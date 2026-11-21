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
//! the laser sits in a nose turret that aims itself anywhere within
//! `LASER_ARC` of the nose (no further, or it would fire through the hull).
//! The nose only follows the pilot's line of sight while they thrust forward
//! along it. A flip-and-burn, or a swing onto a rock the cutter picked, would
//! throw a first-person crew about.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

use glam::{DMat3, DQuat, DVec3};

use super::field;
use crate::protocol::{
    AsteroidState, EntityId, EntityKind, EntityState, LandmarkCrater, LandmarkCut, LandmarkLobe, LandmarkShape,
    LandmarkState, MissionPhase, MissionState, PlayerId, PlayerState, Resource, Rules, Seat, ServerMsg, ShipState,
    Tonnes, Vec3,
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
const SHIP_RADIUS: f64 = 6.0; // m, for collisions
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
const MINING_RANGE: f64 = 80.0; // m from the asteroid's surface
/// How far off the nose the laser turret swings, to a rock's nearest edge.
/// Any further round and the beam would cross the tug's own hull.
const LASER_ARC: f64 = 100.0 * std::f64::consts::PI / 180.0; // rad
const DELIVERY_RATE: f64 = 30.0; // t/s unloaded inside the delivery zone
/// Mined-down rocks shrink with their mass, but never below this share of their radius.
const MIN_ROCK_SCALE: f64 = 0.35;

/// serde_json writes NaN and infinity as `null`, which the client doesn't expect.
fn all_finite(values: impl IntoIterator<Item = f64>) -> bool {
    values.into_iter().all(f64::is_finite)
}

fn mining_rate(resource: Resource) -> f64 {
    match resource {
        Resource::Ice => 8.0,
        Resource::Iron => 5.0,
        Resource::Platinum => 2.5,
    }
}

// Mothership. Its hull is treated as a capsule along local Z for collisions.
const HULL_RADIUS: f64 = 32.0;
const HULL_HALF_SEGMENT: f64 = 168.0; // the round caps add HULL_RADIUS at each end
/// Centre of the delivery zone, just outside the starboard cargo bay.
const DOCK_OFFSET: DVec3 = DVec3::new(75.0, 0.0, 20.0);
const DOCK_RANGE: f64 = 55.0;
/// Where stowed tugs ride, inside the cargo bay: one berth either side of this, nose forward.
const STOWED_OFFSET: DVec3 = DVec3::new(20.0, 0.0, 20.0);
/// Between the two berths. A Sidecar tug is 20.3 m from nose to nozzles.
const BERTH_SPACING: f64 = 25.0;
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
    pub mine: Option<EntityId>,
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
    asteroids: BTreeMap<EntityId, Asteroid>,
    /// Rubble piles: solid, never mined, fixed for the level.
    landmarks: Vec<field::Landmark>,
    /// Asteroids touched this tick, reported in the snapshot.
    changed: Vec<AsteroidState>,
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
    delivered: Tonnes,
    /// What the cutter wants to mine.
    mine_target: Option<EntityId>,
    /// What the laser actually cut this tick.
    mining: Option<EntityId>,
    /// Stowed in the cargo bay: carried by the mothership, not flown.
    docked: bool,
}

struct Asteroid {
    resource: Resource,
    position: DVec3,
    full_radius: f64,
    full_tonnes: f64,
    remaining: f64,
}

struct Mission {
    phase: MissionPhase,
    elapsed: f64,
    timer: Option<f64>,
    required: Tonnes,
    delivered: Tonnes,
    propellant_issued: f64,
}

impl Asteroid {
    /// Whether a tug at `position` can reach this rock with the laser,
    /// measured to its surface. Aiming and cutting both use it.
    fn in_cutting_range(&self, position: DVec3) -> bool {
        position.distance(self.position) - self.radius() <= MINING_RANGE
    }

    /// Whether the laser turret on a tug at `position`, nose along `nose`,
    /// can swing onto some part of this rock.
    fn in_laser_arc(&self, position: DVec3, nose: DVec3) -> bool {
        let to_centre = self.position - position;
        let distance = to_centre.length();
        let radius = self.radius();
        distance <= radius || nose.angle_between(to_centre) - (radius / distance).asin() <= LASER_ARC
    }

