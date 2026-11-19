//! WebSocket connections. Each socket gets a reader and a writer task; the
//! reader decodes client messages and forwards them to the game loop, the
//! writer drains this client's outbound channel onto the socket.

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::AppState;
use crate::game::Command;
use crate::protocol::{self, ClientMsg, ServerMsg};

/// Client messages are tiny; anything bigger is a bug or abuse.
const MAX_MESSAGE_BYTES: usize = 16 * 1024;
/// Outbound frames buffered per client before snapshots start being dropped.
const OUTBOUND_BUFFER: usize = 64;

pub async fn upgrade(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let player_id = state.next_player_id();
    let (outbound, mut outbound_rx) = mpsc::channel::<Message>(OUTBOUND_BUFFER);
    state.game.send(Command::Join { player_id, outbound: outbound.clone() }).await;

    let (mut sink, mut stream) = socket.split();

    let mut writer = tokio::spawn(async move {
        while let Some(msg) = outbound_rx.recv().await {
            if sink.send(msg).await.is_err() {
                break;
            }
        }
    });

    let game = state.game.clone();
    let mut reader = tokio::spawn(async move {
        while let Some(Ok(msg)) = stream.next().await {
            let text = match msg {
                Message::Text(text) => text,
                Message::Close(_) => break,
                // axum answers protocol-level pings itself; we don't use binary yet.
                _ => continue,
            };
            match protocol::decode(&text) {
                Ok(ClientMsg::Ping { client_time }) => {
                    // Answered here rather than in the game loop so RTT excludes tick latency.
                    let _ = outbound.try_send(protocol::encode(&ServerMsg::Pong { client_time }));
                }
                Ok(ClientMsg::Input { thrust, boost, mine }) => {
                    game.send(Command::Input { player_id, thrust, boost, mine }).await;
                }
                Ok(ClientMsg::TakeSeat { ship, seat }) => {
                    game.send(Command::TakeSeat { player_id, ship, seat }).await;
                }
                Err(err) => warn!(player = player_id.0, %err, "bad client message"),
            }
        }
    });

    // Whichever side finishes first (client hung up, or socket write failed)
    // tears down the other. The game loop holds an outbound sender, so the
    // writer would otherwise never see its channel close.
    tokio::select! {
        _ = &mut writer => reader.abort(),
        _ = &mut reader => writer.abort(),
    }

    state.game.send(Command::Leave { player_id }).await;
    debug!(player = player_id.0, "connection closed");
}
