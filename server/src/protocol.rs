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
//!
//! Bump [`PROTOCOL_VERSION`] whenever a message changes shape. A client built
//! from a different version refuses to play rather than misreading the wire.

use std::ops::{Index, IndexMut};

use axum::extract::ws::Message;
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The shape of every message below. Sent in [`ServerMsg::Welcome`]; `cargo
/// test` also writes it to the client as `PROTOCOL_VERSION` (see the
/// `export_bindings_protocol_version` test), so the two can be compared.
pub const PROTOCOL_VERSION: u32 = 3;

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
        /// World-space unit vector along the pilot's line of sight, or zero.
        /// While `thrust` leads forward along it, the tug turns its nose onto
        /// it. Thrust any other way (strafing, reversing, braking) comes from
        /// jets and doesn't turn the tug.
        aim: Vec3,
        /// Burn harder: multiplies thrust.
        boost: bool,
        /// Asteroid to run the mining laser on. Ignored unless it's in range.
        mine: Option<EntityId>,
    },
    /// Turns the tug's flight computer on or off; only the pilot's counts.
    /// On: `thrust` sets a velocity to reach and hold, and letting go brakes
    /// to a stop. Off: `thrust` is raw thrust. It comes back on whenever the
    /// pilot seat changes hands. `ShipState::assist` shows what's in force.
    Assist { on: bool },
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
    /// Always the first message on an accepted connection. `protocol_version`
    /// is this server's [`PROTOCOL_VERSION`].
    Welcome {
        protocol_version: u32,
        player_id: PlayerId,
        tick_rate: u32,
        rules: Rules,
    },
    /// Every crew slot is taken. The server closes the connection after this.
    Full {
        max_players: u32,
    },
    Pong {
        client_time: f64,
    },
    /// Every asteroid in the field. Sent after `Welcome`, when the level
    /// resets, and to resync a client that missed snapshots (and with them
    /// asteroid changes). Replaces whatever the client had.
    Field {
        asteroids: Vec<AsteroidState>,
        /// The level's rubble-pile landmarks. They never change mid-level.
        landmarks: Vec<LandmarkState>,
    },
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
    /// Tonnes of propellant in a tug's full tanks.
    pub propellant_capacity: f64,
    /// Furthest the mining laser reaches, measured to the asteroid's surface.
    pub mining_range: f64,
    /// How far off the nose the laser turret swings (radians), measured to
    /// the rock's nearest edge. Behind that, the tug has to turn first.
    pub laser_arc: f64,
    /// Centre of the mothership's delivery zone, in the mothership's local frame.
    pub dock_offset: Vec3,
    /// Radius of the delivery zone. Cargo unloads automatically inside it.
    pub dock_range: f64,
    /// How quickly a tug swings onto its pilot's line of sight (1/s): each
    /// second it closes all but `exp(-turn_rate)` of the angle that's left.
    pub turn_rate: f64,
    /// The nose follows the line of sight only while the thrust along it
    /// (thrust · aim, thrust at most 1) is above this.
    pub min_thrust_to_turn: f64,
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
    /// Only thrust along the nose counts; jets make no plume.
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
    /// Flies the tug: thrust, boost and the flight computer.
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
    /// Tonnes left in the tanks.
    pub propellant: f64,
    /// Velocity change the tanks can still buy at the tug's current mass, m/s.
    pub delta_v: f64,
    /// Estimated tonnes to fly back to the delivery zone from here and stop,
    /// with today's load. 0 inside the zone.
    pub propellant_home: f64,
    /// Flight computer on (set by whoever flies).
    pub assist: bool,
    /// The flight computer's speed limit right now, m/s: what full thrust can
    /// stop in a couple of seconds, so a heavier tug is slower. `None` with
    /// the assist off.
    pub speed_limit: Option<f64>,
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

/// A rubble-pile landmark: hundreds of metres across, not mined, but solid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LandmarkState {
    pub position: Vec3,
    /// Size, m: one unit of `shape`.
    pub radius: f64,
    /// Takes the landmark's local frame (+Y is its spin axis) into the world.
    pub orientation: Quat,
    pub shape: LandmarkShape,
    /// Picks the surface detail to draw (lumps, boulders, small craters),
    /// which stays within a couple of percent of the shape's surface.
    pub seed: u32,
}

