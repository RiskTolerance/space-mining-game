//! World state and the per-tick simulation for level 1: the crew flies two
//! mining tugs out of the mothership, cuts ice and ore out of the belt, and
//! hauls it back until the mothership's quotas are met. Then everyone boards
//! and the mothership burns out of the belt.
//!
//! Each tug has two seats. The pilot flies; the cutter runs the mining laser.
//! A player alone in a tug works both, until an autopilot can cover the empty
//! seat. Tugs belong to the crew, not to a player: they exist from the start,
//! wait stowed in the mothership's cargo bay while nobody is aboard, and keep
//! their hold and tally through crew changes.
//!
//! The flight model is Newtonian: nothing slows a tug but its own thrust.
//! Thrust burns propellant at the real rate for the drive's force and exhaust
//! speed, and acceleration comes from the tug's whole mass: hull, propellant
//! and cargo. Tugs refuel at the mothership.
//!
//! A flight computer (on by default) turns the pilot's stick into a velocity
//! to reach and hold, and brakes to a stop when they let go, spending
//! propellant like any other burn. It caps speed at what full thrust can stop
//! in `STOP_TIME`, so a laden tug is slower. With the computer off, the stick
//! is raw thrust and momentum carries.
//!
//! Tugs never swing round to brake. Jets on every face, forward-facing
//! braking thrusters included, push a tug any way without turning it, and
//! the beam director under the cab's chin swings anywhere within `LASER_ARC`
//! of the nose (no further, or it would fire through the hull). The nose only
//! follows the pilot's line of sight while they thrust forward along it. A
//! flip-and-burn, or a swing onto a rock the cutter picked, would throw a
//! first-person crew about.
//!
//! Mining is cut and capture (docs/design/systems/cutter.md and rocks.md).
//! The cutter scans a rock's face and picks a block; the beam cuts it free
//! along a Kerf Line while the pilot holds the standoff; the block drifts
//! off tumbling, the cutter despins it with pulses, and the pilot catches it
//! on the open cargo deck, which stows it in the hold. Rocks spin and never
//! shrink. `cutter.rs` runs the beam and `rocks.rs` the rocks and blocks;
//! this module anchors the cut to the turning rock, routes their events and
//! keeps the hold.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use glam::{DMat3, DQuat, DVec3};

use super::cutter::{self, BlockView, Conditions, Cutter, Face, Head, Job, Material, Mode};
use super::field::{self, Rng};
use super::meridian::{self, LAYOUT};
use super::rocks::{self, Catch, HullBox, ParentRock, RockEvent, Rocks, TugView};
use crate::protocol::{
    AsteroidState, BlockPlanState, BlockState, Blocked, CatchCheck, CatchState, CutMarkState, CutterJob, CutterLimits,
    CutterMode, CutterState, EntityId, EntityKind, EntityState, LandmarkCrater, LandmarkCut, LandmarkLobe,
    LandmarkShape, LandmarkState, MiningEvent, MissionPhase, MissionState, PlayerId, PlayerState, Regime, Resource,
    Rules, ScanState, Seat, SegmentState, ServerMsg, ShipScan, ShipState, Tonnes, Vec3,
};

/// Two seats in each tug.
pub const TUG_COUNT: u32 = 2;
pub const MAX_PLAYERS: u32 = TUG_COUNT * 2;

// Ships.
const THRUST_ACCEL: f64 = 30.0; // m/s² at full thrust, full tanks and an empty hold
const BOOST_FACTOR: f64 = 3.0;
/// The flight computer's speed limit is what full thrust can stop in this
/// long: 50 m/s for a fuelled, empty tug (150 boosting), less when laden.
const STOP_TIME: f64 = 5.0 / 3.0; // s
const TURN_RATE: f64 = 4.0; // 1/s, how quickly a ship swings onto its new heading
/// Forward stick (thrust along the pilot's aim) needed before the nose follows the aim.
const MIN_THRUST_TO_TURN: f64 = 0.05;
/// The tug's hull for collisions: a box round the Sidecar (tug.glb), ship-local
/// (nose -Z, up +Y). The tug's origin is on the thrust axis mid-deck, so the
/// box sits off it: the crew module is to port and the drives aft.
const HULL_BOX_CENTRE: DVec3 = DVec3::new(-0.61, 0.68, 1.22);
const HULL_BOX_HALF: DVec3 = DVec3::new(6.48, 2.64, 10.14);
/// The box's furthest corner from the tug's origin.
const HULL_REACH: f64 = 13.8;
/// The hull as freed blocks meet it: four boxes round the crew module, the
/// forward frame, the aft housing and the deck slab, measured from tug.glb.
/// Unlike the one box above, they leave the open cargo deck clear, so a block
/// can come aboard to be caught.
static HULL_PARTS: [HullBox; 4] = [
    HullBox { centre: DVec3::new(-4.65, 0.75, 1.1), half: DVec3::new(2.45, 2.57, 10.25) },
    HullBox { centre: DVec3::new(0.9, -0.59, -5.84), half: DVec3::new(3.09, 1.21, 1.99) },
    HullBox { centre: DVec3::new(1.84, 0.38, 7.51), half: DVec3::new(4.03, 2.32, 3.85) },
    HullBox { centre: DVec3::new(0.15, -1.51, -0.07), half: DVec3::new(2.34, 0.45, 3.67) },
];
/// Where the beam leaves the tug: the cutting head under the cab's chin (the
/// `Laser` anchor in tug.glb), ship-local. Range and arc are measured from here.
const CUTTING_HEAD: DVec3 = DVec3::new(-4.53, -0.51, -9.13);
/// Where a block is caught: over the open cargo deck (the `Capture` anchor).
const CATCH_POINT: DVec3 = DVec3::new(2.45, -0.1, -0.14);
const BOUNCE: f64 = 0.3; // share of impact speed kept when hitting something

// Mass and propellant. Tugs burn hydrogen and oxygen made from mined water.
const DRY_MASS: f64 = 27.0; // t
const PROPELLANT_CAPACITY: f64 = 18.0; // t
/// Main drive thrust in kN (t·m/s²), set so a fuelled, empty tug gets THRUST_ACCEL.
const MAIN_THRUST: f64 = THRUST_ACCEL * (DRY_MASS + PROPELLANT_CAPACITY);
/// Exhaust speed, m/s: hydrogen-oxygen at about 450 s specific impulse. A full
/// tank buys about 2,250 m/s empty and 830 m/s with a full hold.
const EXHAUST_SPEED: f64 = 4_400.0;
/// With the tanks dry, cold-gas thrusters still give this share of main thrust.
const RESERVE_THRUST_SHARE: f64 = 0.12;
/// Tonnes per second the mothership pumps into a tug in the delivery zone.
const REFUEL_RATE: f64 = 6.0;

// Mining and hauling.
const CARGO_CAPACITY: f64 = 60.0; // t
/// How far off the nose the beam director swings, to the spot. Any further
/// round and the beam would cross the tug's own hull.
const LASER_ARC: f64 = 100.0 * std::f64::consts::PI / 180.0; // rad
/// The beam needs the face this far above the tug's horizon, as the sine of
/// the angle (5°): any lower and it grazes off.
const MIN_FACE_SINE: f64 = 0.087;
/// The smallest block a scan offers: the rocks' minimum, before ice's shatter loss.
const MIN_SCAN_TONNES: f64 = rocks::MIN_BLOCK_MASS / 0.85;
const DELIVERY_RATE: f64 = 30.0; // t/s unloaded inside the delivery zone
/// The catch readout follows the nearest free block within this, m.
const CATCH_WATCH_RANGE: f64 = 100.0;
/// Rocks' spins and faces draw from their own streams, so neither moves a rock.
const SPIN_SALT: u64 = 0x7370_696E;
const FACE_SALT: u64 = 0x6661_6365;

/// serde_json writes NaN and infinity as `null`, which the client doesn't expect.
fn all_finite(values: impl IntoIterator<Item = f64>) -> bool {
    values.into_iter().all(f64::is_finite)
}

// Mothership. Its berths, delivery zone, launch points and hull come from
// the game model (meridian.rs).
/// Most a tug's hull box is tested at: points over its surface no further apart.
const PROBE_SPACING: f64 = 2.0; // m
/// Near the Meridian no part of a tug's hull moves further than this in one
/// step, whether the tug flies or turns, so it can't step over a thin part:
/// the hull's field holds them as slabs about 2 m thick.
const SWEEP_STEP: f64 = 1.0; // m
/// Pushes tried per step to clear the Meridian's hull: a tug in a corner
/// needs one for each wall.
const MAX_PUSHES: usize = 4;
/// Overlap a step may add without counting as going deeper, m.
const CONTACT_SLOP: f64 = 0.01;
const DEPART_SPOOL_TIME: f64 = 3.0; // s of drive glow before it moves
const DEPART_ACCEL: f64 = 60.0; // m/s² at full burn

// Mission.
const BASE_QUOTA: Tonnes = Tonnes { ice: 1200.0, iron: 900.0, platinum: 240.0 };
const RECALL_TIME: f64 = 90.0;
const DEPART_TIME: f64 = 14.0;
const COMPLETE_TIME: f64 = 25.0;
/// An abandoned level resets after the server has been empty this long.
const EMPTY_RESET_TIME: f64 = 60.0;

/// One player's control state, from `ClientMsg::Input`. Each part only counts
/// from a player who works that seat's controls.
#[derive(Debug, Clone, Copy)]
pub struct Controls {
    /// World-space, length ≤ 1.
    pub thrust: Vec3,
    /// World-space unit vector along the pilot's line of sight, or zero.
    pub aim: Vec3,
    pub boost: bool,
}

pub struct WorldConfig {
    pub seed: u64,
    /// Multiplies the quotas; below 1 makes a level quicker (testing, small crews).
    pub quota_scale: f64,
}

pub struct World {
    tick: u32,
    next_entity_id: u32,
    seed: u64,
    quota_scale: f64,
    mothership: Mothership,
    // BTreeMaps so snapshots list things in a stable order.
    players: BTreeMap<PlayerId, Player>,
    /// The tugs, in tug-number order. They live as long as the world.
    ships: BTreeMap<EntityId, Ship>,
    /// Parent rocks and freed blocks.
    rocks: Rocks,
    /// Rubble piles: solid, never mined, fixed for the level.
    landmarks: Vec<field::Landmark>,
    /// Rocks a block came off this tick, reported in the snapshot.
    changed: BTreeSet<EntityId>,
    /// This tick's mining events, reported in the snapshot.
    events: Vec<MiningEvent>,
    /// Tugs whose scan changed, to send.
    scans_changed: BTreeSet<EntityId>,
    mission: Mission,
    /// Seconds since the last player left; `None` while anyone is connected.
    empty_for: Option<f64>,
    /// The field was regenerated; every client needs the new one.
    field_reset: bool,
}

struct Mothership {
    id: EntityId,
    position: DVec3,
    velocity: DVec3,
    orientation: DQuat,
    throttle: f64,
}

#[derive(Clone, Copy)]
struct Player {
    slot: u32,
    ship: EntityId,
    seat: Seat,
}

struct Ship {
    tug: u32,
    pilot: Option<PlayerId>,
    cutter: Option<PlayerId>,
    position: DVec3,
    velocity: DVec3,
    orientation: DQuat,
    /// World-space, length ≤ 1. Set by whoever flies: a velocity to hold
    /// with the assist on, raw thrust with it off.
    thrust: DVec3,
    /// Unit vector along the pilot's line of sight, or zero.
    aim: DVec3,
    boost: bool,
    /// Flight computer on.
    assist: bool,
    throttle: f64,
    cargo: Tonnes,
    /// Tonnes left in the tanks.
    propellant: f64,
    /// Standard tonnes the hold counts for on the board (see `ShipState::haul`);
    /// `cargo` is the blocks' mass.
    haul: Tonnes,
    delivered: Tonnes,
    laser: Cutter,
    /// The face the cutter last scanned.
    scan: Option<ScanSite>,
    /// Where the kerf under way is cutting.
    job_site: Option<JobSite>,
    /// Kerf segments glazed on the cut under way.
    glazed: Vec<u32>,
    /// The beam was on its spot last tick: station-keeping is held to
    /// fine-pointing this tick.
    beam_on: bool,
    /// Why the beam couldn't reach its spot last tick.
    blocked: Option<Blocked>,
    /// Where the spot sat last tick.
    spot: Option<DVec3>,
    /// Stowed in the cargo bay: carried by the mothership, not flown.
    docked: bool,
}

/// Where a kerf is cut: the rock, the face's centre in the rock's unturned
/// frame, and which of the scan's blocks.
#[derive(Clone, Copy)]
struct JobSite {
    rock: EntityId,
    anchor: DVec3,
    block: u32,
}

/// A face the cutter has read, and where it is.
struct ScanSite {
    rock: EntityId,
    face: Face,
    scan: cutter::Scan,
    /// The face's centre, in the rock's unturned frame.
    anchor: DVec3,
}

struct Mission {
    phase: MissionPhase,
    elapsed: f64,
    timer: Option<f64>,
    required: Tonnes,
    delivered: Tonnes,
    propellant_issued: f64,
}

fn asteroid_state(id: EntityId, rock: &ParentRock) -> AsteroidState {
    AsteroidState {
        id,
        resource: rock.resource.unwrap_or(Resource::Ice),
        position: rock.position.into(),
        radius: rock.radius,
        remaining: rock.remaining,
        workable: rock.workable,
        mass: rock.mass,
        spin_axis: rock.spin_axis.into(),
        spin_rate: rock.spin_rate,
        spin_angle: rock.spin_angle,
        base_orientation: rock.base_orientation.into(),
        shape: rock.shape.map_or(0, u32::from),
        cuts: rock.cuts.iter().map(|c| CutMarkState { at: c.at.into(), radius: c.radius }).collect(),
    }
}

fn scan_state(site: &ScanSite) -> ScanState {
    let scan = &site.scan;
    ScanState {
        rock: site.rock,
        resource: scan.material.resource().unwrap_or(Resource::Ice),
        resistance: scan.resistance,
        crack_density: scan.crack_density,
        instability: scan.instability,
        grade: scan.grade,
        band: [scan.band.0, scan.band.1],
        ready: scan.kit == cutter::Verdict::Ready,
        blocks: scan
            .blocks
            .iter()
            .map(|b| BlockPlanState {
                tonnes: b.tonnes,
                grade: b.grade,
                estimate: b.estimate,
                band: [b.band.0, b.band.1],
                segments: b
                    .segments
                    .iter()
                    .map(|s| SegmentState { length: s.length, crack: s.crack, grain: s.grain, pocket: s.pocket })
                    .collect(),
            })
            .collect(),
    }
}

