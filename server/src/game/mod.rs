//! The authoritative simulation.
//!
//! One task owns all game state and advances it at a fixed tick rate.
//! Connections never touch the world directly: they send [`Command`]s through
//! a [`GameHandle`], and the loop pushes encoded messages back through each
//! client's outbound channel. No locks, and every state change happens at a
//! tick boundary in arrival order.

mod burn_window;
mod campaign;
#[cfg(test)]
mod crew_bot;
mod cutter;
mod field;
mod maintenance;
mod meridian;
mod mid_belt;
mod rocks;
mod shapes;
mod world;

// First drafts of the systems still to come, one module each, written but not
// yet wired into the world. Each builds only with its own feature, so a draft
// in progress never breaks the default build: `cargo test -p server --features
// draft-harvesters`, or `--features drafts` for both. Design notes are in
// docs/design/systems/.
#[cfg(feature = "draft-harvesters")]
mod harvesters;

use std::collections::HashMap;
use std::time::Duration;

use axum::extract::ws::Message;
use tokio::sync::mpsc::{self, error::TryRecvError, error::TrySendError};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::{self, MissedTickBehavior};
use tracing::{debug, info, warn};

use crate::protocol::{self, CutterJob, EntityId, PlayerId, Seat, ServerMsg, SystemAction, TugSystem};
pub use cutter::Controls as CutterControls;
pub use maintenance::Director;
pub use world::{Controls, WorldConfig};
use world::{MAX_PLAYERS, World};

pub const TICK_RATE: u32 = 30;
const COMMAND_BUFFER: usize = 4096;

pub enum Command {
    /// `joined` answers whether the player got a seat. The connection waits
    /// for it before reading anything, so `Welcome` is always first out.
    Join {
        player_id: PlayerId,
        outbound: mpsc::Sender<Message>,
        joined: oneshot::Sender<bool>,
    },
    Leave {
        player_id: PlayerId,
    },
    Input {
        player_id: PlayerId,
        controls: Controls,
    },
    SetAssist {
        player_id: PlayerId,
        on: bool,
    },
    TakeSeat {
        player_id: PlayerId,
        ship: EntityId,
        seat: Seat,
    },
    Launch {
        player_id: PlayerId,
    },
    ProposeWait {
        player_id: PlayerId,
        days: f64,
    },
    VoteWait {
        player_id: PlayerId,
        yes: bool,
    },
    VoteLeave {
        player_id: PlayerId,
        yes: bool,
    },
    Active {
        player_id: PlayerId,
    },
    Look {
        player_id: PlayerId,
        head: [f64; 2],
    },
    Cutter {
        player_id: PlayerId,
        controls: CutterControls,
    },
    CutterJob {
        player_id: PlayerId,
        job: CutterJob,
    },
    /// Work a switch or tool of the player's own tug.
    Interact {
        player_id: PlayerId,
        action: SystemAction,
    },
    OpenSystem {
        player_id: PlayerId,
        system: Option<TugSystem>,
    },
    PatchIn {
        player_id: PlayerId,
        ship: Option<EntityId>,
    },
}

struct Client {
    outbound: mpsc::Sender<Message>,
    /// Needs the whole asteroid field: just joined, a stop started, the crew
    /// waited, or it missed a snapshot (and so maybe some asteroid changes).
    needs_field: bool,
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

/// Starts the game loop. The task only ends if the loop panics (it runs as
/// long as any `GameHandle` exists), so the caller should treat that as fatal.
/// A `drill` plants its faults in place of the random ones.
pub fn spawn(config: WorldConfig, drill: Option<Director>) -> (GameHandle, JoinHandle<()>) {
    let (commands, rx) = mpsc::channel(COMMAND_BUFFER);
    let task = tokio::spawn(run(rx, config, drill));
    (GameHandle { commands }, task)
}

async fn run(mut commands: mpsc::Receiver<Command>, config: WorldConfig, drill: Option<Director>) {
    let dt = 1.0 / f64::from(TICK_RATE);
    let mut interval = time::interval(Duration::from_secs_f64(dt));
    // If a tick overruns, skip the missed ones rather than bursting to catch up.
    // The sim always advances by a fixed `dt`, so overload slows game time down.
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    info!(tick_rate = TICK_RATE, seed = config.seed, quota_scale = config.quota_scale, "game loop started");
    let mut world = World::new(config);
    if let Some(drill) = drill {
        world.set_drill(drill);
    }
    let mut clients: HashMap<PlayerId, Client> = HashMap::new();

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
        if world.take_field_reset() {
            for client in clients.values_mut() {
                client.needs_field = true;
            }
        }

        let scans = world.take_scans();
        if !clients.is_empty() {
            send_field(&mut clients, &world);
            // A client that can't take a scan is flagged for the field, which carries them all.
            for scan in &scans {
                broadcast(&mut clients, &protocol::encode(scan));
            }
            // One that misses this gets the next, a second later.
            if let Some(outlook) = world.outlook() {
                broadcast(&mut clients, &protocol::encode(&outlook));
            }
            broadcast(&mut clients, &protocol::encode(&world.snapshot()));
        }
        for (player_id, msg) in world.take_private() {
            // A client with no room misses this one; how its tug stands is repeated within a second.
            if let Some(client) = clients.get(&player_id) {
                let _ = client.outbound.try_send(protocol::encode(&msg));
            }
        }
    }
}