/// A landmark's shape in its own frame, in units of its radius. Its surface
/// along a unit direction is the body, unioned with the lobes, sliced by the
/// cuts, then dented by the craters: see `Shape::surface` in
/// server/src/game/field.rs, which ships collide with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LandmarkShape {
    /// The body: a top with equatorial radius 1 along Z and `stretch` along
    /// X, polar radius `squash`, and an outline that's a superellipse of
    /// exponent `profile` (2 is a spheroid, lower a sharper waist).
    pub squash: f64,
    pub stretch: f64,
    pub profile: f64,
    pub lobes: Vec<LandmarkLobe>,
    pub cuts: Vec<LandmarkCut>,
    pub craters: Vec<LandmarkCrater>,
}

/// An axis-aligned ellipsoid unioned with a landmark's body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LandmarkLobe {
    pub centre: Vec3,
    pub radii: Vec3,
}

/// A flat face: nothing lies further than `offset` along the unit `normal`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LandmarkCut {
    pub normal: Vec3,
    pub offset: f64,
}

/// A bowl around the unit direction `centre`, `size` radians across (its
/// angular radius) and `depth` deep, with a rim a quarter as high.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LandmarkCrater {
    pub centre: Vec3,
    pub size: f64,
    pub depth: f64,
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
    /// Tonnes of propellant the mothership has pumped into tugs this level.
    pub propellant_issued: f64,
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

/// Reads a client frame. `None` for frames that carry no message (pings,
/// pongs, close and, for now, binary), which the connection handles itself.
pub fn decode(frame: &Message) -> Option<Result<ClientMsg, serde_json::Error>> {
    match frame {
        Message::Text(text) => Some(serde_json::from_str(text)),
        _ => None,
    }
}

