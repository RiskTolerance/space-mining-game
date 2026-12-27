//! The Meridian's bay: docking, launching, unloading and refuelling.
//!
//! There is no dock button. A pilot flies to the bay, and the tug's own berth
//! catches the tug once it's slow enough and its nose or tail is in the bay's
//! mouth. The berth then draws the tug in from whatever attitude it came in at,
//! turning its nose to point out of the mouth (berthing.rs). A docked tug stays
//! until its pilot launches: the berth lets go with a gentle push straight out,
//! and leaves the tug alone until it's out of the bay or its pilot turns back.
//! A berth never catches a tug whose pilot is thrusting out of the bay.
//!
//! The berths and the delivery zone come from the game model (meridian.rs).

use glam::{DQuat, DVec3};

use super::berthing::{Berthing, Motion};
use super::contact::{HULL_ENDS, HULL_SLACK};
use super::ship::Ship;
use super::turning::Steering;
use super::{Mothership, World};
use crate::game::burn_window::TONNES_PER_KILOTONNE;
use crate::game::meridian::{LAYOUT, Pose};
use crate::protocol::{DockPhase, EntityId, PlayerId, Resource, Seat, ServerMsg};

/// A tug this near its berth is in the bay whichever way it lies, m. The bay's
/// mouth is about 15 m from the berths.
const BERTH_RANGE: f64 = 13.0;
/// The room round each berth up to the bay's mouth, from corner to corner in
/// the berth's frame (up off its floor, nose out), m. The two berths' rooms meet.
const ROOM: [DVec3; 2] = [DVec3::new(-11.0, -3.0, -17.0), DVec3::new(11.0, 12.0, 12.0)];
/// The same room carried on over the guide booms, which run out of the mouth
/// below the tugs' path, to just past the bar across their far end.
const OVER_BOOMS: [DVec3; 2] = [DVec3::new(-11.0, -8.0, -34.0), DVec3::new(11.0, 12.0, 12.0)];
/// A berth catches a tug slower than this, relative to the Meridian, m/s. The
/// flight computer gets there within a moment of the pilot letting go.
pub(super) const BERTH_SPEED: f64 = 5.0;
/// Speed of the push that launches a tug, m/s.
const LAUNCH_SPEED: f64 = 4.0;
/// A launched tug drifts on its push until its flight computer stops it this
/// far from its berth, m: its tail is past the guide booms that reach 15 m out
/// of the bay's mouth, so it can turn and fly off any way.
const LAUNCH_RUN: f64 = 46.0;
/// A launched tug that its pilot thrusts back into the bay has turned back once
/// it moves inwards faster than this, m/s: the berth may catch it again.
const TURNED_BACK: f64 = 0.5;
/// A pilot is thrusting into or out of the bay within 60° of straight in or
/// out: the cosine.
const MEANT: f64 = 0.5;
/// While the other tug flies within `CLOSE_BY` metres it may be in every way
/// in, so a berth looks for one only every `LOOK_AGAIN` ticks.
const CLOSE_BY: f64 = 80.0;
/// About how long a tug near the bay goes on after its pilot lets go, s.
const STOPS_IN: f64 = 0.5;
const LOOK_AGAIN: u32 = 8;
/// Tonnes per second the mothership pumps into a tug at the mothership.
const REFUEL_RATE: f64 = 6.0;
const DELIVERY_RATE: f64 = 30.0; // t/s unloaded at the mothership

/// What a tug's berth is doing with the tug.
pub(super) enum Dock {
    /// Flying. The tug's berth catches it if it comes into the bay slowly.
    Free,
    /// Flying, launched but not yet `LAUNCH_RUN` from its berth: the berth
    /// doesn't catch the tug again unless its pilot turns back.
    Leaving,
    /// Caught: the berth is drawing the tug in. Nobody flies it.
    Berthing(Box<Berthing>),
    /// The tug is in its berth, carried by the mothership.
    Docked,
}

impl Ship {
    /// Whether the mothership holds the tug: in its berth, or being drawn into it.
    pub(super) fn held(&self) -> bool {
        matches!(self.dock, Dock::Berthing(_) | Dock::Docked)
    }

    /// Whether the pilot is thrusting more or less along `way`, a unit vector.
    fn thrusts_along(&self, way: DVec3) -> bool {
        self.thrust.dot(way) > MEANT * self.thrust.length()
    }

    /// Drops what the pilot was asking of the tug and what a launch left it with.
    fn let_go_of_the_stick(&mut self) {
        self.thrust = DVec3::ZERO;
        self.steering.stop();
        self.boost = false;
        self.throttle = 0.0;
        self.drift = None;
        self.hull_slack = 0.0;
    }
}

impl Mothership {
    pub(super) fn dock_centre(&self) -> DVec3 {
        self.to_world(LAYOUT.dock_centre)
    }

    /// Where tug number `tug` docks: its berth in the ventral bay.
    pub(super) fn berth(&self, tug: u32) -> (DVec3, DQuat) {
        let pose = LAYOUT.berth(tug);
        (self.to_world(pose.position), self.orientation * pose.orientation)
    }

    /// `ship`'s pose in the Meridian's frame.
    pub(super) fn local(&self, ship: &Ship) -> Pose {
        let to_local = self.orientation.inverse();
        Pose { position: to_local * (ship.position - self.position), orientation: to_local * ship.orientation }
    }

    /// Whether `ship` is at least partly in the bay: near its berth, or with its
    /// nose or tail in the room round either berth.
    fn in_bay(&self, ship: &Ship) -> bool {
        ship.position.distance(self.berth(ship.tug).0) <= BERTH_RANGE || self.has_end_in(ship, ROOM)
    }

    /// Whether `ship`'s nose or tail is in `room` at either berth, its corners
    /// in the berth's frame.
    fn has_end_in(&self, ship: &Ship, room: [DVec3; 2]) -> bool {
        let tug = self.local(ship);
        LAYOUT.berths.iter().any(|berth| {
            HULL_ENDS.iter().any(|&end| {
                let at = tug.position + tug.orientation * end - berth.position;
                let at = berth.orientation.inverse() * at;
                at.cmpge(room[0]).all() && at.cmple(room[1]).all()
            })
        })
    }