fn regime(regime: cutter::Regime) -> Regime {
    match regime {
        cutter::Regime::Off => Regime::Off,
        cutter::Regime::OutOfRange => Regime::OutOfRange,
        cutter::Regime::Soak => Regime::Soak,
        cutter::Regime::Dross => Regime::Dross,
        cutter::Regime::Window => Regime::Window,
        cutter::Regime::Glaze => Regime::Glaze,
        cutter::Regime::Spatter => Regime::Spatter,
        cutter::Regime::Steam => Regime::Steam,
    }
}

impl Ship {
    fn new(tug: u32) -> Self {
        Self {
            tug,
            pilot: None,
            cutter: None,
            position: DVec3::ZERO,
            velocity: DVec3::ZERO,
            orientation: DQuat::IDENTITY,
            thrust: DVec3::ZERO,
            aim: DVec3::ZERO,
            boost: false,
            assist: true,
            throttle: 0.0,
            cargo: Tonnes::default(),
            propellant: PROPELLANT_CAPACITY,
            haul: Tonnes::default(),
            delivered: Tonnes::default(),
            laser: Cutter::new(Head::STOCK),
            scan: None,
            job_site: None,
            glazed: Vec::new(),
            beam_on: false,
            blocked: None,
            spot: None,
            docked: true,
        }
    }

    /// One player works both seats: the auto-cutter takes the beam by default.
    fn solo(&self) -> bool {
        self.pilot.is_none() != self.cutter.is_none()
    }

    /// Hands the beam to the auto-cutter or takes it back, from rest.
    fn set_auto(&mut self, on: bool) {
        self.laser.auto = on;
        self.laser.set_controls(cutter::Controls { firing: false, ..*self.laser.controls() });
    }

    /// Drops the cut under way, keeping the scan.
    fn stop_cutting(&mut self) {
        self.laser.take_job();
        self.job_site = None;
        self.glazed.clear();
        self.laser.set_controls(cutter::Controls { firing: false, ..*self.laser.controls() });
    }

    /// Hull, propellant and cargo, in tonnes.
    /// The cutting head's position in the world.
    fn head(&self) -> DVec3 {
        self.position + self.orientation * CUTTING_HEAD
    }

    fn mass(&self) -> f64 {
        DRY_MASS + self.propellant + self.cargo.total()
    }

    /// Thrust available right now, kN: the main drive (boosted or not) while
    /// there's propellant, cold-gas jets after.
    fn max_force(&self) -> f64 {
        match (self.propellant > 0.0, self.boost) {
            (true, true) => MAIN_THRUST * BOOST_FACTOR,
            (true, false) => MAIN_THRUST,
            (false, _) => MAIN_THRUST * RESERVE_THRUST_SHARE,
        }
    }

    /// The flight computer's speed limit, m/s, or `None` with it off: what the
    /// main drive (boosted or not) could stop in `STOP_TIME`. It holds when the
    /// tanks run dry, so a tug coasting home on cold gas keeps its speed
    /// rather than being braked to a crawl; it just changes speed slowly.
    fn speed_limit(&self) -> Option<f64> {
        let drive = if self.boost { MAIN_THRUST * BOOST_FACTOR } else { MAIN_THRUST };
        self.assist.then(|| drive / self.mass() * STOP_TIME)
    }

    /// Velocity change the tanks can still buy at today's mass (rocket equation).
    fn delta_v(&self) -> f64 {
        EXHAUST_SPEED * (self.mass() / (self.mass() - self.propellant)).ln()
    }

    /// Propellant to get back into the delivery zone and stop there, flying
    /// the computer's way without boost: turn the current velocity into a
    /// homeward cruise (at the speed limit, or slower if home is close), then
    /// brake. With no drag, distance itself is free; speed and mass cost.
    fn propellant_home(&self, dock: DVec3) -> f64 {
        let offset = dock - self.position;
        let distance = (offset.length() - LAYOUT.dock_range).max(0.0);
        if self.docked || distance <= 0.0 {
            return 0.0;
        }
        let homeward = offset.normalize_or_zero();
        let accel = MAIN_THRUST / self.mass();
        let cruise = (accel * STOP_TIME).min((accel * distance).sqrt());
        let delta_v = (self.velocity - homeward * cruise).length() + cruise;
        self.mass() * (1.0 - (-delta_v / EXHAUST_SPEED).exp())
    }

    fn seat(&self, seat: Seat) -> Option<PlayerId> {
        match seat {
            Seat::Pilot => self.pilot,
            Seat::Cutter => self.cutter,
        }
    }

    fn seat_mut(&mut self, seat: Seat) -> &mut Option<PlayerId> {
        match seat {
            Seat::Pilot => &mut self.pilot,
            Seat::Cutter => &mut self.cutter,
        }
    }

    fn is_crewed(&self) -> bool {
        self.pilot.is_some() || self.cutter.is_some()
    }

    /// Whether `player` works the controls of `seat`: their own seat, or an
    /// empty one in their tug (nothing else covers it yet).
    fn controls(&self, player: PlayerId, seat: Seat) -> bool {
        match self.seat(seat) {
            Some(holder) => holder == player,
            None => self.seat(seat.other()) == Some(player),
        }
    }

    /// Drops what `seat` was commanding, so a new occupant starts from rest.
    fn clear_controls(&mut self, seat: Seat) {
        match seat {
            Seat::Pilot => {
                self.thrust = DVec3::ZERO;
                self.aim = DVec3::ZERO;
                self.boost = false;
                self.assist = true;
            }
            // The job carries on; the beam starts from rest under its new hands.
            Seat::Cutter => self.laser.set_controls(cutter::Controls { firing: false, ..*self.laser.controls() }),
        }
    }

    fn state(&self, id: EntityId, dock: DVec3) -> ShipState {
        ShipState {
            id,
            tug: self.tug,
            pilot: self.pilot,
            cutter: self.cutter,
            cargo: self.cargo,
            propellant: self.propellant,
            delta_v: self.delta_v(),
            propellant_home: self.propellant_home(dock),
            assist: self.assist,
            speed_limit: self.speed_limit(),
            haul: self.haul,
            delivered: self.delivered,
            cutting: self.cutter_state(),
            catch: None,
            docked: self.docked,
        }
    }

    fn cutter_state(&self) -> CutterState {
        let r = self.laser.readout();
        let c = self.laser.controls();
        let job = self.laser.job();
        let target = match job {
            Job::Kerf(_) => self.job_site.map(|site| site.rock),
            Job::Despin(despin) => Some(despin.block()),
            _ => None,
        };
        let block = match job {
            Job::Kerf(_) => self.job_site.map(|site| site.block),
            _ => None,
        };
        CutterState {
            mode: match r.mode {
                Mode::Idle | Mode::Crazing => CutterMode::Idle,
                Mode::Kerf => CutterMode::Kerf,
                Mode::Despin => CutterMode::Despin,
            },
            auto: self.laser.auto,
            firing: self.beam_on,
            blocked: self.blocked,
            target,
            block,
            spot_at: self.spot.map(Into::into),
            regime: regime(r.regime),
            charge: r.charge,
            window: [r.window.0, r.window.1],
            line_energy: r.line_energy,
            line_band: [r.line_band.0, r.line_band.1],
            spot: r.spot,
            focal_band: [r.focal_band.0, r.focal_band.1],
            standoff: r.standoff,
            band: [r.band.0, r.band.1],
            progress: r.progress,
            segment: [r.segment.0 as u32, r.segment.1 as u32],
            glazed: self.glazed.clone(),
            quality: r.quality,
            spin: r.spin,
            axial_spin: r.axial_spin,
            spin_after_pulse: r.spin_after_pulse,
            aim: r.aim.map(Into::into),
            power: c.power,
            sweep: c.sweep,
            spot_setting: c.spot,
            focus: c.focus,
            station_accel: 0.0,
        }
    }
}

impl Mothership {
    fn to_world(&self, local: DVec3) -> DVec3 {
        self.position + self.orientation * local
    }

    fn dock_centre(&self) -> DVec3 {
        self.to_world(LAYOUT.dock_centre)
    }

    /// Where tug number `tug` launches: at the delivery zone's edge, facing the belt.
    fn launch_point(&self, tug: u32) -> (DVec3, DQuat) {
        let pose = LAYOUT.launch(tug);
        (self.to_world(pose.position), self.orientation * pose.orientation)
    }

    /// Where tug number `tug` rides when stowed: its berth in the ventral bay.
    fn berth(&self, tug: u32) -> (DVec3, DQuat) {
        let pose = LAYOUT.berth(tug);
        (self.to_world(pose.position), self.orientation * pose.orientation)
    }

    /// How far `point` is from the hull, m (negative inside it).
    fn clearance(&self, point: DVec3) -> f64 {
        meridian::clearance(self.orientation.inverse() * (point - self.position))
    }

    /// How far `point` is from the hull, m (negative inside it), and the way out.
    fn hull_clearance(&self, point: DVec3) -> (f64, DVec3) {
        let local = self.orientation.inverse() * (point - self.position);
        (meridian::clearance(local), self.orientation * meridian::normal(local))
    }

    /// Stowed tugs or ones inside the delivery zone: close enough to change crew.
    fn has_alongside(&self, ship: &Ship) -> bool {
        ship.docked || ship.position.distance(self.dock_centre()) <= LAYOUT.dock_range
    }
}

impl Mission {
    fn new(required: Tonnes) -> Self {
        Self {
            phase: MissionPhase::Mining,
            elapsed: 0.0,
            timer: None,
            required,
            delivered: Tonnes::default(),
            propellant_issued: 0.0,
        }
    }

    fn quotas_met(&self) -> bool {
        Resource::ALL.iter().all(|&r| self.delivered[r] >= self.required[r])
    }

    fn accepts_cargo(&self) -> bool {
        matches!(self.phase, MissionPhase::Mining | MissionPhase::Recall)
    }
}

impl World {
    pub fn new(config: WorldConfig) -> Self {
        let mut world = Self {
            tick: 0,
            next_entity_id: 0,
            seed: config.seed,
            quota_scale: config.quota_scale,
            mothership: Mothership {
                id: EntityId(0),
                position: DVec3::ZERO,
                velocity: DVec3::ZERO,
                orientation: DQuat::IDENTITY,
                throttle: 0.0,
            },
            players: BTreeMap::new(),
            ships: BTreeMap::new(),
            rocks: Rocks::new(rocks::swarm_around(&[])),
            landmarks: Vec::new(),
            changed: BTreeSet::new(),
            events: Vec::new(),
            scans_changed: BTreeSet::new(),
            mission: Mission::new(Tonnes::default()),
            empty_for: Some(0.0),
            field_reset: false,
        };
        world.mothership.id = world.allocate_id();
        for tug in 0..TUG_COUNT {
            let id = world.allocate_id();
            world.ships.insert(id, Ship::new(tug));
        }
        world.start_level();
        world
    }

