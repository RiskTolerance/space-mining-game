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
pub const PROTOCOL_VERSION: u32 = 23;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlayerId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EntityId(pub u32);

/// Proves that a connection comes from a page the server has met, so that a
/// player who comes back gets their own seat. 32 hexadecimal digits that each
/// page draws at random. A token is a secret between that page and the server:
/// no message to a client carries one, and printing one for a log hides it.
#[derive(Clone, Copy, PartialEq, Eq, TS)]
#[ts(export, type = "string")]
pub struct SeatToken(u128);

impl SeatToken {
    const DIGITS: usize = 32;

    #[cfg(test)]
    pub const fn test(token: u128) -> Self {
        Self(token)
    }
}

impl std::fmt::Debug for SeatToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SeatToken(hidden)")
    }
}

impl Serialize for SeatToken {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("{:032x}", self.0))
    }
}

impl<'de> Deserialize<'de> for SeatToken {
    /// The error leaves the text out: errors are logged.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let hex = text.len() == Self::DIGITS && text.bytes().all(|b| b.is_ascii_hexdigit());
        let token = if hex { u128::from_str_radix(&text, 16).ok() } else { None };
        token.map(Self).ok_or_else(|| serde::de::Error::custom("a seat token is 32 hexadecimal digits"))
    }
}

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
    /// Who is connecting. The first message on every connection: the server
    /// gives nobody a seat before it. A client with another
    /// `protocol_version` gets [`ServerMsg::Welcome`] with the server's own,
    /// and no seat.
    Hello {
        protocol_version: u32,
        /// This page's own token, the same each time the page connects.
        token: SeatToken,
        /// The token of the page that this browser tab showed before, after a
        /// reload. A player who had that token gets their seat back, unless
        /// somebody plays with the token now: then this tab is a copy of
        /// theirs, and its player is a new one.
        was: Option<SeatToken>,
    },
    /// Latency probe; echoed back as [`ServerMsg::Pong`].
    Ping { client_time: f64 },
    /// Current control state. Replaces whatever was sent before.
    Input {
        /// World-space direction with length ≤ 1.
        thrust: Vec3,
        /// World-space unit vector along the pilot's line of sight, or zero.
        /// While `thrust` leads forward along it, or `turn` is set, the tug
        /// turns its nose onto it. Thrust any other way (strafing, reversing,
        /// braking) comes from jets and doesn't turn the tug.
        aim: Vec3,
        /// Turn the nose onto `aim` whatever the thrust, so a tug can turn in place.
        turn: bool,
        /// How fast to roll the tug about its nose, as a share of
        /// `Rules.roll_rate`: 1 rolls to starboard (clockwise, seen from the
        /// seats), -1 to port. Other values are clamped to that range.
        roll: f64,
        /// Burn harder: multiplies thrust. It also pauses the cutter's beam,
        /// which can't hold its spot through a hard burn.
        boost: bool,
    },
    /// The cutter seat's settings, sent whenever they change. Only counts
    /// from whoever works the cutter seat, and only while the auto-cutter is
    /// off; it starts from the auto-cutter's settings for each new cut.
    Cutter {
        /// Beam on. Despinning: fire pulses while held.
        firing: bool,
        /// MW, up to the head's rating (`Rules.cutter.power`).
        power: f64,
        /// Kerf Line: how fast the spot sweeps along the kerf, m/s.
        sweep: f64,
        /// Spot diameter at the focus, m: tight cuts metal, wide spalls stone.
        spot: f64,
        /// Distance the optics focus at, m.
        focus: f64,
        /// Despinning: where the line of sight passes the block, as an offset
        /// from the block's centre, world axes. Pulses land there; an aim past
        /// the block's corners fires none ([`Blocked::OffTarget`]).
        aim: Vec3,
        /// Crazing: the cell the beam heats, as `[row, column]` from the
        /// face's top left (see [`CrazeState`]).
        cell: [u8; 2],
    },
    /// Starts or stops a cutter job. From whoever works the cutter seat.
    CutterJob { job: CutterJob },
    /// Turns the tug's flight computer on or off; only the pilot's counts.
    /// On: `thrust` sets a velocity to reach and hold, and letting go brakes
    /// to a stop. Off: `thrust` is raw thrust. It comes back on whenever the
    /// pilot seat changes hands. `ShipState::assist` shows what's in force.
    Assist { on: bool },
    /// Move to a seat: the other seat in your own tug (swapping with whoever
    /// sits there), or a free seat in the other tug while neither tug is
    /// [`DockPhase::Out`]. A change of tugs that can't be is answered with
    /// [`ServerMsg::SeatRefused`].
    TakeSeat { ship: EntityId, seat: Seat },
    /// Leave the berth: the Meridian releases a docked tug with a gentle push
    /// out of the bay. Only counts from whoever works the pilot's controls,
    /// and not once the Meridian is departing. While the other tug is being
    /// drawn in across the way out, the answer is [`ServerMsg::LaunchRefused`].
    /// A launch ends any vote at the departure board.
    Launch,
    /// Put a wait of `days` on the departure board, which is also a vote for
    /// it. A different number from the one on the board clears the votes for
    /// that one. Refused while [`BoardState::wait_holds`] lists anything.
    ProposeWait { days: f64 },
    /// Vote for the wait on the board, or withdraw the vote. `days` is
    /// [`BoardState::wait`] as the voter saw it: a vote for a wait that is no
    /// longer on the board is answered with [`ServerMsg::WaitVoteRefused`].
    VoteWait { yes: bool, days: f64 },
    /// Vote for the Meridian to leave now, or withdraw the vote. Refused
    /// while [`BoardState::leave_holds`] lists anything.
    VoteLeave { yes: bool },
    /// Buy an upgrade for the expedition from its banked stock. Anyone may.
    /// Refused while [`UpgradeState::blocked`] lists anything.
    BuyUpgrade { upgrade: UpgradeId },
    /// Have the Meridian's workshop strip a spare out of her own equipment, in
    /// the shop or with the player's tug docked at a stop. Refused while
    /// [`SpareOffer::left`] is 0.
    BuySpare { spare: Spare },
    /// Put a project at the end of the research queue. Anyone may, in the shop
    /// or during a stop. Refused while [`ResearchState::needs`] names a project.
    QueueResearch { research: ResearchId },
    /// Move a queued project to place `to` (0 is worked first). Refused if a
    /// project would then come before one it needs.
    MoveResearch { research: ResearchId, to: u32 },
    /// Take a project off the queue, and every queued one that needs it. The
    /// days already put in are kept.
    UnqueueResearch { research: ResearchId },
    /// Vote to start the next stop from the shop, or withdraw the vote.
    VoteStart { yes: bool },
    /// Vote to give this expedition up and start a new one, or withdraw the
    /// vote. Taken in the shop, and at a stop with every crewed tug docked.
    /// The new expedition replaces the saved one.
    VoteNewExpedition { yes: bool },
    /// The player touched the keys or the mouse. Clients send this every few
    /// seconds while the player does anything at all, and
    /// [`PlayerState::idle`] goes by it. Votes count as activity too. Controls
    /// don't: a client also sends those by itself, when a seat changes hands.
    Active,
    /// Work a switch, valve or tool of the tug the player is aboard. Either
    /// seat may work any of them. The server answers what it can't do with
    /// [`ServerMsg::SystemRefused`].
    Interact { action: SystemAction },
    /// Open one system's panel, or close it with `None`. The server sends a
    /// system's gauges ([`SystemPage`]) only while its panel is open. The
    /// panel is the player's own tug's, or the other tug's while patched in.
    OpenSystem { system: Option<TugSystem> },
    /// Patch into the other tug's systems, to read them but not work them, or
    /// drop the patch with `None`.
    PatchIn { ship: Option<EntityId> },
    /// Which way the player's head is turned, for [`PlayerState::head`]. Sent
    /// a few times a second while the head moves; nothing in the game depends
    /// on it.
    Look { head: [f64; 2] },
}

/// Server → client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum ServerMsg {
    /// Always the first message on an accepted connection. `protocol_version`
    /// is this server's [`PROTOCOL_VERSION`]; a client with another gets
    /// nothing after it, and the server closes the connection.
    Welcome {
        protocol_version: u32,
        player_id: PlayerId,
        tick_rate: u32,
        rules: Rules,
    },
    /// What the shop and the lab offer. Sent once, straight after `Welcome`.
    Catalogue(Catalogue),
    /// What the expedition owns, holds and researches. Sent after
    /// `Catalogue`, and again whenever any of it changes.
    Campaign(Box<CampaignState>),
    /// Every crew slot is taken. The server closes the connection after this.
    Full {
        max_players: u32,
    },
    Pong {
        client_time: f64,
    },
    /// Every asteroid in the field. Sent after `Welcome`, when a stop starts,
    /// when the crew waits (the belt drifts apart meanwhile), and to resync a
    /// client that missed snapshots (and with them asteroid changes).
    /// Replaces whatever the client had.
    Field {
        /// The tick the rocks' spin angles are given at.
        tick: u32,
        asteroids: Vec<AsteroidState>,
        /// The belt's rubble-pile landmarks. Only a wait moves them.
        landmarks: Vec<LandmarkState>,
        /// Every tug's last scan, so a resynced client has them.
        scans: Vec<ShipScan>,
    },
    /// A tug's cutter scanned a face, or its scan was used up or dropped.
    /// Sent when it changes; [`ServerMsg::Field`] carries them all.
    Scan(ShipScan),
    /// What waiting and leaving would mean, for the departure board. Sent
    /// about once a second while every crewed tug is docked. The server
    /// applies the same numbers when a vote passes.
    Outlook {
        /// Each wait the crew could choose, shortest first: a whole number of
        /// days each, then the one that reaches the close. Empty where the
        /// crew can't wait.
        waits: Vec<WaitPreview>,
        /// How the stop would end if the Meridian left now.
        leave: DepartureState,
        /// How the cracked ice faces fare if the crew waits to the close.
        harvest: HarvestForecast,
    },
    /// The cracked ice faces and the drones that work them. Sent after
    /// [`ServerMsg::Field`] and whenever a face or a drone's phase changes,
    /// which is seldom: between two of these, everything about a drone
    /// follows from the tick.
    Harvest(HarvestState),
    /// World state as of `tick`. Sent every tick.
    Snapshot {
        tick: u32,
        entities: Vec<EntityState>,
        players: Vec<PlayerState>,
        /// Every tug, crewed or not.
        ships: Vec<ShipState>,
        /// Only asteroids that changed this tick (a block came off, or an ice face cracked). Rocks
        /// never go away; one with nothing left is worked out.
        asteroids: Vec<AsteroidState>,
        /// Every freed block still in the field; their motion is in `entities`.
        blocks: Vec<BlockState>,
        /// What happened this tick, for effects and the HUD.
        events: Vec<MiningEvent>,
        mission: Box<MissionState>,
    },
    /// What this player may know of a tug's systems. Sent about ten times a
    /// second, only to the tug's own crew and to a player patched into it.
    Systems(SystemsState),
    /// Something happened in a tug's systems. Sent to the same players as
    /// [`ServerMsg::Systems`].
    SystemEvent {
        ship: EntityId,
        event: SystemEvent,
    },
    /// An ultrasonic reading on one hull panel, 0 (silence) to 1 (full
    /// scale). Sent only to the player who probed.
    Probe {
        ship: EntityId,
        zone: u32,
        panel: u32,
        signal: f64,
    },
    /// The tug couldn't do what this player asked. Sent only to that player.
    SystemRefused {
        action: SystemAction,
        reason: SystemRefusal,
    },
    /// This player's vote for a wait of `days` didn't count: by the time the
    /// vote arrived, the board had a wait of `now` days. Sent only to that player.
    WaitVoteRefused {
        days: f64,
        now: f64,
    },
    /// This player's tug stays docked: the Meridian is drawing the tug `by`
    /// into its berth across this one's way out. Sent only to that player.
    LaunchRefused {
        by: EntityId,
    },
    /// This player can't change tugs now. Sent only to that player.
    SeatRefused {
        reason: SeatRefusal,
    },
    /// Something happened that this player should hear of. Sent once.
    News(News),
}

