//! A stop from start to finish: a fresh belt with the campaign's plan for it,
//! the time the crew spends on station, and the mothership's departure. What
//! the crew does with the burn window in between is window.rs.

use glam::{DQuat, DVec3};

use super::World;
use super::docking::Dock;
use super::harvest::DRONE_SADDLES;
use super::window::{STOP, begin_stop, new_expedition};
use crate::game::burn_window::BurnWindow;
use crate::game::campaign::{Lines, Phase, StagePlan};
use crate::game::field::{self, Rng};
use crate::game::harvesters::{Harvest, HarvestConfig};
use crate::game::rocks::{self, Rocks};
use crate::protocol::{DepartureState, MissionPhase, Tonnes, WaitRecord};

const DEPART_TIME: f64 = 14.0;
const DEPART_SPOOL_TIME: f64 = 3.0; // s of drive glow before it moves
const DEPART_ACCEL: f64 = 60.0; // m/s² at full burn
const COMPLETE_TIME: f64 = 25.0;
/// The world stands still once the server has been empty this long: time for a
/// tug left out in the belt to brake, and for a departure to reach the shop.
const EMPTY_PAUSE_TIME: f64 = 60.0;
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
    /// Counts the stop's time while anyone is connected. Returns whether the
    /// world stands still: nobody has been connected for a while, and the
    /// expedition waits as it is for someone to join.
    pub(super) fn keep_time(&mut self, dt: f64) -> bool {
        if let Some(empty) = &mut self.empty_for {
            *empty += dt;
            return *empty >= EMPTY_PAUSE_TIME;
        }
        if self.mission.on_station() {
            self.mission.elapsed += dt;
        }
        false
    }

    /// The Meridian arrives at the expedition's next stop, or a new
    /// expedition's first if the last one has ended.
    pub(super) fn start_stop(&mut self) {
        if self.campaign.phase() != Phase::Shop {
            self.renew_campaign();
        }
        self.campaign.visit(STOP);
        let plan = begin_stop(&mut self.campaign, self.quota_scale);
        self.set_up_stop(plan);
    }

    /// Puts a new voyage in the campaign's place, on the server's own
    /// `QUOTA_SCALE`. An expedition from a save kept the scale it began with.
    pub(super) fn renew_campaign(&mut self) {
        self.campaign = new_expedition();
        self.quota_scale = self.next_quota_scale;
    }

    /// The start of the stop `plan` describes: a fresh belt, the mothership on
    /// station, holds empty and the window open.
    pub(super) fn set_up_stop(&mut self, plan: StagePlan) {
        let seed = self.seed;
        self.seed = self.seed.wrapping_add(1);

        self.clear_space();
        let rocks = field::generate(seed);
        self.landmarks = field::landmarks(seed, &rocks);
        self.rocks = Rocks::new(rocks::swarm_around(&rocks));
        let mut spin = Rng::new(seed ^ SPIN_SALT);
        for rock in &rocks {
            let id = self.allocate_id();
            self.rocks.add_parent(id, rocks::parent_from(id, rock, &mut spin));
        }

        self.lay_water_line(&plan);
        self.mission = Mission::new(BurnWindow::new(plan));
        self.start_vote.clear();
        self.renew_vote.clear();
        self.known.stop_is_over();
        // A Meridian that comes late finds the swarm already wider.
        self.spread_belt(self.mission.window.spread());
        self.berth_tugs();
        self.ready_systems(seed);
        self.campaign_changed();
    }

    /// The water line for the stop `plan` describes: every drone in its cell,
    /// no face cracked, and in the tanks what the Meridian arrives with.
    pub(super) fn lay_water_line(&mut self, plan: &StagePlan) {
        let config = HarvestConfig::for_plan(plan, self.quota_scale);
        self.harvest = Harvest::new(config, self.mothership.to_world(DRONE_SADDLES[0]));
        self.harvest_sent = None;
    }

    /// Leaves nothing around the mothership, which rests at the origin. The
    /// client gets the emptied field, or the next one if it follows at once.
    pub(super) fn clear_space(&mut self) {
        self.rocks = Rocks::new(rocks::swarm_around(&[]));
        self.landmarks.clear();
        self.events.clear();
        self.changed.clear();
        self.drop_scans();
        self.field_reset = true;

        let ms = &mut self.mothership;
        ms.position = DVec3::ZERO;
        ms.velocity = DVec3::ZERO;
        ms.orientation = DQuat::IDENTITY;
        ms.throttle = 0.0;
    }

    /// Both tugs in their berths, empty, fuelled and fitted out.
    pub(super) fn berth_tugs(&mut self) {
        self.fit_out();
        for ship in self.ships.values_mut() {
            ship.cargo = Tonnes::default();
            ship.deck.clear();
            ship.haul = Tonnes::default();
            ship.fill_tanks();
            ship.delivered = Tonnes::default();
            ship.unloaded = Tonnes::default();
            ship.thrust = DVec3::ZERO;
            ship.boost = false;
            ship.throttle = 0.0;
            ship.dock = Dock::Docked;
        }
        self.carry_docked_ships();
    }

    /// Starts the burn, with every tug stowed.
    pub(super) fn start_departure(&mut self) {
        self.mission.phase = MissionPhase::Departing;
        self.mission.timer = Some(DEPART_TIME);
    }

    /// Runs the burn window on station, then the departure's clock and drive,
    /// then the shop.
    pub(super) fn advance_mission(&mut self, dt: f64) {
        if self.mission.on_station() {
            self.work_window(dt);
        }
        if matches!(self.mission.phase, MissionPhase::OnStation | MissionPhase::Shop) {
            self.count_votes(dt);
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
            self.open_shop();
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
    fn a_vote_to_leave_burns_out_of_the_belt_to_the_shop_and_then_the_next_stop() {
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
        assert_eq!(world.mission.phase, MissionPhase::Shop);
        assert!(world.mission.departure.is_some(), "the crew can still look back at the last stop");
        assert!(world.take_field_reset() && world.rocks.parents().next().is_none(), "the belt is far behind");
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked);
        assert!(!world.launch(P1), "nobody launches on the leg");
        steps(&mut world, 30.0);
        assert_eq!((world.mission.phase, world.mission.window.day()), (MissionPhase::Shop, 0.0), "the shop waits");

        assert!(world.vote_start(P1, true) && world.vote_start(P2, true));
        world.step(DT);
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
    fn an_empty_server_stands_still_and_keeps_the_expedition() {
        let mut world = world();
        world.add_player(P1);
        ready_to_leave(&mut world);
        steps(&mut world, 5.0);
        world.propose_wait(P1, 3.0);
        world.step(DT);
        world.remove_player(P1);
        steps(&mut world, EMPTY_PAUSE_TIME + 1.0);
        let (elapsed, held, campaign) = (world.mission.elapsed, world.held(), world.campaign.clone());
        steps(&mut world, 600.0);
        assert_eq!((world.mission.elapsed, world.held()), (elapsed, held));
        assert_eq!(world.campaign, campaign, "ten minutes alone change nothing");

        world.add_player(P2);
        steps(&mut world, 1.0);
        assert!(world.mission.elapsed > elapsed, "the stop goes on when someone joins");
        assert!(world.mission.window.day() > 3.0, "on the day it had reached");
    }

    #[test]
    fn a_crew_that_drops_out_during_the_burn_comes_back_to_the_shop() {
        let mut world = world();
        world.add_player(P1);
        ready_to_leave(&mut world);
        world.vote_leave(P1, true);
        world.step(DT);
        world.remove_player(P1);
        steps(&mut world, 600.0);
        assert_eq!(world.mission.phase, MissionPhase::Shop);
        assert_eq!(world.campaign.ledger().history.len(), 1, "the next stop waits for a crew");
        world.add_player(P1);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Shop);
        assert!(world.vote_start(P1, true));
        world.step(DT);
        assert!(world.mission.on_station());
        assert_eq!(world.campaign.ledger().history.len(), 2);
    }
}
