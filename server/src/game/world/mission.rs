//! A stop from start to finish: a fresh belt with the campaign's plan for it,
//! the time the crew spends on station, and the mothership's departure. What
//! the crew does with the burn window in between is window.rs.

use glam::{DQuat, DVec3};

use super::World;
use super::docking::Dock;
use super::harvest::DRONE_SADDLES;
use super::ship::PROPELLANT_CAPACITY;
use super::window::{new_expedition, open_window};
use crate::game::burn_window::BurnWindow;
use crate::game::campaign::Lines;
use crate::game::field::{self, Rng};
use crate::game::harvesters::{Harvest, HarvestConfig};
use crate::game::rocks::{self, Rocks};
use crate::protocol::{DepartureState, MissionPhase, Tonnes, WaitRecord};

const DEPART_TIME: f64 = 14.0;
const DEPART_SPOOL_TIME: f64 = 3.0; // s of drive glow before it moves
const DEPART_ACCEL: f64 = 60.0; // m/s² at full burn
const COMPLETE_TIME: f64 = 25.0;
/// An abandoned expedition starts over after the server has been empty this long.
const EMPTY_RESET_TIME: f64 = 60.0;
/// Rocks' spins and faces draw from their own streams, so neither moves a rock.
const SPIN_SALT: u64 = 0x7370_696E;

/// One stop: where it stands and what it has brought in.
pub(super) struct Mission {
    pub(super) phase: MissionPhase,
    pub(super) elapsed: f64,
    pub(super) timer: Option<f64>,
    /// The day, the votes, and the campaign's plan for the stop.
    pub(super) window: BurnWindow,
    /// Unloaded from the tugs, standard tonnes.
    pub(super) delivered: Tonnes,
    /// What waits brought in besides water, which the harvest's tanks hold.
    pub(super) brought_in: Lines,
    pub(super) propellant_issued: f64,
    /// Nickel-iron the bay has worked into the tugs' repairs, t.
    pub(super) repair_iron: f64,
    pub(super) last_wait: Option<WaitRecord>,
    pub(super) departure: Option<DepartureState>,
}

impl Mission {
    pub(super) fn new(window: BurnWindow) -> Self {
        Self {
            phase: MissionPhase::OnStation,
            elapsed: 0.0,
            timer: None,
            window,
            delivered: Tonnes::default(),
            brought_in: Lines::ZERO,
            propellant_issued: 0.0,
            repair_iron: 0.0,
            last_wait: None,
            departure: None,
        }
    }

    /// Before the departure: tugs launch, holds unload and the stop's time counts.
    pub(super) fn on_station(&self) -> bool {
        self.phase == MissionPhase::OnStation
    }
}

impl World {
    /// Counts the stop's time while anyone is connected, and starts a new
    /// expedition once one has been left empty too long.
    pub(super) fn keep_time(&mut self, dt: f64) {
        if let Some(empty) = &mut self.empty_for {
            *empty += dt;
            let begun = self.mission.elapsed > 0.0 || self.campaign.ledger().history.len() > 1;
            if *empty >= EMPTY_RESET_TIME && begun {
                self.campaign = new_expedition();
                self.start_stop();
            }
        } else if self.mission.on_station() {
            self.mission.elapsed += dt;
        }
    }

    /// The expedition's next stop: a fresh belt, the mothership on station,
    /// holds empty and the window open.
    pub(super) fn start_stop(&mut self) {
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

        self.mission = Mission::new(open_window(&mut self.campaign, self.quota_scale));
        let water_line = HarvestConfig::for_plan(self.mission.window.plan(), self.quota_scale);
        self.harvest = Harvest::new(water_line, self.mothership.to_world(DRONE_SADDLES[0]));
        self.harvest_sent = None;
        // A Meridian that comes late finds the swarm already wider.
        self.spread_belt(self.mission.window.spread());

        for ship in self.ships.values_mut() {
            ship.cargo = Tonnes::default();
            ship.deck.clear();
            ship.haul = Tonnes::default();
            ship.propellant = PROPELLANT_CAPACITY;
            ship.delivered = Tonnes::default();
            ship.thrust = DVec3::ZERO;
            ship.boost = false;
            ship.throttle = 0.0;
            ship.dock = Dock::Docked;
        }
        self.ready_systems(seed);
        self.carry_docked_ships();
        if self.players.is_empty() {
            self.empty_for = Some(0.0);
        }
    }

    /// Starts the burn, with every tug stowed.
    pub(super) fn start_departure(&mut self) {
        self.mission.phase = MissionPhase::Departing;
        self.mission.timer = Some(DEPART_TIME);
    }