/// Why a player can't move to a seat in the other tug. Tugs are numbered as in
/// [`ShipState::tug`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum SeatRefusal {
    /// The player's own tug or the other one is [`DockPhase::Out`].
    TugOut { tug: u32 },
    /// Both seats of the other tug are taken.
    TugFull { tug: u32 },
    /// Somebody took that seat first.
    SeatTaken { tug: u32, seat: Seat },
}

/// News for one player: what the rest of the crew did, and what the Meridian
/// counted or spent. Crew members go by their slot, because one who left is in
/// no snapshot any more. Tugs are numbered as in [`ShipState::tug`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum News {
    /// `who` left `seat` of `tug` and the game. `empty`: nobody is aboard that
    /// tug now.
    Left { who: CrewSlot, tug: u32, seat: Seat, empty: bool },
    /// `who` joined the game in `seat` of `tug`. `back`: `who` was here before.
    Arrived { who: CrewSlot, tug: u32, seat: Seat, back: bool },
    /// `who`, in the player's own tug, changed seats with them. `seat` is the
    /// player's own seat now.
    Swapped { who: CrewSlot, seat: Seat },
    /// `who` left the seat `left` of tug `from` for `seat` of tug `tug`.
    /// `empty`: nobody is aboard tug `from` now.
    Moved { who: CrewSlot, from: u32, left: Seat, empty: bool, tug: u32, seat: Seat },
    /// `who` bought an upgrade, which fits both tugs.
    BoughtUpgrade { who: CrewSlot, upgrade: UpgradeId },
    /// `who` had the workshop strip out a spare.
    BoughtSpare { who: CrewSlot, spare: Spare },
    /// The player came back to find `by` in their old seat, and sits in `seat`
    /// of `tug` now.
    Reseated { by: CrewSlot, tug: u32, seat: Seat },
    /// The server restarted while the player was aboard, so the stop started
    /// over with every tug docked.
    Restarted,
    /// The Meridian has unloaded `tug`, and counted this much on the departure
    /// board, in standard tonnes.
    Delivered { tug: u32, counted: Tonnes },
    /// The bay finished `job` on `tug`, with `spent` from the Meridian's stores.
    Repaired { tug: u32, job: BayJob, spent: RepairStock },
    /// The bay overhauled both tugs on the way to the next stop, with `spent`
    /// from the Meridian's stores.
    Overhauled { spent: RepairStock },
}

/// A cutter job request.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum CutterJob {
    /// Read the face of `rock` nearest the cutting head: three blocks to choose from.
    Scan { rock: EntityId },
    /// Cut candidate `block` (0–2) out of the last scan of `rock`.
    Kerf { rock: EntityId, block: u32 },
    /// Despin a freed block. A cut moves on to despinning its block by itself.
    Despin { block: EntityId },
    /// Craze the face of `rock` that the last scan read, so that the drones can
    /// harvest its ice. Refused unless [`CutterState::craze_check`] is `Ready`.
    Craze { rock: EntityId },
    /// Call the face being crazed done, at the share that is loose now.
    /// Refused below `Rules.min_loose`. More loose ice is more water.
    Finish,
    /// Stop the job. A half-cut block or a half-crazed face is given up.
    Stop,
    /// Hand the beam to the auto-cutter (about 60% of a skilled cutter's
    /// pace), or take it back.
    Auto { on: bool },
}

/// Fixed numbers the client needs to draw the game. They don't change while
/// connected, except the four [`TugFit`] replaces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Rules {
    pub max_players: u32,
    /// Tonnes a ship's hold carries, all resources together.
    pub cargo_capacity: f64,
    /// Tonnes of propellant in a tug's full tanks.
    pub propellant_capacity: f64,
    /// Furthest the beam reaches, from the cutting head to the spot.
    pub beam_range: f64,
    /// Furthest the cutter reads a rock's face, with the sensors on full.
    /// Upgrades raise this rule, `propellant_capacity`, `cutter.power` and
    /// `catch_speed`: [`CampaignState::fit`] has them as they stand.
    pub scan_range: f64,
    /// How far off the nose the laser turret swings (radians), measured from
    /// the cutting head to the rock's nearest edge. Behind that, the tug has
    /// to turn first.
    pub laser_arc: f64,
    /// Where the beam leaves the tug, ship-local (metres, nose -Z, up +Y).
    pub cutting_head: Vec3,
    /// The cutter's ranges, for its controls.
    pub cutter: CutterLimits,
    /// Where a block is caught, over the open cargo deck, ship-local.
    pub catch_point: Vec3,
    /// A block is caught only within `catch_reach` of its surface, moving
    /// slower than `catch_speed` relative to the tug, with its corners
    /// turning slower than `catch_tip_speed`. m and m/s.
    pub catch_reach: f64,
    pub catch_speed: f64,
    pub catch_tip_speed: f64,
    /// While the beam fires, the tug holds station on fine-pointing thrust
    /// alone: at most this acceleration, m/s².
    pub fine_pointing_accel: f64,
    /// Centre of the mothership's delivery zone, in the mothership's local frame.
    pub dock_offset: Vec3,
    /// Radius of the delivery zone. Cargo unloads automatically inside it.
    pub dock_range: f64,
    /// Where each tug's berth holds it, by tug number, in the mothership's
    /// local frame.
    pub berths: Vec<Vec3>,
    /// A berth catches its own tug in the bay below this speed, relative to
    /// the mothership, m/s.
    pub berth_speed: f64,
    /// How quickly a tug swings onto its pilot's line of sight (1/s): each
    /// second it closes all but `exp(-turn_rate)` of the angle that's left.
    pub turn_rate: f64,
    /// The nose follows the line of sight only while the thrust along it
    /// (thrust · aim, thrust at most 1) is above this.
    pub min_thrust_to_turn: f64,
    /// How fast a tug rolls about its nose at full roll, rad/s.
    pub roll_rate: f64,
    /// How long a roll takes to reach `roll_rate`, and to stop from it, s.
    pub roll_ease: f64,
    /// The shortest roll a press gives, s: a shorter press rolls this long too.
    pub roll_tap: f64,
    /// Share of an ice face that has to be loose before the face counts as
    /// cracked, 0–1.
    pub min_loose: f64,
    /// How long a vote counts down, in plain sight, before it passes without an
    /// idle player who hasn't voted, s. See [`VoteCount`].
    pub idle_count: f64,
    /// Where each drone lies when it has nothing to fetch, by its place in
    /// [`HarvestState::drones`], in the mothership's local frame. A drone in
    /// its cell points along the mothership's nose with its roof to starboard,
    /// and lifts straight off that way.
    pub drone_cells: Vec<Vec3>,
    /// The saddles at the ice intake where drones hand over their bags, in
    /// the mothership's local frame. A drone on one lies as in its cell and
    /// comes and goes from ahead.
    pub drone_saddles: Vec<Vec3>,
}

/// What the cutter seat's controls can be set to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CutterLimits {
    /// The head's rated power, MW.
    pub power: f64,
    /// Kerf sweep speed, m/s.
    pub sweep: [f64; 2],
    /// Spot diameter, m.
    pub spot: [f64; 2],
    /// Focus distance, m.
    pub focus: [f64; 2],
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
    /// Angular velocity, rad/s about each world axis, for what tumbles
    /// (blocks), so the client can carry the tumble on between snapshots.
    pub spin: Option<Vec3>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EntityKind {
    Ship,
    Mothership,
    /// A block cut free from a rock.
    Block,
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
    /// The player hasn't touched the game for two minutes. A vote passes
    /// without them after a [`VoteCount`], unless they come back first.
    pub idle: bool,
    /// Which way the player's head is turned from straight ahead in the seat:
    /// yaw to the right, then pitch up, radians.
    pub head: [f64; 2],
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
    /// The blocks `cargo` is, in the order they were caught. The Meridian
    /// takes the last one off first.
    pub stowed: Vec<StowedBlock>,
    /// Tonnes left in the tanks.
    pub propellant: f64,
    /// Velocity change the tanks can still buy at the tug's current mass, m/s.
    pub delta_v: f64,
    /// Estimated tonnes to fly back to the delivery zone from here and stop,
    /// with today's load. 0 inside the zone.
    pub propellant_home: f64,
    /// Flight computer on (set by whoever flies).
    pub assist: bool,
    /// The pilot has rolled the tug since its launch. A tug that hasn't been
    /// rolled levels its roof toward world up as it turns; this one doesn't.
    pub rolled: bool,
    /// The hull met something that stopped or slowed the tug's turn or roll
    /// this tick, whatever the pilot asks.
    pub turn_blocked: bool,
    /// The flight computer's speed limit right now, m/s: what full thrust can
    /// stop in a couple of seconds, so a heavier tug is slower. `None` with
    /// the assist off.
    pub speed_limit: Option<f64>,
    /// What the hold's blocks count for on the board: standard tonnes, each
    /// block's mass × grade ÷ its material's typical grade. `cargo` is their mass.
    pub haul: Tonnes,
    /// Everything this tug has unloaded into the mothership this level, in standard tonnes.
    pub delivered: Tonnes,
    /// The cutting laser: its job and gauges.
    pub cutting: CutterState,
    /// The free block nearest the cargo deck's catch point, within 100 m.
    pub catch: Option<CatchState>,
    /// What the manoeuvring jets did this tick.
    pub jets: JetState,
    /// Where the tug is with the mothership. An empty tug left alongside is
    /// docked, and so is everyone during departure.
    pub dock: DockPhase,
}

/// The work of a tug's manoeuvring jets over one tick, in the tug's frame
/// (nose -Z, up +Y). The main drive's share is `EntityState::throttle`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JetState {
    /// Force from the jets, kN: strafing, reversing, braking and holding station.
    pub push: Vec3,
    /// Angular acceleration the jets give, rad/s² about each axis.
    pub turn: Vec3,
}

