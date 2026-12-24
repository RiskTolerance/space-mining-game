//! The Meridian's bay: docking, launching, unloading and refuelling.
//!
//! There is no dock button. A pilot flies into the bay, and the tug's own
//! berth catches it once it's near and slow enough. The berth then draws the
//! tug in from whatever attitude it came in at, turning its nose to point out
//! of the bay's mouth. A docked tug stays until its pilot launches: the berth
//! lets go with a gentle push straight out, and leaves the tug alone until
//! it's out of reach.
//!
//! The berths and the delivery zone come from the game model (meridian.rs).

use std::f64::consts::PI;

use glam::{DMat3, DQuat, DVec3};

use super::flight::HULL_PROBES;
use super::ship::{PROPELLANT_CAPACITY, Ship};
use super::{Mothership, World};
use crate::game::burn_window::TONNES_PER_KILOTONNE;
use crate::game::meridian::{self, LAYOUT, Pose};
use crate::protocol::{DockPhase, PlayerId, Resource, Seat};

/// A berth catches its own tug within this of it, m. The bay's mouth is about
/// 15 m from the berths, so a tug has to come inside.
const BERTH_RANGE: f64 = 13.0;
/// A berth catches a tug slower than this, relative to the Meridian, m/s. The
/// flight computer gets there within a moment of the pilot letting go.
pub(super) const BERTH_SPEED: f64 = 5.0;
/// Speed of the push that launches a tug, m/s.
const LAUNCH_SPEED: f64 = 4.0;
/// A launched tug drifts on its push until its flight computer stops it this
/// far from its berth, m: its tail is past the guide booms that reach 15 m out
/// of the bay's mouth, so it can turn and fly off any way.
const LAUNCH_RUN: f64 = 46.0;
/// A launched tug closing on its berth faster than this has turned back, so
/// the berth may catch it again, m/s.
const TURNED_BACK: f64 = 0.5;
/// A launched tug that gets no further from its berth for this long has
/// stopped short, say against the bay's wall, so the berth may catch it again, s.
const STOPPED_SHORT: f64 = 2.0;
/// How much further a launched tug has to get to count as still leaving, m.
const HEADWAY: f64 = 0.1;
/// How far into the margin round the Meridian's hull a berth takes a tug, m:
/// on the way in where it can, and on launch until the tug is clear of the
/// hull (see `Ship::hull_slack`). The margin is 1.1 m, so the hulls don't meet.
const HULL_SLACK: f64 = 0.8;

/// Berthing takes `BERTH_TIME`, `TURN_TIME` more for turning a tug end for
/// end (less for less of a turn), and a second more for each `DETOUR_SPEED`
/// metres the tug goes out of its way.
const BERTH_TIME: f64 = 3.0; // s
const TURN_TIME: f64 = 3.0; // s
const DETOUR_SPEED: f64 = 5.0; // m/s
/// A berth stops the drift a tug came in with over this long, s.
const SETTLE_TIME: f64 = 1.5;
/// Ways out of the bay's walls while a tug turns, tried in order: metres off
/// the berth's floor and metres out towards the bay's mouth, at the furthest.
const DETOURS: [[f64; 2]; 9] =
    [[0.0, 0.0], [2.0, 0.0], [4.0, 0.0], [4.0, 6.0], [4.0, 12.0], [4.0, 18.0], [4.0, 24.0], [4.0, 30.0], [2.0, 36.0]];
/// Poses checked along each way in.
const PATH_SAMPLES: u32 = 24;

/// Tonnes per second the mothership pumps into a tug at the mothership.
const REFUEL_RATE: f64 = 6.0;
const DELIVERY_RATE: f64 = 30.0; // t/s unloaded at the mothership

/// What a tug's berth is doing with the tug.
pub(super) enum Dock {
    /// Flying. The tug's berth catches it if it comes in near and slow enough.
    Free,
    /// Flying, launched but not yet out of its berth's reach: the berth
    /// doesn't catch it again unless its pilot turns back or it stops short.
    Leaving(Leaving),
    /// Caught: the berth is drawing the tug in. Nobody flies it.
    Berthing(Box<Berthing>),
    /// The tug is in its berth, carried by the mothership.
    Docked,
}