    /// Where `ship` is with the mothership.
    pub(super) fn dock_phase(&self, ship: &Ship) -> DockPhase {
        match ship.dock {
            Dock::Docked => DockPhase::Docked,
            Dock::Berthing(_) => DockPhase::Berthing,
            Dock::Free | Dock::Leaving if ship.position.distance(self.dock_centre()) <= LAYOUT.dock_range => {
                DockPhase::Alongside
            }
            Dock::Free | Dock::Leaving => DockPhase::Out,
        }
    }
}

impl World {
    /// Releases `player`'s docked tug with a gentle push straight out of the
    /// bay, its nose already that way, if they work the pilot's controls and
    /// the Meridian isn't leaving. A pilot whose lane the other tug is being
    /// drawn in across is told so, and stays docked. Returns whether the tug
    /// launched.
    pub fn launch(&mut self, player: PlayerId) -> bool {
        let Some(p) = self.players.get(&player) else { return false };
        let Some(ship) = self.ships.get(&p.ship) else { return false };
        if !matches!(ship.dock, Dock::Docked) || !ship.controls(player, Seat::Pilot) || !self.mission.on_station() {
            return false;
        }
        if let Some(by) = self.in_the_lane(ship.tug) {
            self.private.outbox.push((player, ServerMsg::LaunchRefused { by }));
            return false;
        }
        let ship = self.ships.get_mut(&p.ship).expect("the player's tug");
        (ship.position, ship.orientation) = self.mothership.berth(ship.tug);
        ship.velocity = self.mothership.velocity + ship.orientation * DVec3::NEG_Z * LAUNCH_SPEED;
        ship.let_go_of_the_stick();
        ship.drift = Some(ship.velocity);
        ship.hull_slack = HULL_SLACK;
        ship.steering = Steering::default();
        ship.dock = Dock::Leaving;
        true
    }

    /// The tug that its berth is drawing in across the lane that tug number
    /// `tug` would launch along now, if there is one.
    fn in_the_lane(&self, tug: u32) -> Option<EntityId> {
        let berth = LAYOUT.berth(tug);
        let launched = |time: f64| {
            let out = (LAUNCH_SPEED * time).min(LAUNCH_RUN);
            Pose { position: berth.position + berth.orientation * DVec3::NEG_Z * out, ..berth }
        };
        self.ships.iter().find_map(|(&id, ship)| match &ship.dock {
            Dock::Berthing(way) if ship.tug != tug && way.crowding(launched, 0.0) > 0.0 => Some(id),
            _ => None,
        })
    }

    /// Runs the berths for a tick: each catches its own tug when a crew
    /// brings it in, and draws in the one it has caught.
    pub(super) fn work_berths(&mut self, dt: f64) {
        for id in self.ships.keys().copied().collect::<Vec<_>>() {
            if let Some(way) = self.catch(id) {
                self.ships.get_mut(&id).expect("a tug").dock = Dock::Berthing(Box::new(way));
            }
        }
        let ms = &self.mothership;
        for ship in self.ships.values_mut() {
            let (berth, facing) = ms.berth(ship.tug);
            let out = facing * DVec3::NEG_Z;
            let clear = ship.position.distance(berth) > LAUNCH_RUN;
            if clear {
                ship.drift = None;
            }
            let turned_back = (ship.velocity - ms.velocity).dot(out) < -TURNED_BACK && ship.thrusts_along(-out);
            if matches!(ship.dock, Dock::Leaving) && (turned_back || clear) {
                ship.dock = Dock::Free;
            }

            let Dock::Berthing(way) = &mut ship.dock else { continue };
            let (pose, velocity, there) = way.draw_in(dt);
            ship.position = ms.to_world(pose.position);
            ship.orientation = ms.orientation * pose.orientation;
            ship.velocity = ms.velocity + ms.orientation * velocity;
            ship.let_go_of_the_stick();
            if there {
                ship.dock = Dock::Docked;
            }
        }
    }

    /// The way into its berth for tug `id`, if the berth catches the tug this
    /// tick: the tug is crewed, slow and at least partly in the bay, its pilot
    /// isn't on the way out, and the other tug leaves it a way in. The berth
    /// also takes a tug that the guide booms hold up while its pilot thrusts
    /// inwards: one lying across the berth's own attitude doesn't fit over them.
    fn catch(&self, id: EntityId) -> Option<Berthing> {
        let (ms, ship) = (&self.mothership, &self.ships[&id]);
        let velocity = ship.velocity - ms.velocity;
        let out = ms.berth(ship.tug).1 * DVec3::NEG_Z;
        let held_up = || ship.strikes.in_touch() && ship.thrusts_along(-out) && ms.has_end_in(ship, OVER_BOOMS);
        if !matches!(ship.dock, Dock::Free)
            || !ship.is_crewed()
            || velocity.length() >= BERTH_SPEED
            || ship.thrusts_along(out)
            || !(ms.in_bay(ship) || held_up())
        {
            return None;
        }
        let other = self.ships.iter().find(|&(&other, _)| other != id).map(|(_, other)| other);
        let close =
            |other: &Ship| !matches!(other.dock, Dock::Docked) && other.position.distance(ship.position) < CLOSE_BY;
        if other.is_some_and(close) && !self.tick.is_multiple_of(LOOK_AGAIN) {
            return None;
        }

        let to_local = ms.orientation.inverse();
        let (own, others) = (LAYOUT.berth(ship.tug), LAYOUT.berth(ship.tug + 1));
        let aside = (own.position - others.position).normalize_or_zero();
        let motion = Motion { velocity: to_local * velocity, turning: ship.jets.turn_rate() };
        let plan = |other: &[&dyn Fn(f64) -> Pose], it_stays| {
            Berthing::plan(ms.local(ship), motion, own, aside, other, it_stays)
        };
        match other.map(|other| (other, &other.dock)) {
            None => plan(&[], false),
            Some((_, Dock::Docked)) => plan(&[&|_| others], true),
            Some((_, Dock::Berthing(way))) => plan(&[&|time| way.ahead(time)], false),
            Some((other, Dock::Free | Dock::Leaving)) => {
                // Its pilot may fly on, or let go and stop.
                let Pose { position, orientation } = ms.local(other);
                let velocity = to_local * (other.velocity - ms.velocity);
                let flies_on = |time: f64| Pose { position: position + velocity * time, orientation };
                plan(&[&flies_on, &|time| flies_on(time.min(STOPS_IN)), &|_| flies_on(0.0)], false)
            }
        }
    }