    pub fn rules() -> Rules {
        Rules {
            max_players: MAX_PLAYERS,
            cargo_capacity: CARGO_CAPACITY,
            propellant_capacity: PROPELLANT_CAPACITY,
            beam_range: cutter::BEAM_RANGE,
            laser_arc: LASER_ARC,
            cutting_head: CUTTING_HEAD.into(),
            cutter: CutterLimits {
                power: Head::STOCK.power,
                sweep: [cutter::MIN_SWEEP, cutter::MAX_SWEEP],
                spot: [cutter::MIN_SPOT, cutter::MAX_SPOT],
                focus: [cutter::MIN_STANDOFF, cutter::BEAM_RANGE],
            },
            catch_point: CATCH_POINT.into(),
            catch_reach: rocks::CATCH_REACH,
            catch_speed: rocks::CATCH_SPEED,
            catch_tip_speed: rocks::CATCH_TIP_SPEED,
            fine_pointing_accel: rocks::FINE_POINTING_ACCEL,
            dock_offset: LAYOUT.dock_centre.into(),
            dock_range: LAYOUT.dock_range,
            turn_rate: TURN_RATE,
            min_thrust_to_turn: MIN_THRUST_TO_TURN,
        }
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    /// Seats `player` in the first free seat, filling one tug (pilot, then
    /// cutter) before the next, so a pair shares a tug. A free seat beside
    /// someone comes before an empty tug, which may have been left out in the
    /// belt. Replaces any seat they already had. Returns their tug, or `None`
    /// if every seat is taken.
    pub fn add_player(&mut self, player: PlayerId) -> Option<EntityId> {
        self.remove_player(player);
        let slot = (0..MAX_PLAYERS).find(|s| self.players.values().all(|p| p.slot != *s))?;
        let free_seat = |s: &Ship| Seat::ALL.into_iter().find(|&seat| s.seat(seat).is_none());
        let (ship, seat) = self
            .ships
            .iter()
            .filter(|(_, s)| s.is_crewed())
            .chain(self.ships.iter().filter(|(_, s)| !s.is_crewed()))
            .find_map(|(&id, s)| free_seat(s).map(|seat| (id, seat)))?;

        self.board(player, ship, seat);
        self.players.insert(player, Player { slot, ship, seat });
        self.empty_for = None;
        Some(ship)
    }

    pub fn remove_player(&mut self, player: PlayerId) {
        if let Some(p) = self.players.remove(&player) {
            self.leave_seat(player, p.ship, p.seat);
        }
        if self.players.is_empty() && self.empty_for.is_none() {
            self.empty_for = Some(0.0);
        }
    }

    /// Moves `player` to `seat` in `ship`. Within their own tug the move always
    /// works, swapping with whoever sits there. Changing tugs needs a free seat
    /// and both tugs at the mothership. Returns whether the player moved.
    pub fn take_seat(&mut self, player: PlayerId, ship: EntityId, seat: Seat) -> bool {
        let Some(&p) = self.players.get(&player) else { return false };
        if !self.ships.contains_key(&ship) || (p.ship == ship && p.seat == seat) {
            return false;
        }

        if p.ship == ship {
            let tug = self.ships.get_mut(&ship).expect("checked above");
            let other = tug.seat(seat);
            *tug.seat_mut(seat) = Some(player);
            *tug.seat_mut(p.seat) = other;
            tug.clear_controls(Seat::Pilot);
            tug.clear_controls(Seat::Cutter);
            if let Some(other) = other.and_then(|o| self.players.get_mut(&o)) {
                other.seat = p.seat;
            }
        } else {
            let (here, there) = (&self.ships[&p.ship], &self.ships[&ship]);
            if there.seat(seat).is_some()
                || !self.mothership.has_alongside(here)
                || !self.mothership.has_alongside(there)
            {
                return false;
            }
            self.leave_seat(player, p.ship, p.seat);
            self.board(player, ship, seat);
        }
        let moved = self.players.get_mut(&player).expect("checked above");
        moved.ship = ship;
        moved.seat = seat;
        true
    }

    /// Ignores non-finite thrust and aim, clamps thrust to length 1 and
    /// normalises the aim. Each part of
    /// the input only counts from a player who works that seat's controls.
    pub fn set_input(&mut self, player: PlayerId, controls: Controls) {
        let thrust = DVec3::from(controls.thrust);
        let aim = DVec3::from(controls.aim);
        let Some(p) = self.players.get(&player) else { return };
        let Some(ship) = self.ships.get_mut(&p.ship) else { return };
        if ship.controls(player, Seat::Pilot) {
            if thrust.is_finite() {
                ship.thrust = thrust.clamp_length_max(1.0);
            }
            if aim.is_finite() {
                ship.aim = aim.normalize_or_zero();
            }
            ship.boost = controls.boost;
        }
    }

    /// The cutter seat's settings, from whoever works it. The auto-cutter
    /// overrides them while it has the beam.
    pub fn set_cutter(&mut self, player: PlayerId, controls: cutter::Controls) {
        let Some(p) = self.players.get(&player) else { return };
        let Some(ship) = self.ships.get_mut(&p.ship) else { return };
        if ship.controls(player, Seat::Cutter) && !ship.laser.auto {
            ship.laser.set_controls(controls);
        }
    }

    /// A cutter job request from whoever works the cutter seat. Anything that
    /// doesn't fit (a rock out of reach, a stale scan) is ignored.
    pub fn cutter_job(&mut self, player: PlayerId, job: CutterJob) {
        let Some(p) = self.players.get(&player) else { return };
        let ship_id = p.ship;
        let Some(ship) = self.ships.get_mut(&ship_id) else { return };
        if !ship.controls(player, Seat::Cutter) || ship.docked {
            return;
        }
        match job {
            CutterJob::Scan { rock } => {
                let Some(parent) = self.rocks.parent(rock) else { return };
                if let Some(site) = scan_face(ship, rock, parent) {
                    ship.scan = Some(site);
                    self.scans_changed.insert(ship_id);
                }
            }
            CutterJob::Kerf { rock, block } => {
                let Some(site) = ship.scan.as_ref().filter(|s| s.rock == rock) else { return };
                let Some(plan) = site.scan.blocks.get(block as usize).cloned() else { return };
                let Some(parent) = self.rocks.parent(rock) else { return };
                if parent.remaining + 1e-9 < plan.tonnes.min(MIN_SCAN_TONNES) {
                    return;
                }
                let (face, anchor) = (site.face, site.anchor);
                ship.stop_cutting();
                if ship.laser.start_kerf(rock, &face, plan).is_err() {
                    return;
                }
                ship.job_site = Some(JobSite { rock, anchor, block });
                // A hand on the beam starts from the auto-cutter's settings and nudges.
                let target = parent.position + parent.orientation() * anchor;
                if let Some(start) = ship.laser.auto_controls(&Conditions::clean(ship.head(), target)) {
                    ship.laser.set_controls(cutter::Controls { firing: false, ..start });
                }
            }
            CutterJob::Despin { block } => {
                if self.rocks.block(block).is_some_and(|b| b.towed_by.is_none()) {
                    ship.stop_cutting();
                    ship.laser.start_despin(block);
                }
            }
            CutterJob::Stop => ship.stop_cutting(),
            CutterJob::Auto { on } => ship.set_auto(on),
        }
    }

    /// Scans to send this tick: each tug whose scan changed.
    pub fn take_scans(&mut self) -> Vec<ServerMsg> {
        std::mem::take(&mut self.scans_changed)
            .into_iter()
            .filter_map(|id| self.ships.get(&id).map(|ship| (id, ship)))
            .map(|(id, ship)| ServerMsg::Scan(ShipScan { ship: id, scan: ship.scan.as_ref().map(scan_state) }))
            .collect()
    }

    /// Turns the flight computer on or off, if `player` flies their tug.
    pub fn set_assist(&mut self, player: PlayerId, on: bool) {
        let Some(p) = self.players.get(&player) else { return };
        let Some(ship) = self.ships.get_mut(&p.ship) else { return };
        if ship.controls(player, Seat::Pilot) {
            ship.assist = on;
        }
    }

    /// True once after the asteroid field has been regenerated.
    pub fn take_field_reset(&mut self) -> bool {
        std::mem::take(&mut self.field_reset)
    }

    pub fn step(&mut self, dt: f64) {
        self.tick = self.tick.wrapping_add(1);
        self.changed.clear();
        self.events.clear();

        if let Some(empty) = &mut self.empty_for {
            *empty += dt;
            if *empty >= EMPTY_RESET_TIME && self.mission.elapsed > 0.0 {
                self.start_level();
            }
        } else if self.mission.accepts_cargo() {
            self.mission.elapsed += dt;
        }

        self.fly_ships(dt);
        self.cut(dt);
        self.move_rocks(dt);
        self.unload(dt);
        self.refuel(dt);
        self.advance_mission(dt);
        self.carry_docked_ships();
    }

    pub fn snapshot(&self) -> ServerMsg {
        let ms = &self.mothership;
        let mut entities = vec![EntityState {
            id: ms.id,
            kind: EntityKind::Mothership,
            position: ms.position.into(),
            velocity: ms.velocity.into(),
            orientation: ms.orientation.into(),
            throttle: ms.throttle,
            spin: None,
        }];
        entities.extend(self.ships.iter().map(|(&id, ship)| EntityState {
            id,
            kind: EntityKind::Ship,
            position: ship.position.into(),
            velocity: ship.velocity.into(),
            orientation: ship.orientation.into(),
            throttle: ship.throttle,
            spin: None,
        }));
        entities.extend(self.rocks.blocks().map(|(id, block)| EntityState {
            id,
            kind: EntityKind::Block,
            position: block.position.into(),
            velocity: block.velocity.into(),
            orientation: block.orientation.into(),
            throttle: 0.0,
            spin: Some(block.angular_velocity().into()),
        }));
        let blocks = self
            .rocks
            .blocks()
            .map(|(id, b)| BlockState {
                id,
                resource: b.resource,
                mass: b.mass,
                grade: b.grade,
                half_extents: b.half_extents.into(),
                parent: b.parent,
            })
            .collect();

        let players =
            self.players.iter().map(|(&id, p)| PlayerState { id, slot: p.slot, ship: p.ship, seat: p.seat }).collect();
        let dock = self.mothership.dock_centre();
        let ships = self
            .ships
            .iter()
            .map(|(&id, ship)| {
                let mut state = ship.state(id, dock);
                state.catch = self.catch_state(id, ship);
                if let Some(parent) = ship.job_site.and_then(|site| self.rocks.parent(site.rock)) {
                    state.cutting.station_accel = parent.station_accel(ship.laser.readout().standoff);
                }
                state
            })
            .collect();

        debug_assert!(
            entities.iter().all(|e| {
                all_finite(e.position.0.into_iter().chain(e.velocity.0).chain(e.orientation.0).chain([e.throttle]))
            }) && self.ships.values().all(|s| all_finite([s.propellant, s.delta_v(), s.propellant_home(dock)])),
            "non-finite numbers would reach clients as null"
        );

        let m = &self.mission;
        ServerMsg::Snapshot {
            tick: self.tick,
            entities,
            players,
            ships,
            asteroids: self
                .changed
                .iter()
                .filter_map(|&id| self.rocks.parent(id).map(|rock| asteroid_state(id, rock)))
                .collect(),
            blocks,
            events: self.events.clone(),
            mission: MissionState {
                phase: m.phase,
                elapsed: m.elapsed,
                timer: m.timer,
                required: m.required,
                delivered: m.delivered,
                propellant_issued: m.propellant_issued,
            },
        }
    }

    /// Every asteroid, for a client that needs the whole field.
    pub fn field(&self) -> ServerMsg {
        ServerMsg::Field {
            tick: self.tick,
            asteroids: self
                .rocks
                .parents()
                .filter(|(_, rock)| rock.resource.is_some())
                .map(|(id, rock)| asteroid_state(id, rock))
                .collect(),
            landmarks: self.landmarks.iter().map(landmark_state).collect(),
            scans: self
                .ships
                .iter()
                .map(|(&id, ship)| ShipScan { ship: id, scan: ship.scan.as_ref().map(scan_state) })
                .collect(),
        }
    }

    fn allocate_id(&mut self) -> EntityId {
        let id = EntityId(self.next_entity_id);
        self.next_entity_id += 1;
        id
    }

    /// Puts `player` in an empty `seat`. A stowed tug that was empty launches,
    /// unless the crew is already being recalled or the level is over.
    fn board(&mut self, player: PlayerId, ship: EntityId, seat: Seat) {
        let launch = self.mission.phase == MissionPhase::Mining;
        let Some(tug) = self.ships.get_mut(&ship) else { return };
        let was_empty = !tug.is_crewed();
        *tug.seat_mut(seat) = Some(player);
        let solo = tug.solo();
        tug.set_auto(solo);
        if was_empty && tug.docked && launch {
            (tug.position, tug.orientation) = self.mothership.launch_point(tug.tug);
            tug.velocity = DVec3::ZERO;
            tug.docked = false;
        }
    }

    /// Frees `player`'s seat. A tug left empty alongside the mothership is
    /// stowed, hold and all. One left out in the belt stays there, its flight
    /// computer braking it to a stop, until someone boards it or the
    /// mothership reels it in for the burn: leaving is no free trip home.
    fn leave_seat(&mut self, player: PlayerId, ship: EntityId, seat: Seat) {
        let Some(tug) = self.ships.get(&ship) else { return };
        let alongside = self.mothership.has_alongside(tug);
        let tug = self.ships.get_mut(&ship).expect("checked above");
        if tug.seat(seat) == Some(player) {
            *tug.seat_mut(seat) = None;
            tug.clear_controls(seat);
            let solo = tug.solo();
            tug.set_auto(solo);
        }
        if !tug.is_crewed() && alongside {
            tug.docked = true;
        }
    }

    /// Fresh belt, mothership back on station, holds empty and quotas reset.
    fn start_level(&mut self) {
        let seed = self.seed;
        self.seed = self.seed.wrapping_add(1);

        let rocks = field::generate(seed);
        self.landmarks = field::landmarks(seed, &rocks);
        self.rocks = Rocks::new(rocks::swarm_around(&rocks));
        let mut spin = Rng::new(seed ^ SPIN_SALT);
        for rock in &rocks {
            let id = self.allocate_id();
            self.rocks.add_parent(id, rocks::parent_from(id, rock, &mut spin));
        }
        self.events.clear();
        self.changed.clear();

        let ms = &mut self.mothership;
        ms.position = DVec3::ZERO;
        ms.velocity = DVec3::ZERO;
        ms.orientation = DQuat::IDENTITY;
        ms.throttle = 0.0;

        let s = self.quota_scale;
        let required = Tonnes {
            ice: (BASE_QUOTA.ice * s).ceil(),
            iron: (BASE_QUOTA.iron * s).ceil(),
            platinum: (BASE_QUOTA.platinum * s).ceil(),
        };
        self.mission = Mission::new(required);

        for ship in self.ships.values_mut() {
            ship.cargo = Tonnes::default();
            ship.haul = Tonnes::default();
            ship.propellant = PROPELLANT_CAPACITY;
            ship.delivered = Tonnes::default();
            ship.stop_cutting();
            ship.scan = None;
            ship.beam_on = false;
            ship.blocked = None;
            ship.spot = None;
            ship.thrust = DVec3::ZERO;
            ship.boost = false;
            ship.throttle = 0.0;
            ship.velocity = DVec3::ZERO;
            ship.docked = !ship.is_crewed();
            if !ship.docked {
                (ship.position, ship.orientation) = self.mothership.launch_point(ship.tug);
            }
        }
        self.carry_docked_ships();
        if self.players.is_empty() {
            self.empty_for = Some(0.0);
        }
        self.scans_changed.extend(self.ships.keys().copied());
        self.field_reset = true;
    }

    fn fly_ships(&mut self, dt: f64) {
        let turn = 1.0 - (-TURN_RATE * dt).exp();

        for ship in self.ships.values_mut() {
            if ship.docked {
                continue;
            }
            let mass = ship.mass();
            let max_force = ship.max_force();
            let mut force = match ship.speed_limit() {
                // Thrust toward the commanded velocity, as hard as needed to get there this tick.
                Some(limit) => ((ship.thrust * limit - ship.velocity) * mass / dt).clamp_length_max(max_force),
                None => ship.thrust * max_force,
            };
            // While the beam is on its spot, harder jet firing would shake it
            // off: the tug holds station on fine-pointing thrust alone. A boost
            // pauses the beam instead.
            if ship.beam_on && !ship.boost {
                force = force.clamp_length_max(rocks::FINE_POINTING_ACCEL * mass);
            }
            let on_main_drive = ship.propellant > 0.0;
            if on_main_drive {
                let burn = force.length() / EXHAUST_SPEED * dt;
                if burn > ship.propellant {
                    // The last of the tanks buys only the thrust it can pay for.
                    force *= ship.propellant / burn;
                }
                ship.propellant = (ship.propellant - force.length() / EXHAUST_SPEED * dt).max(0.0);
            }
            ship.velocity += force / mass * dt;
            // The main drive pushes along the nose. Jets do the rest (braking,
            // reversing, strafing) and make no plume; neither does cold gas.
            let nose = ship.orientation * DVec3::NEG_Z;
            ship.throttle = if on_main_drive { force.dot(nose).max(0.0) / MAIN_THRUST } else { 0.0 };

            // Turn onto the pilot's line of sight while they thrust forward
            // along it, and at no other time: not to brake, reverse or strafe,
            // and not to cut, since the laser turret aims itself.
            let turned = if ship.thrust.dot(ship.aim) > MIN_THRUST_TO_TURN {
                look_rotation(ship.aim, ship.orientation).map(|to| ship.orientation.slerp(to, turn).normalize())
            } else {
                None
            };
            let near = ship.position.distance(self.mothership.position)
                < LAYOUT.reach + HULL_REACH + ship.velocity.length() * dt + SWEEP_STEP;
            if near {
                move_past_meridian(ship, turned, &self.mothership, dt);
            } else {
                ship.position += ship.velocity * dt;
                ship.orientation = turned.unwrap_or(ship.orientation);
            }

            for (_, rock) in self.rocks.parents() {
                push_out_of_rock(ship, rock);
            }
            for landmark in &self.landmarks {
                push_out_of_landmark(ship, landmark);
            }
        }
    }

    /// Runs each crewed tug's cutter for a tick. The cut is anchored to its
    /// face on the turning rock, and the beam only reaches it while the face
    /// is turned towards the tug, in range and in the arc, and the pilot isn't
    /// boosting. Otherwise the cutter still steps, with no power, so its gauges
    /// stay live and a despin can end. Events are routed afterwards, since a
    /// freed block needs an id.
    fn cut(&mut self, dt: f64) {
        let mut routed = Vec::new();
        for (&id, ship) in &mut self.ships {
            if ship.docked || !ship.is_crewed() {
                if *ship.laser.job() != Job::Idle {
                    ship.stop_cutting();
                }
                (ship.beam_on, ship.blocked, ship.spot) = (false, None, None);
                continue;
            }
            let head = ship.head();
            let nose = ship.orientation * DVec3::NEG_Z;
            let reach = |target: DVec3| -> Option<Blocked> {
                if (target - head).length() > cutter::BEAM_RANGE {
                    Some(Blocked::OutOfRange)
                } else if nose.angle_between(target - head) > LASER_ARC {
                    Some(Blocked::OutOfArc)
                } else {
                    None
                }
            };
            let (target, blocked, view) = match ship.laser.job() {
                Job::Kerf(_) => {
                    let Some(JobSite { rock: rock_id, anchor, .. }) = ship.job_site else {
                        ship.stop_cutting();
                        continue;
                    };
                    let Some(rock) = self.rocks.parent(rock_id) else {
                        ship.stop_cutting();
                        continue;
                    };
                    let target = rock.position + rock.orientation() * anchor;
                    // The face as drawn, which may lean off the line to the centre.
                    let normal = rock.normal_along(target - rock.position);
                    let blocked = if rock.remaining <= 0.0 {
                        Some(Blocked::RockSpent)
                    } else if (head - target).normalize_or_zero().dot(normal) < MIN_FACE_SINE {
                        Some(Blocked::FaceTurnedAway)
                    } else {
                        reach(target)
                    };
                    (target, blocked, None)
                }
                Job::Despin(despin) => match self.rocks.block(despin.block()) {
                    Some(block) => {
                        let target = block.position;
                        let at = Conditions::clean(head, target);
                        let material = Material::from(block.resource);
                        let impulse = ship.laser.pulse_impulse(material, &at);
                        let view = BlockView {
                            id: despin.block(),
                            material,
                            position: block.position,
                            spin: block.angular_velocity(),
                            radius: block.radius(),
                            tonnes: block.mass,
                            despin_aim: block.despin_aim(block.position - head, impulse),
                        };
                        let arc = (nose.angle_between(target - head) > LASER_ARC).then_some(Blocked::OutOfArc);
                        (target, arc, Some(view))
                    }
                    // Caught or lost: stepping with no block ends the job.
                    None => (head + nose, None, None),
                },
                _ => (head + nose * 50.0, None, None),
            };
            let blocked = if ship.boost && *ship.laser.job() != Job::Idle { Some(Blocked::Unsteady) } else { blocked };
            let mut at = Conditions::clean(head, target);
            if blocked.is_some() {
                at.power_cap = 0.0;
            }
            let events = ship.laser.step(dt, &at, view.as_ref());
            let r = ship.laser.readout();
            ship.beam_on =
                r.mode != Mode::Idle && !matches!(r.regime, cutter::Regime::Off | cutter::Regime::OutOfRange);
            ship.blocked = blocked;
            ship.spot = (r.mode != Mode::Idle).then_some(target);
            if *ship.laser.job() == Job::Idle {
                ship.job_site = None;
            }
            routed.extend(events.into_iter().map(|event| (id, event)));
        }

        for (ship_id, event) in routed {
            match event {
                cutter::Event::BlockFreed {
                    rock,
                    tonnes,
                    grade,
                    at,
                    direction,
                    push,
                    sloppiness,
                    instability,
                    shattered,
                    ..
                } => {
                    let block = self.allocate_id();
                    let freed = rocks::BlockFreed {
                        parent: rock,
                        mass: tonnes.min(rocks::MAX_BLOCK_MASS),
                        grade,
                        point: at,
                        direction,
                        push,
                        sloppiness,
                        instability,
                        shattered,
                    };
                    let ship = self.ships.get_mut(&ship_id).expect("routed from a ship");
                    ship.glazed.clear();
                    if !self.rocks.free_block(block, &freed) {
                        ship.blocked = Some(Blocked::RockSpent);
                        continue;
                    }
                    ship.laser.start_despin(block);
                    self.changed.insert(rock);
                    self.events.push(MiningEvent::BlockFreed { ship: ship_id, rock, block, at: at.into() });
                    // The face is used up: every tug's scan of this rock is stale.
                    for (&id, other) in &mut self.ships {
                        if other.scan.as_ref().is_some_and(|s| s.rock == rock) {
                            other.scan = None;
                            self.scans_changed.insert(id);
                        }
                    }
                }
                cutter::Event::Push { target, at, direction, impulse } => {
                    self.rocks.push(&rocks::Push { target, point: at, direction, impulse });
                }
                cutter::Event::SegmentCut { rock, .. } => {
                    let at = self.ships[&ship_id].spot.unwrap_or_default();
                    self.events.push(MiningEvent::SegmentCut { ship: ship_id, rock, at: at.into() });
                }
                cutter::Event::Glazed { rock, segment } => {
                    let ship = self.ships.get_mut(&ship_id).expect("routed from a ship");
                    ship.glazed.push(segment as u32);
                    let at = ship.spot.unwrap_or_default();
                    self.events.push(MiningEvent::Glazed { ship: ship_id, rock, at: at.into() });
                }
                cutter::Event::Despun { block } => self.events.push(MiningEvent::Despun { ship: ship_id, block }),
                cutter::Event::OutOfReach { block } => {
                    self.events.push(MiningEvent::OutOfReach { ship: ship_id, block });
                }
                // Heat, fouling, ejecta and current spikes wait for maintenance.
                _ => {}
            }
        }
    }

    /// Turns the rocks, flies the free blocks, bumps them off the tugs, the
    /// Meridian and the landmarks, and stows what the tugs catch.
    fn move_rocks(&mut self, dt: f64) {
        let mut views = Vec::new();
        for (&id, ship) in &mut self.ships {
            if ship.docked {
                continue;
            }
            let towed = self.rocks.towed_mass(id);
            let view = TugView {
                id,
                position: ship.position,
                velocity: ship.velocity,
                mass: ship.mass() + towed,
                orientation: ship.orientation,
                hull: &HULL_PARTS,
                catch_point: ship.position + ship.orientation * CATCH_POINT,
                hold_space: CARGO_CAPACITY - ship.cargo.total() - towed,
            };
            ship.velocity += self.rocks.collide_tug(&view);
            views.push(TugView { velocity: ship.velocity, ..view });
        }
        let ms = &self.mothership;
        self.rocks.push_blocks_out(|p| {
            (p.distance(ms.position) < LAYOUT.reach + 20.0).then(|| {
                let (clearance, out) = ms.hull_clearance(p);
                (clearance, out, ms.velocity)
            })
        });
        for landmark in &self.landmarks {
            self.rocks.push_blocks_out(|p| {
                (p.distance(landmark.position) < landmark.reach + 10.0).then(|| {
                    let offset = p - landmark.position;
                    let out = offset.try_normalize().unwrap_or(DVec3::Y);
                    (offset.length() - landmark_radius_towards(landmark, p), out, DVec3::ZERO)
                })
            });
        }

        for event in self.rocks.step(dt, &views) {
            match event {
                RockEvent::Caught(caught) => {
                    self.rocks.take(caught.block);
                    let Some(ship) = self.ships.get_mut(&caught.tug) else { continue };
                    ship.velocity += caught.tug_velocity_change;
                    ship.cargo[caught.resource] += caught.mass;
                    ship.haul[caught.resource] +=
                        Material::from(caught.resource).standard_tonnes(caught.mass, caught.grade);
                    let at = ship.position + ship.orientation * CATCH_POINT;
                    self.events.push(MiningEvent::Caught { ship: caught.tug, block: caught.block, at: at.into() });
                }
                RockEvent::Lost(lost) => self.events.push(MiningEvent::Lost { block: lost.block }),
                RockEvent::Recovered(_) => {}
            }
        }
    }

    /// The free block nearest `ship`'s catch point, and whether it would be caught.
    fn catch_state(&self, id: EntityId, ship: &Ship) -> Option<CatchState> {
        if ship.docked {
            return None;
        }
        let catch_point = ship.position + ship.orientation * CATCH_POINT;
        let towed = self.rocks.towed_mass(id);
        let view = TugView {
            id,
            position: ship.position,
            velocity: ship.velocity,
            mass: ship.mass() + towed,
            orientation: ship.orientation,
            hull: &HULL_PARTS,
            catch_point,
            hold_space: CARGO_CAPACITY - ship.cargo.total() - towed,
        };
        let (block_id, block) =
            self.rocks.blocks().filter(|(_, b)| b.towed_by.is_none()).min_by(|(_, a), (_, b)| {
                a.position.distance(catch_point).total_cmp(&b.position.distance(catch_point))
            })?;
        let distance = (block.position.distance(catch_point) - block.radius()).max(0.0);
        if distance > CATCH_WATCH_RANGE {
            return None;
        }
        let check = match block.catch_check(&view) {
            Catch::Ready | Catch::Towed => CatchCheck::Ready,
            Catch::NoRoom => CatchCheck::NoRoom,
            Catch::OutOfReach => CatchCheck::OutOfReach,
            Catch::TooFast => CatchCheck::TooFast,
            Catch::Tumbling => CatchCheck::Tumbling,
        };
        Some(CatchState {
            block: block_id,
            check,
            relative_speed: (block.velocity - ship.velocity).length(),
            tip_speed: block.tip_speed(),
            distance,
        })
    }

    /// Empties holds into the mothership: tugs in the delivery zone, and
    /// stowed ones (which ride inside the cargo bay).
    fn unload(&mut self, dt: f64) {
        if !self.mission.accepts_cargo() {
            return;
        }
        let dock = self.mothership.dock_centre();
        for ship in self.ships.values_mut() {
            if !ship.docked && ship.position.distance(dock) > LAYOUT.dock_range {
                continue;
            }
            let mut budget = DELIVERY_RATE * dt;
            for r in Resource::ALL {
                let moved = ship.cargo[r].min(budget);
                if moved <= 0.0 {
                    continue;
                }
                // The board counts standard tonnes, unloaded in step with the mass.
                let counted = ship.haul[r] * moved / ship.cargo[r];
                ship.cargo[r] -= moved;
                ship.haul[r] -= counted;
                if ship.cargo[r] <= 1e-9 {
                    (ship.cargo[r], ship.haul[r]) = (0.0, 0.0);
                }
                ship.delivered[r] += counted;
                self.mission.delivered[r] += counted;
                budget -= moved;
            }
        }
    }

    /// Tops up the tanks of tugs in the delivery zone or stowed in the bay,
    /// from the mothership's stores. The mission keeps count.
    fn refuel(&mut self, dt: f64) {
        let dock = self.mothership.dock_centre();
        for ship in self.ships.values_mut() {
            if !ship.docked && ship.position.distance(dock) > LAYOUT.dock_range {
                continue;
            }
            let pumped = (REFUEL_RATE * dt).min(PROPELLANT_CAPACITY - ship.propellant).max(0.0);
            ship.propellant += pumped;
            self.mission.propellant_issued += pumped;
        }
    }

    fn advance_mission(&mut self, dt: f64) {
        let m = &mut self.mission;
        if let Some(timer) = &mut m.timer {
            *timer = (*timer - dt).max(0.0);
        }
        let expired = m.timer == Some(0.0);

        match m.phase {
            MissionPhase::Mining => {
                if m.quotas_met() {
                    m.phase = MissionPhase::Recall;
                    m.timer = Some(RECALL_TIME);
                }
            }
            MissionPhase::Recall => {
                let dock = self.mothership.dock_centre();
                for ship in self.ships.values_mut() {
                    if ship.position.distance(dock) <= LAYOUT.dock_range {
                        ship.docked = true;
                    }
                }
                // Only crewed tugs are waited for; an empty one can't fly itself home.
                let aboard = self.ships.values().filter(|s| s.is_crewed()).all(|s| s.docked);
                if (aboard && !self.players.is_empty()) || expired {
                    // Anyone still out gets reeled in; nobody is left behind.
                    // Unloading stops once the burn starts, so whatever is
                    // still in a hold is delivered now rather than lost.
                    for ship in self.ships.values_mut() {
                        ship.docked = true;
                        for r in Resource::ALL {
                            ship.delivered[r] += ship.haul[r];
                            m.delivered[r] += ship.haul[r];
                        }
                        ship.cargo = Tonnes::default();
                        ship.haul = Tonnes::default();
                    }
                    m.phase = MissionPhase::Departing;
                    m.timer = Some(DEPART_TIME);
                }
            }
            MissionPhase::Departing | MissionPhase::Complete => {
                let burn_time = DEPART_TIME - m.timer.unwrap_or(0.0);
                let ms = &mut self.mothership;
                if m.phase == MissionPhase::Complete || burn_time > DEPART_SPOOL_TIME {
                    let ramp = ((burn_time - DEPART_SPOOL_TIME) / 4.0).clamp(0.0, 1.0);
                    let ramp = if m.phase == MissionPhase::Complete { 1.0 } else { ramp };
                    ms.throttle = 1.0 + ramp;
                    let forward = ms.orientation * DVec3::NEG_Z;
                    ms.velocity += forward * DEPART_ACCEL * ramp * dt;
                } else {
                    ms.throttle = burn_time / DEPART_SPOOL_TIME;
                }
                ms.position += ms.velocity * dt;

                if expired && m.phase == MissionPhase::Departing {
                    m.phase = MissionPhase::Complete;
                    m.timer = Some(COMPLETE_TIME);
                } else if expired {
                    self.start_level();
                }
            }
        }
    }

    /// Stowed tugs ride along in their berths in the ventral bay.
    fn carry_docked_ships(&mut self) {
        let ms = &self.mothership;
        for ship in self.ships.values_mut() {
            if !ship.docked {
                continue;
            }
            (ship.position, ship.orientation) = ms.berth(ship.tug);
            ship.velocity = ms.velocity;
            ship.thrust = DVec3::ZERO;
            ship.boost = false;
            ship.throttle = 0.0;
        }
    }
}

/// Reads the face of `rock` nearest `ship`'s cutting head, if the beam can
/// reach it: three blocks to choose from, none heavier than the rock has left.
fn scan_face(ship: &Ship, rock_id: EntityId, rock: &ParentRock) -> Option<ScanSite> {
    let resource = rock.resource?;
    let head = ship.head();
    let outward = (head - rock.position).try_normalize()?;
    let nose = ship.orientation * DVec3::NEG_Z;
    // The face nearest the head, on the rock as drawn.
    let spot = rock.position + outward * rock.surface_along(outward);
    if spot.distance(head) > cutter::BEAM_RANGE || nose.angle_between(spot - head) > LASER_ARC {
        return None;
    }
    let material = Material::from(resource);
    // Each block taken bares a fresh face.
    let seed = Rng::new(FACE_SALT ^ (u64::from(rock_id.0) << 20) ^ u64::from(rock.blocks_taken)).next_u64();
    let face = Face::typical(material, seed);
    let mut scan = ship.laser.scan(&face);
    let left = rock.remaining;
    scan.blocks.retain(|_| left >= MIN_SCAN_TONNES);
    for plan in &mut scan.blocks {
        if plan.tonnes > left {
            let segments = plan.segments.clone();
            *plan = ship.laser.plan(material, left.floor().max(MIN_SCAN_TONNES), face.grade, segments);
        }
    }
    Some(ScanSite { rock: rock_id, face, scan, anchor: rock.orientation().inverse() * (spot - rock.position) })
}

/// Rotation whose -Z points along `forward`, keeping roll close to `current`
/// with a gentle pull toward world up. `None` if `forward` is zero.
fn look_rotation(forward: DVec3, current: DQuat) -> Option<DQuat> {
    let f = forward.try_normalize()?;
    let current_up = current * DVec3::Y;
    let right = [current_up + DVec3::Y * 0.5, current_up, current * DVec3::X]
        .into_iter()
        .find_map(|up| f.cross(up).try_normalize())?;
    let up = right.cross(f);
    Some(DQuat::from_mat3(&DMat3::from_cols(right, up, -f)))
}

impl Ship {
    /// The middle of the hull box, in the world.
    fn hull_centre(&self) -> DVec3 {
        self.position + self.orientation * HULL_BOX_CENTRE
    }