/// How a launched tug is getting on with leaving its berth.
#[derive(Default)]
pub(super) struct Leaving {
    /// The furthest it has been from the berth, m.
    furthest: f64,
    /// How long ago it got there, s.
    since: f64,
}

impl Leaving {
    /// Notes that the tug is `away` from its berth after `dt` more seconds.
    /// Returns whether it has stopped short.
    fn stops_short(&mut self, away: f64, dt: f64) -> bool {
        if away > self.furthest + HEADWAY {
            *self = Self { furthest: away, since: 0.0 };
        } else {
            self.since += dt;
        }
        self.since >= STOPPED_SHORT
    }
}

/// A tug's way from where its berth caught it into the berth, in the
/// Meridian's frame.
pub(super) struct Berthing {
    from: Pose,
    to: Pose,
    /// `from` laid flat to the berth's floor, its nose turned as little as can be.
    flat: DQuat,
    /// The turn about the floor's normal that then points the nose out, rad.
    spin: f64,
    /// The velocity the tug came in with, m/s, eased off over `SETTLE_TIME`.
    velocity: DVec3,
    /// How far the tug swings off the straight way in, halfway along, m.
    detour: DVec3,
    duration: f64,
    elapsed: f64,
}

/// A value from 0 to 1 as `t` goes from 0 to 1, starting and ending at rest,
/// and its slope.
fn ease(t: f64) -> (f64, f64) {
    let t = t.clamp(0.0, 1.0);
    (t * t * t * (t * (t * 6.0 - 15.0) + 10.0), 30.0 * t * t * (1.0 - t) * (1.0 - t))
}

impl Berthing {
    /// Plans a tug's way from `from` into `to`: the most direct one that keeps
    /// it out of the bay's walls or, if none does, the one that cuts them least.
    fn plan(from: Pose, velocity: DVec3, to: Pose) -> Self {
        let floor = to.orientation * DVec3::Y;
        let (nose, out) = (from.orientation * DVec3::NEG_Z, to.orientation * DVec3::NEG_Z);
        let ahead = nose.reject_from(floor).try_normalize().unwrap_or(out);
        let flat = DQuat::from_mat3(&DMat3::from_cols(ahead.cross(floor), floor, -ahead));
        let spin = ahead.cross(out).dot(floor).atan2(ahead.dot(out));
        let turn = from.orientation.angle_between(flat) + spin.abs();
        let along = |[lift, out]: [f64; 2]| {
            let detour = to.orientation * DVec3::new(0.0, lift, -out);
            let duration = BERTH_TIME + TURN_TIME * turn / PI + detour.length() / DETOUR_SPEED;
            Self { from, to, flat, spin, velocity, detour, duration, elapsed: 0.0 }
        };
        let mut best = along(DETOURS[0]);
        let mut least = best.deepest(f64::INFINITY);
        for detour in &DETOURS[1..] {
            if least <= HULL_SLACK {
                break;
            }
            let way = along(*detour);
            let depth = way.deepest(least);
            if depth < least {
                (best, least) = (way, depth);
            }
        }
        best
    }

    /// The tug's pose and velocity `time` seconds after the catch.
    fn at(&self, time: f64) -> (Pose, DVec3) {
        let t = (time / self.duration).clamp(0.0, 1.0);
        let (share, slope) = ease(t);
        // Out and back again, at rest at both ends.
        let swing = 16.0 * t * t * (1.0 - t) * (1.0 - t);
        let swing_slope = 32.0 * t * (1.0 - t) * (1.0 - 2.0 * t);
        // The way in starts from the tug's own drift, which comes to nothing.
        let s = (time / SETTLE_TIME).min(1.0);
        let drift = s * (1.0 - s) * (1.0 - s) * SETTLE_TIME;
        let drift_slope = (1.0 - s) * (1.0 - 3.0 * s);
        let way = self.to.position - self.from.position;
        let pose = Pose {
            position: self.from.position + way * share + self.detour * swing + self.velocity * drift,
            orientation: (DQuat::from_axis_angle(self.to.orientation * DVec3::Y, self.spin * share)
                * self.from.orientation.slerp(self.flat, share))
            .normalize(),
        };
        let velocity = (way * slope + self.detour * swing_slope) / self.duration + self.velocity * drift_slope;
        (pose, velocity)
    }