/// Where a tug is with the mothership.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DockPhase {
    /// Away from the Meridian.
    Out,
    /// Flying inside the delivery zone.
    Alongside,
    /// The tug's berth has caught the tug and is drawing it in. Nobody flies
    /// the tug.
    Berthing,
    /// The tug is in its berth, until its pilot launches.
    Docked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AsteroidState {
    pub id: EntityId,
    pub resource: Resource,
    pub position: Vec3,
    /// Fixed: cutting scars a rock rather than shrinking it. The rock is
    /// drawn at this scale and reaches about 1.05 of it at its furthest.
    pub radius: f64,
    /// Which of the client's asteroid shapes it is (`ASTEROID_SHAPE_SEEDS`):
    /// the server collides against the same shape.
    pub shape: u32,
    /// Workable tonnes left: the clean blocks still to cut.
    pub remaining: f64,
    /// Workable tonnes it started with.
    pub workable: f64,
    /// Its real mass, t: what it would take to move it.
    pub mass: f64,
    /// It turns about this world axis at `spin_rate` rad/s. Its orientation is
    /// a turn of `spin_angle` about the axis applied to `base_orientation`,
    /// with `spin_angle` as of the tick of the message carrying it.
    pub spin_axis: Vec3,
    pub spin_rate: f64,
    pub spin_angle: f64,
    pub base_orientation: Quat,
    /// Where blocks came off, in the rock's own (unturned) frame, oldest first.
    pub cuts: Vec<CutMarkState>,
    /// Ice faces the rock offers the drones in all, and how many are still to
    /// crack. Zero for anything but ice.
    pub faces: u32,
    pub faces_left: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CutMarkState {
    pub at: Vec3,
    pub radius: f64,
}

/// A block cut free from a rock, drifting and tumbling until a tug catches it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BlockState {
    pub id: EntityId,
    pub resource: Resource,
    /// t.
    pub mass: f64,
    /// Share of it that's the resource, 0–1.
    pub grade: f64,
    /// Half its size along its own axes, m.
    pub half_extents: Vec3,
    /// The rock it came from.
    pub parent: EntityId,
}

/// A caught block on a tug's deck, until it's unloaded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StowedBlock {
    /// The id the block had when it was loose.
    pub id: EntityId,
    pub resource: Resource,
    /// What's still aboard, t: the mass falls as the block is unloaded.
    pub mass: f64,
    /// Half its size along its own axes, longest first, m.
    pub half_extents: Vec3,
}

/// One tug's scan of a face.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShipScan {
    pub ship: EntityId,
    pub scan: Option<ScanState>,
}

/// What a scan shows before anyone commits to a cut.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScanState {
    pub rock: EntityId,
    pub resource: Resource,
    /// How hard the face is to bring into its charge window with this head:
    /// effusivity ÷ absorptance. Nickel-iron about 27,000 with the stock head.
    pub resistance: f64,
    /// Share of the face crossed by existing cracks, 0–1.
    pub crack_density: f64,
    /// Stored energy that throws pieces, 0–1.
    pub instability: f64,
    pub grade: f64,
    /// Standoff to hold, m.
    pub band: [f64; 2],
    /// Whether this kit can bring the face into its window at all.
    pub ready: bool,
    pub blocks: Vec<BlockPlanState>,
}

/// A block a scan offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BlockPlanState {
    pub tonnes: f64,
    pub grade: f64,
    /// Seconds to cut the block free from now, waits for the heat sink
    /// included, at the pace of whoever has the beam. `None` when the beam
    /// can't finish the block.
    pub time: Option<f64>,
    /// Standoff to hold, m: nearer the metal cliff if it crosses veins.
    pub band: [f64; 2],
    pub segments: Vec<SegmentState>,
}

/// One stretch of a cut line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SegmentState {
    /// m.
    pub length: f64,
    /// Follows an existing crack: quick.
    pub crack: bool,
    /// Crosses a metal vein: cuts like nickel-iron.
    pub grain: bool,
    /// Runs past a volatile pocket: overdrive here and it bursts.
    pub pocket: bool,
}

/// What the cutter is doing, from its gauges. Every number is the simulation's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CutterState {
    pub mode: CutterMode,
    /// The auto-cutter has the beam.
    pub auto: bool,
    /// The beam is on the spot this tick.
    pub firing: bool,
    /// Why the beam can't reach its spot, if it can't.
    pub blocked: Option<Blocked>,
    /// The rock being cut or crazed, or the block being despun.
    pub target: Option<EntityId>,
    /// Kerf Line: which of the scan's blocks is being cut.
    pub block: Option<u32>,
    /// Where the spot sits, world space.
    pub spot_at: Option<Vec3>,
    pub regime: Regime,
    /// Surface temperature rise, K, and the window it has to sit in.
    pub charge: f64,
    pub window: [f64; 2],
    /// Line energy, power ÷ sweep, J/m, and the band that puts the charge in
    /// the window at this power and spot.
    pub line_energy: f64,
    pub line_band: [f64; 2],
    /// Spot on the face, m, and the standoffs that keep it within √2 of focus.
    pub spot: f64,
    pub focal_band: [f64; 2],
    /// From the cutting head to the spot, m, and the band to hold.
    pub standoff: f64,
    pub band: [f64; 2],
    /// Share of the job done, 0–1.
    pub progress: f64,
    /// Kerf Line: seconds until the block is free, waits for the heat sink
    /// included. `None` when the beam can't finish the cut.
    pub time_left: Option<f64>,
    /// Kerf Line: the segment under the beam, of how many, and those glazed.
    pub segment: [u32; 2],
    pub glazed: Vec<u32>,
    /// Kerf Line: share of firing time in the window.
    pub quality: f64,
    /// Despin: the block's spin, the part along the line of sight (out of
    /// reach from here), and what one pulse at the current aim would leave, rad/s.
    pub spin: f64,
    pub axial_spin: f64,
    pub spin_after_pulse: f64,
    /// Despin: where the auto-cutter would aim, as an offset from the
    /// block's centre, world axes. `None`: move round.
    pub aim: Option<Vec3>,
    /// The settings in force (the auto-cutter's while it has the beam).
    pub power: f64,
    pub sweep: f64,
    pub spot_setting: f64,
    pub focus: f64,
    /// Kerf on a spinning rock: the acceleration holding station at this
    /// standoff takes, m/s², against `Rules.fine_pointing_accel`. Above it,
    /// the face comes round once a turn (a lathe cut).
    pub station_accel: f64,
    /// The face being crazed.
    pub craze: Option<CrazeState>,
    /// Whether the ice face last scanned can be crazed. `None`: no scan, or
    /// the rock isn't ice.
    pub craze_check: Option<CrazeCheck>,
}

/// An ice face being crazed: an 8 × 8 grid of cells. Cracks grow where a hot
/// cell meets a cold one, so the beam works every other cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrazeState {
    /// The centre of the face, and the directions its rows and columns run,
    /// world space. Row 0 is the top row, column 0 the leftmost.
    pub centre: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// How wide a cell is, m.
    pub cell_size: f64,
    /// The cell under the beam, `[row, column]`.
    pub cell: [u8; 2],
    /// How much warmer each cell is than the ice around it, K, row by row.
    pub heat: Vec<u8>,
    /// The cells that have come loose: a byte for each row, its lowest bit
    /// the leftmost column.
    pub loose: Vec<u8>,
    /// The cells with a volatile pocket under them, as `loose`.
    pub pockets: Vec<u8>,
    /// A pocket bursts once its cell is this warm, K.
    pub burst_heat: f64,
    /// Steam bursts so far. Each one blows some of the ice away.
    pub bursts: u32,
    /// Water the face would give the drones if it were called done now, t.
    /// Zero while too little is loose.
    pub water: f64,
}

/// Whether an ice face can be crazed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CrazeCheck {
    Ready,
    /// The Meridian has no drones to harvest with.
    NoDrones,
    /// Every face the rock offers is cracked, or being crazed.
    NoFacesLeft,
    /// The ice here is already loose. The rock's other sides have faces left.
    AlreadyCracked,
    /// Another tug is crazing this face.
    Taken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CutterMode {
    Idle,
    Kerf,
    Despin,
    Crazing,
}

/// What the beam is doing to the face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Regime {
    Off,
    /// The spot is past the beam director's reach.
    OutOfRange,
    /// Under the window: the rock soaks the heat away.
    Soak,
    /// Metal melts but the spot is too dim to blow it out; it refreezes.
    Dross,
    /// In the window: ice cracks, stone spalls, metal melts and blows clear.
    Window,
    /// Over it on rock: a glaze seals the kerf.
    Glaze,
    /// Over it on metal: the plume stalls the cut and throws spatter.
    Spatter,
    /// Over it on ice: the surface boils explosively.
    Steam,
}

/// Why the beam isn't on its spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Blocked {
    /// The rock's turn has carried the face away from the tug.
    FaceTurnedAway,
    OutOfRange,
    /// Further off the nose than the turret swings.
    OutOfArc,
    /// The rock has nothing left to cut, or no face left to craze.
    RockSpent,
    /// The pilot is boosting: the beam can't hold its spot.
    Unsteady,
    /// The auto-cutter has stopped until the heat sink has cooled.
    Cooling,
    /// The other tug cracked the face under the kerf: no clean block is left in it.
    FaceCracked,
    /// Despin: the player fired while they looked past the block, so no pulse went out.
    OffTarget,
}

/// The free block nearest a tug's catch point, and whether it would be caught.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CatchState {
    pub block: EntityId,
    pub check: CatchCheck,
    /// m/s, against `Rules.catch_speed`.
    pub relative_speed: f64,
    /// Speed of its corners from its tumble, m/s, against `Rules.catch_tip_speed`.
    pub tip_speed: f64,
    /// From the catch point to its surface, m, against `Rules.catch_reach`.
    pub distance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CatchCheck {
    Ready,
    /// Heavier than the room left in the hold.
    NoRoom,
    OutOfReach,
    TooFast,
    Tumbling,
}

/// Something that happened this tick at a rock, or to a tug's hull.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum MiningEvent {
    /// A stretch of kerf broke through.
    SegmentCut { ship: EntityId, rock: EntityId, at: Vec3 },
    /// Overdriving glazed the kerf: that stretch needs a bypass.
    Glazed { ship: EntityId, rock: EntityId, at: Vec3 },
    /// A block came free.
    BlockFreed { ship: EntityId, rock: EntityId, block: EntityId, at: Vec3 },
    /// The block's spin is down to what a tug can catch.
    Despun { ship: EntityId, block: EntityId },
    /// The block drifted out of the beam's reach before it was despun.
    OutOfReach { ship: EntityId, block: EntityId },
    /// A tug netted a block into its hold, at its catch point (`at`, world).
    Caught { ship: EntityId, block: EntityId, at: Vec3 },
    /// A block drifted out of the swarm and is gone.
    Lost { block: EntityId },
    /// A tug cracked an ice face open: `water` tonnes for the drones to fetch.
    FaceCracked { ship: EntityId, rock: EntityId, at: Vec3, water: f64 },
    /// A tug's hull struck something. A tug left leaning on what it struck
    /// doesn't report it again.
    Impact {
        ship: EntityId,
        with: Obstacle,
        /// The rock or block struck.
        other: Option<EntityId>,
        /// Where they met, in the world and in the tug's own frame (nose -Z, up +Y).
        at: Vec3,
        hull: Vec3,
        /// Unit vector the tug was pushed along, out of what it struck; world.
        push: Vec3,
        /// How fast the hull was closing along `push`, m/s.
        speed: f64,
        /// Momentum the tug took, kN·s: over its mass in tonnes, the jolt in m/s.
        impulse: f64,
    },
}