    /// How far the hull box clears a sphere (negative when they overlap), and
    /// the world direction that moves the tug straight away from it.
    fn hull_clearance(&self, centre: DVec3, radius: f64) -> (f64, DVec3) {
        // The sphere's centre in the box's frame.
        let c = self.orientation.inverse() * (centre - self.position) - HULL_BOX_CENTRE;
        let gap = c - c.clamp(-HULL_BOX_HALF, HULL_BOX_HALF);
        let distance = gap.length();
        if distance > 1e-9 {
            return (distance - radius, self.orientation * (-gap / distance));
        }
        // The centre is inside the box: out through the nearest face.
        let room = HULL_BOX_HALF - c.abs();
        let axis = if room.x <= room.y && room.x <= room.z {
            DVec3::X
        } else if room.y <= room.z {
            DVec3::Y
        } else {
            DVec3::Z
        };
        let side = if c.dot(axis) >= 0.0 { 1.0 } else { -1.0 };
        (-(room.dot(axis) + radius), self.orientation * (-axis * side))
    }
}

/// Pushes `ship`'s hull out of a sphere and removes most of its speed into it.
fn push_out(ship: &mut Ship, centre: DVec3, radius: f64) {
    if ship.position.distance(centre) >= radius + HULL_REACH {
        return;
    }
    let (clearance, normal) = ship.hull_clearance(centre, radius);
    if clearance >= 0.0 {
        return;
    }
    ship.position -= normal * clearance;
    let into = ship.velocity.dot(normal);
    if into < 0.0 {
        ship.velocity -= normal * into * (1.0 + BOUNCE);
    }
}

/// Moves `ship` for a tick near the Meridian, turning it to `turned` on the
/// way. The move and the turn go together in steps that carry no part of the
/// hull further than SWEEP_STEP, so neither can swing the tug through a thin
/// part. A step that would leave the tug deeper in the hull than it was is
/// undone, and ends the tick's movement.
fn move_past_meridian(ship: &mut Ship, turned: Option<DQuat>, ms: &Mothership, dt: f64) {
    let from = ship.orientation;
    let to = turned.unwrap_or(from);
    let travel = ship.velocity.length() * dt + from.angle_between(to) * HULL_REACH;
    let steps = (travel / SWEEP_STEP).ceil().max(1.0);
    let mut depth = depth_in_meridian(ship, ms).map_or(0.0, |(depth, _)| depth);
    for step in 1..=steps as usize {
        let before = (ship.position, ship.orientation);
        ship.position += ship.velocity * (dt / steps);
        ship.orientation = from.slerp(to, step as f64 / steps).normalize();
        let left = push_out_of_meridian(ship, ms);
        if left > depth + CONTACT_SLOP {
            (ship.position, ship.orientation) = before;
            ship.velocity = ms.velocity;
            break;
        }
        depth = left;
    }
}

/// Pushes `ship`'s hull out of the Meridian's, and removes most of its speed
/// into it (relative to the Meridian, which moves when it burns). Returns how
/// deep the hull still is, m: 0 unless the tug is wedged between two parts.
fn push_out_of_meridian(ship: &mut Ship, ms: &Mothership) -> f64 {
    for _ in 0..MAX_PUSHES {
        let Some((depth, at)) = depth_in_meridian(ship, ms) else { return 0.0 };
        let out = ms.hull_clearance(at).1;
        ship.position += out * depth;
        let into = (ship.velocity - ms.velocity).dot(out);
        if into < 0.0 {
            ship.velocity -= out * into * (1.0 + BOUNCE);
        }
    }
    depth_in_meridian(ship, ms).map_or(0.0, |(depth, _)| depth)
}

/// How deep `ship`'s hull is in the Meridian's at the deepest of its probes,
/// and where that probe is. `None`: clear.
fn depth_in_meridian(ship: &Ship, ms: &Mothership) -> Option<(f64, DVec3)> {
    let mut deepest: Option<(f64, DVec3)> = None;
    for probe in HULL_PROBES.iter() {
        let point = ship.position + ship.orientation * *probe;
        let depth = -ms.clearance(point);
        if depth > deepest.map_or(0.0, |(d, _)| d) {
            deepest = Some((depth, point));
        }
    }
    deepest
}

/// Points over a tug's hull box, ship-local, no more than PROBE_SPACING apart:
/// where the Meridian's distance field is tested.
static HULL_PROBES: LazyLock<Vec<DVec3>> = LazyLock::new(|| {
    let cells = (HULL_BOX_HALF * 2.0 / PROBE_SPACING).ceil();
    let (nx, ny, nz) = (cells.x as u32, cells.y as u32, cells.z as u32);
    let mut probes = Vec::new();
    for i in 0..=nx {
        for j in 0..=ny {
            for k in 0..=nz {
                let surface = i == 0 || i == nx || j == 0 || j == ny || k == 0 || k == nz;
                if surface {
                    let t = DVec3::new(
                        f64::from(i) / f64::from(nx),
                        f64::from(j) / f64::from(ny),
                        f64::from(k) / f64::from(nz),
                    );
                    probes.push(HULL_BOX_CENTRE - HULL_BOX_HALF + t * HULL_BOX_HALF * 2.0);
                }
            }
        }
    }
    probes
});

/// Pushes `ship`'s hull out of `rock` as it's drawn, and removes most of its
/// speed into it.
fn push_out_of_rock(ship: &mut Ship, rock: &ParentRock) {
    if ship.position.distance(rock.position) >= rock.outer_radius() + HULL_REACH {
        return;
    }
    let Some((depth, out)) = rock_overlap(ship, rock) else { return };
    // Out of the face, which may lean away from the line to the centre: the
    // hull slides along a slanted face rather than being shoved off it.
    let face = rock.normal_along(out);
    ship.position += face * (depth * out.dot(face).max(0.2));
    let into = ship.velocity.dot(face);
    if into < 0.0 {
        ship.velocity -= face * into * (1.0 + BOUNCE);
    }
}

/// How far `rock`'s surface reaches into `ship`'s hull box at the deepest of
/// a few probes, and the way out (from the rock's centre). The probes are
/// the box's point nearest the centre, its corners, edge midpoints and face
/// centres, so a shard's tip is caught wherever it pokes in. `None`: clear.
fn rock_overlap(ship: &Ship, rock: &ParentRock) -> Option<(f64, DVec3)> {
    let centre = ship.orientation.inverse() * (rock.position - ship.position) - HULL_BOX_CENTRE;
    let nearest = centre.clamp(-HULL_BOX_HALF, HULL_BOX_HALF);
    // Every combination of -1, 0 and 1 per axis but the centre: corners, edge
    // midpoints and face centres.
    let probes = (0..27)
        .filter(|&i| i != 13)
        .map(|i| DVec3::new((i % 3) as f64 - 1.0, (i / 3 % 3) as f64 - 1.0, (i / 9) as f64 - 1.0) * HULL_BOX_HALF)
        .chain([nearest]);
    let mut deepest: Option<(f64, DVec3)> = None;
    for probe in probes {
        let offset = ship.position + ship.orientation * (HULL_BOX_CENTRE + probe) - rock.position;
        let depth = rock.surface_along(offset) - offset.length();
        if depth > deepest.map_or(0.0, |(d, _)| d) {
            deepest = Some((depth, offset.try_normalize().unwrap_or(DVec3::Y)));
        }
    }
    deepest
}

/// Pushes `ship` out of a landmark, taken as a sphere as tall as its surface
/// towards the hull, and removes most of its speed into it.
fn push_out_of_landmark(ship: &mut Ship, landmark: &field::Landmark) {
    if ship.position.distance(landmark.position) >= landmark.reach + HULL_REACH {
        return;
    }
    push_out(ship, landmark.position, landmark_radius_towards(landmark, ship.hull_centre()));
}

/// The landmark's surface height in the direction of `point`.
fn landmark_radius_towards(landmark: &field::Landmark, point: DVec3) -> f64 {
    let local = landmark.orientation.inverse() * (point - landmark.position);
    landmark.radius * landmark.surface(local.try_normalize().unwrap_or(DVec3::Y))
}

fn landmark_state(landmark: &field::Landmark) -> LandmarkState {
    let shape = &landmark.shape;
    LandmarkState {
        position: landmark.position.into(),
        radius: landmark.radius,
        orientation: landmark.orientation.into(),
        shape: LandmarkShape {
            squash: shape.squash,
            stretch: shape.stretch,
            profile: shape.profile,
            lobes: shape
                .lobes
                .iter()
                .map(|l| LandmarkLobe { centre: l.centre.into(), radii: l.radii.into() })
                .collect(),
            cuts: shape.cuts.iter().map(|c| LandmarkCut { normal: c.normal.into(), offset: c.offset }).collect(),
            craters: shape
                .craters
                .iter()
                .map(|c| LandmarkCrater { centre: c.centre.into(), size: c.size, depth: c.depth })
                .collect(),
        },
        seed: landmark.seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;
    const P1: PlayerId = PlayerId(1);
    const P2: PlayerId = PlayerId(2);
    const P3: PlayerId = PlayerId(3);
    const P4: PlayerId = PlayerId(4);

    fn world() -> World {
        World::new(WorldConfig { seed: 1, quota_scale: 1.0 })
    }

    fn tug_of(world: &World, player: PlayerId) -> EntityId {
        world.players[&player].ship
    }

    fn ship(world: &World, player: PlayerId) -> &Ship {
        &world.ships[&tug_of(world, player)]
    }

    fn ship_mut(world: &mut World, player: PlayerId) -> &mut Ship {
        let id = tug_of(world, player);
        world.ships.get_mut(&id).unwrap()
    }

    /// The tug `player` isn't aboard.
    fn other_tug(world: &World, player: PlayerId) -> EntityId {
        let mine = tug_of(world, player);
        *world.ships.keys().find(|&&id| id != mine).unwrap()
    }

    /// P1 alone in one tug, P2 alone in the other: two independent ships.
    fn two_solo_tugs(world: &mut World) {
        world.add_player(P1);
        world.add_player(P2);
        let other = other_tug(world, P1);
        assert!(world.take_seat(P2, other, Seat::Pilot), "both tugs start at the mothership");
        assert_ne!(tug_of(world, P1), tug_of(world, P2));
    }

    /// Controls with the flight computer on.
    /// Input from a pilot looking where they thrust.
    fn input(thrust: Vec3, boost: bool) -> Controls {
        let aim = Vec3(DVec3::from(thrust).normalize_or_zero().to_array());
        Controls { thrust, aim, boost }
    }

    /// Thrust `thrust` while looking along `aim`.
    fn aimed(thrust: DVec3, aim: DVec3) -> Controls {
        Controls { thrust: Vec3(thrust.to_array()), aim: Vec3(aim.to_array()), boost: false }
    }

    fn steps(world: &mut World, seconds: f64) {
        for _ in 0..(seconds / DT).round() as usize {
            world.step(DT);
        }
    }

    /// The rock of `resource` nearest the mothership.
    fn nearest_rock(world: &World, resource: Resource) -> EntityId {
        world
            .rocks
            .parents()
            .filter(|(_, r)| r.resource == Some(resource))
            .min_by(|(_, a), (_, b)| a.position.length().total_cmp(&b.position.length()))
            .unwrap()
            .0
    }

    /// Holds `rock` still, so its face stays put through a test.
    fn hold_still(world: &mut World, rock: EntityId) {
        world.rocks.parent_mut(rock).unwrap().spin_rate = 1e-9;
    }

    /// Puts `player`'s tug at rest with its cutting head `standoff` m off
    /// `rock`'s surface on the mothership's side, nose on the rock.
    fn face_rock(world: &mut World, player: PlayerId, rock: EntityId, standoff: f64) {
        let r = world.rocks.parent(rock).unwrap();
        let head = r.position - DVec3::X * (r.surface_along(DVec3::NEG_X) + standoff);
        let ship = ship_mut(world, player);
        ship.orientation = look_rotation(DVec3::X, DQuat::IDENTITY).unwrap();
        ship.position = head - ship.orientation * CUTTING_HEAD;
        ship.velocity = DVec3::ZERO;
    }

    /// Fills `player`'s hold with `load` of typical grade: mass and haul alike.
    fn load(world: &mut World, player: PlayerId, load: Tonnes) {
        let ship = ship_mut(world, player);
        ship.cargo = load;
        ship.haul = load;
    }

    /// Steps until `done`, for at most `seconds`. Returns whether it happened.
    fn step_until(world: &mut World, seconds: f64, done: impl Fn(&World) -> bool) -> bool {
        for _ in 0..(seconds / DT).round() as usize {
            world.step(DT);
            if done(world) {
                return true;
            }
        }
        false
    }

    /// `player` scans `rock` and cuts its first block with whatever has the beam.
    fn start_cut(world: &mut World, player: PlayerId, rock: EntityId) {
        world.cutter_job(player, CutterJob::Scan { rock });
        assert!(ship(world, player).scan.is_some(), "the scan should reach the rock");
        world.cutter_job(player, CutterJob::Kerf { rock, block: 0 });
        assert!(matches!(ship(world, player).laser.job(), Job::Kerf(_)));
    }

    /// Cuts a block off `rock` with `player`'s auto-cutter and returns it.
    fn cut_block(world: &mut World, player: PlayerId, rock: EntityId) -> EntityId {
        start_cut(world, player, rock);
        assert!(step_until(world, 180.0, |w| w.rocks.blocks().count() > 0), "no block came free");
        world.rocks.blocks().next().unwrap().0
    }

    fn park_at_dock(world: &mut World, player: PlayerId) {
        let dock = world.mothership.dock_centre();
        let ship = ship_mut(world, player);
        ship.position = dock;
        ship.velocity = DVec3::ZERO;
    }

    #[test]
    fn thrust_moves_ship_and_turns_its_nose_onto_the_thrust() {
        let mut world = world();
        world.add_player(P1);
        let start = ship(&world, P1).position;

        world.set_input(P1, input(Vec3([0.0, 0.0, 1.0]), false));
        steps(&mut world, 1.0);

        let s = ship(&world, P1);
        assert!(s.position.z > start.z + 1.0, "ship should have moved +Z");
        let forward = s.orientation * DVec3::NEG_Z;
        assert!(forward.dot(DVec3::Z) > 0.95, "ship should face +Z, faces {forward}");
    }

    #[test]
    fn the_nose_follows_the_aim_not_the_thrust() {
        let mut world = world();
        world.add_player(P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);

        // Forward and to the side at once, looking straight ahead along +Z.
        world.set_input(P1, aimed((DVec3::Z + DVec3::X).normalize(), DVec3::Z));
        steps(&mut world, 1.5);
        let nose = ship(&world, P1).orientation * DVec3::NEG_Z;
        assert!(nose.dot(DVec3::Z) > 0.99, "the nose should follow the aim, faces {nose}");
    }

    #[test]
    fn tugs_cant_fly_into_a_landmark() {
        let mut world = world();
        world.add_player(P1);
        let landmark = world.landmarks.first().expect("every level has landmarks").clone();
        // Just inside its surface over a pole, falling in.
        let pole = landmark.orientation * DVec3::Y;
        let tug = ship_mut(&mut world, P1);
        tug.position = landmark.position + pole * landmark.radius * landmark.surface(DVec3::Y) * 0.95;
        tug.velocity = -pole * 20.0;
        world.set_input(P1, input(Vec3([0.0; 3]), false));
        world.step(DT);

        let s = ship(&world, P1);
        let surface = landmark_radius_towards(&landmark, s.hull_centre());
        let (clearance, _) = s.hull_clearance(landmark.position, surface);
        assert!(clearance >= -1e-6, "the hull is {} m inside", -clearance);
        assert!(s.velocity.dot(pole) >= 0.0, "it should be heading back out");
    }

    #[test]
    fn cutting_never_turns_the_tug() {
        let mut world = world();
        world.add_player(P1); // alone, so the auto-cutter has the beam
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        let ahead = ship(&world, P1).orientation * DVec3::NEG_Z;
        start_cut(&mut world, P1, rock);
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        assert!(s.beam_on, "the beam should be on its spot ({:?})", s.blocked);
        assert!((s.orientation * DVec3::NEG_Z).dot(ahead) > 0.999_999, "cutting turned the tug");
    }

    #[test]
    fn the_beam_cant_reach_behind_the_tug() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Iron);
        hold_still(&mut world, rock);
        let r = world.rocks.parent(rock).unwrap();
        let (centre, radius) = (r.position, r.surface_along(DVec3::NEG_X));
        // The rock dead astern, its surface 40 m behind the drives.
        let tug = ship_mut(&mut world, P1);
        tug.orientation = look_rotation(DVec3::NEG_X, DQuat::IDENTITY).unwrap();
        tug.position = centre - DVec3::X * (radius + 52.0);
        tug.velocity = DVec3::ZERO;
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_none(), "the beam would cross the hull");