    /// Runs the burn window on station, then the departure's clock and drive.
    pub(super) fn advance_mission(&mut self, dt: f64) {
        if self.mission.on_station() {
            self.work_window(dt);
            return;
        }
        let m = &mut self.mission;
        let left = (m.timer.unwrap_or(0.0) - dt).max(0.0);
        m.timer = Some(left);

        let ms = &mut self.mothership;
        let burn_time = if m.phase == MissionPhase::Complete { f64::INFINITY } else { DEPART_TIME - left };
        if burn_time > DEPART_SPOOL_TIME {
            let ramp = ((burn_time - DEPART_SPOOL_TIME) / 4.0).clamp(0.0, 1.0);
            ms.throttle = 1.0 + ramp;
            let forward = ms.orientation * DVec3::NEG_Z;
            ms.velocity += forward * DEPART_ACCEL * ramp * dt;
        } else {
            ms.throttle = burn_time / DEPART_SPOOL_TIME;
        }
        ms.position += ms.velocity * dt;

        if left > 0.0 {
            return;
        }
        if m.phase == MissionPhase::Departing {
            m.phase = MissionPhase::Complete;
            m.timer = Some(COMPLETE_TIME);
        } else {
            self.start_stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::WorldConfig;
    use crate::game::world::test_support::*;
    use crate::protocol::{DockPhase, LeaveReason};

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

    /// Fills every line to its target, and docks everyone.
    fn ready_to_leave(world: &mut World) {
        world.bring_in(Lines { water: 19.6, nickel_iron: 75.0, pgm_ore: 70.0, ..Lines::ZERO });
        for ship in world.ships.values_mut().filter(|s| s.is_crewed()) {
            ship.dock = Dock::Docked;
        }
        world.step(DT);
    }

    #[test]
    fn the_burn_reels_in_an_uncrewed_tug_and_delivers_its_hold() {
        let mut world = world();
        two_solo_tugs(&mut world);
        let abandoned = tug_of(&world, P2);
        ship_mut(&mut world, P2).position = DVec3::new(2000.0, 0.0, 0.0);
        load(&mut world, P2, Tonnes { ice: 0.0, iron: 7.0, platinum: 0.0 });
        world.remove_player(P2);
        ready_to_leave(&mut world);
        assert!(world.vote_leave(P1, true), "the empty tug doesn't hold up the vote");
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing);
        let s = &world.ships[&abandoned];
        assert_eq!(world.mothership.dock_phase(s), DockPhase::Docked);
        assert_eq!(s.cargo, Tonnes::default());
        assert!((s.delivered.iron - 7.0).abs() < 1e-9);
        let iron = world.mission.departure.as_ref().unwrap().lines[1];
        assert!((iron.held - 82.0).abs() < 1e-9 && (iron.surplus - 7.0).abs() < 1e-9, "it counts at the burn");
    }

    #[test]
    fn a_vote_to_leave_burns_out_of_the_belt_and_opens_the_next_stop() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.take_field_reset();
        let first_rock = world.rocks.parents().next().unwrap().0;
        ready_to_leave(&mut world);
        world.vote_leave(P1, true);
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::OnStation, "P2 hasn't agreed");
        world.vote_leave(P2, true);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing);
        assert!(!world.launch(P1), "nobody launches now");

        let start = world.mothership.position;
        steps(&mut world, DEPART_TIME + 0.1);
        assert_eq!(world.mission.phase, MissionPhase::Complete);
        let travelled = world.mothership.position.distance(start);
        assert!(travelled > 500.0, "mothership should have burned away, moved {travelled} m");
        let (berth, _) = world.mothership.berth(ship(&world, P1).tug);
        assert!(ship(&world, P1).position.distance(berth) < 1e-9, "carried along in its berth");

        steps(&mut world, COMPLETE_TIME + 0.1);
        assert_eq!(world.mission.phase, MissionPhase::OnStation);
        assert!(world.mission.departure.is_none());
        assert!(world.take_field_reset(), "a new stop sends a new field");
        assert!(world.rocks.parent(first_rock).is_none(), "the new field has new ids");
        assert_eq!(world.mothership.position, DVec3::ZERO);
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked, "crews start each stop in their berths");
        assert_eq!(ship(&world, P1).delivered, Tonnes::default());
        assert_eq!(world.campaign.ledger().history.len(), 2, "the voyage goes on");
    }

    #[test]
    fn a_window_that_closes_reels_everyone_in() {
        let mut world = world();
        two_solo_tugs(&mut world);
        ready_to_leave(&mut world);
        fly_out(&mut world, P2);
        ship_mut(&mut world, P2).position = DVec3::new(2000.0, 0.0, 0.0);
        load(&mut world, P2, Tonnes { ice: 10.0, iron: 0.0, platinum: 0.0 });
        // The last seconds of the last day, in real time.
        world.mission.window.step(&crate::game::burn_window::Inputs {
            dt: 60.0 * 86_400.0 - 10.0,
            held: Lines::ZERO,
            in_holds: Lines::ZERO,
            crew: &[P1, P2],
            idle: &[],
            docked: false,
            blocked: false,
        });
        steps(&mut world, 12.0);
        assert_eq!(world.mission.phase, MissionPhase::Departing);
        assert_eq!(world.mission.departure.as_ref().unwrap().reason, LeaveReason::WindowClosed);
        assert!(world.ships.values().all(|s| world.mothership.dock_phase(s) == DockPhase::Docked));
        assert!((ship(&world, P2).delivered.ice - 10.0).abs() < 1e-9, "a reeled-in hold is delivered, not lost");
    }

    #[test]
    fn an_abandoned_expedition_starts_over() {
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
        assert!(!world.take_field_reset(), "an untouched expedition isn't reset again");
    }

    #[test]
    fn an_expedition_abandoned_between_stops_starts_over_too() {
        let mut world = world();
        world.add_player(P1);
        ready_to_leave(&mut world);
        world.vote_leave(P1, true);
        world.step(DT);
        world.remove_player(P1);
        steps(&mut world, DEPART_TIME + COMPLETE_TIME + 1.0);
        assert_eq!(world.campaign.ledger().history.len(), 2, "the Meridian arrives without them");
        steps(&mut world, EMPTY_RESET_TIME + 1.0);
        assert_eq!(world.campaign.ledger().history.len(), 1);
    }
}
