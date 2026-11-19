//! The authoritative simulation.
//!
//! One task owns all game state and advances it at a fixed tick rate.
//! Connections never touch the world directly: they send [`Command`]s through
//! a [`GameHandle`], and the loop pushes encoded messages back through each
//! client's outbound channel. No locks, and every state change happens at a
//! tick boundary in arrival order.

mod world;

use std::collections::HashMap;
use std::time::Duration;

use axum::extract::ws::Message;
use tokio::sync::mpsc::{self, error::TryRecvError, error::TrySendError};
use tokio::time::{self, MissedTickBehavior};
use tracing::{debug, info, warn};

use crate::protocol::{self, PlayerId, ServerMsg, Vec3};
use world::World;

pub const TICK_RATE: u32 = 30;
const COMMAND_BUFFER: usize = 4096;

pub enum Command {
    Join { player_id: PlayerId, outbound: mpsc::Sender<Message> },
    Leave { player_id: PlayerId },
    Input { player_id: PlayerId, thrust: Vec3 },
}

#[derive(Clone)]
pub struct GameHandle {
    commands: mpsc::Sender<Command>,
}

impl GameHandle {
    pub async fn send(&self, command: Command) {
        if self.commands.send(command).await.is_err() {
            warn!("game loop has stopped; dropping command");
        }
    }
}

pub fn spawn() -> GameHandle {
    let (commands, rx) = mpsc::channel(COMMAND_BUFFER);
    tokio::spawn(run(rx));
    GameHandle { commands }
}

async fn run(mut commands: mpsc::Receiver<Command>) {
    let dt = 1.0 / f64::from(TICK_RATE);
    let mut interval = time::interval(Duration::from_secs_f64(dt));
    // If a tick overruns, skip the missed ones rather than bursting to catch up.
    // The sim always advances by a fixed `dt`, so overload slows game time down.
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut world = World::default();
    let mut clients: HashMap<PlayerId, mpsc::Sender<Message>> = HashMap::new();
    info!(tick_rate = TICK_RATE, "game loop started");

    loop {
        interval.tick().await;

        loop {
            match commands.try_recv() {
                Ok(command) => apply(command, &mut world, &mut clients),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        world.step(dt);

        if !clients.is_empty() {
            broadcast(&mut clients, &protocol::encode(&world.snapshot()));
        }
    }
}

fn apply(command: Command, world: &mut World, clients: &mut HashMap<PlayerId, mpsc::Sender<Message>>) {
    match command {
        Command::Join { player_id, outbound } => {
            world.add_player(player_id);
            let welcome = ServerMsg::Welcome { player_id, tick_rate: TICK_RATE };
            // The channel is fresh, so this only fails if the client already hung up.
            if outbound.try_send(protocol::encode(&welcome)).is_ok() {
                clients.insert(player_id, outbound);
            }
            info!(player = player_id.0, players = world.player_count(), "player joined");
        }
        Command::Leave { player_id } => {
            world.remove_player(player_id);
            clients.remove(&player_id);
            info!(player = player_id.0, players = world.player_count(), "player left");
        }
        Command::Input { player_id, thrust } => world.set_thrust(player_id, thrust),
    }
}

/// Sends `msg` to every client without blocking the tick. A client whose
/// buffer is full just misses this snapshot; the next one supersedes it anyway.
fn broadcast(clients: &mut HashMap<PlayerId, mpsc::Sender<Message>>, msg: &Message) {
    clients.retain(|player_id, outbound| match outbound.try_send(msg.clone()) {
        Ok(()) => true,
        Err(TrySendError::Full(_)) => {
            debug!(player = player_id.0, "client lagging; dropped a snapshot");
            true
        }
        Err(TrySendError::Closed(_)) => false,
    });
}