        // The pilot looks at the rock and nudges forward: the nose comes round.
        world.set_input(P1, aimed(DVec3::X * 0.1, DVec3::X));
        steps(&mut world, 1.5);
        world.set_input(P1, input(Vec3([0.0; 3]), false));
        steps(&mut world, 1.0);
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_some(), "facing the rock, the beam reaches it");
    }

    #[test]
    fn reversing_strafing_and_braking_never_turn_the_tug() {
        let mut world = world();
        world.add_player(P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        let nose = |world: &World| ship(world, P1).orientation * DVec3::NEG_Z;
        let ahead = nose(&world);
        let side = ahead.any_orthonormal_vector();

        let facing_ahead = |world: &World, what: &str| {
            assert!(nose(world).dot(ahead) > 0.999_999, "{what} turned the tug to face {}", nose(world));
        };

        // Fly ahead, then let go: the computer brakes on the forward jets.
        world.set_input(P1, aimed(ahead, ahead));
        steps(&mut world, 1.0);
        assert!(ship(&world, P1).throttle > 0.0, "flying ahead is on the main drive");
        world.set_input(P1, aimed(DVec3::ZERO, ahead));
        steps(&mut world, 0.5);
        facing_ahead(&world, "braking");
        assert_eq!(ship(&world, P1).throttle, 0.0, "braking is on the jets: no plume");
        steps(&mut world, 1.5);
        assert!(ship(&world, P1).velocity.length() < 1e-6, "the computer should have braked to a stop");

        // Back up, then strafe, still looking ahead.
        world.set_input(P1, aimed(-ahead, ahead));
        steps(&mut world, 1.0);
        facing_ahead(&world, "reversing");
        assert_eq!(ship(&world, P1).throttle, 0.0, "reversing is on the jets: no plume");
        world.set_input(P1, aimed(side, ahead));
        steps(&mut world, 1.0);
        facing_ahead(&world, "strafing");
    }

    #[test]
    fn boost_goes_faster_and_cargo_slows_you_down() {
        let speed_after = |boost: bool, cargo: f64| {
            let mut world = world();
            world.add_player(P1);
            ship_mut(&mut world, P1).cargo.iron = cargo;
            world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), boost));
            steps(&mut world, 1.0);
            ship(&world, P1).velocity.length()
        };
        assert!(speed_after(true, 0.0) > speed_after(false, 0.0) * 2.0);
        assert!(speed_after(false, CARGO_CAPACITY) < speed_after(false, 0.0) * 0.7);
    }

    #[test]
    fn input_is_clamped_and_validated() {
        let mut world = world();
        world.add_player(P1);

        world.set_input(P1, input(Vec3([10.0, 0.0, 0.0]), false));
        assert!((ship(&world, P1).thrust.length() - 1.0).abs() < 1e-9);

        world.set_input(P1, input(Vec3([f64::NAN, 0.0, 0.0]), false));
        assert!(ship(&world, P1).thrust.is_finite(), "NaN input must be ignored");
    }

    #[test]
    fn players_fill_one_tug_before_the_next_and_the_crew_is_capped() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P1);
        assert_eq!(world.player_count(), 1, "rejoining replaces the old seat");
        assert_eq!(world.ships.len(), TUG_COUNT as usize, "tugs exist whoever is aboard");

        for p in [P2, P3, P4] {
            assert!(world.add_player(p).is_some());
        }
        let first = tug_of(&world, P1);
        assert_eq!((tug_of(&world, P2), world.players[&P2].seat), (first, Seat::Cutter));
        assert_eq!(world.players[&P1].seat, Seat::Pilot);
        let second = tug_of(&world, P3);
        assert_ne!(second, first);
        assert_eq!(
            (world.players[&P3].seat, tug_of(&world, P4), world.players[&P4].seat),
            (Seat::Pilot, second, Seat::Cutter)
        );
        assert!(world.add_player(PlayerId(99)).is_none(), "fifth player should be turned away");

        // A freed seat and crew number are reused.
        world.remove_player(P2);
        assert_eq!(world.ships[&first].cutter, None);
        assert!(world.add_player(PlayerId(99)).is_some());
        assert_eq!(world.players[&PlayerId(99)].slot, 1);
        assert_eq!(world.ships[&first].cutter, Some(PlayerId(99)));
    }

    #[test]
    fn the_pilot_flies_and_the_cutter_cuts() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);

        world.set_input(P2, input(Vec3([1.0, 0.0, 0.0]), true));
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false));
        let s = ship(&world, P1);
        assert_eq!(s.thrust, DVec3::Y, "only the pilot's thrust counts");
        assert!(!s.boost);
        assert!(!s.laser.auto, "a crewed cutter seat cuts by hand");

        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_none(), "only the cutter seat scans");
        world.cutter_job(P2, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_some());

        // Alone in the tug, the remaining player works both seats, and the
        // auto-cutter takes the beam.
        world.remove_player(P1);
        assert_eq!(ship(&world, P2).thrust, DVec3::ZERO, "the departing pilot's thrust is dropped");
        assert!(ship(&world, P2).laser.auto);
        world.cutter_job(P2, CutterJob::Auto { on: false });
        assert!(!ship(&world, P2).laser.auto, "and the cutter can take it back");
    }

    #[test]
    fn seats_swap_in_a_tug_but_tugs_only_change_at_the_mothership() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let first = tug_of(&world, P1);
        let second = other_tug(&world, P1);
        assert!(world.ships[&second].docked, "an empty tug waits in the bay");

        assert!(world.take_seat(P2, first, Seat::Pilot));
        assert_eq!((world.ships[&first].pilot, world.ships[&first].cutter), (Some(P2), Some(P1)));
        assert_eq!(world.players[&P1].seat, Seat::Cutter);

        assert!(world.take_seat(P2, second, Seat::Pilot), "at the mothership, the free tug can be boarded");
        assert_eq!(tug_of(&world, P2), second);
        assert!(!world.ships[&second].docked, "boarding an empty tug launches it");
        assert_eq!(world.ships[&first].pilot, None);

        // Out in the belt, nobody changes tugs.
        ship_mut(&mut world, P2).position = DVec3::new(-1500.0, 0.0, 0.0);
        assert!(!world.take_seat(P1, second, Seat::Cutter));
        assert_eq!(tug_of(&world, P1), first);

        // Back alongside, a taken seat is still refused, and a free one isn't.
        park_at_dock(&mut world, P1);
        park_at_dock(&mut world, P2);
        assert!(!world.take_seat(P1, second, Seat::Pilot), "an occupied seat in another tug is refused");
        assert!(world.take_seat(P1, second, Seat::Cutter));
    }

    #[test]
    fn only_the_pilot_sets_the_flight_computer_and_a_new_pilot_gets_it_on() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let tug = tug_of(&world, P1);

        world.set_assist(P2, false);
        assert!(world.ships[&tug].assist, "the cutter can't switch it off");
        world.set_assist(P1, false);
        assert!(!world.ships[&tug].assist);
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false));
        assert!(!world.ships[&tug].assist, "flying doesn't switch it back on");

        assert!(world.take_seat(P2, tug, Seat::Pilot));
        assert!(world.ships[&tug].assist, "a new pilot starts with it on");
    }

    #[test]
    fn an_empty_tug_alongside_is_stowed_and_its_hold_unloads() {
        let mut world = world();
        world.add_player(P1);
        let tug = tug_of(&world, P1);
        park_at_dock(&mut world, P1);
        load(&mut world, P1, Tonnes { ice: 12.0, iron: 0.0, platinum: 0.0 });

        world.remove_player(P1);
        assert!(world.ships[&tug].docked);
        steps(&mut world, 1.0);
        assert_eq!(world.ships[&tug].cargo.total(), 0.0);
        assert_eq!(world.mission.delivered.ice, 12.0);
        let (berth, _) = world.mothership.berth(world.ships[&tug].tug);
        assert!(world.ships[&tug].position.distance(berth) < 1e-9, "stowed in its berth");
    }

    #[test]
    fn a_tug_left_in_the_belt_stays_there_hold_and_all() {
        let mut world = world();
        world.add_player(P1);
        let tug = tug_of(&world, P1);
        let out = DVec3::new(-1500.0, 0.0, 0.0);
        ship_mut(&mut world, P1).position = out;
        ship_mut(&mut world, P1).velocity = DVec3::new(20.0, 0.0, 0.0);
        ship_mut(&mut world, P1).cargo = Tonnes { ice: 12.0, iron: 0.0, platinum: 0.0 };
        ship_mut(&mut world, P1).propellant = 5.0;

        world.remove_player(P1);
        steps(&mut world, 3.0);
        let s = &world.ships[&tug];
        assert!(!s.docked, "no free trip home");
        assert!(s.position.distance(out) < 100.0, "it stays where it was left");
        assert!(s.velocity.length() < 1e-6, "its flight computer brings it to a stop");
        assert_eq!(s.cargo.ice, 12.0);
        assert!(s.propellant < 5.0, "and nothing refuels it");

        assert_eq!(world.add_player(P1), Some(tug), "rejoining finds it out there");
        assert!(world.ships[&tug].position.distance(out) < 100.0);
    }

    #[test]
    fn a_joining_player_takes_a_seat_beside_someone_before_an_empty_tug() {
        let mut world = world();
        two_solo_tugs(&mut world);
        world.remove_player(P1);
        world.add_player(P3);
        assert_eq!(tug_of(&world, P3), tug_of(&world, P2));
        assert_eq!(world.players[&P3].seat, Seat::Cutter);
    }

    #[test]
    fn the_recall_waits_only_for_crewed_tugs() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        two_solo_tugs(&mut world);
        let abandoned = tug_of(&world, P2);
        ship_mut(&mut world, P2).position = DVec3::new(2000.0, 0.0, 0.0);
        load(&mut world, P2, Tonnes { ice: 0.0, iron: 7.0, platinum: 0.0 });
        world.remove_player(P2);

        let required = world.mission.required;
        load(&mut world, P1, required);
        park_at_dock(&mut world, P1);
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::Departing, "the empty tug doesn't hold up the burn");
        let s = &world.ships[&abandoned];
        assert!(s.docked, "it is reeled in for the burn");
        assert_eq!(s.cargo, Tonnes::default());
        assert!((s.delivered.iron - 7.0).abs() < 1e-9, "and its hold delivered");
    }

    #[test]
    fn a_scan_offers_only_what_the_rock_has_left() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Platinum);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 40.0);
        world.rocks.parent_mut(rock).unwrap().remaining = 12.0;
        world.cutter_job(P1, CutterJob::Scan { rock });
        let scan = &ship(&world, P1).scan.as_ref().unwrap().scan;
        assert!(!scan.blocks.is_empty());
        assert!(scan.blocks.iter().all(|b| (MIN_SCAN_TONNES..=12.0).contains(&b.tonnes)), "{:?}", scan.blocks);

        world.rocks.parent_mut(rock).unwrap().remaining = 0.5;
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.as_ref().unwrap().scan.blocks.is_empty(), "nothing left to offer");
        world.cutter_job(P1, CutterJob::Kerf { rock, block: 0 });
        assert_eq!(*ship(&world, P1).laser.job(), Job::Idle);
    }

    #[test]
    fn rocks_are_kept_off_the_whole_hull_not_just_its_middle() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        // As a sphere, so the hull's reach is all that's measured.
        world.rocks.parent_mut(rock).unwrap().shape = None;
        let (centre, radius) = (world.rocks.parent(rock).unwrap().position, world.rocks.parent(rock).unwrap().radius);
        // The crew module reaches 7.1 m to port: drift sideways into the rock.
        let s = ship_mut(&mut world, P1);
        let port = s.orientation * DVec3::NEG_X;
        s.position = centre - port * (radius + 6.5);
        s.velocity = port * 2.0;
        world.set_input(P1, input(Vec3([0.0; 3]), false));
        world.step(DT);

        let s = ship(&world, P1);
        let gap = (centre - s.position).dot(port) - radius;
        assert!(gap >= 7.09 - 1e-6, "the rock is {:.2} m into the crew module", 7.09 - gap);
        assert!(s.velocity.dot(port) <= 0.0, "it should be heading away");
    }

    #[test]
    fn tugs_meet_rocks_as_drawn_not_as_spheres() {
        let mut world = world();
        world.add_player(P1);
        // Its sides in a spread of directions.
        let dirs: Vec<DVec3> = (0..200)
            .map(|k| {
                let z = 2.0 * (f64::from(k) + 0.5) / 200.0 - 1.0;
                let phi = f64::from(k) * 2.399_963;
                let s = (1.0 - z * z).sqrt();
                DVec3::new(s * phi.cos(), s * phi.sin(), z)
            })
            .collect();
        let thinnest = |r: &ParentRock| dirs.iter().map(|&d| r.surface_along(d)).fold(f64::INFINITY, f64::min);
        // A long rock, so one side is drawn well inside its sphere.
        let (rock, r) = world
            .rocks
            .parents()
            .find(|(_, r)| thinnest(r) < 0.55 * r.radius)
            .map(|(id, r)| (id, r.clone()))
            .expect("a shard in the field");
        hold_still(&mut world, rock);
        let by_surface = |a: &&DVec3, b: &&DVec3| r.surface_along(**a).total_cmp(&r.surface_along(**b));
        let thin = *dirs.iter().min_by(by_surface).unwrap();
        let far = *dirs.iter().max_by(by_surface).unwrap();

        // Puts the hull's nose face `gap` m off the surface along `dir`, nose on.
        let place = |world: &mut World, dir: DVec3, gap: f64| {
            let s = ship_mut(world, P1);
            s.orientation = look_rotation(-dir, DQuat::IDENTITY).unwrap();
            s.velocity = DVec3::ZERO;
            let nose = HULL_BOX_HALF.z - HULL_BOX_CENTRE.z;
            s.position = r.position + dir * (r.surface_along(dir) + gap + nose);
        };

        // Parked 3 m off the thin side, well inside the old sphere: it stays.
        assert!(r.surface_along(thin) + 3.0 < r.radius);
        place(&mut world, thin, 3.0);
        let before = ship(&world, P1).position;
        world.step(DT);
        assert!(ship(&world, P1).position.distance(before) < 1e-6, "pushed off empty space");
        assert!(rock_overlap(ship(&world, P1), &r).is_none());

        // Nosed 1 m into its furthest side: pushed back out of it.
        place(&mut world, far, -1.0);
        for _ in 0..5 {
            world.step(DT);
        }
        let into = rock_overlap(ship(&world, P1), &r).map_or(0.0, |(depth, _)| depth);
        assert!(into < 0.05, "the hull is {into} m into the rock");
    }

    #[test]
    fn a_scan_anchors_on_the_face_as_drawn() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        world.cutter_job(P1, CutterJob::Scan { rock });
        let r = world.rocks.parent(rock).unwrap();
        let anchor = r.orientation() * ship(&world, P1).scan.as_ref().unwrap().anchor;
        let head = ship(&world, P1).head();
        assert!((anchor.length() - r.surface_towards(head)).abs() < 1e-9);
        assert!(((r.position + anchor).distance(head) - 50.0).abs() < 0.5, "the face is 50 m from the head");
    }

    #[test]
    fn a_fast_tug_cant_be_pushed_through_a_radiator_panel() {
        let mut world = world();
        world.add_player(P1);
        let ms = &world.mothership;
        // A starboard radiator panel, edge-on to the belt: the thinnest part of the hull.
        let (y, z) = (0.0, 120.0);
        let panel = (0..240)
            .map(|i| 100.0 - f64::from(i) * 0.125)
            .min_by(|a, b| {
                ms.hull_clearance(DVec3::new(*a, y, z)).0.total_cmp(&ms.hull_clearance(DVec3::new(*b, y, z)).0)
            })
            .unwrap();
        let (thin, _) = ms.hull_clearance(DVec3::new(panel, y, z));
        assert!(thin < 0.0, "a thin panel reads as a solid slab: {thin} m at x {panel}");

        // Nose on, boosting at it from 40 m out: several metres a tick.
        let s = ship_mut(&mut world, P1);
        s.orientation = look_rotation(DVec3::NEG_X, DQuat::IDENTITY).unwrap();
        s.position = DVec3::new(panel + 40.0, y, z);
        s.velocity = DVec3::NEG_X * 120.0;
        world.set_input(P1, input(Vec3([-1.0, 0.0, 0.0]), true));
        // It bounces off the panel's near side, within a second. (Left to
        // drift, it can slide along the panel into the gap at its boom.)
        for _ in 0..30 {
            world.step(DT);
            if ship(&world, P1).velocity.x > 0.0 {
                break;
            }
        }
        let s = ship(&world, P1);
        assert!(s.velocity.x > 0.0, "bounced back off the panel: {}", s.velocity);
        let nearest = HULL_PROBES.iter().map(|p| (s.position + s.orientation * *p).x).fold(f64::INFINITY, f64::min);
        assert!(nearest > panel, "the hull's nearest point {nearest} is still outboard of the panel at {panel}");
    }

    #[test]
    fn a_turning_tug_cant_swing_through_a_radiator_panel() {
        let mut world = world();
        world.add_player(P1);
        // Lying along the starboard panel's outboard face, just clear of it.
        let s = ship_mut(&mut world, P1);
        s.orientation = DQuat::IDENTITY;
        s.position = DVec3::new(94.2, 9.8, 81.6);
        s.velocity = DVec3::ZERO;
        // Turning to face the panel would swing the nose through it.
        world.set_input(P1, aimed(DVec3::NEG_X * 0.3, DVec3::NEG_X));
        for tick in 0..90 {
            world.step(DT);
            let s = ship(&world, P1);
            assert!(s.position.x > 86.0, "tick {tick}: the tug went through the panel to {}", s.position);
            let depth = depth_in_meridian(s, &world.mothership).map_or(0.0, |(depth, _)| depth);
            assert!(depth < 0.05, "tick {tick}: the hull is {depth} m into the panel");
        }
    }

    #[test]
    fn a_tug_rammed_about_the_meridian_never_ends_a_tick_in_its_hull() {
        let mut world = world();
        world.add_player(P1);
        let mut rng = Rng::new(7);
        let mut axis = || rng.next_u64() as f64 / u64::MAX as f64 * 2.0 - 1.0;
        for run in 0..12 {
            let towards = DVec3::new(axis(), axis(), axis()).normalize_or(DVec3::X);
            let aim_point = DVec3::new(axis() * 60.0, axis() * 40.0, axis() * 200.0);
            let s = ship_mut(&mut world, P1);
            s.position = aim_point - towards * 320.0;
            s.velocity = towards * 120.0;
            s.propellant = PROPELLANT_CAPACITY;
            for tick in 0..150 {
                // Swing the nose about while pressing on.
                let aim = (towards + DVec3::new(axis(), axis(), axis())).normalize_or(towards);
                world.set_input(P1, Controls { boost: true, ..aimed(aim, aim) });
                world.step(DT);
                let depth = depth_in_meridian(ship(&world, P1), &world.mothership).map_or(0.0, |(depth, _)| depth);
                assert!(depth < 0.05, "run {run}, tick {tick}: {depth} m into the hull");
            }
        }
    }

    #[test]
    fn a_tug_flown_into_the_bay_unloads_and_docks_when_recalled() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        world.add_player(P1);
        let required = world.mission.required;
        load(&mut world, P1, required);
        let (berth, facing) = world.mothership.berth(ship(&world, P1).tug);
        let s = ship_mut(&mut world, P1);
        (s.position, s.orientation, s.velocity) = (berth, facing, DVec3::ZERO);
        steps(&mut world, 2.0);
        assert!(world.mission.delivered.total() > 0.0, "the hold unloads in the bay");
        assert!(world.mission.phase != MissionPhase::Mining, "the quotas are met");
        assert!(ship(&world, P1).docked, "a recalled tug docks in the bay");
    }

    #[test]
    fn ships_bounce_off_asteroids_and_the_mothership() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        let (centre, radius) = (world.rocks.parent(rock).unwrap().position, world.rocks.parent(rock).unwrap().radius);

        let s = ship_mut(&mut world, P1);
        s.position = centre - DVec3::X * (radius + 10.0);
        world.set_input(P1, input(Vec3([1.0, 0.0, 0.0]), true));
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        let into = rock_overlap(s, world.rocks.parent(rock).unwrap()).map_or(0.0, |(depth, _)| depth);
        assert!(into < 0.05, "ship went {into} m inside a rock");

        let s = ship_mut(&mut world, P1);
        s.position = DVec3::new(-100.0, 0.0, 0.0);
        s.velocity = DVec3::ZERO;
        world.set_input(P1, input(Vec3([1.0, 0.0, 0.0]), true));
        steps(&mut world, 3.0);
        let s = ship(&world, P1);
        let into = HULL_PROBES
            .iter()
            .map(|p| -world.mothership.hull_clearance(s.position + s.orientation * *p).0)
            .fold(0.0, f64::max);
        assert!(into < 0.05, "ship went {into} m into the Meridian's hull");
        assert!(s.position.x < 0.0, "ship went through the hull");
    }

    #[test]
    fn a_cut_frees_a_block_and_scars_the_rock_without_shrinking_it() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        let r = world.rocks.parent(rock).unwrap();
        let (before, radius) = (r.remaining, r.radius);

        // Out of reach, a scan sees nothing.
        let far = ship(&world, P1).position - DVec3::X * 200.0;
        ship_mut(&mut world, P1).position = far;
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_none());

        face_rock(&mut world, P1, rock, 50.0);
        let block = cut_block(&mut world, P1, rock);
        assert!(world.changed.contains(&rock), "the cut rock is reported");
        assert!(world.events.iter().any(|e| matches!(e, MiningEvent::BlockFreed { .. })));
        let r = world.rocks.parent(rock).unwrap();
        let b = world.rocks.block(block).unwrap();
        assert!((before - r.remaining - b.mass).abs() < 1e-6, "mass is conserved");
        assert_eq!(r.radius, radius, "rocks don't shrink");
        assert_eq!(r.cuts.len(), 1, "it's scarred where the block came off");
        assert!(ship(&world, P1).scan.is_none(), "the face is used up");
        assert!(matches!(ship(&world, P1).laser.job(), Job::Despin(_)), "the cutter moves on to despinning it");
    }

    #[test]
    fn a_worked_out_rock_stays() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        world.rocks.parent_mut(rock).unwrap().remaining = 3.0;
        cut_block(&mut world, P1, rock);
        let r = world.rocks.parent(rock).expect("rocks never go");
        assert!(r.remaining < 1.0, "{} t left", r.remaining);
        let ServerMsg::Field { asteroids, .. } = world.field() else { unreachable!() };
        assert!(asteroids.iter().any(|a| a.id == rock), "still in the field");
    }

    #[test]
    fn field_rocks_keep_their_place_and_tonnage_and_spin() {
        let world = World::new(WorldConfig { seed: 3, quota_scale: 1.0 });
        let generated = field::generate(3);
        let parents: Vec<_> = world.rocks.parents().map(|(_, r)| r).collect();
        assert_eq!(parents.len(), generated.len());
        for (rock, parent) in generated.iter().zip(parents) {
            assert_eq!((parent.position, parent.radius, parent.remaining), (rock.position, rock.radius, rock.tonnes));
            assert!(parent.spin_rate > 0.0 && parent.mass > 100.0 * rock.tonnes);
        }
    }

    #[test]
    fn a_kerf_on_a_turning_rock_pauses_while_its_face_is_away() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        face_rock(&mut world, P1, rock, 50.0);
        let r = world.rocks.parent_mut(rock).unwrap();
        (r.spin_axis, r.spin_rate) = (DVec3::Y, 0.4);
        start_cut(&mut world, P1, rock);
        world.step(DT);
        assert!(ship(&world, P1).beam_on, "the face starts towards the tug");

        let away = |w: &World| ship(w, P1).blocked == Some(Blocked::FaceTurnedAway);
        assert!(step_until(&mut world, 10.0, away), "the face turns away");
        let progress = ship(&world, P1).laser.readout().progress;
        steps(&mut world, 1.0);
        assert!(away(&world) && !ship(&world, P1).beam_on);
        assert_eq!(ship(&world, P1).laser.readout().progress, progress, "no cutting while it's away");
        assert!(step_until(&mut world, 20.0, |w| ship(w, P1).beam_on), "it comes round again");
        steps(&mut world, 1.0);
        assert!(ship(&world, P1).laser.readout().progress > progress, "and the cut carries on");
    }

    #[test]
    fn a_caught_block_fills_the_hold_by_mass_and_the_haul_by_grade() {
        let mut world = world();
        two_solo_tugs(&mut world);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        let block = cut_block(&mut world, P1, rock);

        // Calm it, carry it clear of the rock, and bring P2's deck to it.
        let b = world.rocks.block_mut(block).unwrap();
        b.angular_momentum = DVec3::ZERO;
        b.position -= DVec3::X * 15.0;
        let (at, velocity, mass, grade) = (b.position, b.velocity, b.mass, b.grade);
        let tug = ship_mut(&mut world, P2);
        tug.orientation = DQuat::IDENTITY;
        tug.position = at - CATCH_POINT;
        tug.velocity = velocity;
        tug.cargo = Tonnes { ice: CARGO_CAPACITY - 0.5, ..Tonnes::default() };
        world.step(DT);
        assert!(world.rocks.block(block).is_some(), "no room: no catch");
        assert_eq!(world.catch_state(tug_of(&world, P2), ship(&world, P2)).unwrap().check, CatchCheck::NoRoom);

        let tug = ship_mut(&mut world, P2);
        tug.cargo = Tonnes::default();
        tug.velocity = velocity;
        world.step(DT);
        assert!(world.rocks.block(block).is_none(), "caught and stowed");
        let s = ship(&world, P2);
        assert!((s.cargo.ice - mass).abs() < 1e-9);
        assert!((s.haul.ice - Material::Ice.standard_tonnes(mass, grade)).abs() < 1e-9);
        assert!(world.events.iter().any(|e| matches!(e, MiningEvent::Caught { .. })));
        world.step(DT);
        assert_eq!(*ship(&world, P1).laser.job(), Job::Idle, "P1's despin ends with its block gone");
    }

    #[test]
    fn fine_pointing_holds_the_tug_while_the_beam_fires_and_boost_lets_go() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        start_cut(&mut world, P1, rock);
        steps(&mut world, 0.5);
        assert!(ship(&world, P1).beam_on);

        world.set_input(P1, aimed(DVec3::Y, DVec3::X));
        steps(&mut world, 1.0);
        let speed = ship(&world, P1).velocity.length();
        assert!(speed <= rocks::FINE_POINTING_ACCEL * 1.0 + 1e-6, "{speed} m/s in a second");

        world.set_input(P1, Controls { boost: true, ..aimed(DVec3::Y, DVec3::X) });
        steps(&mut world, 0.5);
        let s = ship(&world, P1);
        assert_eq!(s.blocked, Some(Blocked::Unsteady));
        assert!(s.velocity.length() > 5.0, "boost lifts the cap and pauses the beam");
    }

    #[test]
    fn a_seat_handover_starts_the_beam_from_rest() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        start_cut(&mut world, P2, rock);
        let firing = cutter::Controls { firing: true, ..*ship(&world, P2).laser.controls() };
        world.set_cutter(P2, firing);
        assert!(ship(&world, P2).laser.controls().firing);
        assert!(world.take_seat(P1, tug_of(&world, P1), Seat::Cutter));
        assert!(!ship(&world, P1).laser.controls().firing, "the new hands start from rest");
        assert!(matches!(ship(&world, P1).laser.job(), Job::Kerf(_)), "the cut carries on");
    }

    #[test]
    fn uncrewed_tugs_dont_cut() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        let tug = tug_of(&world, P1);
        start_cut(&mut world, P1, rock);
        world.remove_player(P1);
        world.step(DT);
        assert_eq!(*world.ships[&tug].laser.job(), Job::Idle);
        assert!(!world.ships[&tug].beam_on);
    }

    #[test]
    fn cargo_unloads_at_the_dock_and_counts_toward_the_quota() {
        let mut world = world();
        world.add_player(P1);
        // A rich ice block counts for more than its mass.
        let s = ship_mut(&mut world, P1);
        s.cargo = Tonnes { ice: 20.0, iron: 10.0, platinum: 5.0 };
        s.haul = Tonnes { ice: 25.0, iron: 10.0, platinum: 5.0 };

        park_at_dock(&mut world, P1);
        steps(&mut world, 2.0);

        let s = ship(&world, P1);
        assert_eq!(s.cargo.total(), 0.0);
        assert_eq!(s.haul.total(), 0.0);
        assert!((s.delivered.ice - 25.0).abs() < 1e-9 && (s.delivered.iron - 10.0).abs() < 1e-9);
        assert_eq!(world.mission.delivered, s.delivered);
        assert_eq!(world.mission.phase, MissionPhase::Mining);
    }

    #[test]
    fn meeting_quotas_recalls_the_crew_then_the_mothership_leaves_and_the_level_restarts() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        two_solo_tugs(&mut world);
        let required = world.mission.required;
        world.take_field_reset();
        let first_rock = world.rocks.parents().next().unwrap().0;

        load(&mut world, P1, required);
        park_at_dock(&mut world, P1);
        ship_mut(&mut world, P2).position = DVec3::new(-300.0, 0.0, 0.0);
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::Recall);
        assert!(ship(&world, P1).docked, "a tug in the zone during recall is aboard");
        assert!(!ship(&world, P2).docked);

        park_at_dock(&mut world, P2);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing, "everyone aboard: leave");

        let start = world.mothership.position;
        steps(&mut world, DEPART_TIME + 0.1);
        assert_eq!(world.mission.phase, MissionPhase::Complete);
        let travelled = world.mothership.position.distance(start);
        assert!(travelled > 500.0, "mothership should have burned away, moved {travelled} m");
        let (berth, _) = world.mothership.berth(ship(&world, P1).tug);
        assert!(ship(&world, P1).position.distance(berth) < 1e-9, "carried home in its berth");

        steps(&mut world, COMPLETE_TIME + 0.1);
        assert_eq!(world.mission.phase, MissionPhase::Mining);
        assert!(world.take_field_reset(), "a new level sends a new field");
        assert!(world.rocks.parent(first_rock).is_none(), "the new field has new ids");
        assert_eq!(world.mothership.position, DVec3::ZERO);
        assert!(!ship(&world, P1).docked, "crewed tugs launch again");
        assert_eq!(ship(&world, P1).delivered, Tonnes::default());
    }

    #[test]
    fn recall_times_out_and_reels_everyone_in() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        two_solo_tugs(&mut world);
        let required = world.mission.required;
        load(&mut world, P1, required);
        park_at_dock(&mut world, P1);
        ship_mut(&mut world, P2).position = DVec3::new(2000.0, 0.0, 0.0);

        load(&mut world, P2, Tonnes { ice: 10.0, iron: 0.0, platinum: 0.0 });

        steps(&mut world, RECALL_TIME + 1.5);
        assert_eq!(world.mission.phase, MissionPhase::Departing);
        assert!(world.ships.values().all(|s| s.docked));
        assert_eq!(ship(&world, P2).cargo, Tonnes::default(), "a reeled-in hold is delivered, not lost");
        assert!((ship(&world, P2).delivered.ice - 10.0).abs() < 1e-9);
    }

    #[test]
    fn the_last_tug_aboard_delivers_its_whole_hold() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        two_solo_tugs(&mut world);
        let required = world.mission.required;
        load(&mut world, P1, required);
        park_at_dock(&mut world, P1);
        ship_mut(&mut world, P2).position = DVec3::new(-300.0, 0.0, 0.0);
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::Recall);

        let hold = Tonnes { ice: 20.0, iron: 15.0, platinum: 5.0 };
        load(&mut world, P2, hold);
        park_at_dock(&mut world, P2);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing, "the burn starts the tick it docks");

        assert!(world.ships.values().all(|s| s.cargo == Tonnes::default()), "every hold is emptied");
        assert!((ship(&world, P2).delivered.total() - hold.total()).abs() < 1e-9);
        let by_tug: f64 = world.ships.values().map(|s| s.delivered.total()).sum();
        assert!((world.mission.delivered.total() - by_tug).abs() < 1e-9, "the tally matches the tugs'");
    }

    #[test]
    fn an_abandoned_level_resets() {
        let mut world = world();
        world.add_player(P1);
        steps(&mut world, 1.0);
        world.remove_player(P1);
        world.take_field_reset();

        steps(&mut world, EMPTY_RESET_TIME - 1.0);
        assert!(!world.take_field_reset(), "too early");
        steps(&mut world, 2.0);
        assert!(world.take_field_reset());
        assert_eq!(world.mission.elapsed, 0.0);

        steps(&mut world, EMPTY_RESET_TIME + 1.0);
        assert!(!world.take_field_reset(), "an untouched level isn't reset again");
    }

    /// Thrusts `player`'s tug along +Y for a second, out in the belt where nothing refuels it.
    fn burn_for_a_second(world: &mut World, player: PlayerId, boost: bool) {
        ship_mut(world, player).position = DVec3::new(-1500.0, 0.0, 0.0);
        ship_mut(world, player).velocity = DVec3::ZERO;
        world.set_input(player, input(Vec3([0.0, 1.0, 0.0]), boost));
        steps(world, 1.0);
    }

    #[test]
    fn thrust_burns_propellant_and_boost_burns_it_faster() {
        let flow = MAIN_THRUST / EXHAUST_SPEED;
        for (boost, expected) in [(false, flow), (true, flow * BOOST_FACTOR)] {
            let mut world = world();
            world.add_player(P1);
            burn_for_a_second(&mut world, P1, boost);
            let burned = PROPELLANT_CAPACITY - ship(&world, P1).propellant;
            assert!((burned - expected).abs() < 1e-6, "boost {boost}: burned {burned} t, expected {expected}");
        }
    }

    #[test]
    fn dry_tanks_leave_only_cold_gas() {
        let speed_after = |propellant: f64| {
            let mut world = world();
            world.add_player(P1);
            ship_mut(&mut world, P1).propellant = propellant;
            burn_for_a_second(&mut world, P1, true);
            let s = ship(&world, P1);
            (s.velocity.length(), s.throttle, s.propellant)
        };
        let (wet, wet_throttle, _) = speed_after(PROPELLANT_CAPACITY);
        let (dry, dry_throttle, left) = speed_after(0.0);
        assert!(dry > 0.0 && dry < wet * 0.1, "cold gas should crawl: {dry} m/s against {wet}");
        assert_eq!((dry_throttle, left), (0.0, 0.0), "no plume and nothing burned");
        assert!(wet_throttle > 1.0);
    }

    #[test]
    fn the_last_of_the_tanks_buys_only_what_it_can_pay_for() {
        let mut world = world();
        world.add_player(P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        let sip = 0.001; // t: less than one tick at full boost burns
        ship_mut(&mut world, P1).propellant = sip;
        let mass = ship(&world, P1).mass();
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), true));
        world.step(DT);
        let s = ship(&world, P1);
        assert_eq!(s.propellant, 0.0);
        let most = EXHAUST_SPEED * (mass / (mass - sip)).ln();
        assert!(
            s.velocity.length() <= most + 1e-9,
            "{} m/s from {sip} t; the rocket equation allows {most}",
            s.velocity.length()
        );
    }

    #[test]
    fn running_dry_keeps_the_speed_you_had() {
        let mut world = world();
        world.add_player(P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        ship_mut(&mut world, P1).propellant = 0.0;
        ship_mut(&mut world, P1).velocity = DVec3::new(0.0, 45.0, 0.0);
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false));
        steps(&mut world, 2.0);
        assert!(ship(&world, P1).velocity.y > 44.0, "holding course on cold gas doesn't brake the coast");
    }

    #[test]
    fn tugs_refuel_at_the_mothership_and_it_keeps_count() {
        let mut world = world();
        world.add_player(P1);
        ship_mut(&mut world, P1).propellant = 3.0;
        park_at_dock(&mut world, P1);
        steps(&mut world, 4.0);
        assert_eq!(ship(&world, P1).propellant, PROPELLANT_CAPACITY);
        assert!((world.mission.propellant_issued - (PROPELLANT_CAPACITY - 3.0)).abs() < 1e-9);
    }

    #[test]
    fn the_cost_of_getting_home_is_speed_not_distance() {
        let mut world = world();
        world.add_player(P1);
        let dock = world.mothership.dock_centre();
        let s = ship_mut(&mut world, P1);
        s.position = dock;
        assert_eq!(s.propellant_home(dock), 0.0, "already home");

        s.position = dock + DVec3::X * 1000.0;
        let near = s.propellant_home(dock);
        s.position = dock + DVec3::X * 2500.0;
        let far = s.propellant_home(dock);
        assert!(near > 0.0 && (far - near).abs() < 1e-9, "past the run-up, distance is free: {near} vs {far}");

        s.velocity = DVec3::X * 40.0;
        let drifting_away = s.propellant_home(dock);
        assert!(drifting_away > far, "drift away from home has to be cancelled first");

        // The deepest haul (out empty, back full) takes a sliver of a tank.
        s.velocity = DVec3::ZERO;
        s.cargo.ice = CARGO_CAPACITY;
        let back_laden = s.propellant_home(dock);
        assert!(far + back_laden < PROPELLANT_CAPACITY * 0.2, "out {far} t + back {back_laden} t");
    }

    #[test]
    fn letting_go_brakes_to_a_stop_and_that_costs_propellant() {
        let mut world = world();
        world.add_player(P1);
        burn_for_a_second(&mut world, P1, false);
        let moving = ship(&world, P1).velocity.length();
        let before = ship(&world, P1).propellant;
        assert!(moving > 20.0);

        world.set_input(P1, input(Vec3([0.0; 3]), false));
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        assert!(s.velocity.length() < 1e-6, "the computer should have stopped the tug, still at {}", s.velocity);
        let spent = before - s.propellant;
        let expected = s.mass() * moving / EXHAUST_SPEED; // the rocket equation, near enough for a small burn
        assert!((spent - expected).abs() < expected * 0.05, "braking burned {spent} t, expected about {expected}");
    }

    #[test]
    fn the_speed_limit_follows_braking_ability() {
        let top_speed = |boost: bool, cargo: f64| {
            let mut world = world();
            world.add_player(P1);
            ship_mut(&mut world, P1).cargo.iron = cargo;
            ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
            world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), boost));
            steps(&mut world, 6.0);
            let s = ship(&world, P1);
            (s.velocity.length(), s.speed_limit().unwrap())
        };
        let (empty, limit) = top_speed(false, 0.0);
        assert!((empty - limit).abs() < 0.5 && (empty - 50.0).abs() < 2.0, "empty tug tops out at {empty} m/s");
        let (boosted, _) = top_speed(true, 0.0);
        assert!(boosted > empty * 2.8, "boost should triple it: {boosted}");
        let (laden, _) = top_speed(false, CARGO_CAPACITY);
        assert!(laden < empty * 0.5, "a full hold is slower: {laden}");
    }

    #[test]
    fn with_the_assist_off_momentum_carries() {
        let mut world = world();
        world.add_player(P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        world.set_assist(P1, false);
        let raw = |thrust: [f64; 3]| input(Vec3(thrust), false);

        world.set_input(P1, raw([0.0, 1.0, 0.0]));
        steps(&mut world, 1.0);
        let coasting = ship(&world, P1).velocity.length();
        world.set_input(P1, raw([0.0; 3]));
        steps(&mut world, 2.0);
        assert!((ship(&world, P1).velocity.length() - coasting).abs() < 1e-9, "nothing slows a coasting tug");
        assert_eq!(ship(&world, P1).speed_limit(), None);

        world.set_input(P1, raw([0.0, 1.0, 0.0]));
        steps(&mut world, 2.0);
        assert!(ship(&world, P1).velocity.length() > 60.0, "no speed limit without the computer");
    }

    #[test]
    fn look_rotation_points_the_nose() {
        for dir in [DVec3::X, DVec3::NEG_Z, DVec3::Y, DVec3::NEG_Y, DVec3::new(1.0, 2.0, -3.0)] {
            let q = look_rotation(dir, DQuat::IDENTITY).unwrap();
            let nose = q * DVec3::NEG_Z;
            assert!(nose.dot(dir.normalize()) > 1.0 - 1e-9, "{dir} → {nose}");
            assert!((q.length() - 1.0).abs() < 1e-9);
        }
        assert!(look_rotation(DVec3::ZERO, DQuat::IDENTITY).is_none());
    }
}