    /// Empties holds into the mothership: tugs docked, being drawn in, or
    /// alongside in the delivery zone.
    pub(super) fn unload(&mut self, dt: f64) {
        if !self.mission.on_station() {
            return;
        }
        for ship in self.ships.values_mut() {
            if self.mothership.dock_phase(ship) == DockPhase::Out {
                continue;
            }
            for (r, counted) in ship.take_off(DELIVERY_RATE * dt) {
                ship.delivered[r] += counted;
                ship.unloaded[r] += counted;
                self.mission.delivered[r] += counted;
                if r == Resource::Ice {
                    self.harvest.deposit(counted / TONNES_PER_KILOTONNE);
                }
            }
        }
        self.report_deliveries();
    }

    /// Tops up the tanks of tugs docked, being drawn in, or alongside in the
    /// delivery zone, out of the mothership's water. The mission keeps count.
    pub(super) fn refuel(&mut self, dt: f64) {
        let mut issued = 0.0;
        for ship in self.ships.values_mut() {
            if self.mothership.dock_phase(ship) == DockPhase::Out {
                continue;
            }
            let pumped = (REFUEL_RATE * dt).min(ship.outfit.propellant_capacity - ship.propellant).max(0.0);
            ship.propellant += pumped;
            issued += pumped;
        }
        self.issue_propellant(issued);
    }

