//! World state and the per-tick simulation for level 1: the crew flies mining
//! tugs out of the mothership, cuts ice and ore out of the belt, and hauls it
//! back until the mothership's quotas are met. Then everyone boards and the
//! mothership burns out of the belt.
//!
//! The flight model is arcade-Newtonian: thrust plus a little drag so ships
//! settle, and ships turn to put their main drive behind the thrust (so
//! braking is a flip-and-burn).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

use glam::{DMat3, DQuat, DVec3};

use super::field;
use crate::protocol::{
    AsteroidState, EntityId, EntityKind, EntityState, MissionPhase, MissionState, PlayerId, PlayerState, Resource,
    Rules, ServerMsg, Tonnes, Vec3,
};

pub const MAX_PLAYERS: u32 = 4;

// Ships.
const THRUST_ACCEL: f64 = 30.0; // m/s² at full thrust with an empty hold
const BOOST_FACTOR: f64 = 3.0;
const LINEAR_DRAG: f64 = 0.6; // 1/s; top speed is accel / drag (50 m/s, 150 boosting)
const LADEN_PENALTY: f64 = 0.75; // a full hold divides acceleration by 1 + this
const TURN_RATE: f64 = 4.0; // 1/s, how quickly a ship swings onto its new heading
const MIN_THRUST_TO_TURN: f64 = 0.05;
const SHIP_RADIUS: f64 = 6.0; // m, for collisions
const BOUNCE: f64 = 0.3; // share of impact speed kept when hitting something

// Mining and hauling.
const CARGO_CAPACITY: f64 = 60.0; // t
const MINING_RANGE: f64 = 80.0; // m from the asteroid's surface
const DELIVERY_RATE: f64 = 30.0; // t/s unloaded inside the delivery zone
/// Mined-down rocks shrink with their mass, but never below this share of their radius.
const MIN_ROCK_SCALE: f64 = 0.35;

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
/// Where boarded ships ride, inside the cargo bay.
const STOWED_OFFSET: DVec3 = DVec3::new(20.0, 0.0, 20.0);
const DEPART_SPOOL_TIME: f64 = 3.0; // s of drive glow before it moves
const DEPART_ACCEL: f64 = 60.0; // m/s² at full burn

// Mission.
const BASE_QUOTA: Tonnes = Tonnes { ice: 1200.0, iron: 900.0, platinum: 240.0 };
const RECALL_TIME: f64 = 90.0;
const DEPART_TIME: f64 = 14.0;
const COMPLETE_TIME: f64 = 25.0;
/// An abandoned level resets after the server has been empty this long.
const EMPTY_RESET_TIME: f64 = 60.0;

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
    ships: BTreeMap<EntityId, Ship>,
    asteroids: BTreeMap<EntityId, Asteroid>,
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

struct Player {
    slot: u32,
    ship: EntityId,
    cargo: Tonnes,
    delivered: Tonnes,
    /// What the player wants to mine.
    mine_target: Option<EntityId>,
    /// What the laser actually cut this tick.
    mining: Option<EntityId>,
    docked: bool,
}

struct Ship {
    owner: PlayerId,
    position: DVec3,
    velocity: DVec3,
    orientation: DQuat,
    /// World-space, length ≤ 1.
    thrust: DVec3,
    boost: bool,
    throttle: f64,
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
}

impl Asteroid {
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

impl Mothership {
    fn to_world(&self, local: DVec3) -> DVec3 {
        self.position + self.orientation * local
    }

    fn dock_centre(&self) -> DVec3 {
        self.to_world(DOCK_OFFSET)
    }

    /// Where a ship in crew slot `slot` starts: lined up off the cargo bay, facing the belt.
    fn spawn_point(&self, slot: u32) -> (DVec3, DQuat) {
        let offset = DOCK_OFFSET + DVec3::new(25.0, 0.0, (f64::from(slot) - 1.5) * 22.0);
        (self.to_world(offset), self.orientation * DQuat::from_rotation_y(-FRAC_PI_2))
    }

