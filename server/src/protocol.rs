//! Wire protocol between server and client.
//!
//! This file is the source of truth. ts-rs generates the matching TypeScript
//! types into `client/src/net/protocol/` whenever `cargo test` runs, so run it
//! (or `bun run gen:protocol`) after any change here and commit the output.
//!
//! Messages are JSON text frames for now so they're easy to read in devtools.
//! Everything goes through [`encode`] / [`decode`], so swapping to a binary
//! codec later only touches this file and `client/src/net/codec.ts`.
//!
//! Coordinates: metres, right-handed, +Y up, -Z forward (three.js convention).

use axum::extract::ws::Message;
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlayerId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EntityId(pub u32);

/// `[x, y, z]`
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Vec3(pub [f64; 3]);

/// Unit quaternion `[x, y, z, w]` (same order as three.js `Quaternion.fromArray`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Quat(pub [f64; 4]);

/// Client → server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum ClientMsg {
    /// Latency probe; echoed back as [`ServerMsg::Pong`].
    Ping { client_time: f64 },
    /// Current control state. Replaces whatever was sent before.
    /// `thrust` is a world-space direction with length ≤ 1.
    Input { thrust: Vec3 },
}

/// Server → client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum ServerMsg {
    /// Always the first message on a connection.
    Welcome { player_id: PlayerId, tick_rate: u32 },
    Pong { client_time: f64 },
    /// Full world state as of `tick`. Sent every tick.
    Snapshot { tick: u32, entities: Vec<EntityState> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EntityState {
    pub id: EntityId,
    pub kind: EntityKind,
    pub owner: Option<PlayerId>,
    pub position: Vec3,
    pub velocity: Vec3,
    pub orientation: Quat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EntityKind {
    Ship,
}

pub fn encode(msg: &ServerMsg) -> Message {
    // Infallible for these types: no maps with non-string keys, no custom Serialize impls.
    let json = serde_json::to_string(msg).expect("ServerMsg always serializes");
    Message::Text(json.into())
}

pub fn decode(text: &str) -> Result<ClientMsg, serde_json::Error> {
    serde_json::from_str(text)
}

impl From<DVec3> for Vec3 {
    fn from(v: DVec3) -> Self {
        Self(v.to_array())
    }
}

impl From<Vec3> for DVec3 {
    fn from(v: Vec3) -> Self {
        DVec3::from_array(v.0)
    }
}

impl From<DQuat> for Quat {
    fn from(q: DQuat) -> Self {
        Self(q.to_array())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(msg: &ServerMsg) -> String {
        match encode(msg) {
            Message::Text(text) => text.as_str().to_owned(),
            other => panic!("expected a text frame, got {other:?}"),
        }
    }

    #[test]
    fn decodes_client_messages() {
        assert_eq!(
            decode(r#"{"type":"ping","clientTime":12.5}"#).unwrap(),
            ClientMsg::Ping { client_time: 12.5 }
        );
        assert_eq!(
            decode(r#"{"type":"input","thrust":[0,0,-1]}"#).unwrap(),
            ClientMsg::Input { thrust: Vec3([0.0, 0.0, -1.0]) }
        );
        assert!(decode(r#"{"type":"nope"}"#).is_err());
    }

    #[test]
    fn encodes_server_messages() {
        let welcome = ServerMsg::Welcome { player_id: PlayerId(7), tick_rate: 30 };
        assert_eq!(encoded(&welcome), r#"{"type":"welcome","playerId":7,"tickRate":30}"#);

        let snapshot = ServerMsg::Snapshot {
            tick: 3,
            entities: vec![EntityState {
                id: EntityId(1),
                kind: EntityKind::Ship,
                owner: None,
                position: Vec3([1.0, 2.0, 3.0]),
                velocity: Vec3([0.0, 0.0, 0.0]),
                orientation: Quat([0.0, 0.0, 0.0, 1.0]),
            }],
        };
        assert_eq!(
            encoded(&snapshot),
            r#"{"type":"snapshot","tick":3,"entities":[{"id":1,"kind":"ship","owner":null,"position":[1.0,2.0,3.0],"velocity":[0.0,0.0,0.0],"orientation":[0.0,0.0,0.0,1.0]}]}"#
        );
    }
}