/// What a tug's hull can strike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Obstacle {
    Rock,
    /// A rubble pile.
    Landmark,
    Meridian,
    /// A block cut free.
    Block,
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

/// Where the stop stands: the departure board, and how the last wait and the
/// departure went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissionState {
    pub phase: MissionPhase,
    /// Seconds of play at this stop (counts only while someone is connected).
    pub elapsed: f64,
    /// Seconds left in the current phase, for phases that end on a clock.
    pub timer: Option<f64>,
    /// What the tugs have unloaded at this stop, in standard tonnes.
    pub delivered: Tonnes,
    /// Tonnes of propellant the mothership has pumped into tugs at this stop.
    pub propellant_issued: f64,
    pub board: BoardState,
    pub votes: CrewVotes,
    /// The vote that is about to pass without an idle player, if one is.
    pub count: Option<VoteCount>,
    /// The last wait at this stop, if the crew has waited.
    pub last_wait: Option<WaitRecord>,
    /// How the Meridian left, once it is leaving.
    pub departure: Option<DepartureState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MissionPhase {
    /// The burn window is open: the crew works the belt, waits and votes.
    OnStation,
    /// Everyone's aboard and the mothership is burning out of the belt.
    Departing,
    /// The stop is over. The shop opens when the timer runs out, or a new
    /// expedition starts if this one has ended.
    Complete,
    /// Between two stops, on the way to the next: the tugs stay docked, and
    /// the crew buys, researches and votes to start the next stop.
    Shop,
}

/// The crew's votes that aren't on the departure board.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrewVotes {
    /// Who has voted to start the next stop, from the shop.
    pub start: Vec<PlayerId>,
    /// Who has voted to give the expedition up for a new one.
    pub new_expedition: Vec<PlayerId>,
    /// Seconds the count still waits for a player who dropped out during a vote.
    pub count_held: Option<f64>,
}

/// A vote that everyone at the keys has answered, about to pass without the
/// crew members who are idle. Anything one of them does stops the count,
/// because that player isn't idle any more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VoteCount {
    pub vote: CountedVote,
    /// Seconds until the vote passes, from [`Rules::idle_count`].
    pub seconds: f64,
    /// The idle players who haven't voted.
    pub idle: Vec<PlayerId>,
}

/// What a vote is for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum CountedVote {
    /// The Meridian leaves the stop.
    Leave,
    /// The crew waits this many days.
    Wait { days: f64 },
    /// The next stop starts.
    Start,
    /// A new expedition takes the place of this one.
    NewExpedition,
}

/// The lines of the departure board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Line {
    /// Reaction water for the next leg. Hauled clean ice counts.
    Water,
    NickelIron,
    PgmOre,
    Carbon,
    Nitrogen,
}

impl Line {
    /// In board order.
    pub const ALL: [Line; 5] = [Line::Water, Line::NickelIron, Line::PgmOre, Line::Carbon, Line::Nitrogen];
}

/// Where a line stands against its floor and target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Standing {
    MetTarget,
    /// Enough to make the trip, at a price (core-loop §7).
    BetweenFloorAndTarget,
    /// Not enough to make the trip at all. At the close, the expedition ends.
    BelowFloor,
}

/// The departure board. Amounts are in tonnes on every line: water by mass,
/// the others in standard tonnes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BoardState {
    /// Which stage of the voyage the stop is, from 1.
    pub stage: u32,
    /// Window day: 0 is the stop's fixed arrival date.
    pub day: f64,
    pub days_left: f64,
    /// How wide the swarm is, as a multiple of its size on window day 0.
    pub spread: f64,
    pub lines: Vec<BoardLine>,
    /// Rows other systems add under the lines.
    pub notes: Vec<BoardNote>,
    /// The longest wait the window allows, days.
    pub longest_wait: f64,
    /// The wait on the board, days.
    pub wait: Option<f64>,
    /// Who has voted for that wait, and who has voted to leave.
    pub wait_votes: Vec<PlayerId>,
    pub leave_votes: Vec<PlayerId>,
    /// Why nobody can vote to wait, or to leave. Empty: the vote is open.
    pub wait_holds: Vec<Hold>,
    pub leave_holds: Vec<Hold>,
    /// Seconds the count still waits for a player who dropped out during a vote.
    pub count_held: Option<f64>,
}

/// One line of the departure board.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BoardLine {
    pub line: Line,
    /// Needed to make the trip at all, today.
    pub floor: f64,
    /// Needed to arrive on time and intact, today.
    pub target: f64,
    /// What the Meridian holds now.
    pub held: f64,
    /// How fast the target rises for each day waited, now.
    pub target_per_day: f64,
    pub standing: Standing,
}

/// A row a system adds to the departure board, worded by that system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BoardNote {
    pub label: String,
    pub value: String,
    /// What the row means for the crew, in a few words.
    pub detail: String,
    /// The crew should look at this row before voting.
    pub caution: bool,
}

/// Something that stops a vote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Hold {
    /// A crewed tug isn't in its berth. Its `ShipState` says who is aboard
    /// and whether it is out, alongside or berthing.
    TugAway { ship: EntityId },
    /// The Meridian holds `short` tonnes less of a line than its floor.
    BelowFloor { line: Line, short: f64 },
    /// The crew can't wait at this stop.
    NoWaiting,
    /// Another system keeps the Meridian here, in that system's words.
    System { reason: String },
}

/// What one wait would mean. Amounts as on [`BoardState`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitPreview {
    pub days: f64,
    /// Days the window has left after the wait.
    pub days_left: f64,
    pub spread: f64,
    /// Each line as it would stand after the wait.
    pub lines: Vec<WaitLine>,
    /// The wait reaches the close, so the Meridian leaves straight after.
    pub forces_burn: bool,
    /// Research the wait would finish, in order.
    pub researched: Vec<ResearchId>,
    /// What the drones hand over from each cracked face during the wait, t,
    /// in the order of [`HarvestState::sites`].
    pub faces: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitLine {
    pub line: Line,
    pub floor: f64,
    pub target: f64,
    pub held: f64,
}

/// A wait the crew agreed, as it went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitRecord {
    /// The tick the days passed on. The picture before that tick doesn't lead
    /// smoothly into the one after: the belt moved out from the Meridian, and
    /// a tug left in the belt came home.
    pub tick: u32,
    pub from_day: f64,
    pub days: f64,
    /// How wide the swarm was before and after.
    pub spread: [f64; 2],
    pub lines: Vec<WaitChange>,
    /// Research the wait finished, in order.
    pub researched: Vec<ResearchId>,
}

/// What a wait did to a line, t.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitChange {
    pub line: Line,
    /// How much more the Meridian held after the wait than before; negative
    /// where the crew's tugs used more than came in.
    pub gained: f64,
    /// What the crew's tugs used of the line during the wait: water that
    /// filled their propellant tanks, nickel-iron that went into their repairs.
    pub used: f64,
    /// How much the target rose.
    pub target_rise: f64,
}

/// How the Meridian came to leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LeaveReason {
    /// The whole crew voted to leave at the departure board.
    Voted,
    /// The window closed, through a wait that reached it or in real time,
    /// and the Meridian left regardless.
    WindowClosed,
}

/// How a stop ended and what it means for the next one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DepartureState {
    pub reason: LeaveReason,
    /// Window day of the burn.
    pub day: f64,
    /// Days of the window the crew waited out.
    pub waited: f64,
    pub lines: Vec<DepartureLine>,
    /// Water borrowed from the Meridian's radiation shield to make the leg, t.
    pub shield_loan: f64,
    /// Days late at the next stop, by the long way round.
    pub late_days: f64,
    /// A line was below its floor: the expedition is over.
    pub ended: bool,
    /// Research the days of the leg ahead finish, in order.
    pub researched: Vec<ResearchId>,
}

/// How one line stood at the burn, t.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DepartureLine {
    pub line: Line,
    pub floor: f64,
    pub target: f64,
    pub held: f64,
    pub standing: Standing,
    /// Left over, aboard for the next stop.
    pub surplus: f64,
    /// Added to the next stop's target.
    pub owed: f64,
}

/// The shop's upgrades, in shop order: the tugs, then the Meridian. The
/// [`Catalogue`] lists those the shop sells today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UpgradeId {
    Cutter400,
    Cutter1000,
    Head2um,
    Head3um,
    Optics,
    HeatSink,
    CatchNet,
    SealedHold,
    Floodlights,
    CabShielding,
    TugTankage,
    VolatilesStill,
    Refinery1,
    Refinery2,
    DroneFlight,
    DriveThrust,
    ShieldJacket,
}

/// The research projects: know-how rather than hardware. They cost in-world
/// days, not stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ResearchId {
    Machining,
    Carbonyl,
    GlassFibre,
    PulsedMode,
    AdaptiveFocus,
    DriveTuning,
}

/// Parts the belt can't supply: rare-earth gain media, semiconductors and
/// superconductors come only from the stock brought from Earth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Spare {
    LaserCrystal,
    Electronics,
    Superconductor,
}

/// A count of each spare.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Spares {
    pub laser_crystals: u32,
    pub electronics: u32,
    pub superconductors: u32,
}

/// A crew member by their slot, 0 to 3: what the screens number and colour
/// players by. A [`PlayerId`] belongs to one connection, so a saved campaign
/// can't name anyone by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CrewSlot(pub u32);

/// What the shop and the lab offer, as far as it never changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Catalogue {
    /// In shop order.
    pub upgrades: Vec<UpgradeInfo>,
    pub research: Vec<ResearchInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpgradeInfo {
    pub id: UpgradeId,
    pub name: String,
    pub summary: String,
    /// The honest cost beyond the price.
    pub trade_off: String,
    /// Upgrades the expedition must own first.
    pub requires: Vec<UpgradeId>,
    /// Research the expedition must know first.
    pub research: Vec<ResearchId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResearchInfo {
    pub id: ResearchId,
    pub name: String,
    pub summary: String,
    /// The honest cost beyond the days.
    pub trade_off: String,
    /// In-world days of work.
    pub days: f64,
    /// Projects that must be known, or queued ahead of this one.
    pub requires: Vec<ResearchId>,
    /// Upgrades in the shop that need this project.
    pub unlocks: Vec<UpgradeId>,
}

/// What the expedition owns, holds and researches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CampaignState {
    /// Which stop of the voyage this is, from 1: the one under way, or in the
    /// shop the next.
    pub stop: u32,
    /// The banked stock, which pays for upgrades, t. In the shop only: at a
    /// stop the stock counts on the board's lines.
    pub stock: Vec<LineAmount>,
    pub spares: Spares,
    /// Every upgrade in the catalogue, in its order.
    pub upgrades: Vec<UpgradeState>,
    pub spare_offers: Vec<SpareOffer>,
    /// Every project in the catalogue, in its order.
    pub research: Vec<ResearchState>,
    /// The projects waiting, the one being worked first.
    pub queue: Vec<ResearchId>,
    /// What the tugs' fit makes of the rules, now.
    pub fit: TugFit,
    /// The next stop, in the shop only.
    pub briefing: Option<Briefing>,
}