    /// How far into the Meridian's hull margin the tug gets on the way, m.
    /// Stops looking once it's past `limit`.
    fn deepest(&self, limit: f64) -> f64 {
        let mut deepest: f64 = 0.0;
        for i in 0..=PATH_SAMPLES {
            let (pose, _) = self.at(self.duration * f64::from(i) / f64::from(PATH_SAMPLES));
            for probe in HULL_PROBES.iter() {
                deepest = deepest.max(-meridian::clearance(pose.position + pose.orientation * *probe));
            }
            if deepest > limit {
                break;
            }
        }
        deepest
    }
}

impl Ship {
    /// Whether the mothership holds the tug: in its berth, or being drawn into it.
    pub(super) fn held(&self) -> bool {
        matches!(self.dock, Dock::Berthing(_) | Dock::Docked)
    }

    /// Drops what the pilot was asking of the tug and what a launch left it with.
    fn let_go_of_the_stick(&mut self) {
        self.thrust = DVec3::ZERO;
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

    /// Where `ship` is with the mothership.
    pub(super) fn dock_phase(&self, ship: &Ship) -> DockPhase {
        match ship.dock {
            Dock::Docked => DockPhase::Docked,
            Dock::Berthing(_) => DockPhase::Berthing,
            Dock::Free | Dock::Leaving(_) if ship.position.distance(self.dock_centre()) <= LAYOUT.dock_range => {
                DockPhase::Alongside
            }
            Dock::Free | Dock::Leaving(_) => DockPhase::Out,
        }
    }
}

impl World {
    /// Releases `player`'s docked tug with a gentle push straight out of the
    /// bay, its nose already that way, if they work the pilot's controls and
    /// the Meridian isn't leaving. Returns whether it launched.
    pub fn launch(&mut self, player: PlayerId) -> bool {
        let Some(p) = self.players.get(&player) else { return false };
        let Some(ship) = self.ships.get_mut(&p.ship) else { return false };
        if !matches!(ship.dock, Dock::Docked) || !ship.controls(player, Seat::Pilot) || !self.mission.on_station() {
            return false;
        }
        (ship.position, ship.orientation) = self.mothership.berth(ship.tug);
        ship.velocity = self.mothership.velocity + ship.orientation * DVec3::NEG_Z * LAUNCH_SPEED;
        ship.let_go_of_the_stick();
        ship.drift = Some(ship.velocity);
        ship.hull_slack = HULL_SLACK;
        ship.dock = Dock::Leaving(Leaving::default());
        true
    }

    /// Runs the berths for a tick: each catches its own tug when a crew
    /// brings it in, and draws in the one it has caught.
    pub(super) fn work_berths(&mut self, dt: f64) {
        let ms = &self.mothership;
        let to_local = ms.orientation.inverse();
        for ship in self.ships.values_mut() {
            let out = ship.position - ms.berth(ship.tug).0;
            let away = out.length();
            if away > LAUNCH_RUN {
                ship.drift = None;
            }
            let velocity = ship.velocity - ms.velocity;
            let turned_back = velocity.dot(out.normalize_or_zero()) < -TURNED_BACK;
            if let Dock::Leaving(leaving) = &mut ship.dock {
                if leaving.stops_short(away, dt) || away > BERTH_RANGE || turned_back {
                    ship.dock = Dock::Free;
                }
            } else if matches!(ship.dock, Dock::Free)
                && ship.is_crewed()
                && away <= BERTH_RANGE
                && velocity.length() < BERTH_SPEED
            {
                let from = Pose {
                    position: to_local * (ship.position - ms.position),
                    orientation: to_local * ship.orientation,
                };
                let way = Berthing::plan(from, to_local * velocity, LAYOUT.berth(ship.tug));
                ship.dock = Dock::Berthing(Box::new(way));
            }

            let Dock::Berthing(way) = &mut ship.dock else { continue };
            way.elapsed += dt;
            let (pose, velocity) = way.at(way.elapsed);
            let there = way.elapsed >= way.duration;
            ship.position = ms.to_world(pose.position);
            ship.orientation = ms.orientation * pose.orientation;
            ship.velocity = ms.velocity + ms.orientation * velocity;
            ship.let_go_of_the_stick();
            if there {
                ship.dock = Dock::Docked;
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
                self.mission.delivered[r] += counted;
                if r == Resource::Ice {
                    self.harvest.deposit(counted / TONNES_PER_KILOTONNE);
                }
            }
        }
    }

