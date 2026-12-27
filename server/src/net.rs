//! WebSocket connections. Each socket gets a reader and a writer task; the
//! reader decodes client messages and forwards them to the game loop, the
//! writer drains this client's outbound channel onto the socket.

use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::{SinkExt, Stream, StreamExt};
use tokio::sync::{OwnedSemaphorePermit, mpsc, oneshot};
use tokio::time::{self, MissedTickBehavior};
use tracing::{debug, warn};

use crate::AppState;
use crate::game::{self, Command, Controls, CutterControls};
use crate::protocol::{self, ClientMsg, PROTOCOL_VERSION, SeatToken, ServerMsg};

/// Client messages are tiny; anything bigger is a bug or abuse. Capping the
/// frame as well as the message stops a frame header from reserving more.
const MAX_MESSAGE_BYTES: usize = 16 * 1024;
/// Outbound frames buffered per client before snapshots start being dropped.
const OUTBOUND_BUFFER: usize = 64;
/// Sockets open at once: the crew, plus room for players being turned away.
pub const MAX_SOCKETS: usize = 32;
/// How often the server sends a WebSocket ping. Browsers answer these in
/// their network stack, so a hidden tab whose timers are throttled still
/// shows it's alive.
const HEARTBEAT: Duration = Duration::from_secs(5);
/// A socket that sends nothing at all (not even a pong) for this long is
/// dead: a dropped network or a sleeping laptop. Closing it frees the seat
/// and stops the tug flying on its last input.
const IDLE_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a new connection may take to say who is there.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// A client that won't take a frame for this long has stopped reading.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn upgrade(ws: WebSocketUpgrade, headers: HeaderMap, State(state): State<AppState>) -> Response {
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    if !origin_allowed(origin, host, &state.allowed_origins) {
        warn!(?origin, "refusing a WebSocket opened by another site");
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let Ok(permit) = state.sockets.clone().try_acquire_owned() else {
        warn!("too many sockets open; refusing a connection");
        return (StatusCode::SERVICE_UNAVAILABLE, "too many connections").into_response();
    };
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .max_frame_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, state, permit))
}