    /// Docked tugs ride along in their berths.
    pub(super) fn carry_docked_ships(&mut self) {
        let ms = &self.mothership;
        for ship in self.ships.values_mut() {
            if !matches!(ship.dock, Dock::Docked) {
                continue;
            }
            (ship.position, ship.orientation) = ms.berth(ship.tug);
            ship.velocity = ms.velocity;
            ship.let_go_of_the_stick();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;
    use crate::game::field::Rng;
    use crate::game::world::contact::hull_gap;
    use crate::game::world::ship::PROPELLANT_CAPACITY;
    use crate::game::world::test_support::*;
    use crate::protocol::{MissionPhase, Tonnes, Vec3};

    /// The hulls only meet this far into the margin round the Meridian's, m.
    const HULL_MARGIN: f64 = 1.1;

    /// Launches P1's or P2's tug, lets it drift for `drift` seconds, then has
    /// its pilot look and thrust along `way` for ten more. Returns how far the
    /// tug got in those ten seconds, m, and how squarely its nose points along
    /// `way`, 1 for dead on.
    fn launch_and_head(player: PlayerId, drift: f64, way: DVec3) -> (f64, f64) {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let other = other_tug(&world, P1);
        assert!(world.take_seat(P2, other, Seat::Pilot));
        assert!(world.launch(player));
        steps(&mut world, drift);
        let start = ship(&world, player).position;
        world.set_input(player, aimed(way, way));
        steps(&mut world, 10.0);
        let ship = ship(&world, player);
        (ship.position.distance(start), (ship.orientation * DVec3::NEG_Z).dot(way))
    }

    #[test]
    fn a_launched_tug_left_to_stop_can_fly_off_any_way() {
        for player in [P1, P2] {
            for way in [DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::NEG_Z, DVec3::NEG_Y] {
                let (gone, facing) = launch_and_head(player, 20.0, way);
                assert!(gone > 60.0 && facing > 0.95, "{player:?} along {way}: {gone:.1} m away, facing {facing:.2}");
            }
        }
    }

    #[test]
    fn a_tug_turning_for_the_belt_on_its_way_out_of_the_bay_never_jams() {
        // The turn swings the tug's tail into the bay's floor or a guide boom.
        // The tug has to fly on until its tail is clear, then finish the turn.
        for player in [P1, P2] {
            for drift in [3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0] {
                let (gone, facing) = launch_and_head(player, drift, DVec3::X);
                assert!(gone > 60.0 && facing > 0.95, "{player:?} at {drift} s: {gone:.1} m away, facing {facing:.2}");
            }
        }
    }

    #[test]
    fn an_empty_tug_alongside_is_stowed_and_its_hold_unloads() {
        let mut world = world();
        world.add_player(P1);
        let tug = tug_of(&world, P1);
        park_at_dock(&mut world, P1);
        load(&mut world, P1, Tonnes { ice: 12.0, iron: 0.0, platinum: 0.0 });

        world.remove_player(P1);
        assert_eq!(world.mothership.dock_phase(&world.ships[&tug]), DockPhase::Docked);
        steps(&mut world, 1.0);
        assert_eq!(world.ships[&tug].cargo.total(), 0.0);
        assert_eq!(world.mission.delivered.ice, 12.0);
        let (berth, _) = world.mothership.berth(world.ships[&tug].tug);
        assert!(world.ships[&tug].position.distance(berth) < 1e-9, "stowed in its berth");
    }

    #[test]
    fn a_tug_left_in_the_belt_stays_there_hold_and_all() {
        let mut world = world();
        join(&mut world, P1);
        let tug = tug_of(&world, P1);
        let out = DVec3::new(-1500.0, 0.0, 0.0);
        ship_mut(&mut world, P1).position = out;
        ship_mut(&mut world, P1).velocity = DVec3::new(20.0, 0.0, 0.0);
        ship_mut(&mut world, P1).cargo = Tonnes { ice: 12.0, iron: 0.0, platinum: 0.0 };
        ship_mut(&mut world, P1).propellant = 5.0;

        world.remove_player(P1);
        steps(&mut world, 3.0);
        let s = &world.ships[&tug];
        assert_eq!(world.mothership.dock_phase(s), DockPhase::Out, "no free trip home");
        assert!(s.position.distance(out) < 100.0, "it stays where it was left");
        assert!(s.velocity.length() < 1e-6, "its flight computer brings it to a stop");
        assert_eq!(s.cargo.ice, 12.0);
        assert!(s.propellant < 5.0, "and nothing refuels it");

        assert_eq!(world.add_player(P1), Some(tug), "rejoining finds it out there");
        assert!(world.ships[&tug].position.distance(out) < 100.0);
    }

    #[test]
    fn a_tug_flown_into_the_bay_unloads_and_docks() {
        let mut world = world();
        world.add_player(P1);
        load(&mut world, P1, Tonnes { ice: 12.0, iron: 0.0, platinum: 0.0 });
        let (berth, _) = world.mothership.berth(ship(&world, P1).tug);
        fly_out(&mut world, P1);
        ship_mut(&mut world, P1).position = berth;
        assert!(step_until(&mut world, 25.0, |w| dock_phase(w, P1) == DockPhase::Docked));
        assert_eq!(world.mission.delivered.ice, 12.0, "the hold unloads in the bay");
    }

    #[test]
    fn cargo_unloads_at_the_dock_in_standard_tonnes() {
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

    /// Puts `player`'s tug, flying, at `offset` from its berth (along the
    /// Meridian's axes) with `velocity` relative to the Meridian.
    fn bring_in(world: &mut World, player: PlayerId, offset: DVec3, orientation: DQuat, velocity: DVec3) {
        fly_out(world, player);
        let (berth, _) = world.mothership.berth(ship(world, player).tug);
        let velocity = world.mothership.velocity + velocity;
        let ship = ship_mut(world, player);
        (ship.position, ship.orientation, ship.velocity) = (berth + offset, orientation, velocity);
    }

    /// Nose up into the bay with the belly to its floor, as a tug that
    /// pitches up from flying alongside comes in.
    fn nose_up(berth: DQuat) -> DQuat {
        DQuat::from_axis_angle(berth * DVec3::Y, PI) * berth
    }

    #[test]
    fn a_berth_catches_a_slow_tug_and_draws_it_in_smoothly() {
        let mut world = world();
        world.add_player(P1);
        let (berth, facing) = world.mothership.berth(0);
        let drift = DVec3::new(0.0, 3.0, 0.0);
        bring_in(&mut world, P1, DVec3::new(3.0, -10.0, 2.0), nose_up(facing), drift);
        world.step(DT);
        assert_eq!(dock_phase(&world, P1), DockPhase::Berthing);

        // Nobody flies the tug now, whatever the pilot asks for.
        world.set_input(P1, input(Vec3([0.0, -1.0, 0.0]), true));
        let caught = ship(&world, P1);
        let (mut from, mut velocity, mut turned) = (caught.position, caught.velocity, caught.orientation);
        let mut seconds = 0.0;
        while dock_phase(&world, P1) == DockPhase::Berthing {
            world.step(DT);
            seconds += DT;
            let s = ship(&world, P1);
            assert!((s.velocity - velocity).length() < 0.6, "its speed never jumps");
            assert!(s.position.distance(from) < 0.4, "nor does its place");
            assert!(s.orientation.angle_between(turned) < 0.06, "nor its heading");
            assert!(margin_cut(&world, P1) < HULL_MARGIN, "it stays out of the bay's walls");
            assert_eq!(s.thrust, DVec3::ZERO);
            (from, velocity, turned) = (s.position, s.velocity, s.orientation);
        }
        assert!((3.0..14.0).contains(&seconds), "it takes a few seconds, not {seconds}");
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked);
        assert!(from.distance(berth) < 1e-6 && turned.angle_between(facing) < 1e-6);
        steps(&mut world, 20.0);
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked, "it stays docked while the stop goes on");
    }

    #[test]
    fn a_berth_lets_a_fast_tug_by() {
        let mut world = world();
        world.add_player(P1);
        let (_, facing) = world.mothership.berth(0);
        ship_mut(&mut world, P1).assist = false;
        let fast = DVec3::new(0.0, -(BERTH_SPEED + 1.0), 0.0);
        bring_in(&mut world, P1, DVec3::new(3.0, -2.0, 0.0), facing, fast);
        steps(&mut world, 1.0);
        assert_eq!(dock_phase(&world, P1), DockPhase::Alongside, "too fast to catch");
    }

    #[test]
    fn a_tug_caught_at_any_attitude_ends_in_its_berth() {
        let mut world = world();
        world.add_player(P1);
        let (berth, facing) = world.mothership.berth(0);
        for i in 0..24 {
            let turn = f64::from(i);
            let attitude = DQuat::from_euler(glam::EulerRot::XYZ, turn * 1.1, turn * 0.7, turn * 2.3);
            bring_in(&mut world, P1, DVec3::new(2.0, -8.0, 1.0), attitude, DVec3::ZERO);
            world.work_berths(DT);
            assert_eq!(dock_phase(&world, P1), DockPhase::Berthing);
            assert!(step_until(&mut world, 20.0, |w| dock_phase(w, P1) == DockPhase::Docked));
            let s = ship(&world, P1);
            assert!(s.position.distance(berth) < 1e-6 && s.orientation.angle_between(facing) < 1e-6);
        }
        // Attitudes where the turn has no obvious way to go: none at all, half round, and nose to the floor.
        for attitude in [facing, nose_up(facing), facing * DQuat::from_rotation_x(PI / 2.0)] {
            bring_in(&mut world, P1, DVec3::new(2.0, -8.0, 0.0), attitude, DVec3::ZERO);
            assert!(step_until(&mut world, 20.0, |w| dock_phase(w, P1) == DockPhase::Docked));
            assert!(ship(&world, P1).orientation.is_finite());
        }
    }

    #[test]
    fn a_launched_tug_leaves_the_bay_on_forward_thrust_alone() {
        for player in [P1, P3] {
            let mut world = world();
            for p in [P1, P2, P3] {
                world.add_player(p);
            }
            let (berth, facing) = world.mothership.berth(ship(&world, player).tug);
            let out = facing * DVec3::NEG_Z;
            assert!(world.launch(player));
            assert_eq!(dock_phase(&world, player), DockPhase::Alongside);
            world.set_input(player, aimed(out, out));
            for _ in 0..(6.0 / DT) as usize {
                world.step(DT);
                let gone = ship(&world, player).position - berth;
                assert!(gone.reject_from(out).length() < 0.05, "nothing kicks it sideways: {gone}");
                assert!(margin_cut(&world, player) < 1.0, "it never touches the hull");
                assert!(dock_phase(&world, player) != DockPhase::Berthing);
            }
            assert!((ship(&world, player).position - berth).dot(out) > 40.0, "and it's well out of the bay");
            assert_eq!(ship(&world, player).hull_slack, 0.0);
        }
    }

    #[test]
    fn a_launched_tug_left_alone_stops_outside_and_can_come_back() {
        let mut world = world();
        world.add_player(P1);
        let (berth, facing) = world.mothership.berth(0);
        assert!(world.launch(P1));
        for _ in 0..(20.0 / DT) as usize {
            world.step(DT);
            assert_eq!(dock_phase(&world, P1), DockPhase::Alongside, "its berth doesn't catch it again");
        }
        let s = ship(&world, P1);
        assert!(s.velocity.length() < 0.01, "its flight computer stops it");
        assert!((LAUNCH_RUN..LAUNCH_RUN + 5.0).contains(&s.position.distance(berth)));

        bring_in(&mut world, P1, DVec3::new(2.0, -8.0, 0.0), nose_up(facing), DVec3::ZERO);
        world.step(DT);
        assert_eq!(dock_phase(&world, P1), DockPhase::Berthing);
    }

    #[test]
    fn a_launched_tug_that_turns_back_inside_its_berths_reach_is_caught() {
        let mut world = world();
        world.add_player(P1);
        let (berth, facing) = world.mothership.berth(0);
        let out = facing * DVec3::NEG_Z;
        assert!(world.launch(P1));
        steps(&mut world, 1.5);
        let away = ship(&world, P1).position.distance(berth);
        assert!((3.0..BERTH_RANGE).contains(&away), "still within reach: {away}");
        world.set_input(P1, aimed(-out * 0.1, out));
        assert!(step_until(&mut world, 5.0, |w| dock_phase(w, P1) == DockPhase::Berthing));
        assert!(step_until(&mut world, 20.0, |w| dock_phase(w, P1) == DockPhase::Docked));
    }

    #[test]
    fn only_the_pilots_controls_launch_a_docked_tug() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        assert_eq!(world.players[&P2].seat, Seat::Cutter);
        assert!(!world.launch(P2), "the cutter doesn't launch with a pilot aboard");
        assert!(!world.launch(P3), "nor does someone who isn't in the game");
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked);
        assert!(world.launch(P1));
        assert!(!world.launch(P1), "a flying tug has nothing to launch from");