/// An amount on one line, t.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LineAmount {
    pub line: Line,
    pub amount: f64,
}

/// One upgrade as it stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpgradeState {
    pub id: UpgradeId,
    /// What it costs from the stock, t, and in spares.
    pub price: Vec<LineAmount>,
    pub spares: Spares,
    /// What it changes: the numbers without it and with it.
    pub effects: Vec<EffectRow>,
    /// Who bought it; `None` while the expedition doesn't own it.
    pub bought_by: Option<CrewSlot>,
    /// Everything that stops the crew from buying it now. Empty also once owned.
    pub blocked: Vec<BuyBlock>,
}

/// One number an upgrade or a project changes, worded for the crew.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EffectRow {
    pub label: String,
    /// The number before, then the number after with its unit.
    pub from: String,
    pub to: String,
    /// The change is a price paid, not a gain.
    pub cost: bool,
}

/// Something that stops a purchase.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum BuyBlock {
    /// Another upgrade comes first.
    Upgrade {
        upgrade: UpgradeId,
    },
    /// A project the crew doesn't know yet.
    Research {
        research: ResearchId,
    },
    /// The stock is `short` tonnes under the price.
    Short {
        line: Line,
        short: f64,
    },
    NoSpare {
        spare: Spare,
    },
    /// The shop is shut: a stop is under way.
    Closed,
}

/// A spare the Meridian's workshop can strip out of her own equipment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SpareOffer {
    pub spare: Spare,
    pub price: Vec<LineAmount>,
    /// How much of the price goes on a stop's targets: in the shop what the
    /// stock can't cover, on the next stop's; at a stop all of it, on that stop's.
    pub owed: Vec<LineAmount>,
    /// Radiator panels each tug loses as the spare is stripped out, until a
    /// stop makes up the nickel-iron owed for it.
    pub panels_lost: u32,
    /// Share of the refinery's rate lost with it, until a stop makes up the
    /// platinum ore owed for it.
    pub refinery_lost: f64,
    /// How many the Meridian can give up now. With none in the stores there is
    /// always one; at a stop that is the only time there is any.
    pub left: u32,
}

/// One research project as it stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResearchState {
    pub id: ResearchId,
    /// Days of work put in, kept when the project leaves the queue.
    pub done_days: f64,
    pub known: bool,
    /// Who queued it; `None` if nobody has.
    pub queued_by: Option<CrewSlot>,
    /// A project to know or queue before this one.
    pub needs: Option<ResearchId>,
    /// What it changes by itself, beside the upgrades it unlocks.
    pub effects: Vec<EffectRow>,
}

/// The rules that upgrades change, as they stand for both tugs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TugFit {
    /// MW: `Rules.cutter.power`.
    pub cutter_power: f64,
    /// t: `Rules.propellant_capacity`.
    pub propellant_capacity: f64,
    /// m/s: `Rules.catch_speed`.
    pub catch_speed: f64,
    /// m: `Rules.scan_range`.
    pub scan_range: f64,
}

/// The next stop, as the expedition would arrive there now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Briefing {
    /// Which stage of the voyage the stop is, from 1, and its name.
    pub stage: u32,
    pub name: String,
    /// The window's length, and what is left of it on arrival, days.
    pub window_days: f64,
    pub days_left: f64,
    /// Days late the Meridian arrives, by the long way round.
    pub late_days: f64,
    /// How wide the swarm is on arrival, as a multiple of its size on window day 0.
    pub spread: f64,
    /// Days of research before the shop after the next stop, with no wait
    /// there. Each day waited adds one more.
    pub research_days: f64,
    /// Radiator panels each tug flies without, while nickel-iron is owed.
    pub panels_down: u32,
    /// Share of the refinery's rate missing, while platinum ore is owed.
    pub refinery_lost: f64,
    pub lines: Vec<BriefingLine>,
}

/// One line of the next stop on arrival, t.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BriefingLine {
    pub line: Line,
    pub floor: f64,
    /// What is owed is in the target already.
    pub target: f64,
    pub owed: f64,
    /// What the Meridian arrives with: whatever the crew leaves in the stock,
    /// and water already in the tanks.
    pub held: f64,
}

/// The Meridian's harvest: every ice face cracked at this stop, and the
/// drones that carry the ice to her intake. Amounts in t.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HarvestState {
    /// The tick the drones' clocks are given at.
    pub tick: u32,
    pub limit: HarvestLimit,
    /// The most water the refinery makes in a day.
    pub refinery_rate: f64,
    /// In the order they were cracked. A worked-out face stays on the list.
    pub sites: Vec<HarvestSite>,
    /// Every drone, by number. The first one lies in the first of `Rules.drone_cells`.
    pub drones: Vec<HarvestDrone>,
}

/// What holds the harvest back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HarvestLimit {
    /// The Meridian has no drones, or has called them home to leave.
    Off,
    /// The refinery runs flat out; the drones could bring more.
    Refinery,
    /// The nearest face is too far away for the drones to keep the refinery fed.
    Drones,
    /// No cracked face has ice left.
    Faces,
}

/// A cracked ice face.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HarvestSite {
    pub rock: EntityId,
    /// The centre of the face, and the directions its rows and columns run,
    /// in the rock's own (unturned) frame. The grid is [`CrazeState`]'s.
    pub at: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// The cells that came loose, as [`CrazeState::loose`], and their share of the face, 0–1.
    pub cells: Vec<u8>,
    pub loose: f64,
    /// What the face held when it was cracked.
    pub water: f64,
    /// Not yet claimed by a drone. A drone claims its load as it sets out, so
    /// the ice still on the face is this plus the loads of the drones on
    /// their way to it.
    pub unclaimed: f64,
    /// Handed over at the intake so far.
    pub delivered: f64,
    /// From the intake as the belt is laid now, m.
    pub distance: f64,
}

/// One of the Meridian's harvester drones.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HarvestDrone {
    pub phase: DronePhase,
    /// The face of the drone's trip, as an index into [`HarvestState::sites`].
    pub site: Option<u32>,
    /// The saddle the drone is on, or set out from on this trip. `None`: the
    /// drone set out from its cell.
    pub saddle: Option<u32>,
    /// Ice claimed at the face, or in the bag, t.
    pub load: f64,
    /// Seconds the phase takes in all, and seconds of it left at
    /// [`HarvestState::tick`]. Both are zero while the drone is idle or holding.
    pub takes: f64,
    pub left: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DronePhase {
    /// In its cell, with nothing to fetch.
    Idle,
    /// Flying to its face, from its cell or from the saddle it left.
    Outbound,
    /// Scooping loose ice into its bag.
    Loading,
    /// Flying to the intake with a full bag.
    Inbound,
    /// Off the intake with a full bag, waiting for a free saddle and for room
    /// in the bunker.
    Holding,
    /// On a saddle, handing over its bag.
    Unloading,
    /// Flying from the intake to its cell: there is no more ice to fetch.
    Stowing,
}

/// How the cracked ice faces fare if the crew waits to the close.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HarvestForecast {
    /// Days from now until the drones have claimed the last loose ice, or
    /// `None` if the ice outlasts the window. Zero with no ice loose now.
    pub dry: Option<f64>,
    /// The same for each face, in the order of [`HarvestState::sites`].
    pub faces_dry: Vec<Option<f64>>,
}

// Tug systems: what a crew sees and works while it keeps a tug running. The
// server never sends where a fault is, except to a lone crew as a
// `SystemHint` and to any crew on the bay's job board.

/// A tug's five systems, each with a light and a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TugSystem {
    /// The laser's output window and its cover slides.
    Optics,
    /// The coolant loop, the heat sink and the radiators.
    Thermal,
    /// The bus and its breakers.
    Power,
    /// The cabin's air, hatches and hull panels.
    Hull,
    /// The manoeuvring jets.
    Jets,
}

/// How a system is doing, from fine to worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SystemStatus {
    Nominal,
    /// Working round something, or in the middle of a job. Nothing needs doing now.
    Advisory,
    /// Act soon.
    Caution,
    /// Act now.
    Warning,
    /// Offline, or down to its last resort, until fixed.
    Failed,
}

/// What a tug's sensors have to say about a system: a reading or a switch, never the cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Symptom {
    /// Deposits on the output window block part of the beam.
    BeamDim,
    /// The output window is absorbing beam and heating up.
    WindowHot,
    /// The output window has cracked: the laser is out until the bay fits another.
    WindowCracked,
    /// A purge, a warm-off or a slide change is under way.
    WindowWork,
    /// The heat sink is filling up. From 90% the laser derates.
    SinkHot,
    SinkFull,
    CoolantLow,
    FlowLow,
    /// The coolant pumps have no power.
    NoFlow,
    /// A radiator panel is valved out.
    PanelShut,
    /// The loop runs on pump B.
    OnPumpB,
    /// The laser draws far more current than it should: easing the beam off lets the surge pass.
    CurrentHigh,
    /// The main bus breaker is open: the whole tug is dark.
    MainOpen,
    /// A circuit's breaker is open.
    BreakerOpen,
    /// A circuit has burnt out.
    CircuitBurnt,
    /// The tug runs on the B bus, which feeds the laser less.
    OnBusB,
    /// A circuit runs on its spare harness, at reduced load.
    OnSpareHarness,
    /// The regulator is feeding make-up air: the cabin is losing some.
    MakeupFlowing,
    /// A pressure zone is low.
    PressureLow,
    /// The cockpit is below helmet pressure.
    HelmetsOn,
    HatchShut,
    /// A jet runs hot.
    JetHot,
    /// A jet won't stop firing.
    JetStuck,
    /// A jet doesn't answer, or is switched off.
    JetOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemAlert {
    pub system: TugSystem,
    pub status: SystemStatus,
    pub symptom: Symptom,
}

/// What the plume lays on the laser's output window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Deposit {
    /// From ice. The beam at low power warms frost off.
    Frost,
    /// From nickel-iron: bonded and absorbing, the worst. Only a fresh slide clears film.
    Film,
    /// From PGM ore and stone. A purge blows grit off.
    Grit,
}

