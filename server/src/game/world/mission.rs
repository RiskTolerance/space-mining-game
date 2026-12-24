//! A level from start to finish: a fresh belt and its quotas, the recall once
//! they're met, and the mothership's departure.

use glam::{DQuat, DVec3};

use super::World;
use super::docking::Dock;
use super::ship::PROPELLANT_CAPACITY;
use crate::game::field::{self, Rng};
use crate::game::rocks::{self, Rocks};
use crate::protocol::{DockPhase, MissionPhase, MissionState, Resource, Tonnes};

const BASE_QUOTA: Tonnes = Tonnes { ice: 1200.0, iron: 900.0, platinum: 240.0 };
const RECALL_TIME: f64 = 90.0;
const DEPART_TIME: f64 = 14.0;
const DEPART_SPOOL_TIME: f64 = 3.0; // s of drive glow before it moves
const DEPART_ACCEL: f64 = 60.0; // m/s² at full burn
const COMPLETE_TIME: f64 = 25.0;
/// An abandoned level resets after the server has been empty this long.
const EMPTY_RESET_TIME: f64 = 60.0;
/// Rocks' spins and faces draw from their own streams, so neither moves a rock.
const SPIN_SALT: u64 = 0x7370_696E;

pub(super) struct Mission {
    pub(super) phase: MissionPhase,
    pub(super) elapsed: f64,
    pub(super) timer: Option<f64>,
    pub(super) required: Tonnes,
    pub(super) delivered: Tonnes,
    pub(super) propellant_issued: f64,
}

impl Mission {
    pub(super) fn new(required: Tonnes) -> Self {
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

    /// Before the departure: tugs launch, holds unload and the level's time counts.
    pub(super) fn on_station(&self) -> bool {
        matches!(self.phase, MissionPhase::Mining | MissionPhase::Recall)
    }

    pub(super) fn state(&self) -> MissionState {
        MissionState {
            phase: self.phase,
            elapsed: self.elapsed,
            timer: self.timer,
            required: self.required,
            delivered: self.delivered,
            propellant_issued: self.propellant_issued,
        }
    }
}

impl World {
    /// Counts the level's time while anyone is connected, and resets a level
    /// left empty too long.
    pub(super) fn keep_time(&mut self, dt: f64) {
        if let Some(empty) = &mut self.empty_for {
            *empty += dt;
            if *empty >= EMPTY_RESET_TIME && self.mission.elapsed > 0.0 {
                self.start_level();
            }
        } else if self.mission.on_station() {
            self.mission.elapsed += dt;
        }
    }

    /// Fresh belt, mothership back on station, holds empty and quotas reset.
    pub(super) fn start_level(&mut self) {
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
            ship.deck.clear();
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
            ship.dock = Dock::Docked;
        }
        self.carry_docked_ships();
        if self.players.is_empty() {
            self.empty_for = Some(0.0);
        }
        self.scans_changed.extend(self.ships.keys().copied());
        self.field_reset = true;
    }

    pub(super) fn advance_mission(&mut self, dt: f64) {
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
                // Only crewed tugs are waited for; an empty one can't fly
                // itself home. The delivery zone is near enough: the tug
                // needn't be in its berth.
                let ms = &self.mothership;
                let aboard = self.ships.values().filter(|s| s.is_crewed()).all(|s| ms.dock_phase(s) != DockPhase::Out);
                if (aboard && !self.players.is_empty()) || expired {
                    // Anyone still out gets reeled in; nobody is left behind.
                    // Unloading stops once the burn starts, so whatever is
                    // still in a hold is delivered now rather than lost.
                    for ship in self.ships.values_mut() {
                        ship.dock = Dock::Docked;
                        for r in Resource::ALL {
                            ship.delivered[r] += ship.haul[r];
                            m.delivered[r] += ship.haul[r];
                        }
                        ship.cargo = Tonnes::default();
                        ship.deck.clear();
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::WorldConfig;
    use crate::game::world::test_support::*;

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
        assert_eq!(world.mothership.dock_phase(s), DockPhase::Docked, "it is reeled in for the burn");
        assert_eq!(s.cargo, Tonnes::default());
        assert!((s.delivered.iron - 7.0).abs() < 1e-9, "and its hold delivered");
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
        assert_eq!(dock_phase(&world, P1), DockPhase::Alongside);
        assert_eq!(dock_phase(&world, P2), DockPhase::Out);
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::Recall, "the recall waits for the tug that's out");

        park_at_dock(&mut world, P2);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing, "a tug in the zone is near enough: leave");
        assert_eq!((dock_phase(&world, P1), dock_phase(&world, P2)), (DockPhase::Docked, DockPhase::Docked));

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
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked, "crews start each level in their berths");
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
        assert!(world.ships.values().all(|s| world.mothership.dock_phase(s) == DockPhase::Docked));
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
}