fn apply(command: Command, world: &mut World, clients: &mut HashMap<PlayerId, Client>) {
    match command {
        Command::Join { player_id, outbound, joined } => {
            if world.add_player(player_id).is_none() {
                // Best effort: if these don't fit, the client was already gone.
                let _ = outbound.try_send(protocol::encode(&ServerMsg::Full { max_players: MAX_PLAYERS }));
                let _ = outbound.try_send(protocol::close());
                let _ = joined.send(false);
                info!(player = player_id.0, "crew full; turned a player away");
                return;
            }
            let welcome = ServerMsg::Welcome {
                protocol_version: protocol::PROTOCOL_VERSION,
                player_id,
                tick_rate: TICK_RATE,
                rules: World::rules(),
            };
            // Nothing else is on this channel yet (the connection waits for
            // `joined` before reading), so this only fails if it already hung up.
            if outbound.try_send(protocol::encode(&welcome)).is_err() {
                world.remove_player(player_id);
                let _ = joined.send(false);
                return;
            }
            clients.insert(player_id, Client { outbound, needs_field: true });
            let _ = joined.send(true);
            info!(player = player_id.0, players = world.player_count(), "player joined");
        }
        Command::Leave { player_id } => {
            world.remove_player(player_id);
            clients.remove(&player_id);
            info!(player = player_id.0, players = world.player_count(), "player left");
        }
        Command::Input { player_id, controls } => world.set_input(player_id, controls),
        Command::SetAssist { player_id, on } => world.set_assist(player_id, on),
        Command::Cutter { player_id, controls } => world.set_cutter(player_id, controls),
        Command::CutterJob { player_id, job } => world.cutter_job(player_id, job),
        Command::Interact { player_id, action } => world.interact(player_id, action),
        Command::OpenSystem { player_id, system } => world.open_system(player_id, system),
        Command::PatchIn { player_id, ship } => world.patch_in(player_id, ship),
        Command::Launch { player_id } => {
            let launched = world.launch(player_id);
            debug!(player = player_id.0, launched, "launch");
        }
        Command::ProposeWait { player_id, days } => {
            let proposed = world.propose_wait(player_id, days);
            debug!(player = player_id.0, days, proposed, "wait proposed");
        }
        Command::VoteWait { player_id, yes } => {
            let counted = world.vote_wait(player_id, yes);
            debug!(player = player_id.0, yes, counted, "vote to wait");
        }
        Command::VoteLeave { player_id, yes } => {
            let counted = world.vote_leave(player_id, yes);
            debug!(player = player_id.0, yes, counted, "vote to leave");
        }
        Command::Active { player_id } => world.touch(player_id),
        Command::Look { player_id, head } => world.turn_head(player_id, head),
        Command::TakeSeat { player_id, ship, seat } => {
            let moved = world.take_seat(player_id, ship, seat);
            debug!(player = player_id.0, ship = ship.0, ?seat, moved, "seat change");
        }
    }
}

/// Sends the whole asteroid field to clients that need it, encoding it at most once.
/// A client with no room keeps the flag and gets it on a later tick.
fn send_field(clients: &mut HashMap<PlayerId, Client>, world: &World) {
    let mut field = None;
    for client in clients.values_mut().filter(|c| c.needs_field) {
        let msg = field.get_or_insert_with(|| protocol::encode(&world.field()));
        if client.outbound.try_send(msg.clone()).is_ok() {
            client.needs_field = false;
        }
    }
}

/// Sends `msg` to every client without blocking the tick. A client whose
/// buffer is full just misses this snapshot; the next one supersedes it, but
/// asteroid changes aren't repeated, so it gets the whole field again.
fn broadcast(clients: &mut HashMap<PlayerId, Client>, msg: &Message) {
    clients.retain(|player_id, client| match client.outbound.try_send(msg.clone()) {
        Ok(()) => true,
        Err(TrySendError::Full(_)) => {
            debug!(player = player_id.0, "client lagging; dropped a snapshot");
            client.needs_field = true;
            true
        }
        Err(TrySendError::Closed(_)) => false,
    });
}