/// The circuits on the breaker board, in the order the lists below use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Circuit {
    Laser,
    /// The coolant pumps.
    Pumps,
    /// Manoeuvring jet valves and heaters.
    Jets,
    /// Scanners, lidar and cameras.
    Sensors,
    /// Fans, scrubbers and the make-up air regulator.
    LifeSupport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CoolantPump {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PowerBus {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HullPatch {
    /// Tape: instant, and leaves a fifth of a hole open.
    Kapton,
    /// Seals a hole once cured.
    Epoxy,
}

/// One thing a crew member does at a panel. Switches carry the position they
/// go to rather than "toggle", so two people on one panel can't undo each
/// other by pressing at once. Zones, panels, hatches and jets count from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum SystemAction {
    /// A puff of gas across the output window: takes most grit and some frost.
    Purge,
    /// Hold the beam at low power for a few seconds to warm frost off the window.
    WarmWindow,
    /// Turn the carousel to a fresh cover slide. Needs the beam off.
    IndexSlide,
    /// Open or shut a radiator panel's valve.
    SetPanel {
        panel: u32,
        open: bool,
    },
    SetPump {
        pump: CoolantPump,
    },
    /// Open or shut the sublimator vent, which boils feedwater off to dump heat.
    SetVent {
        open: bool,
    },
    /// The main bus breaker.
    SetMain {
        closed: bool,
    },
    SetBreaker {
        circuit: Circuit,
        closed: bool,
    },
    SetBus {
        bus: PowerBus,
    },
    /// Move a circuit onto its spare harness, round its wiring. Needs its breaker open.
    Reroute {
        circuit: Circuit,
    },
    /// Hatch 0 is between the cockpit and the cabin, hatch 1 between the cabin and the tunnel.
    SetHatch {
        hatch: u32,
        open: bool,
    },
    /// Listen at one hull panel; answered with [`ServerMsg::Probe`].
    Probe {
        zone: u32,
        panel: u32,
    },
    Patch {
        zone: u32,
        panel: u32,
        patch: HullPatch,
    },
    SetJet {
        jet: u32,
        enabled: bool,
    },
}

/// Why the tug didn't do what a player asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SystemRefusal {
    /// The tug has no such panel, hatch, zone or jet.
    NoSuchPart,
    /// The beam has to be off first.
    LaserOn,
    /// The laser has no power.
    NoPower,
    /// The last job at that part isn't finished, or the bay is working on the tug.
    Busy,
    /// Nothing left: no slides, purge gas, patches, feedwater or spare harness.
    NoneLeft,
    /// The circuit's breaker has to be open first.
    Live,
    /// Burnt out: only a new part at the bay fixes the circuit.
    Burnt,
    /// That hull panel is patched already.
    AlreadyPatched,
}

/// What one player may know of one tug's systems.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemsState {
    pub ship: EntityId,
    /// The player is patched in from the other tug: gauges only.
    pub read_only: bool,
    /// One light per system, in [`TugSystem`]'s order: its worst alert.
    pub lights: [SystemStatus; 5],
    /// Everything the sensors report, worst first.
    pub alerts: Vec<SystemAlert>,
    pub switches: SwitchStates,
    pub limits: TugLimits,
    /// The gauges of the panel this player has open.
    pub page: Option<SystemPage>,
    /// Which panels the tug's crew have open, so two people can share the work.
    pub panels: Vec<PanelUse>,
    /// Where to look, once a fault has stayed open a while, for a crew with
    /// one player at work: alone in the tug, or with an idle crewmate. Never
    /// sent to a pair at work or to a patched-in player.
    pub hint: Option<SystemHint>,
    /// The Meridian's job board for the tug, while it's alongside or docked.
    pub bay: Option<BayState>,
}

/// Where every switch and valve stands. Anyone aboard can see these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SwitchStates {
    /// The main bus breaker is closed.
    pub main: bool,
    /// Each circuit's breaker is closed, in [`Circuit`]'s order.
    pub breakers: [bool; 5],
    pub bus: PowerBus,
    pub pump: CoolantPump,
    /// Each radiator panel's valve is open.
    pub panels: [bool; 3],
    pub vent: bool,
    /// Each hatch is open, cockpit to cabin first.
    pub hatches: [bool; 2],
    /// Each jet is switched on: starboard, port, up, down, aft, forward,
    /// by the way it pushes the tug.
    pub jets: [bool; 6],
}

/// What the tug can do as its systems stand, each a share of normal.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TugLimits {
    /// Most of its rated power the cutter may run. 0 with the laser out.
    pub cutter_power: f64,
    pub thrust: f64,
    /// How far the scanners and lidar reach.
    pub sensor_range: f64,
    /// The cockpit is below helmet pressure: the crew is on suit air.
    pub helmets: bool,
}

/// A crew member at a system's panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelUse {
    pub player: PlayerId,
    pub system: TugSystem,
}

/// One system's gauges. Trends are the last two minutes, oldest first, a
/// sample every [`TREND_INTERVAL`] seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "system", rename_all = "camelCase")]
#[ts(export)]
pub enum SystemPage {
    Optics(OpticsPage),
    Thermal(ThermalPage),
    Power(PowerPage),
    Hull(HullPage),
    Jets(JetsPage),
}

/// Seconds between the samples of a [`SystemPage`]'s trends.
pub const TREND_INTERVAL: f64 = 2.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpticsPage {
    /// Share of the beam that gets through the window.
    pub transmission: f64,
    /// K.
    pub window_temp: f64,
    /// Window temperatures that light the caution, light the warning and crack it, K.
    pub window_limits: [f64; 3],
    /// Share of the window under frost, film and grit, in [`Deposit`]'s order.
    pub deposits: [f64; 3],
    /// Fresh cover slides left in the carousel.
    pub slides: u32,
    pub purge_charges: u32,
    /// The job under way at the window.
    pub work: Option<OpticsWorkState>,
    pub transmission_trend: Vec<f64>,
    pub window_temp_trend: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpticsWorkState {
    pub kind: OpticsWork,
    /// Seconds left, of how many.
    pub left: f64,
    pub of: f64,
}

/// A job at the output window; the window does one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OpticsWork {
    Purging,
    Warming,
    /// The laser is out until the slide is in.
    Indexing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThermalPage {
    /// How full the heat sink is, 0–1, and from where the laser derates.
    pub sink: f64,
    pub derate_from: f64,
    /// K.
    pub sink_temp: f64,
    /// How fast the laser and the cabin fill the heat sink, and how fast the
    /// radiators and the vent empty it, as shares of the whole sink a minute.
    /// The tug's heat is counted on the cut-rate bend, so in watts these flows
    /// would dwarf the beam that makes them.
    pub filling: f64,
    pub cooling: f64,
    pub venting: f64,
    /// Seconds until the sink reaches `derate_from` at this rate, when the beam
    /// has to rest. `None` while the sink isn't filling, or once it is there.
    pub rest_in: Option<f64>,
    /// Seconds until a hot sink has cooled enough for the auto-cutter to fire
    /// again. `None` while the sink isn't hot, or isn't cooling.
    pub ready_in: Option<f64>,
    /// kg, of how much. Below `coolant_starved` the loop loses flow.
    pub coolant: f64,
    pub coolant_full: f64,
    pub coolant_starved: f64,
    /// Share of the loop's nominal flow.
    pub flow: f64,
    /// Water left for the vent, kg, of how much.
    pub feedwater: f64,
    pub feedwater_full: f64,
    pub sink_trend: Vec<f64>,
    pub coolant_trend: Vec<f64>,
    pub flow_trend: Vec<f64>,
}

/// The breaker board's meters. Lists are in [`Circuit`]'s order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PowerPage {
    /// V, and what a healthy bus holds.
    pub bus_voltage: f64,
    pub bus_nominal: f64,
    /// A.
    pub currents: [f64; 5],
    /// The circuit runs on its spare harness.
    pub rerouted: [bool; 5],
    pub burnt: [bool; 5],
    pub voltage_trend: Vec<f64>,
}

/// The cabin's air. Zones are the cockpit, the cabin and the cargo tunnel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HullPage {
    /// kPa.
    pub pressures: [f64; 3],
    /// The crew needs helmets below this cockpit pressure, kPa.
    pub helmet_pressure: f64,
    /// Make-up air left, kg, of how much.
    pub makeup: f64,
    pub makeup_full: f64,
    /// What the regulator feeds the cockpit's side of the hatches, g/s.
    pub makeup_flow: f64,
    pub kapton: u32,
    pub epoxy: u32,
    /// Hull panels in each zone that a probe or a patch can go on.
    pub panels_per_zone: u32,
    /// Where the crew has put patches, right or wrong.
    pub patches: Vec<PatchState>,
    /// Each zone's pressure, kPa.
    pub pressure_trends: [Vec<f64>; 3],
    pub makeup_flow_trend: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PatchState {
    pub zone: u32,
    pub panel: u32,
    pub patch: HullPatch,
    /// Seconds until an epoxy patch has cured.
    pub curing: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JetsPage {
    /// Each jet's temperature, K, in [`SwitchStates::jets`]'s order.
    pub temps: [f64; 6],
    /// Above this the jets are hot enough to fail, K.
    pub safe_temp: f64,
    /// Share of the time the jets are firing.
    pub duty: f64,
    pub temp_trends: [Vec<f64>; 6],
}

/// Where a lone crew's computer says to look. A hint names a site, never the fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum SystemHint {
    /// Optics: the output window.
    Window,
    /// Power: this circuit's wiring.
    Circuit { circuit: Circuit },
    /// Power: bus A, upstream of the breakers.
    BusA,
    /// Thermal: this radiator panel.
    RadiatorPanel { panel: u32 },
    /// Thermal: pump A.
    PumpA,
    /// Hull: this pressure zone. The probe still has to find the panel.
    Zone { zone: u32 },
    /// Jets: this jet.
    Jet { jet: u32 },
}

/// Something the crew should hear about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum SystemEvent {
    /// A system's light changed.
    Light { system: TugSystem, status: SystemStatus },
    /// A breaker opened by itself: a circuit's, or the main bus breaker (`None`).
    Tripped { circuit: Option<Circuit> },
    /// Someone aboard worked a switch or tool. A probe isn't announced: only
    /// the player who probed knows what they heard.
    Acted { player: PlayerId, action: SystemAction },
}

/// The Meridian's job board for one tug.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BayState {
    /// The job under way, with seconds left, of how many.
    pub job: Option<BayJobState>,
    /// What the bay does next, in order.
    pub queue: Vec<BayJob>,
    /// What the bay can't do now, and what each job lacks.
    pub held: Vec<HeldJob>,
    /// What the Meridian has for repairs.
    pub stock: RepairStock,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BayJobState {
    pub job: BayJob,
    pub left: f64,
    pub of: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HeldJob {
    pub job: BayJob,
    /// Parts the job takes. A job with its parts in stock is held because
    /// it's too heavy for a turnaround and waits for an overhaul.
    pub needs: RepairStock,
    pub heavy: bool,
}

/// What repairs draw on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RepairStock {
    /// Nickel-iron from the board, t of feedstock: the Meridian's shop
    /// machines it into harnesses, panels, pumps, jets and hull plate.
    pub nickel_iron: f64,
    /// Spares the belt can't supply. Output windows are crystal.
    pub laser_crystals: u32,
    /// Breakers, switchgear and power conditioning.
    pub electronics: u32,
}