/// `_permit` holds this socket's place under `MAX_SOCKETS` until it closes.
async fn handle_socket(socket: WebSocket, state: AppState, _permit: OwnedSemaphorePermit) {
    let player_id = state.next_player_id();
    let (outbound, mut outbound_rx) = mpsc::channel::<Message>(OUTBOUND_BUFFER);
    let (mut sink, mut stream) = socket.split();

    let mut writer = tokio::spawn(async move {
        let mut heartbeat = time::interval(HEARTBEAT);
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let msg = tokio::select! {
                msg = outbound_rx.recv() => match msg {
                    Some(msg) => msg,
                    None => break,
                },
                _ = heartbeat.tick() => Message::Ping(Bytes::new()),
            };
            match time::timeout(WRITE_TIMEOUT, sink.send(msg)).await {
                Ok(Ok(())) => {}
                Ok(Err(_)) => break,
                Err(_) => {
                    debug!(player = player_id.0, "client stopped reading; closing");
                    break;
                }
            }
        }
    });

    let seated = match time::timeout(HELLO_TIMEOUT, first_message(&mut stream)).await {
        Ok(Some(Greeting::Hello { token, was })) => {
            let (joined, answer) = oneshot::channel();
            state.game.send(Command::Join { player_id, token, was, outbound: outbound.clone(), joined }).await;
            answer.await.unwrap_or(false)
        }
        Ok(Some(Greeting::Outdated)) => {
            // The client reads the version in the welcome and tells its player.
            let _ = outbound.try_send(protocol::encode(&game::welcome(player_id)));
            let _ = outbound.try_send(protocol::close());
            false
        }
        Ok(None) | Err(_) => false,
    };
    if !seated {
        // Turned away: the crew is full, or the page isn't one of this
        // version's. The writer flushes the reason and the close frame, then
        // ends once both senders are gone; nothing more is read.
        drop(outbound);
        if time::timeout(WRITE_TIMEOUT, &mut writer).await.is_err() {
            writer.abort();
        }
        debug!(player = player_id.0, "connection refused");
        return;
    }

    let game = state.game.clone();
    let mut reader = tokio::spawn(async move {
        loop {
            let msg = match time::timeout(IDLE_TIMEOUT, stream.next()).await {
                Ok(Some(Ok(msg))) => msg,
                Ok(_) => break, // closed or failed
                Err(_) => {
                    debug!(player = player_id.0, "nothing heard from client; closing");
                    break;
                }
            };
            if let Message::Close(_) = msg {
                break;
            }
            // axum answers protocol-level pings itself, and pongs only prove
            // the client is alive: neither carries a message.
            let Some(decoded) = protocol::decode(&msg) else { continue };
            match decoded {
                Ok(ClientMsg::Ping { client_time }) => {
                    // Answered here rather than in the game loop so RTT excludes tick latency.
                    let _ = outbound.try_send(protocol::encode(&ServerMsg::Pong { client_time }));
                }
                Ok(ClientMsg::Input { thrust, aim, turn, roll, boost }) => {
                    let controls = Controls { thrust, aim, turn, roll, boost };
                    game.send(Command::Input { player_id, controls }).await;
                }
                Ok(ClientMsg::Cutter { firing, power, sweep, spot, focus, aim, cell: [row, column] }) => {
                    let cell = (row.into(), column.into());
                    let controls = CutterControls { firing, power, sweep, spot, focus, aim: aim.into(), cell };
                    game.send(Command::Cutter { player_id, controls }).await;
                }
                Ok(ClientMsg::CutterJob { job }) => {
                    game.send(Command::CutterJob { player_id, job }).await;
                }
                Ok(ClientMsg::Assist { on }) => {
                    game.send(Command::SetAssist { player_id, on }).await;
                }
                Ok(ClientMsg::TakeSeat { ship, seat }) => {
                    game.send(Command::TakeSeat { player_id, ship, seat }).await;
                }
                Ok(ClientMsg::Interact { action }) => {
                    game.send(Command::Interact { player_id, action }).await;
                }
                Ok(ClientMsg::OpenSystem { system }) => {
                    game.send(Command::OpenSystem { player_id, system }).await;
                }
                Ok(ClientMsg::PatchIn { ship }) => game.send(Command::PatchIn { player_id, ship }).await,
                Ok(ClientMsg::Launch) => game.send(Command::Launch { player_id }).await,
                Ok(ClientMsg::ProposeWait { days }) => game.send(Command::ProposeWait { player_id, days }).await,
                Ok(ClientMsg::VoteWait { yes, days }) => game.send(Command::VoteWait { player_id, yes, days }).await,
                Ok(ClientMsg::VoteLeave { yes }) => game.send(Command::VoteLeave { player_id, yes }).await,
                Ok(ClientMsg::BuyUpgrade { upgrade }) => game.send(Command::BuyUpgrade { player_id, upgrade }).await,
                Ok(ClientMsg::BuySpare { spare }) => game.send(Command::BuySpare { player_id, spare }).await,
                Ok(ClientMsg::QueueResearch { research }) => {
                    game.send(Command::QueueResearch { player_id, research }).await;
                }
                Ok(ClientMsg::MoveResearch { research, to }) => {
                    game.send(Command::MoveResearch { player_id, research, to }).await;
                }
                Ok(ClientMsg::UnqueueResearch { research }) => {
                    game.send(Command::UnqueueResearch { player_id, research }).await;
                }
                Ok(ClientMsg::VoteStart { yes }) => game.send(Command::VoteStart { player_id, yes }).await,
                Ok(ClientMsg::VoteNewExpedition { yes }) => {
                    game.send(Command::VoteNewExpedition { player_id, yes }).await;
                }
                Ok(ClientMsg::Active) => game.send(Command::Active { player_id }).await,
                Ok(ClientMsg::Look { head }) => game.send(Command::Look { player_id, head }).await,
                Ok(ClientMsg::Hello { .. }) => debug!(player = player_id.0, "a second hello; ignored"),
                Err(err) => warn!(player = player_id.0, %err, "bad client message"),
            }
        }
    });

    // Whichever side finishes first (client hung up, went quiet, or a socket
    // write failed) tears down the other. The game loop holds an outbound
    // sender, so the writer would otherwise never see its channel close.
    tokio::select! {
        _ = &mut writer => reader.abort(),
        _ = &mut reader => writer.abort(),
    }

    state.game.send(Command::Leave { player_id }).await;
    debug!(player = player_id.0, "connection closed");
}

/// How a connection opens.
#[derive(Debug, PartialEq)]
enum Greeting {
    Hello {
        token: SeatToken,
        was: Option<SeatToken>,
    },
    /// The page was built for another version of the protocol: it said so, or
    /// it began with something other than a hello that this server can read.
    Outdated,
}