    /// Closest point on the hull's centre line to `point`.
    fn spine_point(&self, point: DVec3) -> DVec3 {
        let axis = self.orientation * DVec3::Z;
        let t = (point - self.position).dot(axis).clamp(-HULL_HALF_SEGMENT, HULL_HALF_SEGMENT);
        self.position + axis * t
    }
}

impl Mission {
    fn new(required: Tonnes) -> Self {
        Self { phase: MissionPhase::Mining, elapsed: 0.0, timer: None, required, delivered: Tonnes::default() }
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
            changed: Vec::new(),
            mission: Mission::new(Tonnes::default()),
            empty_for: Some(0.0),
            field_reset: false,
        };
        world.mothership.id = world.allocate_id();
        world.start_level();
        world
    }

    pub fn rules() -> Rules {
        Rules {
            max_players: MAX_PLAYERS,
            cargo_capacity: CARGO_CAPACITY,
            mining_range: MINING_RANGE,
            dock_offset: DOCK_OFFSET.into(),
            dock_range: DOCK_RANGE,
        }
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    /// Spawns a ship for `player`, replacing any ship they already had.
    /// Returns `None` if every crew slot is taken.
    pub fn add_player(&mut self, player: PlayerId) -> Option<EntityId> {
        self.remove_player(player);
        let slot = (0..MAX_PLAYERS).find(|s| self.players.values().all(|p| p.slot != *s))?;

        let id = self.allocate_id();
        let (position, orientation) = self.mothership.spawn_point(slot);
        self.ships.insert(
            id,
            Ship {
                owner: player,
                position,
                velocity: DVec3::ZERO,
                orientation,
                thrust: DVec3::ZERO,
                boost: false,
                throttle: 0.0,
            },
        );
        self.players.insert(
            player,
            Player {
                slot,
                ship: id,
                cargo: Tonnes::default(),
                delivered: Tonnes::default(),
                mine_target: None,
                mining: None,
                docked: matches!(self.mission.phase, MissionPhase::Departing | MissionPhase::Complete),
            },
        );
        self.empty_for = None;
        Some(id)
    }

    pub fn remove_player(&mut self, player: PlayerId) {
        if let Some(p) = self.players.remove(&player) {
            self.ships.remove(&p.ship);
        }
        if self.players.is_empty() && self.empty_for.is_none() {
            self.empty_for = Some(0.0);
        }
    }

    /// Ignores non-finite thrust and clamps its magnitude to 1.
    pub fn set_input(&mut self, player: PlayerId, thrust: Vec3, boost: bool, mine: Option<EntityId>) {
        let thrust = DVec3::from(thrust);
        let Some(p) = self.players.get_mut(&player) else { return };
        p.mine_target = mine;
        let Some(ship) = self.ships.get_mut(&p.ship) else { return };
        if thrust.is_finite() {
            ship.thrust = thrust.clamp_length_max(1.0);
        }
        ship.boost = boost;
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
        self.advance_mission(dt);
        self.carry_docked_ships();
    }

    pub fn snapshot(&self) -> ServerMsg {
        let ms = &self.mothership;
        let mut entities = vec![EntityState {
            id: ms.id,
            kind: EntityKind::Mothership,
            owner: None,
            position: ms.position.into(),
            velocity: ms.velocity.into(),
            orientation: ms.orientation.into(),
            throttle: ms.throttle,
        }];
        entities.extend(self.ships.iter().map(|(&id, ship)| EntityState {
            id,
            kind: EntityKind::Ship,
            owner: Some(ship.owner),
            position: ship.position.into(),
            velocity: ship.velocity.into(),
            orientation: ship.orientation.into(),
            throttle: ship.throttle,
        }));

        let players = self
            .players
            .iter()
            .map(|(&id, p)| PlayerState {
                id,
                slot: p.slot,
                ship: p.ship,
                cargo: p.cargo,
                delivered: p.delivered,
                mining: p.mining,
                docked: p.docked,
            })
            .collect();

        let m = &self.mission;
        ServerMsg::Snapshot {
            tick: self.tick,
            entities,
            players,
            asteroids: self.changed.clone(),
            mission: MissionState {
                phase: m.phase,
                elapsed: m.elapsed,
                timer: m.timer,
                required: m.required,
                delivered: m.delivered,
            },
        }
    }

    /// Every asteroid, for a client that needs the whole field.
    pub fn field(&self) -> ServerMsg {
        ServerMsg::Field { asteroids: self.asteroids.iter().map(|(&id, a)| a.state(id)).collect() }
    }

    fn allocate_id(&mut self) -> EntityId {
        let id = EntityId(self.next_entity_id);
        self.next_entity_id += 1;
        id
    }

    /// Fresh belt, mothership back on station, everyone's hold empty and quotas reset.
    fn start_level(&mut self) {
        let seed = self.seed;
        self.seed = self.seed.wrapping_add(1);

        self.asteroids.clear();
        for rock in field::generate(seed) {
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

        for p in self.players.values_mut() {
            p.cargo = Tonnes::default();
            p.delivered = Tonnes::default();
            p.mining = None;
            p.docked = false;
            if let Some(ship) = self.ships.get_mut(&p.ship) {
                (ship.position, ship.orientation) = self.mothership.spawn_point(p.slot);
                ship.velocity = DVec3::ZERO;
                ship.throttle = 0.0;
            }
        }
        if self.players.is_empty() {
            self.empty_for = Some(0.0);
        }
        self.field_reset = true;
    }

    fn fly_ships(&mut self, dt: f64) {
        let drag = (-LINEAR_DRAG * dt).exp();
        let turn = 1.0 - (-TURN_RATE * dt).exp();

        for p in self.players.values() {
            if p.docked {
                continue;
            }
            let Some(ship) = self.ships.get_mut(&p.ship) else { continue };

            let load = (p.cargo.total() / CARGO_CAPACITY).clamp(0.0, 1.0);
            let boost = if ship.boost { BOOST_FACTOR } else { 1.0 };
            let accel = THRUST_ACCEL * boost / (1.0 + LADEN_PENALTY * load);
            ship.velocity += ship.thrust * accel * dt;
            ship.velocity *= drag;
            ship.position += ship.velocity * dt;
            ship.throttle = ship.thrust.length() * boost;

            // Point the laser at the rock being mined; otherwise put the drive behind the thrust.
            let target = p.mine_target.and_then(|id| self.asteroids.get(&id)).filter(|rock| {
                ship.position.distance(rock.position) - rock.radius() <= MINING_RANGE + SHIP_RADIUS
            });
            let heading = match target {
                Some(rock) => Some(rock.position - ship.position),
                None if ship.thrust.length() > MIN_THRUST_TO_TURN => Some(ship.thrust),
                None => None,
            };
            if let Some(facing) = heading.and_then(|h| look_rotation(h, ship.orientation)) {
                ship.orientation = ship.orientation.slerp(facing, turn).normalize();
            }

            for rock in self.asteroids.values() {
                push_out(ship, rock.position, rock.radius() + SHIP_RADIUS);
            }
            let spine = self.mothership.spine_point(ship.position);
            push_out(ship, spine, HULL_RADIUS + SHIP_RADIUS);
        }
    }

    fn mine(&mut self, dt: f64) {
        let mut touched = BTreeSet::new();
        for p in self.players.values_mut() {
            p.mining = None;
            if p.docked {
                continue;
            }
            let (Some(target), Some(ship)) = (p.mine_target, self.ships.get(&p.ship)) else { continue };
            let Some(rock) = self.asteroids.get_mut(&target) else { continue };
            let space = CARGO_CAPACITY - p.cargo.total();
            if space <= 1e-9 || ship.position.distance(rock.position) - rock.radius() > MINING_RANGE {
                continue;
            }
            let cut = (mining_rate(rock.resource) * dt).min(rock.remaining).min(space);
            rock.remaining -= cut;
            if rock.remaining < 1e-6 {
                rock.remaining = 0.0;
            }
            p.cargo[rock.resource] += cut;
            p.mining = Some(target);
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

    fn unload(&mut self, dt: f64) {
        if !self.mission.accepts_cargo() {
            return;
        }
        let dock = self.mothership.dock_centre();
        for p in self.players.values_mut() {
            let Some(ship) = self.ships.get(&p.ship) else { continue };
            if p.docked || ship.position.distance(dock) > DOCK_RANGE {
                continue;
            }
            let mut budget = DELIVERY_RATE * dt;
            for r in Resource::ALL {
                let moved = p.cargo[r].min(budget);
                p.cargo[r] -= moved;
                p.delivered[r] += moved;
                self.mission.delivered[r] += moved;
                budget -= moved;
            }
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
                for p in self.players.values_mut() {
                    let Some(ship) = self.ships.get(&p.ship) else { continue };
                    if ship.position.distance(dock) <= DOCK_RANGE {
                        p.docked = true;
                    }
                }
                let aboard = self.players.values().all(|p| p.docked);
                if (aboard && !self.players.is_empty()) || expired {
                    // Anyone still out gets reeled in; nobody is left behind.
                    for p in self.players.values_mut() {
                        p.docked = true;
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

    /// Boarded ships ride along inside the cargo bay.
    fn carry_docked_ships(&mut self) {
        let ms = &self.mothership;
        for p in self.players.values_mut() {
            if !p.docked {
                continue;
            }
            p.mine_target = None;
            if let Some(ship) = self.ships.get_mut(&p.ship) {
                ship.position = ms.to_world(STOWED_OFFSET);
                ship.velocity = ms.velocity;
                ship.orientation = ms.orientation;
                ship.thrust = DVec3::ZERO;
                ship.throttle = 0.0;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;
    const P1: PlayerId = PlayerId(1);
    const P2: PlayerId = PlayerId(2);

    fn world() -> World {
        World::new(WorldConfig { seed: 1, quota_scale: 1.0 })
    }

    fn ship(world: &World, player: PlayerId) -> &Ship {
        &world.ships[&world.players[&player].ship]
    }

    fn ship_mut(world: &mut World, player: PlayerId) -> &mut Ship {
        let id = world.players[&player].ship;
        world.ships.get_mut(&id).unwrap()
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

    /// Parks `player`'s ship just off `rock`'s surface.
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

        world.set_input(P1, Vec3([0.0, 0.0, 1.0]), false, None);
        steps(&mut world, 1.0);

        let s = ship(&world, P1);
        assert!(s.position.z > start.z + 1.0, "ship should have moved +Z");
        let forward = s.orientation * DVec3::NEG_Z;
        assert!(forward.dot(DVec3::Z) > 0.95, "ship should face +Z, faces {forward}");
    }

    #[test]
    fn boost_goes_faster_and_cargo_slows_you_down() {
        let speed_after = |boost: bool, cargo: f64| {
            let mut world = world();
            world.add_player(P1);
            world.players.get_mut(&P1).unwrap().cargo.iron = cargo;
            world.set_input(P1, Vec3([0.0, 1.0, 0.0]), boost, None);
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

        world.set_input(P1, Vec3([10.0, 0.0, 0.0]), false, None);
        assert!((ship(&world, P1).thrust.length() - 1.0).abs() < 1e-9);

        world.set_input(P1, Vec3([f64::NAN, 0.0, 0.0]), false, None);
        assert!(ship(&world, P1).thrust.is_finite(), "NaN input must be ignored");
    }

    #[test]
    fn players_own_exactly_one_ship_and_the_crew_is_capped() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P1);
        assert_eq!(world.ships.len(), 1);

        for i in 2..=MAX_PLAYERS {
            assert!(world.add_player(PlayerId(i)).is_some());
        }
        assert!(world.add_player(PlayerId(99)).is_none(), "fifth player should be turned away");
        let mut slots: Vec<_> = world.players.values().map(|p| p.slot).collect();
        slots.sort_unstable();
        assert_eq!(slots, (0..MAX_PLAYERS).collect::<Vec<_>>());

        // A freed slot is reused.
        world.remove_player(P2);
        assert!(world.add_player(PlayerId(99)).is_some());
        assert_eq!(world.players[&PlayerId(99)].slot, 1);

        world.remove_player(P1);
        assert_eq!(world.player_count(), MAX_PLAYERS as usize - 1);
    }

    #[test]
    fn ships_bounce_off_asteroids_and_the_mothership() {
        let mut world = world();
        world.add_player(P1);
        let rock = nearest_rock(&world, Resource::Ice);
        let (centre, radius) = (world.asteroids[&rock].position, world.asteroids[&rock].radius());

        let s = ship_mut(&mut world, P1);
        s.position = centre - DVec3::X * (radius + 10.0);
        world.set_input(P1, Vec3([1.0, 0.0, 0.0]), true, None);
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        assert!(s.position.distance(centre) >= radius + SHIP_RADIUS - 1e-6, "ship went inside a rock");

        let s = ship_mut(&mut world, P1);
        s.position = DVec3::new(-100.0, 0.0, 0.0);
        world.set_input(P1, Vec3([1.0, 0.0, 0.0]), true, None);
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
        world.set_input(P1, Vec3([0.0; 3]), false, Some(rock));
        world.step(DT);
        assert_eq!(world.players[&P1].mining, None);
        assert_eq!(world.players[&P1].cargo.total(), 0.0);

        park_at(&mut world, P1, rock);
        world.step(DT);
        let snapshot_changes = world.changed.len();
        assert_eq!(world.players[&P1].mining, Some(rock));
        assert_eq!(snapshot_changes, 1, "the mined rock is reported");
        assert!(world.players[&P1].cargo.ice > 0.0);
        assert!(world.asteroids[&rock].remaining < before);

        steps(&mut world, 30.0);
        let cargo = world.players[&P1].cargo;
        assert!((cargo.total() - CARGO_CAPACITY).abs() < 1e-6, "hold should be exactly full, has {cargo:?}");
        assert_eq!(world.players[&P1].mining, None, "a full hold stops the laser");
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
        world.set_input(P1, Vec3([0.0; 3]), false, Some(rock));
        steps(&mut world, 1.0);

        assert!(!world.asteroids.contains_key(&rock));
        assert!((world.players[&P1].cargo.platinum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn cargo_unloads_at_the_dock_and_counts_toward_the_quota() {
        let mut world = world();
        world.add_player(P1);
        world.players.get_mut(&P1).unwrap().cargo = Tonnes { ice: 20.0, iron: 10.0, platinum: 5.0 };

        park_at_dock(&mut world, P1);
        steps(&mut world, 2.0);

        let p = &world.players[&P1];
        assert_eq!(p.cargo.total(), 0.0);
        assert_eq!(p.delivered, Tonnes { ice: 20.0, iron: 10.0, platinum: 5.0 });
        assert_eq!(world.mission.delivered, p.delivered);
        assert_eq!(world.mission.phase, MissionPhase::Mining);
    }

    #[test]
    fn meeting_quotas_recalls_the_crew_then_the_mothership_leaves_and_the_level_restarts() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        world.add_player(P1);
        world.add_player(P2);
        let required = world.mission.required;
        world.take_field_reset();
        let first_rock = *world.asteroids.keys().next().unwrap();

        world.players.get_mut(&P1).unwrap().cargo = required;
        park_at_dock(&mut world, P1);
        ship_mut(&mut world, P2).position = DVec3::new(-300.0, 0.0, 0.0);
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::Recall);
        assert!(world.players[&P1].docked, "a ship in the zone during recall is aboard");
        assert!(!world.players[&P2].docked);

        park_at_dock(&mut world, P2);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing, "everyone aboard: leave");

        let start = world.mothership.position;
        steps(&mut world, DEPART_TIME + 0.1);
        assert_eq!(world.mission.phase, MissionPhase::Complete);
        let travelled = world.mothership.position.distance(start);
        assert!(travelled > 500.0, "mothership should have burned away, moved {travelled} m");
        assert!(ship(&world, P1).position.distance(world.mothership.to_world(STOWED_OFFSET)) < 1e-6);

        steps(&mut world, COMPLETE_TIME + 0.1);
        assert_eq!(world.mission.phase, MissionPhase::Mining);
        assert!(world.take_field_reset(), "a new level sends a new field");
        assert!(!world.asteroids.contains_key(&first_rock), "the new field has new ids");
        assert_eq!(world.mothership.position, DVec3::ZERO);
        assert!(!world.players[&P1].docked);
        assert_eq!(world.players[&P1].delivered, Tonnes::default());
    }

    #[test]
    fn recall_times_out_and_reels_everyone_in() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.01 });
        world.add_player(P1);
        world.add_player(P2);
        world.players.get_mut(&P1).unwrap().cargo = world.mission.required;
        park_at_dock(&mut world, P1);
        ship_mut(&mut world, P2).position = DVec3::new(2000.0, 0.0, 0.0);

        steps(&mut world, RECALL_TIME + 1.5);
        assert_eq!(world.mission.phase, MissionPhase::Departing);
        assert!(world.players.values().all(|p| p.docked));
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