/// One job for the bay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum BayJob {
    // Restocking.
    /// Coolant and feedwater.
    TopUpLoop,
    /// Kapton, epoxy and make-up air, and every zone back to cabin pressure.
    RestockHull,
    /// Purge gas and a full carousel of cover slides.
    RestockOptics,
    // Minor fixes.
    /// Wipe the window.
    CleanWindow,
    /// Re-wrap a chafed harness that hasn't burnt or been bypassed.
    Rewire { circuit: Circuit },
    // Burnt-out parts.
    /// A new output window for a cracked one: a laser crystal.
    ReplaceWindow,
    /// A burnt circuit's breaker and switchgear: electronics.
    ReplaceCircuit { circuit: Circuit },
    /// A new spare harness for one spent by a reroute, and the chafed run rewired: nickel-iron.
    ReplaceHarness { circuit: Circuit },
    /// A pitted radiator panel: nickel-iron.
    ReplacePanel { panel: u32 },
    /// A worn-out pump A: nickel-iron.
    ReplacePump,
    /// A cooked jet: nickel-iron.
    ReplaceJet { jet: u32 },
    /// Hull plate over a hole that wasn't sealed with epoxy: nickel-iron.
    PlateHole { zone: u32, panel: u32 },
    // Heavy work.
    /// Bus A's upstream fault, deep in the power conditioning: electronics.
    RepairBus,
    // Last of all.
    /// Every switch back to normal, except what a fault still in the tug needs left off.
    Lineup,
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
        assert_eq!(
            decode_text(
                r#"{"type":"hello","protocolVersion":23,"token":"0123456789abcdef0123456789abcdef","was":null}"#
            )
            .unwrap(),
            ClientMsg::Hello {
                protocol_version: 23,
                token: SeatToken(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef),
                was: None
            }
        );
        assert_eq!(decode_text(r#"{"type":"ping","clientTime":12.5}"#).unwrap(), ClientMsg::Ping { client_time: 12.5 });
        assert_eq!(
            decode_text(r#"{"type":"input","thrust":[0,0,-1],"aim":[0,0,-1],"turn":true,"roll":-1,"boost":true}"#)
                .unwrap(),
            ClientMsg::Input {
                thrust: Vec3([0.0, 0.0, -1.0]),
                aim: Vec3([0.0, 0.0, -1.0]),
                turn: true,
                roll: -1.0,
                boost: true
            }
        );
        assert_eq!(
            decode_text(
                r#"{"type":"cutter","firing":true,"power":0.15,"sweep":2.0,"spot":0.1,"focus":50,"aim":[0,1,0],"cell":[2,5]}"#
            )
            .unwrap(),
            ClientMsg::Cutter {
                firing: true,
                power: 0.15,
                sweep: 2.0,
                spot: 0.1,
                focus: 50.0,
                aim: Vec3([0.0, 1.0, 0.0]),
                cell: [2, 5],
            }
        );
        assert_eq!(
            decode_text(r#"{"type":"cutterJob","job":{"kind":"kerf","rock":9,"block":2}}"#).unwrap(),
            ClientMsg::CutterJob { job: CutterJob::Kerf { rock: EntityId(9), block: 2 } }
        );
        assert_eq!(
            decode_text(r#"{"type":"cutterJob","job":{"kind":"craze","rock":9}}"#).unwrap(),
            ClientMsg::CutterJob { job: CutterJob::Craze { rock: EntityId(9) } }
        );
        assert_eq!(
            decode_text(r#"{"type":"cutterJob","job":{"kind":"stop"}}"#).unwrap(),
            ClientMsg::CutterJob { job: CutterJob::Stop }
        );
        assert_eq!(decode_text(r#"{"type":"assist","on":false}"#).unwrap(), ClientMsg::Assist { on: false });
        assert_eq!(
            decode_text(r#"{"type":"takeSeat","ship":3,"seat":"cutter"}"#).unwrap(),
            ClientMsg::TakeSeat { ship: EntityId(3), seat: Seat::Cutter }
        );
        assert_eq!(decode_text(r#"{"type":"launch"}"#).unwrap(), ClientMsg::Launch);
        assert_eq!(decode_text(r#"{"type":"proposeWait","days":6}"#).unwrap(), ClientMsg::ProposeWait { days: 6.0 });
        assert_eq!(
            decode_text(r#"{"type":"voteWait","yes":true,"days":6}"#).unwrap(),
            ClientMsg::VoteWait { yes: true, days: 6.0 }
        );
        assert_eq!(decode_text(r#"{"type":"voteLeave","yes":false}"#).unwrap(), ClientMsg::VoteLeave { yes: false });
        assert_eq!(decode_text(r#"{"type":"active"}"#).unwrap(), ClientMsg::Active);
        assert_eq!(
            decode_text(r#"{"type":"look","head":[0.5,-0.25]}"#).unwrap(),
            ClientMsg::Look { head: [0.5, -0.25] }
        );
        assert_eq!(
            decode_text(r#"{"type":"interact","action":{"kind":"setBreaker","circuit":"lifeSupport","closed":false}}"#)
                .unwrap(),
            ClientMsg::Interact { action: SystemAction::SetBreaker { circuit: Circuit::LifeSupport, closed: false } }
        );
        assert_eq!(
            decode_text(r#"{"type":"openSystem","system":null}"#).unwrap(),
            ClientMsg::OpenSystem { system: None }
        );
        assert_eq!(
            decode_text(r#"{"type":"patchIn","ship":2}"#).unwrap(),
            ClientMsg::PatchIn { ship: Some(EntityId(2)) }
        );
        let out_of_range = r#"{"type":"interact","action":{"kind":"probe","zone":-1,"panel":0}}"#;
        assert!(decode_text(out_of_range).is_err());
        assert!(decode_text(r#"{"type":"nope"}"#).is_err());
        assert!(decode(&Message::Ping(Default::default())).is_none(), "control frames carry no message");
    }

    #[test]
    fn a_seat_token_keeps_out_of_logs() {
        let secret = "00c0ffee00c0ffee00c0ffee00c0ffee";
        let token: SeatToken = serde_json::from_str(&format!("\"{secret}\"")).unwrap();
        assert_eq!(serde_json::to_string(&token).unwrap(), format!("\"{secret}\""), "a save gives it back whole");
        let hello = ClientMsg::Hello { protocol_version: PROTOCOL_VERSION, token, was: Some(token) };
        assert!(!format!("{hello:?}").contains(&secret[..8]));
        // The server logs why it couldn't read a message.
        for bad in [&secret[1..], "+0c0ffee00c0ffee00c0ffee00c0ffee", "zzc0ffee00c0ffee00c0ffee00c0ffee"] {
            let text = format!(r#"{{"type":"hello","protocolVersion":23,"token":"{bad}","was":null}}"#);
            let err = decode_text(&text).unwrap_err().to_string();
            assert!(err.contains("32 hexadecimal digits") && !err.contains("c0ffee"), "{err}");
        }
    }

    #[test]
    fn encodes_server_messages() {
        let full = ServerMsg::Full { max_players: 4 };
        assert_eq!(encoded(&full), r#"{"type":"full","maxPlayers":4}"#);

        let left = News::Left { who: CrewSlot(1), tug: 0, seat: Seat::Pilot, empty: false };
        assert_eq!(
            encoded(&ServerMsg::News(left)),
            r#"{"type":"news","kind":"left","who":1,"tug":0,"seat":"pilot","empty":false}"#
        );
        assert_eq!(encoded(&ServerMsg::News(News::Restarted)), r#"{"type":"news","kind":"restarted"}"#);
        let spent = RepairStock { nickel_iron: 5.0, laser_crystals: 0, electronics: 0 };
        assert_eq!(
            encoded(&ServerMsg::News(News::Repaired { tug: 1, job: BayJob::ReplacePump, spent })),
            concat!(
                r#"{"type":"news","kind":"repaired","tug":1,"job":{"kind":"replacePump"},"#,
                r#""spent":{"nickelIron":5.0,"laserCrystals":0,"electronics":0}}"#
            )
        );
        let refused = ServerMsg::SeatRefused { reason: SeatRefusal::TugOut { tug: 1 } };
        assert_eq!(encoded(&refused), r#"{"type":"seatRefused","reason":{"kind":"tugOut","tug":1}}"#);

        let probe = ServerMsg::Probe { ship: EntityId(1), zone: 2, panel: 4, signal: 0.5 };
        assert_eq!(encoded(&probe), r#"{"type":"probe","ship":1,"zone":2,"panel":4,"signal":0.5}"#);
        let tripped = ServerMsg::SystemEvent { ship: EntityId(1), event: SystemEvent::Tripped { circuit: None } };
        assert_eq!(encoded(&tripped), r#"{"type":"systemEvent","ship":1,"event":{"kind":"tripped","circuit":null}}"#);
        let page = SystemPage::Jets(JetsPage {
            temps: [290.0; 6],
            safe_temp: 400.0,
            duty: 0.0,
            temp_trends: std::array::from_fn(|_| Vec::new()),
        });
        assert_eq!(
            serde_json::to_string(&page).unwrap(),
            r#"{"system":"jets","temps":[290.0,290.0,290.0,290.0,290.0,290.0],"safeTemp":400.0,"duty":0.0,"tempTrends":[[],[],[],[],[],[]]}"#
        );

        let welcome = ServerMsg::Welcome {
            protocol_version: PROTOCOL_VERSION,
            player_id: PlayerId(2),
            tick_rate: 30,
            rules: Rules {
                max_players: 4,
                cargo_capacity: 60.0,
                propellant_capacity: 18.0,
                beam_range: 100.0,
                laser_arc: 1.5,
                cutting_head: Vec3([-4.5, -0.5, -9.0]),
                cutter: CutterLimits { power: 0.15, sweep: [0.1, 200.0], spot: [0.0, 1.0], focus: [1.0, 100.0] },
                scan_range: 100.0,
                catch_point: Vec3([2.5, 0.0, 0.0]),
                catch_reach: 3.0,
                catch_speed: 0.5,
                catch_tip_speed: 0.25,
                fine_pointing_accel: 0.15,
                dock_offset: Vec3([0.0, 0.0, 10.0]),
                dock_range: 40.0,
                berths: vec![Vec3([1.0, 2.0, 3.0])],
                berth_speed: 5.0,
                turn_rate: 4.0,
                min_thrust_to_turn: 0.05,
                roll_rate: 1.0,
                roll_ease: 0.5,
                roll_tap: 0.25,
                min_loose: 0.75,
                idle_count: 10.0,
                drone_cells: vec![Vec3([3.5, -29.0, 23.0])],
                drone_saddles: vec![],
            },
        };
        assert_eq!(
            encoded(&welcome),
            concat!(
                r#"{"type":"welcome","protocolVersion":23,"playerId":2,"tickRate":30,"rules":{"maxPlayers":4,"#,
                r#""cargoCapacity":60.0,"propellantCapacity":18.0,"beamRange":100.0,"scanRange":100.0,"laserArc":1.5,"#,
                r#""cuttingHead":[-4.5,-0.5,-9.0],"#,
                r#""cutter":{"power":0.15,"sweep":[0.1,200.0],"spot":[0.0,1.0],"focus":[1.0,100.0]},"#,
                r#""catchPoint":[2.5,0.0,0.0],"catchReach":3.0,"catchSpeed":0.5,"catchTipSpeed":0.25,"#,
                r#""finePointingAccel":0.15,"#,
                r#""dockOffset":[0.0,0.0,10.0],"#,
                r#""dockRange":40.0,"berths":[[1.0,2.0,3.0]],"berthSpeed":5.0,"turnRate":4.0,"minThrustToTurn":0.05,"#,
                r#""rollRate":1.0,"rollEase":0.5,"rollTap":0.25,"#,
                r#""minLoose":0.75,"idleCount":10.0,"droneCells":[[3.5,-29.0,23.0]],"droneSaddles":[]}}"#
            )
        );

        let field = ServerMsg::Field {
            tick: 5,
            asteroids: vec![AsteroidState {
                id: EntityId(9),
                resource: Resource::Platinum,
                position: Vec3([1.0, 2.0, 3.0]),
                radius: 8.0,
                remaining: 30.0,
                workable: 40.0,
                mass: 9000.0,
                spin_axis: Vec3([0.0, 1.0, 0.0]),
                spin_rate: 0.01,
                spin_angle: 0.5,
                base_orientation: Quat([0.0, 0.0, 0.0, 1.0]),
                shape: 3,
                cuts: vec![CutMarkState { at: Vec3([0.0, 0.0, 8.0]), radius: 1.5 }],
                faces: 0,
                faces_left: 0,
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
            scans: vec![ShipScan { ship: EntityId(2), scan: None }],
        };
        assert_eq!(
            encoded(&field),
            concat!(
                r#"{"type":"field","tick":5,"asteroids":[{"id":9,"resource":"platinum","position":[1.0,2.0,3.0],"#,
                r#""radius":8.0,"shape":3,"remaining":30.0,"workable":40.0,"mass":9000.0,"spinAxis":[0.0,1.0,0.0],"#,
                r#""spinRate":0.01,"spinAngle":0.5,"baseOrientation":[0.0,0.0,0.0,1.0],"#,
                r#""cuts":[{"at":[0.0,0.0,8.0],"radius":1.5}],"faces":0,"facesLeft":0}],"landmarks":[{"position":[4.0,5.0,6.0],"radius":200.0,"#,
                r#""orientation":[0.0,0.0,0.0,1.0],"shape":{"squash":0.9,"stretch":1.1,"profile":1.6,"#,
                r#""lobes":[{"centre":[1.0,0.0,0.0],"radii":[0.5,0.5,0.5]}],"#,
                r#""cuts":[{"normal":[0.0,1.0,0.0],"offset":0.8}],"#,
                r#""craters":[{"centre":[0.0,0.0,1.0],"size":0.3,"depth":0.05}]},"seed":11}],"#,
                r#""scans":[{"ship":2,"scan":null}]}"#
            )
        );

        let scan = ServerMsg::Scan(ShipScan { ship: EntityId(2), scan: None });
        assert_eq!(encoded(&scan), r#"{"type":"scan","ship":2,"scan":null}"#);

        let snapshot = ServerMsg::Snapshot {
            tick: 3,
            entities: vec![EntityState {
                id: EntityId(1),
                kind: EntityKind::Mothership,
                position: Vec3([1.0, 2.0, 3.0]),
                velocity: Vec3([0.0, 0.0, 0.0]),
                orientation: Quat([0.0, 0.0, 0.0, 1.0]),
                throttle: 0.0,
                spin: None,
            }],
            players: vec![],
            ships: vec![],
            asteroids: vec![],
            blocks: vec![],
            events: vec![MiningEvent::Lost { block: EntityId(12) }],
            mission: Box::new(MissionState {
                phase: MissionPhase::Departing,
                elapsed: 1.5,
                timer: Some(14.0),
                delivered: Tonnes { ice: 1.0, iron: 2.0, platinum: 3.0 },
                propellant_issued: 0.0,
                board: BoardState {
                    stage: 2,
                    day: 6.0,
                    days_left: 54.0,
                    spread: 1.5,
                    lines: vec![BoardLine {
                        line: Line::NickelIron,
                        floor: 6.0,
                        target: 10.0,
                        held: 2.0,
                        target_per_day: 0.0,
                        standing: Standing::BelowFloor,
                    }],
                    notes: vec![BoardNote {
                        label: "Blocks adrift".into(),
                        value: "2".into(),
                        detail: "a wait brings them in".into(),
                        caution: false,
                    }],
                    longest_wait: 54.0,
                    wait: Some(4.0),
                    wait_votes: vec![PlayerId(2)],
                    leave_votes: vec![],
                    wait_holds: vec![Hold::TugAway { ship: EntityId(3) }],
                    leave_holds: vec![Hold::BelowFloor { line: Line::NickelIron, short: 4.0 }],
                    count_held: None,
                },
                votes: CrewVotes { start: vec![PlayerId(2)], new_expedition: vec![], count_held: None },
                count: Some(VoteCount { vote: CountedVote::Wait { days: 4.0 }, seconds: 7.5, idle: vec![PlayerId(1)] }),
                last_wait: Some(WaitRecord {
                    tick: 2,
                    from_day: 0.0,
                    days: 6.0,
                    spread: [1.0, 1.5],
                    lines: vec![WaitChange { line: Line::Water, gained: 9.0, used: 0.5, target_rise: 2.0 }],
                    researched: vec![],
                }),
                departure: Some(DepartureState {
                    reason: LeaveReason::Voted,
                    day: 6.0,
                    waited: 6.0,
                    lines: vec![DepartureLine {
                        line: Line::Water,
                        floor: 1.0,
                        target: 2.0,
                        held: 3.0,
                        standing: Standing::MetTarget,
                        surplus: 1.0,
                        owed: 0.0,
                    }],
                    shield_loan: 0.0,
                    late_days: 0.0,
                    ended: false,
                    researched: vec![],
                }),
            }),
        };
        assert_eq!(
            encoded(&snapshot),
            concat!(
                r#"{"type":"snapshot","tick":3,"entities":[{"id":1,"kind":"mothership","#,
                r#""position":[1.0,2.0,3.0],"velocity":[0.0,0.0,0.0],"orientation":[0.0,0.0,0.0,1.0],"throttle":0.0,"#,
                r#""spin":null}],"players":[],"ships":[],"asteroids":[],"blocks":[],"#,
                r#""events":[{"kind":"lost","block":12}],"mission":{"phase":"departing","elapsed":1.5,"timer":14.0,"#,
                r#""delivered":{"ice":1.0,"iron":2.0,"platinum":3.0},"propellantIssued":0.0,"#,
                r#""board":{"stage":2,"day":6.0,"daysLeft":54.0,"spread":1.5,"#,
                r#""lines":[{"line":"nickelIron","floor":6.0,"target":10.0,"held":2.0,"targetPerDay":0.0,"#,
                r#""standing":"belowFloor"}],"#,
                r#""notes":[{"label":"Blocks adrift","value":"2","detail":"a wait brings them in","caution":false}],"#,
                r#""longestWait":54.0,"wait":4.0,"waitVotes":[2],"leaveVotes":[],"#,
                r#""waitHolds":[{"kind":"tugAway","ship":3}],"#,
                r#""leaveHolds":[{"kind":"belowFloor","line":"nickelIron","short":4.0}],"countHeld":null},"#,
                r#""votes":{"start":[2],"newExpedition":[],"countHeld":null},"#,
                r#""count":{"vote":{"kind":"wait","days":4.0},"seconds":7.5,"idle":[1]},"#,
                r#""lastWait":{"tick":2,"fromDay":0.0,"days":6.0,"spread":[1.0,1.5],"#,
                r#""lines":[{"line":"water","gained":9.0,"used":0.5,"targetRise":2.0}],"researched":[]},"#,
                r#""departure":{"reason":"voted","day":6.0,"waited":6.0,"lines":[{"line":"water","floor":1.0,"#,
                r#""target":2.0,"held":3.0,"standing":"metTarget","surplus":1.0,"owed":0.0}],"#,
                r#""shieldLoan":0.0,"lateDays":0.0,"ended":false,"researched":[]}}}"#
            )
        );

        let outlook = ServerMsg::Outlook {
            waits: vec![WaitPreview {
                days: 54.0,
                days_left: 0.0,
                spread: 2.7,
                lines: vec![WaitLine { line: Line::Water, floor: 1.0, target: 2.0, held: 3.0 }],
                forces_burn: true,
                researched: vec![ResearchId::Machining],
                faces: vec![3500.0],
            }],
            leave: DepartureState {
                reason: LeaveReason::Voted,
                day: 6.0,
                waited: 6.0,
                lines: vec![],
                shield_loan: 75.0,
                late_days: 0.0,
                ended: false,
                researched: vec![],
            },
            harvest: HarvestForecast { dry: None, faces_dry: vec![Some(12.5)] },
        };
        assert_eq!(
            encoded(&outlook),
            concat!(
                r#"{"type":"outlook","waits":[{"days":54.0,"daysLeft":0.0,"spread":2.7,"#,
                r#""lines":[{"line":"water","floor":1.0,"target":2.0,"held":3.0}],"forcesBurn":true,"#,
                r#""researched":["machining"],"faces":[3500.0]}],"#,
                r#""leave":{"reason":"voted","day":6.0,"waited":6.0,"lines":[],"shieldLoan":75.0,"lateDays":0.0,"#,
                r#""ended":false,"researched":[]},"harvest":{"dry":null,"facesDry":[12.5]}}"#
            )
        );

        let harvest = ServerMsg::Harvest(HarvestState {
            tick: 9,
            limit: HarvestLimit::Refinery,
            refinery_rate: 700.0,
            sites: vec![HarvestSite {
                rock: EntityId(4),
                at: Vec3([0.0, 0.0, 20.0]),
                right: Vec3([1.0, 0.0, 0.0]),
                up: Vec3([0.0, 1.0, 0.0]),
                cells: vec![255, 254],
                loose: 0.85,
                water: 3967.0,
                unclaimed: 3952.0,
                delivered: 0.0,
                distance: 640.0,
            }],
            drones: vec![HarvestDrone {
                phase: DronePhase::Outbound,
                site: Some(0),
                saddle: None,
                load: 15.0,
                takes: 2560.0,
                left: 12.5,
            }],
        });
        assert_eq!(
            encoded(&harvest),
            concat!(
                r#"{"type":"harvest","tick":9,"limit":"refinery","refineryRate":700.0,"#,
                r#""sites":[{"rock":4,"at":[0.0,0.0,20.0],"right":[1.0,0.0,0.0],"up":[0.0,1.0,0.0],"#,
                r#""cells":[255,254],"loose":0.85,"water":3967.0,"unclaimed":3952.0,"delivered":0.0,"#,
                r#""distance":640.0}],"drones":[{"phase":"outbound","site":0,"saddle":null,"load":15.0,"#,
                r#""takes":2560.0,"left":12.5}]}"#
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
