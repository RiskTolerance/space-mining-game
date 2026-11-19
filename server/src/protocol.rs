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
//! Masses: tonnes.

use std::ops::{Index, IndexMut};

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
    Input {
        /// World-space direction with length ≤ 1.
        thrust: Vec3,
        /// Burn harder: multiplies thrust.
        boost: bool,
        /// Asteroid to run the mining laser on. Ignored unless it's in range.
        mine: Option<EntityId>,
    },
    /// Move to a seat: the other seat in your own tug (swapping with whoever
    /// sits there), or a free seat in the other tug while both tugs are at
    /// the mothership. Refused otherwise.
    TakeSeat { ship: EntityId, seat: Seat },
}

/// Server → client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum ServerMsg {
    /// Always the first message on an accepted connection.
    Welcome { player_id: PlayerId, tick_rate: u32, rules: Rules },
    /// Every crew slot is taken. The server closes the connection after this.
    Full { max_players: u32 },
    Pong { client_time: f64 },
    /// Every asteroid in the field. Sent after `Welcome`, when the level
    /// resets, and to resync a client that missed snapshots (and with them
    /// asteroid changes). Replaces whatever the client had.
    Field { asteroids: Vec<AsteroidState> },
    /// World state as of `tick`. Sent every tick.
    Snapshot {
        tick: u32,
        entities: Vec<EntityState>,
        players: Vec<PlayerState>,
        /// Every tug, crewed or not.
        ships: Vec<ShipState>,
        /// Only asteroids that changed this tick. `remaining == 0` means it
        /// was mined out and is gone.
        asteroids: Vec<AsteroidState>,
        mission: MissionState,
    },
}

