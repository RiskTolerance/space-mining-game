//! The Meridian's cargo bay: the delivery zone round it, the berths tugs are
//! stowed in, unloading and refuelling. The berths, the zone and the launch
//! points come from the game model (meridian.rs).

use glam::{DQuat, DVec3};

use super::ship::{PROPELLANT_CAPACITY, Ship};
use super::{Mothership, World};
use crate::game::meridian::LAYOUT;
use crate::protocol::Resource;

/// Tonnes per second the mothership pumps into a tug in the delivery zone.
const REFUEL_RATE: f64 = 6.0;
const DELIVERY_RATE: f64 = 30.0; // t/s unloaded inside the delivery zone

impl Mothership {
    pub(super) fn dock_centre(&self) -> DVec3 {
        self.to_world(LAYOUT.dock_centre)
    }

    /// Where tug number `tug` launches: at the delivery zone's edge, facing the belt.
    pub(super) fn launch_point(&self, tug: u32) -> (DVec3, DQuat) {
        let pose = LAYOUT.launch(tug);
        (self.to_world(pose.position), self.orientation * pose.orientation)
    }

    /// Where tug number `tug` rides when stowed: its berth in the ventral bay.
    pub(super) fn berth(&self, tug: u32) -> (DVec3, DQuat) {
        let pose = LAYOUT.berth(tug);
        (self.to_world(pose.position), self.orientation * pose.orientation)
    }

    /// Stowed tugs or ones inside the delivery zone: close enough to change crew.
    pub(super) fn has_alongside(&self, ship: &Ship) -> bool {
        ship.docked || ship.position.distance(self.dock_centre()) <= LAYOUT.dock_range
    }
}

impl World {
    /// Empties holds into the mothership: tugs in the delivery zone, and
    /// stowed ones (which ride inside the cargo bay).
    pub(super) fn unload(&mut self, dt: f64) {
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
    pub(super) fn refuel(&mut self, dt: f64) {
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

    /// Stowed tugs ride along in their berths in the ventral bay.
    pub(super) fn carry_docked_ships(&mut self) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::WorldConfig;
    use crate::game::world::test_support::*;
    use crate::protocol::{MissionPhase, Tonnes};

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
    fn tugs_refuel_at_the_mothership_and_it_keeps_count() {
        let mut world = world();
        world.add_player(P1);
        ship_mut(&mut world, P1).propellant = 3.0;
        park_at_dock(&mut world, P1);
        steps(&mut world, 4.0);
        assert_eq!(ship(&world, P1).propellant, PROPELLANT_CAPACITY);
        assert!((world.mission.propellant_issued - (PROPELLANT_CAPACITY - 3.0)).abs() < 1e-9);
    }
}