    fn radius(&self) -> f64 {
        let share = (self.remaining / self.full_tonnes).clamp(0.0, 1.0);
        self.full_radius * share.cbrt().max(MIN_ROCK_SCALE)
    }

    fn state(&self, id: EntityId) -> AsteroidState {
        AsteroidState {
            id,
            resource: self.resource,
            position: self.position.into(),
            radius: self.radius(),
            remaining: self.remaining,
        }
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
            delivered: Tonnes::default(),
            mine_target: None,
            mining: None,
            docked: true,
        }
    }

    /// Hull, propellant and cargo, in tonnes.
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
        let distance = (offset.length() - DOCK_RANGE).max(0.0);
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
            Seat::Cutter => self.mine_target = None,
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
            delivered: self.delivered,
            mining: self.mining,
            docked: self.docked,
        }
    }
}

impl Mothership {
    fn to_world(&self, local: DVec3) -> DVec3 {
        self.position + self.orientation * local
    }

    fn dock_centre(&self) -> DVec3 {
        self.to_world(DOCK_OFFSET)
    }

    /// Where tug number `tug` launches: lined up off the cargo bay, facing the belt.
    fn launch_point(&self, tug: u32) -> (DVec3, DQuat) {
        let offset = DOCK_OFFSET + DVec3::new(25.0, 0.0, (f64::from(tug) - 0.5) * 30.0);
        (self.to_world(offset), self.orientation * DQuat::from_rotation_y(-FRAC_PI_2))
    }

    /// Closest point on the hull's centre line to `point`.
    fn spine_point(&self, point: DVec3) -> DVec3 {
        let axis = self.orientation * DVec3::Z;
        let t = (point - self.position).dot(axis).clamp(-HULL_HALF_SEGMENT, HULL_HALF_SEGMENT);
        self.position + axis * t
    }