/// Fixed numbers the client needs to draw the game. They don't change while connected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Rules {
    pub max_players: u32,
    /// Tonnes a ship's hold carries, all resources together.
    pub cargo_capacity: f64,
    /// Furthest the mining laser reaches, measured to the asteroid's surface.
    pub mining_range: f64,
    /// Centre of the mothership's delivery zone, in the mothership's local frame.
    pub dock_offset: Vec3,
    /// Radius of the delivery zone. Cargo unloads automatically inside it.
    pub dock_range: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EntityState {
    pub id: EntityId,
    pub kind: EntityKind,
    pub position: Vec3,
    pub velocity: Vec3,
    pub orientation: Quat,
    /// Main drive output: 0 = off, 1 = full thrust, more while boosting.
    pub throttle: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EntityKind {
    Ship,
    Mothership,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayerState {
    pub id: PlayerId,
    /// Crew number, `0..max_players`. Stable while connected; names the player.
    pub slot: u32,
    /// The tug this player is aboard.
    pub ship: EntityId,
    pub seat: Seat,
}

/// The two forward seats in a tug.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Seat {
    /// Flies the tug: thrust and boost.
    Pilot,
    /// Runs the mining laser.
    Cutter,
}

impl Seat {
    pub const ALL: [Seat; 2] = [Seat::Pilot, Seat::Cutter];

    pub fn other(self) -> Seat {
        match self {
            Seat::Pilot => Seat::Cutter,
            Seat::Cutter => Seat::Pilot,
        }
    }
}

/// A mining tug. Tugs belong to the crew, not to a player: they exist whether
/// or not anyone is aboard, and their hold and tally survive crew changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShipState {
    pub id: EntityId,
    /// Tug number, `0..tug count`. Picks the paint colour and launch slot.
    pub tug: u32,
    pub pilot: Option<PlayerId>,
    pub cutter: Option<PlayerId>,
    pub cargo: Tonnes,
    /// Everything this tug has unloaded into the mothership this level.
    pub delivered: Tonnes,
    /// The asteroid being mined this tick, if the laser is actually cutting.
    pub mining: Option<EntityId>,
    /// Stowed in the mothership's cargo bay: not drawn or flown. Empty tugs
    /// are always stowed, and everyone is during departure.
    pub docked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AsteroidState {
    pub id: EntityId,
    pub resource: Resource,
    pub position: Vec3,
    /// Current radius; asteroids shrink as they're mined.
    pub radius: f64,
    /// Tonnes left to mine.
    pub remaining: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Resource {
    /// Water ice: drinking water, oxygen and reaction mass.
    Ice,
    /// Nickel-iron: structural metal for repairs.
    Iron,
    /// Platinum-group metals: drive and electronics parts. Rare.
    Platinum,
}

impl Resource {
    pub const ALL: [Resource; 3] = [Resource::Ice, Resource::Iron, Resource::Platinum];
}

/// An amount of each resource, in tonnes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Tonnes {
    pub ice: f64,
    pub iron: f64,
    pub platinum: f64,
}

impl Tonnes {
    pub fn total(&self) -> f64 {
        self.ice + self.iron + self.platinum
    }
}

impl Index<Resource> for Tonnes {
    type Output = f64;
    fn index(&self, resource: Resource) -> &f64 {
        match resource {
            Resource::Ice => &self.ice,
            Resource::Iron => &self.iron,
            Resource::Platinum => &self.platinum,
        }
    }
}

impl IndexMut<Resource> for Tonnes {
    fn index_mut(&mut self, resource: Resource) -> &mut f64 {
        match resource {
            Resource::Ice => &mut self.ice,
            Resource::Iron => &mut self.iron,
            Resource::Platinum => &mut self.platinum,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissionState {
    pub phase: MissionPhase,
    /// Seconds of play this level (counts only while someone is connected).
    pub elapsed: f64,
    /// Seconds left in the current phase, for phases that end on a clock.
    pub timer: Option<f64>,
    /// What the mothership needs before it can leave.
    pub required: Tonnes,
    /// What the crew has unloaded so far.
    pub delivered: Tonnes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MissionPhase {
    /// Fill the quotas.
    Mining,
    /// Quotas met: get back aboard before the timer runs out.
    Recall,
    /// Everyone's aboard and the mothership is burning out of the belt.
    Departing,
    /// Level over. The next one starts when the timer runs out.
    Complete,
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
            decode(r#"{"type":"input","thrust":[0,0,-1],"boost":true,"mine":42}"#).unwrap(),
            ClientMsg::Input { thrust: Vec3([0.0, 0.0, -1.0]), boost: true, mine: Some(EntityId(42)) }
        );
        assert_eq!(
            decode(r#"{"type":"input","thrust":[0,0,0],"boost":false,"mine":null}"#).unwrap(),
            ClientMsg::Input { thrust: Vec3([0.0, 0.0, 0.0]), boost: false, mine: None }
        );
        assert_eq!(
            decode(r#"{"type":"takeSeat","ship":3,"seat":"cutter"}"#).unwrap(),
            ClientMsg::TakeSeat { ship: EntityId(3), seat: Seat::Cutter }
        );
        assert!(decode(r#"{"type":"nope"}"#).is_err());
    }

    #[test]
    fn encodes_server_messages() {
        let full = ServerMsg::Full { max_players: 4 };
        assert_eq!(encoded(&full), r#"{"type":"full","maxPlayers":4}"#);

        let field = ServerMsg::Field {
            asteroids: vec![AsteroidState {
                id: EntityId(9),
                resource: Resource::Platinum,
                position: Vec3([1.0, 2.0, 3.0]),
                radius: 8.0,
                remaining: 30.0,
            }],
        };
        assert_eq!(
            encoded(&field),
            r#"{"type":"field","asteroids":[{"id":9,"resource":"platinum","position":[1.0,2.0,3.0],"radius":8.0,"remaining":30.0}]}"#
        );

        let snapshot = ServerMsg::Snapshot {
            tick: 3,
            entities: vec![EntityState {
                id: EntityId(1),
                kind: EntityKind::Mothership,
                position: Vec3([1.0, 2.0, 3.0]),
                velocity: Vec3([0.0, 0.0, 0.0]),
                orientation: Quat([0.0, 0.0, 0.0, 1.0]),
                throttle: 0.0,
            }],
            players: vec![],
            ships: vec![],
            asteroids: vec![],
            mission: MissionState {
                phase: MissionPhase::Recall,
                elapsed: 1.5,
                timer: Some(60.0),
                required: Tonnes { ice: 1.0, iron: 2.0, platinum: 3.0 },
                delivered: Tonnes::default(),
            },
        };
        assert_eq!(
            encoded(&snapshot),
            concat!(
                r#"{"type":"snapshot","tick":3,"entities":[{"id":1,"kind":"mothership","#,
                r#""position":[1.0,2.0,3.0],"velocity":[0.0,0.0,0.0],"orientation":[0.0,0.0,0.0,1.0],"throttle":0.0}],"#,
                r#""players":[],"ships":[],"asteroids":[],"mission":{"phase":"recall","elapsed":1.5,"timer":60.0,"#,
                r#""required":{"ice":1.0,"iron":2.0,"platinum":3.0},"delivered":{"ice":0.0,"iron":0.0,"platinum":0.0}}}"#
            )
        );
    }

    #[test]
    fn tonnes_index_by_resource() {
        let mut t = Tonnes::default();
        t[Resource::Iron] += 5.0;
        t[Resource::Platinum] = 1.5;
        assert_eq!(t, Tonnes { ice: 0.0, iron: 5.0, platinum: 1.5 });
        assert!((t.total() - 6.5).abs() < 1e-12);
    }
}