        let mut world = super::super::test_support::world();
        world.add_player(P1);
        world.mission.phase = MissionPhase::Departing;
        assert!(!world.launch(P1), "nobody launches once the Meridian is leaving");
    }

    #[test]
    fn a_docked_tug_unloads_and_refuels_and_its_crew_can_move() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let first = tug_of(&world, P1);
        load(&mut world, P1, Tonnes { ice: 12.0, iron: 0.0, platinum: 0.0 });
        ship_mut(&mut world, P1).propellant = 3.0;
        steps(&mut world, 4.0);
        assert_eq!(ship(&world, P1).cargo.total(), 0.0);
        assert_eq!(world.mission.delivered.ice, 12.0);
        assert_eq!(ship(&world, P1).propellant, PROPELLANT_CAPACITY);
        assert_eq!(ship(&world, P1).propellant_home(world.mothership.dock_centre()), 0.0);

        assert!(world.take_seat(P2, first, Seat::Pilot), "seats swap in the bay");
        let second = other_tug(&world, P1);
        assert!(world.take_seat(P1, second, Seat::Pilot), "and so do tugs");
        assert_eq!((dock_phase(&world, P1), dock_phase(&world, P2)), (DockPhase::Docked, DockPhase::Docked));
    }

    #[test]
    fn a_player_who_joins_an_empty_tug_starts_docked() {
        let mut world = world();
        world.add_player(P1);
        let (berth, facing) = world.mothership.berth(0);
        steps(&mut world, 5.0);
        let s = ship(&world, P1);
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked);
        assert!(s.position.distance(berth) < 1e-9 && s.orientation.angle_between(facing) < 1e-6);
    }

    #[test]
    fn a_tug_its_crew_leaves_while_berthing_still_docks() {
        let mut world = world();
        world.add_player(P1);
        let tug = tug_of(&world, P1);
        let (_, facing) = world.mothership.berth(0);
        bring_in(&mut world, P1, DVec3::new(2.0, -8.0, 0.0), nose_up(facing), DVec3::ZERO);
        world.step(DT);
        world.remove_player(P1);
        assert_eq!(world.mothership.dock_phase(&world.ships[&tug]), DockPhase::Berthing);
        steps(&mut world, 20.0);
        assert_eq!(world.mothership.dock_phase(&world.ships[&tug]), DockPhase::Docked);
    }

    /// A world with P1 alone at the controls of tug `tug` (0 or 1), flying. The
    /// other tug is docked.
    fn alone_in(tug: u32) -> World {
        let mut world = world();
        world.add_player(P1);
        if tug == 1 {
            let other = other_tug(&world, P1);
            assert!(world.take_seat(P1, other, Seat::Pilot));
        }
        fly_out(&mut world, P1);
        world
    }

    /// A tick of the berths' work and of flight, and nothing else.
    fn tick(world: &mut World) {
        world.tick += 1;
        world.work_berths(DT);
        world.fly_ships(DT);
        world.events.clear();
        world.report_impacts(DT);
    }

    /// Flies P1's tug for `seconds`, or until its berth catches it. Returns whether it did.
    fn fly(world: &mut World, stick: DVec3, aim: DVec3, seconds: f64) -> bool {
        world.set_input(P1, aimed(stick, aim));
        for _ in 0..(seconds / DT).round() as usize {
            tick(world);
            if ship(world, P1).held() {
                return true;
            }
        }
        false
    }

    /// Puts P1's tug at rest with the middle of its nose, or of its tail, at
    /// `end` in the frame of berth `berth` (side, up off the floor, out of the
    /// mouth) and that end inwards, rolled by `roll`.
    fn reach_in(world: &mut World, berth: u32, nose_first: bool, end: [f64; 3], roll: f64) {
        let (at, facing) = world.mothership.berth(berth);
        let (inwards, end_at) = if nose_first { (DVec3::Z, HULL_ENDS[0]) } else { (DVec3::NEG_Z, HULL_ENDS[1]) };
        let turned = look_rotation(facing * inwards, facing).unwrap();
        let s = ship_mut(world, P1);
        s.dock = Dock::Free;
        s.orientation = DQuat::from_axis_angle(facing * DVec3::Z, roll) * turned;
        s.position = at + facing * DVec3::new(end[0], end[1], -end[2]) - s.orientation * end_at;
        (s.velocity, s.thrust, s.hull_slack) = (DVec3::ZERO, DVec3::ZERO, 0.0);
    }

    /// Follows P1's tug from the catch into its berth, and checks its way in.
    /// Returns how deep into the margin round the Meridian's hull the way went, m.
    fn watch_it_in(world: &mut World, whose: &str) -> f64 {
        let other = &world.ships[&other_tug(world, P1)];
        let docked = matches!(other.dock, Dock::Docked).then(|| world.mothership.local(other));
        let (mut seconds, mut deepest) = (0.0, 0.0_f64);
        while !matches!(ship(world, P1).dock, Dock::Docked) {
            assert!(ship(world, P1).held() && seconds < 22.0, "{whose}: the berth draws the tug in");
            for _ in 0..3 {
                world.work_berths(DT);
                seconds += DT;
            }
            let cut = margin_cut(world, P1);
            assert!(cut < HULL_MARGIN, "{whose}, {seconds:.1} s in: {cut} m into the Meridian's hull");
            deepest = deepest.max(cut);
            let tug = world.mothership.local(ship(world, P1));
            assert!(!docked.is_some_and(|other| hull_gap(tug, other) <= 0.0), "{whose}: it meets the other tug");
        }
        deepest
    }

    #[test]
    fn a_berth_takes_a_slow_tug_with_an_end_in_the_mouth_at_any_roll() {
        let (mut ways, mut deep) = (0, 0);
        for tug in [0, 1] {
            let mut world = alone_in(tug);
            for (berth, nose_first, roll) in (0..32).map(|i| (i / 16, i / 8 % 2 == 0, i % 8)) {
                let whose = format!("tug {tug}, berth {berth}, nose first {nose_first}, roll {roll}/8");
                reach_in(&mut world, berth, nose_first, [0.0, 4.5, 11.0], f64::from(roll) * PI / 4.0);
                if margin_cut(&world, P1) > 0.0 {
                    continue; // no tug gets there
                }
                if berth != tug && hull_gap(world.mothership.local(ship(&world, P1)), LAYOUT.berth(berth)) <= 0.0 {
                    continue; // the other tug is docked there
                }
                world.work_berths(DT);
                ways += 1;
                deep += u32::from(watch_it_in(&mut world, &whose) > 0.3);
            }
        }
        // The distance field reads the umbilical arm between the berths, and other
        // thin parts, about a metre shallower than they are drawn.
        assert!(ways >= 30 && deep * 10 <= ways, "{deep} of {ways} ways in go through something thin");
    }

    #[test]
    fn a_tug_flown_into_the_docked_one_is_drawn_out_of_it_and_docks() {
        for tug in [0, 1] {
            let mut world = alone_in(tug);
            let other = LAYOUT.berth(tug + 1);
            for (side, lift, out) in [(0.0, 3.0, 9.0), (0.0, 4.5, 6.0), (4.0, 3.0, 8.0), (-4.0, 3.0, 8.0)] {
                reach_in(&mut world, tug + 1, true, [side, lift, out], 0.0);
                let gap = |world: &World| hull_gap(world.mothership.local(ship(world, P1)), other);
                let start = gap(&world);
                assert!(start < 0.0, "tug {tug} at {side}, {lift}, {out} is {start} m from the docked one");
                world.work_berths(DT);
                let mut widest = start;
                let docks = (0..(22.0 / DT) as usize).any(|_| {
                    world.work_berths(DT);
                    assert!(gap(&world) > widest.min(0.0) - 0.05, "tug {tug} at {side}, {lift}, {out} goes back in");
                    widest = widest.max(gap(&world));
                    matches!(ship(&world, P1).dock, Dock::Docked)
                });
                assert!(docks, "tug {tug} at {side}, {lift}, {out} is left where it is");
            }
        }
    }

    #[test]
    fn a_pilot_whose_way_out_the_other_tug_crosses_is_told_so_and_stays_docked() {
        let (mut refused, mut launched) = (0, 0);
        for (side, lift, out) in [(-14.0, 4.5, 24.0), (-20.0, 4.0, 24.0), (-11.0, 5.0, 22.0), (0.0, 5.0, 24.0)] {
            for wait in 0..6 {
                let mut world = world();
                two_solo_tugs(&mut world);
                ship_mut(&mut world, P2).dock = Dock::Docked;
                world.carry_docked_ships();
                let (berth, facing) = world.mothership.berth(0);
                let s = ship_mut(&mut world, P1);
                s.position = berth + facing * DVec3::new(side, lift, -out);
                s.orientation = look_rotation(facing * DVec3::Z, facing).unwrap();
                assert!(step_until(&mut world, 1.0, |w| dock_phase(w, P1) == DockPhase::Berthing));
                steps(&mut world, f64::from(wait));

                world.private.outbox.clear();
                let (whose, by) = (format!("{side}, {lift}, {out}, {wait} s in"), tug_of(&world, P1));
                if world.launch(P2) {
                    launched += 1;
                    assert!(world.private.outbox.is_empty(), "{whose}");
                    for _ in 0..(10.0 / DT) as usize {
                        world.step(DT);
                        let [a, b] = [P1, P2].map(|player| world.mothership.local(ship(&world, player)));
                        assert!(hull_gap(a, b) > 0.0, "{whose}: the tugs meet");
                    }
                } else {
                    refused += 1;
                    assert_eq!(dock_phase(&world, P2), DockPhase::Docked, "{whose}");
                    let told = &world.private.outbox[..];
                    let why = matches!(told, [(P2, ServerMsg::LaunchRefused { by: tug })] if *tug == by);
                    assert!(why, "{whose}: its pilot is told {told:?}");
                    assert!(step_until(&mut world, 22.0, |w| dock_phase(w, P1) == DockPhase::Docked));
                    assert!(world.launch(P2), "{whose}: the way out is clear again");
                }
            }
        }
        assert!(refused >= 3 && launched >= 3, "{refused} refused, {launched} launched");
    }

    #[test]
    fn a_berth_leaves_a_pilot_on_the_way_out_alone() {
        let mut world = alone_in(0);
        let out = world.mothership.berth(0).1 * DVec3::NEG_Z;
        let side = world.mothership.berth(0).1 * DVec3::X;
        for nose_first in [true, false] {
            for way in [out, (out + side).normalize(), (out - side).normalize()] {
                reach_in(&mut world, 0, nose_first, [0.0, 4.5, 11.0], 0.0);
                ship_mut(&mut world, P1).thrust = way; // it was already under way
                let nose = ship(&world, P1).orientation * DVec3::NEG_Z;
                assert!(!fly(&mut world, way, nose, 6.0), "nose first {nose_first}, thrusting along {way}");
            }
        }
        // Crossing the mouth faster than a berth catches a tug, its assist off.
        reach_in(&mut world, 0, true, [-8.0, 4.5, 11.0], 0.0);
        ship_mut(&mut world, P1).velocity = side * (BERTH_SPEED + 0.5);
        ship_mut(&mut world, P1).assist = false;
        assert!(!fly(&mut world, DVec3::ZERO, -out, 1.0), "a tug passing by");
    }

    #[test]
    fn a_launched_tug_can_hover_in_the_bay_and_leaves_any_way() {
        for tug in [0, 1] {
            let mut world = alone_in(tug);
            let (berth, facing) = world.mothership.berth(tug);
            let out = facing * DVec3::NEG_Z;
            for wait in [0.5, 2.0] {
                ship_mut(&mut world, P1).dock = Dock::Docked;
                assert!(world.launch(P1));
                fly(&mut world, DVec3::ZERO, out, wait);
                // A touch on the stick ends the launch's drift, and the flight computer stops the tug.
                assert!(!fly(&mut world, out, out, DT) && !fly(&mut world, DVec3::ZERO, out, 5.0), "{wait} s out");
                assert!(ship(&world, P1).velocity.length() < 0.01);
                assert!(ship(&world, P1).position.distance(berth) < LAUNCH_RUN - 10.0, "it hovers by the bay");
            }
            for way in [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::NEG_Z] {
                for wait in [1.0, 5.0] {
                    ship_mut(&mut world, P1).dock = Dock::Docked;
                    assert!(world.launch(P1));
                    fly(&mut world, DVec3::ZERO, out, wait);
                    let way = facing * way;
                    assert!(!fly(&mut world, way, way, 4.0), "tug {tug}, {wait} s out, leaving along {way}");
                }
            }
        }
    }

    #[test]
    fn a_launched_tug_that_turns_aside_near_the_bay_is_not_pulled_back() {
        // Turned across the bay's mouth, a tug has neither end in the bay for a
        // moment; turned back, its tail is in the mouth again.
        for tug in [0, 1] {
            for wait in [2.5, 3.5, 4.0, 5.0, 6.0] {
                for side in [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y] {
                    let mut world = alone_in(tug);
                    ship_mut(&mut world, P1).dock = Dock::Docked;
                    world.carry_docked_ships();
                    let facing = world.mothership.berth(tug).1;
                    let (out, side) = (facing * DVec3::NEG_Z, facing * side);
                    assert!(world.launch(P1));
                    fly(&mut world, DVec3::ZERO, out, wait);
                    let caught = fly(&mut world, side * 0.1, side, 1.0) || {
                        world.set_input(P1, turning(side, 0.0));
                        steps(&mut world, 1.5);
                        world.set_input(P1, turning(out, 0.0));
                        steps(&mut world, 2.0);
                        fly(&mut world, out * 0.1, out, 0.8) || fly(&mut world, DVec3::ZERO, out, 2.0)
                    };
                    assert!(!caught, "tug {tug}, turned along {side} after {wait} s");
                }
            }
        }
    }

    #[test]
    fn a_launched_tug_flown_out_and_back_is_caught() {
        // L, then W for 3.5 s while looking a little aside, then S until something happens.
        for tug in [0, 1] {
            for (yaw, pitch) in [(0.0, 0.0), (0.0, 15.0), (0.0, -15.0), (10.0, 0.0), (10.0, 15.0), (-10.0, 15.0)] {
                let mut world = alone_in(tug);
                ship_mut(&mut world, P1).dock = Dock::Docked;
                world.carry_docked_ships();
                let facing = ship(&world, P1).orientation;
                assert!(world.launch(P1));
                steps(&mut world, 8.0);
                let look = DQuat::from_euler(glam::EulerRot::YXZ, f64::to_radians(yaw), f64::to_radians(pitch), 0.0);
                let ahead = facing * look * DVec3::NEG_Z;
                world.set_input(P1, aimed(ahead, ahead));
                steps(&mut world, 3.5);
                world.set_input(P1, aimed(-ahead, ahead));
                let caught = step_until(&mut world, 15.0, |w| dock_phase(w, P1) == DockPhase::Berthing);
                assert!(caught, "tug {tug}, looking {yaw}, {pitch}: it ends up at {}", ship(&world, P1).position);
            }
        }
    }

    #[test]
    fn a_tug_turned_early_in_the_bay_can_always_be_flown_on() {
        // W held in every direction before the tug is out of the bay, then S.
        for tug in [0, 1] {
            for wait in [2.0, 5.0] {
                for (yaw, pitch) in (0..6).map(|i| (f64::from(i) * 60.0 + 30.0, f64::from(i % 2) * 80.0 - 40.0)) {
                    let mut world = alone_in(tug);
                    ship_mut(&mut world, P1).dock = Dock::Docked;
                    world.carry_docked_ships();
                    let facing = ship(&world, P1).orientation;
                    assert!(world.launch(P1));
                    fly(&mut world, DVec3::ZERO, facing * DVec3::NEG_Z, wait);
                    let look =
                        DQuat::from_euler(glam::EulerRot::YXZ, f64::to_radians(yaw), f64::to_radians(pitch), 0.0);
                    let ahead = facing * look * DVec3::NEG_Z;
                    fly(&mut world, ahead, ahead, 6.0);
                    let there = ship(&world, P1).position;
                    fly(&mut world, -ahead, ahead, 3.0);
                    let s = ship(&world, P1);
                    let moved = s.position.distance(there);
                    assert!(s.held() || moved > 5.0, "tug {tug}, {wait} s out, {yaw}, {pitch}: it moves {moved} m");
                }
            }
        }
    }

    #[test]
    fn a_tug_tapped_in_over_the_guide_booms_docks_at_any_roll() {
        // The pilot lines up 70 m out in the delivery zone, looks into the bay
        // and taps W. A tug that lies across the berth's attitude, or comes in
        // low, meets the bar at the booms' far end and can't get over it.
        for (tug, lift) in [(0, 0.7), (1, 0.7), (0, -4.0), (1, -4.0)] {
            let mut world = alone_in(tug);
            let inwards = world.mothership.berth(tug).1 * DVec3::Z;
            for roll in 0..8 {
                reach_in(&mut world, tug, true, [0.0, lift, 45.0], f64::from(roll) * PI / 4.0);
                ship_mut(&mut world, P1).propellant = 12.0;
                let caught = (0..80)
                    .any(|_| fly(&mut world, inwards, inwards, 0.2) || fly(&mut world, DVec3::ZERO, inwards, 0.3));
                let left = ship(&world, P1).position.distance(world.mothership.berth(tug).0);
                assert!(caught, "tug {tug}, lift {lift}, roll {roll}/8: it stops {left} m from its berth");
                watch_it_in(&mut world, &format!("tug {tug}, lift {lift}, roll {roll}/8"));
            }
        }
    }

    #[test]
    fn a_berth_leaves_a_tug_over_the_guide_booms_alone_unless_they_hold_it_up() {
        let mut world = alone_in(0);
        let inwards = world.mothership.berth(0).1 * DVec3::Z;
        reach_in(&mut world, 0, true, [0.0, 4.5, 28.0], 0.0);
        assert!(!fly(&mut world, DVec3::ZERO, inwards, 5.0), "a tug that waits there");
        // Thrusting in, with nothing in its way: the berth takes it at the mouth.
        assert!(fly(&mut world, inwards * 0.1, inwards, 15.0));
        let end = ship(&world, P1).position + ship(&world, P1).orientation * HULL_ENDS[0];
        let gone = world.mothership.berth(0).0.distance(end);
        assert!(gone < 20.0, "caught with its nose {gone} m from the berth");
    }

    #[test]
    fn a_pilot_who_flies_at_the_marker_gets_home() {
        let mut rng = Rng::new(9);
        let mut unit = || rng.next_u64() as f64 / u64::MAX as f64;
        for flight in 0..24 {
            let tug = flight % 2;
            let mut world = alone_in(tug);
            let (berth, zone) = (world.mothership.berth(tug).0, world.mothership.dock_centre());
            // Any way but down through the Meridian, 100 to 300 m from the zone.
            let way = DVec3::new(unit() * 2.0 - 1.0, -unit(), unit() * 2.0 - 1.0).normalize();
            let start = zone + way * (100.0 + 200.0 * unit());
            let s = ship_mut(&mut world, P1);
            (s.position, s.orientation) = (start, look_rotation(-way, DQuat::IDENTITY).unwrap());
            if margin_cut(&world, P1) > 0.0 {
                continue;
            }
            // The pilot looks at the marker (hud.ts) five times a second, and holds W or lets go.
            let caught = (0..60 * 5).any(|_| {
                let s = ship(&world, P1);
                let in_front = (s.position - berth).normalize().dot((zone - berth).normalize()) > (PI / 6.0).cos();
                let alongside = dock_phase(&world, P1) == DockPhase::Alongside;
                let to = if alongside && in_front { berth } else { zone } - s.position;
                let aim = to.normalize_or(DVec3::Y);
                let speed = (s.position.distance(berth) / 2.0 - 2.0).clamp(3.5, 50.0);
                let stick = if s.velocity.dot(aim) < speed { aim } else { DVec3::ZERO };
                fly(&mut world, stick, aim, 0.2)
            });
            assert!(caught, "flight {flight} from {start} ends at {}", ship(&world, P1).position);
        }
    }

    #[test]
    fn two_tugs_in_the_mouth_dock_without_touching() {
        let mut world = world();
        two_solo_tugs(&mut world);
        let place = |world: &mut World, player: PlayerId, side: f64, out: f64, nose_in: bool| {
            let (at, facing) = world.mothership.berth(0);
            let s = ship_mut(world, player);
            s.dock = Dock::Free;
            s.position = at + facing * DVec3::new(side, 5.0, -out);
            s.orientation = if nose_in { nose_up(facing) } else { facing };
            (s.velocity, s.thrust, s.hull_slack) = (DVec3::ZERO, DVec3::ZERO, 0.0);
        };
        // Side by side, each in front of its own berth or of the other's; and one behind the other.
        for (first, second) in [((0.0, 20.0), (-22.0, 20.0)), ((-22.0, 20.0), (0.0, 20.0)), ((0.0, 8.0), (0.0, 32.0))] {
            for noses in 0..4 {
                place(&mut world, P1, first.0, first.1, noses & 1 == 0);
                place(&mut world, P2, second.0, second.1, noses & 2 == 0);
                let mut seconds = 0.0;
                let docked = |world: &World, player| matches!(ship(world, player).dock, Dock::Docked);
                while !(docked(&world, P1) && docked(&world, P2)) {
                    // Two tugs in each other's way both wait. The second one's pilot backs
                    // out for the first, and comes on in once the first has docked.
                    let inwards = world.mothership.berth(0).1 * DVec3::Z;
                    let stick = match ship(&world, P1).dock {
                        Dock::Docked => inwards * 0.05,
                        Dock::Free if seconds > 2.0 => inwards * -0.2,
                        _ => DVec3::ZERO,
                    };
                    let nose = ship(&world, P2).orientation * DVec3::NEG_Z;
                    world.set_input(P2, aimed(stick, nose));
                    tick(&mut world);
                    seconds += DT;
                    let [a, b] = [P1, P2].map(|player| world.mothership.local(ship(&world, player)));
                    assert!(hull_gap(a, b) > 0.0, "{first:?}, {second:?}, noses {noses}: the hulls meet");
                    assert!(seconds < 60.0, "{first:?}, {second:?}, noses {noses}: a tug never docks");
                }
            }
        }
    }
}