    /// Stowed tugs or ones inside the delivery zone: close enough to change crew.
    fn has_alongside(&self, ship: &Ship) -> bool {
        ship.docked || ship.position.distance(self.dock_centre()) <= DOCK_RANGE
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
            asteroids: BTreeMap::new(),
            landmarks: Vec::new(),
            changed: Vec::new(),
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
            mining_range: MINING_RANGE,
            laser_arc: LASER_ARC,
            dock_offset: DOCK_OFFSET.into(),
            dock_range: DOCK_RANGE,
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
        if ship.controls(player, Seat::Cutter) {
            ship.mine_target = controls.mine;
        }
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

        if let Some(empty) = &mut self.empty_for {
            *empty += dt;
            if *empty >= EMPTY_RESET_TIME && self.mission.elapsed > 0.0 {
                self.start_level();
            }
        } else if self.mission.accepts_cargo() {
            self.mission.elapsed += dt;
        }

        self.fly_ships(dt);
        self.mine(dt);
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
        }];
        entities.extend(self.ships.iter().map(|(&id, ship)| EntityState {
            id,
            kind: EntityKind::Ship,
            position: ship.position.into(),
            velocity: ship.velocity.into(),
            orientation: ship.orientation.into(),
            throttle: ship.throttle,
        }));

        let players =
            self.players.iter().map(|(&id, p)| PlayerState { id, slot: p.slot, ship: p.ship, seat: p.seat }).collect();
        let dock = self.mothership.dock_centre();
        let ships = self.ships.iter().map(|(&id, ship)| ship.state(id, dock)).collect();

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
            asteroids: self.changed.clone(),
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
            asteroids: self.asteroids.iter().map(|(&id, a)| a.state(id)).collect(),
            landmarks: self.landmarks.iter().map(landmark_state).collect(),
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
        }
        if !tug.is_crewed() && alongside {
            tug.docked = true;
        }
    }

    /// Fresh belt, mothership back on station, holds empty and quotas reset.
    fn start_level(&mut self) {
        let seed = self.seed;
        self.seed = self.seed.wrapping_add(1);

        self.asteroids.clear();
        let rocks = field::generate(seed);
        self.landmarks = field::landmarks(seed, &rocks);
        for rock in rocks {
            let id = self.allocate_id();
            self.asteroids.insert(
                id,
                Asteroid {
                    resource: rock.resource,
                    position: rock.position,
                    full_radius: rock.radius,
                    full_tonnes: rock.tonnes,
                    remaining: rock.tonnes,
                },
            );
        }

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
            ship.propellant = PROPELLANT_CAPACITY;
            ship.delivered = Tonnes::default();
            ship.mine_target = None;
            ship.mining = None;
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
            ship.position += ship.velocity * dt;
            // The main drive pushes along the nose. Jets do the rest (braking,
            // reversing, strafing) and make no plume; neither does cold gas.
            let nose = ship.orientation * DVec3::NEG_Z;
            ship.throttle = if on_main_drive { force.dot(nose).max(0.0) / MAIN_THRUST } else { 0.0 };

            // Turn onto the pilot's line of sight while they thrust forward
            // along it, and at no other time: not to brake, reverse or strafe,
            // and not to cut, since the laser turret aims itself.
            if ship.thrust.dot(ship.aim) > MIN_THRUST_TO_TURN
                && let Some(facing) = look_rotation(ship.aim, ship.orientation)
            {
                ship.orientation = ship.orientation.slerp(facing, turn).normalize();
            }

            for rock in self.asteroids.values() {
                push_out(ship, rock.position, rock.radius() + SHIP_RADIUS);
            }
            for landmark in &self.landmarks {
                push_out_of_landmark(ship, landmark);
            }
            let spine = self.mothership.spine_point(ship.position);
            push_out(ship, spine, HULL_RADIUS + SHIP_RADIUS);
        }
    }

    fn mine(&mut self, dt: f64) {
        let mut touched = BTreeSet::new();
        for ship in self.ships.values_mut() {
            ship.mining = None;
            if ship.docked {
                continue;
            }
            let Some(target) = ship.mine_target else { continue };
            let Some(rock) = self.asteroids.get_mut(&target) else { continue };
            let space = CARGO_CAPACITY - ship.cargo.total();
            let nose = ship.orientation * DVec3::NEG_Z;
            // A rock the other tug finished off this tick has nothing left to cut.
            if space <= 1e-9
                || rock.remaining <= 0.0
                || !rock.in_cutting_range(ship.position)
                || !rock.in_laser_arc(ship.position, nose)
            {
                continue;
            }
            let cut = (mining_rate(rock.resource) * dt).min(rock.remaining).min(space);
            rock.remaining -= cut;
            if rock.remaining < 1e-6 {
                rock.remaining = 0.0;
            }
            ship.cargo[rock.resource] += cut;
            ship.mining = Some(target);
            touched.insert(target);
        }

        for id in touched {
            let state = self.asteroids[&id].state(id);
            if state.remaining <= 0.0 {
                self.asteroids.remove(&id);
            }
            self.changed.push(state);
        }
    }

    /// Empties holds into the mothership: tugs in the delivery zone, and
    /// stowed ones (which ride inside the cargo bay).
    fn unload(&mut self, dt: f64) {
        if !self.mission.accepts_cargo() {
            return;
        }
        let dock = self.mothership.dock_centre();
        for ship in self.ships.values_mut() {
            if !ship.docked && ship.position.distance(dock) > DOCK_RANGE {
                continue;
            }
            let mut budget = DELIVERY_RATE * dt;
            for r in Resource::ALL {
                let moved = ship.cargo[r].min(budget);
                ship.cargo[r] -= moved;
                ship.delivered[r] += moved;
                self.mission.delivered[r] += moved;
                budget -= moved;
            }
        }
    }

    /// Tops up the tanks of tugs in the delivery zone or stowed in the bay,
    /// from the mothership's stores. The mission keeps count.
    fn refuel(&mut self, dt: f64) {
        let dock = self.mothership.dock_centre();
        for ship in self.ships.values_mut() {
            if !ship.docked && ship.position.distance(dock) > DOCK_RANGE {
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
                    if ship.position.distance(dock) <= DOCK_RANGE {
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
                            ship.delivered[r] += ship.cargo[r];
                            m.delivered[r] += ship.cargo[r];
                        }
                        ship.cargo = Tonnes::default();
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

    /// Stowed tugs ride along inside the cargo bay, side by side.
    fn carry_docked_ships(&mut self) {
        let ms = &self.mothership;
        for ship in self.ships.values_mut() {
            if !ship.docked {
                continue;
            }
            let berth = STOWED_OFFSET + DVec3::new(0.0, 0.0, (f64::from(ship.tug) - 0.5) * BERTH_SPACING);
            ship.position = ms.to_world(berth);
            ship.velocity = ms.velocity;
            ship.orientation = ms.orientation;
            ship.thrust = DVec3::ZERO;
            ship.boost = false;
            ship.throttle = 0.0;
            ship.mine_target = None;
        }
    }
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

/// Pushes `ship` out of a sphere and removes most of its speed into it.
fn push_out(ship: &mut Ship, centre: DVec3, min_distance: f64) {
    let offset = ship.position - centre;
    let distance = offset.length();
    if distance >= min_distance {
        return;
    }
    let normal = offset.try_normalize().unwrap_or(DVec3::Y);
    ship.position = centre + normal * min_distance;
    let into = ship.velocity.dot(normal);
    if into < 0.0 {
        ship.velocity -= normal * into * (1.0 + BOUNCE);
    }
}

/// Pushes `ship` straight out from a landmark's centre until it clears the
/// surface by its own radius, and removes most of its speed into it.
fn push_out_of_landmark(ship: &mut Ship, landmark: &field::Landmark) {
    let offset = ship.position - landmark.position;
    if offset.length() >= landmark.reach + SHIP_RADIUS {
        return;
    }
    let local = landmark.orientation.inverse() * offset;
    let dir = local.try_normalize().unwrap_or(DVec3::Y);
    let clear = landmark.radius * landmark.surface(dir) + SHIP_RADIUS;
    if local.length() >= clear {
        return;
    }
    let normal = landmark.orientation * dir;
    ship.position = landmark.position + normal * clear;
    let into = ship.velocity.dot(normal);
    if into < 0.0 {
        ship.velocity -= normal * into * (1.0 + BOUNCE);
    }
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
    fn input(thrust: Vec3, boost: bool, mine: Option<EntityId>) -> Controls {
        let aim = Vec3(DVec3::from(thrust).normalize_or_zero().to_array());
        Controls { thrust, aim, boost, mine }
    }

    /// Thrust `thrust` while looking along `aim`.
    fn aimed(thrust: DVec3, aim: DVec3) -> Controls {
        Controls { thrust: Vec3(thrust.to_array()), aim: Vec3(aim.to_array()), boost: false, mine: None }
    }

    fn steps(world: &mut World, seconds: f64) {
        for _ in 0..(seconds / DT).round() as usize {
            world.step(DT);
        }
    }

    /// The asteroid of `resource` nearest the mothership.
    fn nearest_rock(world: &World, resource: Resource) -> EntityId {
        *world
            .asteroids
            .iter()
            .filter(|(_, a)| a.resource == resource)
            .min_by(|(_, a), (_, b)| a.position.length().total_cmp(&b.position.length()))
            .unwrap()
            .0
    }

    /// The asteroid of `resource` holding the most.
    fn biggest_rock(world: &World, resource: Resource) -> EntityId {
        *world
            .asteroids
            .iter()
            .filter(|(_, a)| a.resource == resource)
            .max_by(|(_, a), (_, b)| a.remaining.total_cmp(&b.remaining))
            .unwrap()
            .0
    }

    /// Parks `player`'s tug just off `rock`'s surface.
    fn park_at(world: &mut World, player: PlayerId, rock: EntityId) {
        let a = &world.asteroids[&rock];
        let spot = a.position - DVec3::X * (a.radius() + 20.0);
        let ship = ship_mut(world, player);
        ship.position = spot;
        ship.velocity = DVec3::ZERO;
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

        world.set_input(P1, input(Vec3([0.0, 0.0, 1.0]), false, None));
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
        world.set_input(P1, input(Vec3([0.0; 3]), false, None));
        world.step(DT);

        let s = ship(&world, P1);
        let local = landmark.orientation.inverse() * (s.position - landmark.position);
        let surface = landmark.radius * landmark.surface(local.normalize());
        assert!(local.length() >= surface + SHIP_RADIUS - 1e-6, "the tug is {} m inside", surface - local.length());
        assert!(s.velocity.dot(pole) >= 0.0, "it should be heading back out");
    }

    #[test]
    fn cutting_never_turns_the_tug() {
        let mut world = world();
        world.add_player(P1); // alone, so P1 works both seats
        let rock = nearest_rock(&world, Resource::Iron);
        let centre = world.asteroids[&rock].position;
        let reach = world.asteroids[&rock].radius() + MINING_RANGE * 0.5;
        // Hold station with the rock square off the tug's side.
        let tug = ship_mut(&mut world, P1);
        let ahead = tug.orientation * DVec3::NEG_Z;
        tug.position = centre + ahead.any_orthonormal_vector() * reach;
        tug.velocity = DVec3::ZERO;

        world.set_input(P1, input(Vec3([0.0; 3]), false, Some(rock)));
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        assert_eq!(s.mining, Some(rock), "the laser should be cutting");
        assert!((s.orientation * DVec3::NEG_Z).dot(ahead) > 0.999_999, "cutting turned the tug");
    }

    #[test]
    fn the_laser_turret_cant_reach_behind_the_tug() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Iron);
        let centre = world.asteroids[&rock].position;
        let reach = world.asteroids[&rock].radius() + MINING_RANGE * 0.5;
        // In range, but with the rock dead astern.
        let tug = ship_mut(&mut world, P1);
        let ahead = tug.orientation * DVec3::NEG_Z;
        tug.position = centre + ahead * reach;
        tug.velocity = DVec3::ZERO;

        world.set_input(P1, input(Vec3([0.0; 3]), false, Some(rock)));
        steps(&mut world, 1.0);
        assert_eq!(ship(&world, P1).mining, None, "the beam would cross the hull");

        // The pilot looks at the rock and nudges forward: the nose comes round.
        world.set_input(P1, aimed(-ahead * 0.2, -ahead));
        steps(&mut world, 1.0);
        world.set_input(P1, input(Vec3([0.0; 3]), false, Some(rock)));
        steps(&mut world, 0.5);
        assert_eq!(ship(&world, P1).mining, Some(rock), "facing the rock, the turret reaches it");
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
            world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), boost, None));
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

        world.set_input(P1, input(Vec3([10.0, 0.0, 0.0]), false, None));
        assert!((ship(&world, P1).thrust.length() - 1.0).abs() < 1e-9);

        world.set_input(P1, input(Vec3([f64::NAN, 0.0, 0.0]), false, None));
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
    fn the_pilot_flies_and_the_cutter_mines() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let rock = biggest_rock(&world, Resource::Ice);

        world.set_input(P2, input(Vec3([1.0, 0.0, 0.0]), true, Some(rock)));
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false, None));
        let s = ship(&world, P1);
        assert_eq!(s.thrust, DVec3::Y, "only the pilot's thrust counts");
        assert!(!s.boost);
        assert_eq!(s.mine_target, Some(rock), "the pilot's input doesn't clear the cutter's target");

        // Alone in the tug, the remaining player works both seats.
        world.remove_player(P1);
        assert_eq!(ship(&world, P2).thrust, DVec3::ZERO, "the departing pilot's thrust is dropped");
        world.set_input(P2, input(Vec3([1.0, 0.0, 0.0]), true, None));
        let s = ship(&world, P2);
        assert_eq!((s.thrust, s.boost, s.mine_target), (DVec3::X, true, None));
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
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false, None));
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
        ship_mut(&mut world, P1).cargo = Tonnes { ice: 12.0, iron: 0.0, platinum: 0.0 };

        world.remove_player(P1);
        assert!(world.ships[&tug].docked);
        steps(&mut world, 1.0);
        assert_eq!(world.ships[&tug].cargo.total(), 0.0);
        assert_eq!(world.mission.delivered.ice, 12.0);
        assert!(world.ships[&tug].position.distance(world.mothership.position) < HULL_RADIUS * 2.0);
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
        ship_mut(&mut world, P2).cargo = Tonnes { ice: 0.0, iron: 7.0, platinum: 0.0 };
        world.remove_player(P2);

        ship_mut(&mut world, P1).cargo = world.mission.required;
        park_at_dock(&mut world, P1);
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::Departing, "the empty tug doesn't hold up the burn");
        let s = &world.ships[&abandoned];
        assert!(s.docked, "it is reeled in for the burn");
        assert_eq!(s.cargo, Tonnes::default());
        assert!((s.delivered.iron - 7.0).abs() < 1e-9, "and its hold delivered");
    }

    #[test]
    fn two_tugs_finishing_one_rock_share_what_was_left() {
        let mut world = world();
        two_solo_tugs(&mut world);
        let rock = nearest_rock(&world, Resource::Iron);
        world.asteroids.get_mut(&rock).unwrap().remaining = 0.05;
        for p in [P1, P2] {
            park_at(&mut world, p, rock);
            world.set_input(p, input(Vec3([0.0; 3]), false, Some(rock)));
        }
        world.step(DT);
        let cut: f64 = world.ships.values().map(|s| s.cargo.iron).sum();
        assert!((cut - 0.05).abs() < 1e-9, "mass is conserved: {cut}");
        assert_eq!(world.ships.values().filter(|s| s.mining == Some(rock)).count(), 1, "only one cut it");
        assert!(!world.asteroids.contains_key(&rock));
        assert_eq!(world.changed.iter().filter(|a| a.id == rock).count(), 1, "reported gone once");
    }

    #[test]
    fn ships_bounce_off_asteroids_and_the_mothership() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        let (centre, radius) = (world.asteroids[&rock].position, world.asteroids[&rock].radius());

        let s = ship_mut(&mut world, P1);
        s.position = centre - DVec3::X * (radius + 10.0);
        world.set_input(P1, input(Vec3([1.0, 0.0, 0.0]), true, None));
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        assert!(s.position.distance(centre) >= radius + SHIP_RADIUS - 1e-6, "ship went inside a rock");

        let s = ship_mut(&mut world, P1);
        s.position = DVec3::new(-100.0, 0.0, 0.0);
        world.set_input(P1, input(Vec3([1.0, 0.0, 0.0]), true, None));
        steps(&mut world, 3.0);
        assert!(ship(&world, P1).position.x <= -(HULL_RADIUS + SHIP_RADIUS) + 1e-6, "ship went through the hull");
    }

    #[test]
    fn mining_fills_the_hold_only_in_range_and_up_to_capacity() {
        let mut world = world();
        world.add_player(P1);
        let rock = biggest_rock(&world, Resource::Ice);
        let before = world.asteroids[&rock].remaining;
        assert!(before > CARGO_CAPACITY);

        // Out of range: nothing happens.
        world.set_input(P1, input(Vec3([0.0; 3]), false, Some(rock)));
        world.step(DT);
        assert_eq!(ship(&world, P1).mining, None);
        assert_eq!(ship(&world, P1).cargo.total(), 0.0);

        park_at(&mut world, P1, rock);
        world.step(DT);
        let snapshot_changes = world.changed.len();
        assert_eq!(ship(&world, P1).mining, Some(rock));
        assert_eq!(snapshot_changes, 1, "the mined rock is reported");
        assert!(ship(&world, P1).cargo.ice > 0.0);
        assert!(world.asteroids[&rock].remaining < before);

        steps(&mut world, 30.0);
        let cargo = ship(&world, P1).cargo;
        assert!((cargo.total() - CARGO_CAPACITY).abs() < 1e-6, "hold should be exactly full, has {cargo:?}");
        assert_eq!(ship(&world, P1).mining, None, "a full hold stops the laser");
        let mined = before - world.asteroids.get(&rock).map_or(0.0, |a| a.remaining);
        assert!((mined - cargo.ice).abs() < 1e-6, "mass is conserved");
    }

    #[test]
    fn a_mined_out_rock_disappears() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Platinum);
        world.asteroids.get_mut(&rock).unwrap().remaining = 1.0;
        park_at(&mut world, P1, rock);
        world.set_input(P1, input(Vec3([0.0; 3]), false, Some(rock)));
        steps(&mut world, 1.0);

        assert!(!world.asteroids.contains_key(&rock));
        assert!((ship(&world, P1).cargo.platinum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn cargo_unloads_at_the_dock_and_counts_toward_the_quota() {
        let mut world = world();
        world.add_player(P1);
        ship_mut(&mut world, P1).cargo = Tonnes { ice: 20.0, iron: 10.0, platinum: 5.0 };

        park_at_dock(&mut world, P1);
        steps(&mut world, 2.0);

        let s = ship(&world, P1);
        assert_eq!(s.cargo.total(), 0.0);
        assert_eq!(s.delivered, Tonnes { ice: 20.0, iron: 10.0, platinum: 5.0 });
        assert_eq!(world.mission.delivered, s.delivered);
        assert_eq!(world.mission.phase, MissionPhase::Mining);
    }

    #[test]
    fn meeting_quotas_recalls_the_crew_then_the_mothership_leaves_and_the_level_restarts() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        two_solo_tugs(&mut world);
        let required = world.mission.required;
        world.take_field_reset();
        let first_rock = *world.asteroids.keys().next().unwrap();

        ship_mut(&mut world, P1).cargo = required;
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
        assert!(ship(&world, P1).position.distance(world.mothership.position) < HULL_RADIUS * 2.0);

        steps(&mut world, COMPLETE_TIME + 0.1);
        assert_eq!(world.mission.phase, MissionPhase::Mining);
        assert!(world.take_field_reset(), "a new level sends a new field");
        assert!(!world.asteroids.contains_key(&first_rock), "the new field has new ids");
        assert_eq!(world.mothership.position, DVec3::ZERO);
        assert!(!ship(&world, P1).docked, "crewed tugs launch again");
        assert_eq!(ship(&world, P1).delivered, Tonnes::default());
    }

    #[test]
    fn recall_times_out_and_reels_everyone_in() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        two_solo_tugs(&mut world);
        ship_mut(&mut world, P1).cargo = world.mission.required;
        park_at_dock(&mut world, P1);
        ship_mut(&mut world, P2).position = DVec3::new(2000.0, 0.0, 0.0);

        ship_mut(&mut world, P2).cargo = Tonnes { ice: 10.0, iron: 0.0, platinum: 0.0 };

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
        ship_mut(&mut world, P1).cargo = world.mission.required;
        park_at_dock(&mut world, P1);
        ship_mut(&mut world, P2).position = DVec3::new(-300.0, 0.0, 0.0);
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::Recall);

        let load = Tonnes { ice: 20.0, iron: 15.0, platinum: 5.0 };
        ship_mut(&mut world, P2).cargo = load;
        park_at_dock(&mut world, P2);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing, "the burn starts the tick it docks");

        assert!(world.ships.values().all(|s| s.cargo == Tonnes::default()), "every hold is emptied");
        assert!((ship(&world, P2).delivered.total() - load.total()).abs() < 1e-9);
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
        world.set_input(player, input(Vec3([0.0, 1.0, 0.0]), boost, None));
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
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), true, None));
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
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false, None));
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

        world.set_input(P1, input(Vec3([0.0; 3]), false, None));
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
            world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), boost, None));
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
        let raw = |thrust: [f64; 3]| input(Vec3(thrust), false, None);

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
