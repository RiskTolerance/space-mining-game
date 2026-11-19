//! World state and the per-tick simulation step.
//!
//! The flight model here is a PLACEHOLDER so the pipeline has something to
//! move: thrust → acceleration, exponential drag, ships turn to face their
//! velocity. Replace it once the real design lands.

use std::collections::{BTreeMap, HashMap};

use glam::{DQuat, DVec3};

use crate::protocol::{EntityId, EntityKind, EntityState, PlayerId, ServerMsg, Vec3};

const THRUST_ACCEL: f64 = 40.0; // m/s² at full thrust
const LINEAR_DRAG: f64 = 1.5; // 1/s
const TURN_RATE: f64 = 6.0; // 1/s, how quickly a ship swings to face its velocity
const MIN_TURN_SPEED: f64 = 0.5; // m/s, below this a ship keeps its heading
const SPAWN_RADIUS: f64 = 30.0; // m
const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653; // rad, spreads spawns without an RNG

#[derive(Default)]
pub struct World {
    tick: u32,
    next_entity_id: u32,
    // BTreeMap so snapshots list entities in a stable order.
    ships: BTreeMap<EntityId, Ship>,
    player_ships: HashMap<PlayerId, EntityId>,
}

struct Ship {
    owner: PlayerId,
    position: DVec3,
    velocity: DVec3,
    orientation: DQuat,
    /// World-space, length ≤ 1.
    thrust: DVec3,
}

impl World {
    pub fn player_count(&self) -> usize {
        self.player_ships.len()
    }

    /// Spawns a ship for `player`, replacing any ship they already had.
    pub fn add_player(&mut self, player: PlayerId) -> EntityId {
        let id = EntityId(self.next_entity_id);
        self.next_entity_id += 1;

        let angle = f64::from(id.0) * GOLDEN_ANGLE;
        let ship = Ship {
            owner: player,
            position: DVec3::new(angle.cos(), 0.0, angle.sin()) * SPAWN_RADIUS,
            velocity: DVec3::ZERO,
            orientation: DQuat::IDENTITY,
            thrust: DVec3::ZERO,
        };
        self.ships.insert(id, ship);
        if let Some(old) = self.player_ships.insert(player, id) {
            self.ships.remove(&old);
        }
        id
    }

    pub fn remove_player(&mut self, player: PlayerId) {
        if let Some(id) = self.player_ships.remove(&player) {
            self.ships.remove(&id);
        }
    }

    /// Ignores non-finite input and clamps the magnitude to 1.
    pub fn set_thrust(&mut self, player: PlayerId, thrust: Vec3) {
        let thrust = DVec3::from(thrust);
        if !thrust.is_finite() {
            return;
        }
        let Some(id) = self.player_ships.get(&player) else { return };
        if let Some(ship) = self.ships.get_mut(id) {
            ship.thrust = thrust.clamp_length_max(1.0);
        }
    }

    pub fn step(&mut self, dt: f64) {
        self.tick = self.tick.wrapping_add(1);
        let drag = (-LINEAR_DRAG * dt).exp();
        let turn = 1.0 - (-TURN_RATE * dt).exp();

        for ship in self.ships.values_mut() {
            ship.velocity += ship.thrust * THRUST_ACCEL * dt;
            ship.velocity *= drag;
            ship.position += ship.velocity * dt;

            if ship.velocity.length() > MIN_TURN_SPEED {
                let facing = DQuat::from_rotation_arc(DVec3::NEG_Z, ship.velocity.normalize());
                ship.orientation = ship.orientation.slerp(facing, turn).normalize();
            }
        }
    }

    pub fn snapshot(&self) -> ServerMsg {
        let entities = self
            .ships
            .iter()
            .map(|(&id, ship)| EntityState {
                id,
                kind: EntityKind::Ship,
                owner: Some(ship.owner),
                position: ship.position.into(),
                velocity: ship.velocity.into(),
                orientation: ship.orientation.into(),
            })
            .collect();
        ServerMsg::Snapshot { tick: self.tick, entities }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;
    const P1: PlayerId = PlayerId(1);

    fn ship(world: &World, player: PlayerId) -> &Ship {
        &world.ships[&world.player_ships[&player]]
    }

    #[test]
    fn thrust_moves_ship_and_turns_it_to_face_travel() {
        let mut world = World::default();
        world.add_player(P1);
        let start = ship(&world, P1).position;

        world.set_thrust(P1, Vec3([1.0, 0.0, 0.0]));
        for _ in 0..30 {
            world.step(DT);
        }

        let s = ship(&world, P1);
        assert!(s.position.x > start.x + 1.0, "ship should have moved +X");
        let forward = s.orientation * DVec3::NEG_Z;
        assert!(forward.dot(DVec3::X) > 0.95, "ship should face +X, faces {forward}");
    }

    #[test]
    fn thrust_is_clamped_and_validated() {
        let mut world = World::default();
        world.add_player(P1);

        world.set_thrust(P1, Vec3([10.0, 0.0, 0.0]));
        assert!((ship(&world, P1).thrust.length() - 1.0).abs() < 1e-9);

        world.set_thrust(P1, Vec3([f64::NAN, 0.0, 0.0]));
        assert!(ship(&world, P1).thrust.is_finite(), "NaN input must be ignored");
    }

    #[test]
    fn players_own_exactly_one_ship() {
        let mut world = World::default();
        world.add_player(P1);
        world.add_player(P1);
        assert_eq!(world.ships.len(), 1);

        world.remove_player(P1);
        assert!(world.ships.is_empty());
        assert_eq!(world.player_count(), 0);
    }
}