/// Reads what a new connection says first. `None` if the connection ends before that.
async fn first_message<E>(stream: &mut (impl Stream<Item = Result<Message, E>> + Unpin)) -> Option<Greeting> {
    loop {
        let msg = stream.next().await?.ok()?;
        if let Message::Close(_) = msg {
            return None;
        }
        // Pings and pongs carry no message.
        let Some(decoded) = protocol::decode(&msg) else { continue };
        return Some(match decoded {
            Ok(ClientMsg::Hello { protocol_version: PROTOCOL_VERSION, token, was }) => Greeting::Hello { token, was },
            _ => Greeting::Outdated,
        });
    }
}

/// Browsers send `Origin` with every WebSocket handshake, so checking it stops
/// another website a player has open from joining their game. Allowed: no
/// `Origin` (not a browser), the host the page itself came from, a loopback
/// origin (a dev server on another port), or one listed in `ALLOWED_ORIGINS`.
fn origin_allowed(origin: Option<&str>, host: Option<&str>, allowed: &[String]) -> bool {
    let Some(origin) = origin else { return true };
    if allowed.iter().any(|a| a.eq_ignore_ascii_case(origin)) {
        return true;
    }
    let Some((_, authority)) = origin.split_once("://") else { return false };
    if host.is_some_and(|h| h.eq_ignore_ascii_case(authority)) {
        return true;
    }
    let hostname = match authority.strip_prefix('[') {
        Some(ipv6) => ipv6.split(']').next().unwrap_or_default(),
        None => authority.rsplit_once(':').map_or(authority, |(name, _port)| name),
    };
    matches!(hostname.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "::1")
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use axum::extract::ws::Message;
    use futures_util::stream;

    use super::{Greeting, first_message, origin_allowed};
    use crate::protocol::{PROTOCOL_VERSION, SeatToken};

    async fn greeting(frames: &[Message]) -> Option<Greeting> {
        let frames: Vec<Result<Message, Infallible>> = frames.iter().cloned().map(Ok).collect();
        first_message(&mut stream::iter(frames)).await
    }

    #[tokio::test]
    async fn a_connection_says_who_is_there_before_it_gets_a_seat() {
        let hello = |version: u32| {
            let digits = "0".repeat(31);
            let text =
                format!(r#"{{"type":"hello","protocolVersion":{version},"token":"{digits}a","was":"{digits}b"}}"#);
            Message::Text(text.into())
        };
        let token = SeatToken::test;
        let known = Some(Greeting::Hello { token: token(0xa), was: Some(token(0xb)) });
        assert_eq!(greeting(&[hello(PROTOCOL_VERSION)]).await, known);
        assert_eq!(greeting(&[Message::Ping(Default::default()), hello(PROTOCOL_VERSION)]).await, known);

        // A page from before there was a hello opens with a ping of its own.
        let old = Message::Text(r#"{"type":"ping","clientTime":1}"#.into());
        assert_eq!(greeting(&[old]).await, Some(Greeting::Outdated));
        assert_eq!(greeting(&[hello(PROTOCOL_VERSION + 1)]).await, Some(Greeting::Outdated));
        assert_eq!(greeting(&[Message::Text("nonsense".into())]).await, Some(Greeting::Outdated));
        assert_eq!(greeting(&[Message::Close(None)]).await, None);
        assert_eq!(greeting(&[]).await, None);
    }

    #[test]
    fn only_this_site_loopback_or_listed_origins_may_connect() {
        let none: &[String] = &[];
        let ok = |origin, host| origin_allowed(Some(origin), host, none);
        assert!(origin_allowed(None, Some("game.example:3000"), none), "not a browser");
        assert!(ok("http://game.example:3000", Some("game.example:3000")), "the page's own host");
        assert!(ok("http://localhost:5173", Some("127.0.0.1:3000")), "the dev server");
        assert!(ok("http://127.0.0.1:5173", None));
        assert!(ok("http://[::1]:5173", None));
        assert!(!ok("https://evil.example", Some("127.0.0.1:3000")));
        assert!(!ok("http://localhost.evil.example", Some("127.0.0.1:3000")));
        assert!(!ok("null", Some("127.0.0.1:3000")), "sandboxed pages and files");
        let listed = ["https://play.example".to_owned()];
        assert!(origin_allowed(Some("https://play.example"), Some("api.example"), &listed));
    }
}