/// The frame that ends a connection, e.g. after turning a player away.
pub fn close() -> Message {
    Message::Close(None)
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

    fn decode_text(text: &str) -> Result<ClientMsg, serde_json::Error> {
        decode(&Message::Text(text.into())).expect("a text frame carries a message")
    }

    fn encoded(msg: &ServerMsg) -> String {
        match encode(msg) {
            Message::Text(text) => text.as_str().to_owned(),
            other => panic!("expected a text frame, got {other:?}"),
        }
    }

    #[test]
    fn decodes_client_messages() {
        assert_eq!(decode_text(r#"{"type":"ping","clientTime":12.5}"#).unwrap(), ClientMsg::Ping { client_time: 12.5 });
        assert_eq!(
            decode_text(r#"{"type":"input","thrust":[0,0,-1],"aim":[0,0,-1],"boost":true,"mine":42}"#).unwrap(),
            ClientMsg::Input {
                thrust: Vec3([0.0, 0.0, -1.0]),
                aim: Vec3([0.0, 0.0, -1.0]),
                boost: true,
                mine: Some(EntityId(42))
            }
        );
        assert_eq!(
            decode_text(r#"{"type":"input","thrust":[0,0,0],"aim":[0,0,0],"boost":false,"mine":null}"#).unwrap(),
            ClientMsg::Input { thrust: Vec3([0.0, 0.0, 0.0]), aim: Vec3([0.0, 0.0, 0.0]), boost: false, mine: None }
        );
        assert_eq!(decode_text(r#"{"type":"assist","on":false}"#).unwrap(), ClientMsg::Assist { on: false });
        assert_eq!(
            decode_text(r#"{"type":"takeSeat","ship":3,"seat":"cutter"}"#).unwrap(),
            ClientMsg::TakeSeat { ship: EntityId(3), seat: Seat::Cutter }
        );
        assert!(decode_text(r#"{"type":"nope"}"#).is_err());
        assert!(decode(&Message::Ping(Default::default())).is_none(), "control frames carry no message");
    }

    #[test]
    fn encodes_server_messages() {
        let full = ServerMsg::Full { max_players: 4 };
        assert_eq!(encoded(&full), r#"{"type":"full","maxPlayers":4}"#);

        let welcome = ServerMsg::Welcome {
            protocol_version: 7,
            player_id: PlayerId(2),
            tick_rate: 30,
            rules: Rules {
                max_players: 4,
                cargo_capacity: 60.0,
                propellant_capacity: 18.0,
                mining_range: 80.0,
                laser_arc: 1.5,
                dock_offset: Vec3([0.0, 0.0, 10.0]),
                dock_range: 40.0,
                turn_rate: 4.0,
                min_thrust_to_turn: 0.05,
            },
        };
        assert_eq!(
            encoded(&welcome),
            concat!(
                r#"{"type":"welcome","protocolVersion":7,"playerId":2,"tickRate":30,"rules":{"maxPlayers":4,"#,
                r#""cargoCapacity":60.0,"propellantCapacity":18.0,"miningRange":80.0,"laserArc":1.5,"#,
                r#""dockOffset":[0.0,0.0,10.0],"#,
                r#""dockRange":40.0,"turnRate":4.0,"minThrustToTurn":0.05}}"#
            )
        );

        let field = ServerMsg::Field {
            asteroids: vec![AsteroidState {
                id: EntityId(9),
                resource: Resource::Platinum,
                position: Vec3([1.0, 2.0, 3.0]),
                radius: 8.0,
                remaining: 30.0,
            }],
            landmarks: vec![LandmarkState {
                position: Vec3([4.0, 5.0, 6.0]),
                radius: 200.0,
                orientation: Quat([0.0, 0.0, 0.0, 1.0]),
                shape: LandmarkShape {
                    squash: 0.9,
                    stretch: 1.1,
                    profile: 1.6,
                    lobes: vec![LandmarkLobe { centre: Vec3([1.0, 0.0, 0.0]), radii: Vec3([0.5, 0.5, 0.5]) }],
                    cuts: vec![LandmarkCut { normal: Vec3([0.0, 1.0, 0.0]), offset: 0.8 }],
                    craters: vec![LandmarkCrater { centre: Vec3([0.0, 0.0, 1.0]), size: 0.3, depth: 0.05 }],
                },
                seed: 11,
            }],
        };
        assert_eq!(
            encoded(&field),
            concat!(
                r#"{"type":"field","asteroids":[{"id":9,"resource":"platinum","position":[1.0,2.0,3.0],"#,
                r#""radius":8.0,"remaining":30.0}],"landmarks":[{"position":[4.0,5.0,6.0],"radius":200.0,"#,
                r#""orientation":[0.0,0.0,0.0,1.0],"shape":{"squash":0.9,"stretch":1.1,"profile":1.6,"#,
                r#""lobes":[{"centre":[1.0,0.0,0.0],"radii":[0.5,0.5,0.5]}],"#,
                r#""cuts":[{"normal":[0.0,1.0,0.0],"offset":0.8}],"#,
                r#""craters":[{"centre":[0.0,0.0,1.0],"size":0.3,"depth":0.05}]},"seed":11}]}"#
            )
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
                propellant_issued: 0.0,
            },
        };
        assert_eq!(
            encoded(&snapshot),
            concat!(
                r#"{"type":"snapshot","tick":3,"entities":[{"id":1,"kind":"mothership","#,
                r#""position":[1.0,2.0,3.0],"velocity":[0.0,0.0,0.0],"orientation":[0.0,0.0,0.0,1.0],"throttle":0.0}],"#,
                r#""players":[],"ships":[],"asteroids":[],"mission":{"phase":"recall","elapsed":1.5,"timer":60.0,"#,
                r#""required":{"ice":1.0,"iron":2.0,"platinum":3.0},"delivered":{"ice":0.0,"iron":0.0,"platinum":0.0},"#,
                r#""propellantIssued":0.0}}"#
            )
        );
    }

    /// Writes `PROTOCOL_VERSION` beside the ts-rs bindings so the client can
    /// compare it with the server's. Named like ts-rs's own export tests so
    /// `bun run gen:protocol` runs it too.
    #[test]
    fn export_bindings_protocol_version() {
        let dir = std::env::var("TS_RS_EXPORT_DIR").unwrap_or_else(|_| "./bindings".into());
        let path = std::path::Path::new(&dir).join("ProtocolVersion.ts");
        let contents = format!(
            "// Generated from PROTOCOL_VERSION in server/src/protocol.rs by `cargo test`. Do not edit this file manually.\n\n\
             /** The wire protocol this client was built for. The server sends its own in `welcome`. */\n\
             export const PROTOCOL_VERSION = {PROTOCOL_VERSION};\n"
        );
        // Leave the file alone when it's current, so the dev server doesn't reload for nothing.
        if std::fs::read_to_string(&path).ok().as_deref() != Some(contents.as_str()) {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, contents).unwrap();
        }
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