    /// Tops up the tanks of tugs docked, being drawn in, or alongside in the
    /// delivery zone, out of the mothership's water. The mission keeps count.
    pub(super) fn refuel(&mut self, dt: f64) {
        let mut issued = 0.0;
        for ship in self.ships.values_mut() {
            if self.mothership.dock_phase(ship) == DockPhase::Out {
                continue;
            }
            let pumped = (REFUEL_RATE * dt).min(PROPELLANT_CAPACITY - ship.propellant).max(0.0);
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
    use super::*;
    use crate::game::world::test_support::*;
    use crate::protocol::{MissionPhase, Tonnes, Vec3};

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
        assert!(step_until(&mut world, 10.0, |w| dock_phase(w, P1) == DockPhase::Docked));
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

    /// How far `player`'s tug is into the margin round the Meridian's hull, m.
    fn margin_cut(world: &World, player: PlayerId) -> f64 {
        let s = ship(world, player);
        HULL_PROBES.iter().map(|p| -world.mothership.clearance(s.position + s.orientation * *p)).fold(0.0, f64::max)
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
        let (mut from, mut velocity, mut turned) = (ship(&world, P1).position, drift, ship(&world, P1).orientation);
        let mut seconds = 0.0;
        while dock_phase(&world, P1) == DockPhase::Berthing {
            world.step(DT);
            seconds += DT;
            let s = ship(&world, P1);
            assert!((s.velocity - velocity).length() < 0.6, "its speed never jumps");
            assert!(s.position.distance(from) < 0.4, "nor does its place");
            assert!(s.orientation.angle_between(turned) < 0.06, "nor its heading");
            assert!(margin_cut(&world, P1) < 1.0, "it stays out of the bay's walls");
            assert_eq!(s.thrust, DVec3::ZERO);
            (from, velocity, turned) = (s.position, s.velocity, s.orientation);
        }
        assert!((3.0..9.0).contains(&seconds), "it takes a few seconds, not {seconds}");
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked);
        assert!(from.distance(berth) < 1e-6 && turned.angle_between(facing) < 1e-6);
        steps(&mut world, 20.0);
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked, "it stays docked while the stop goes on");
    }

    #[test]
    fn a_berth_lets_a_fast_tug_or_the_other_tug_by() {
        let mut world = world();
        world.add_player(P1);
        let (_, facing) = world.mothership.berth(0);
        ship_mut(&mut world, P1).assist = false;
        let fast = DVec3::new(0.0, -(BERTH_SPEED + 1.0), 0.0);
        bring_in(&mut world, P1, DVec3::new(3.0, -2.0, 0.0), facing, fast);
        steps(&mut world, 1.0);
        assert_eq!(dock_phase(&world, P1), DockPhase::Alongside, "too fast to catch");

        let apart = world.mothership.berth(1).0 - world.mothership.berth(0).0;
        bring_in(&mut world, P1, apart + DVec3::new(3.0, -2.0, 0.0), facing, DVec3::ZERO);
        steps(&mut world, 1.0);
        assert_eq!(dock_phase(&world, P1), DockPhase::Alongside, "the other tug's berth leaves it alone");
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
        steps(&mut world, 10.0);
        assert_eq!(world.mothership.dock_phase(&world.ships[&tug]), DockPhase::Docked);
    }
}
