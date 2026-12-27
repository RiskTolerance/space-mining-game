//! How a pilot turns and rolls a tug.
//!
//! A tug's nose swings onto its pilot's line of sight while they thrust
//! forward along it, or for as long as they ask it to turn, which works in
//! place. It turns at no other time: not to brake, reverse or strafe, and not
//! to cut, since the laser turret aims itself.
//!
//! A tug fresh from its berth pulls its roof gently toward world up as it
//! turns, so a pilot who never rolls stays level with the belt. Rolling the
//! tug ends that until its next launch: the roof then stays where the pilot
//! put it, say to match a berth that lies on its side.
//!
//! The jets do the turning, and turning costs no propellant. The client
//! predicts all of this on its own input (client/src/game/attitude.ts), so
//! the two must follow the same rule. `turning_script.json` holds both to it.

use std::f64::consts::PI;

use glam::{DMat3, DQuat, DVec3};

use super::flight::{MIN_THRUST_TO_TURN, TURN_RATE};
use super::ship::Ship;

/// How fast a tug rolls about its nose at full roll, rad/s: a quarter turn
/// takes a second and a half.
pub(super) const ROLL_RATE: f64 = PI / 3.0;
/// How long a roll takes to come up to `ROLL_RATE`, and to stop from it, s.
/// The crew sit in the cab, so a roll never starts or stops with a jolt.
pub(super) const ROLL_EASE: f64 = 0.4;
/// The shortest roll a press of the key gives, s. Any tap shorter than this
/// rolls the tug by the same 1.5°, however the network spaces its messages, so
/// a pilot can count on taps to line the tug up.
pub(super) const ROLL_TAP: f64 = 0.1;
/// How hard a tug's roof is pulled toward world up as the tug turns, as a
/// share of how hard it stays where it is.
pub(super) const LEVELLING: f64 = 0.5;

/// What a pilot asks of their tug's attitude, and the roll under way.
#[derive(Debug, Default)]
pub(super) struct Steering {
    /// Turn the nose onto the pilot's line of sight, whatever the thrust.
    turn: bool,
    /// The roll asked for: a share of `ROLL_RATE`, -1 to 1, positive to starboard.
    roll: f64,
    /// The roll last asked for, and how much longer it lasts even if the pilot
    /// lets go, s (see `ROLL_TAP`).
    tapped: (f64, f64),
    /// The roll under way, rad/s, positive to starboard.
    rate: f64,
    /// The pilot has rolled the tug since its launch, so nothing levels it.
    rolled: bool,
    /// The hull met something that stopped this tick's turn, or slowed it.
    blocked: bool,
}

impl Steering {
    /// Sets what the pilot asks for. A roll that isn't a number is ignored,
    /// and one past full is full.
    pub(super) fn ask(&mut self, turn: bool, roll: f64) {
        self.turn = turn;
        if roll.is_finite() {
            let roll = roll.clamp(-1.0, 1.0);
            if roll != 0.0 {
                let pressed = roll * self.roll <= 0.0;
                self.tapped = (roll, if pressed { ROLL_TAP } else { self.tapped.1 });
            }
            self.roll = roll;
        }
    }

    /// Stops any turn at once: the Meridian holds the tug.
    pub(super) fn stop(&mut self) {
        *self = Self { rolled: self.rolled, ..Self::default() };
    }

    pub(super) fn rolled(&self) -> bool {
        self.rolled
    }

    pub(super) fn blocked(&self) -> bool {
        self.blocked
    }

    /// Moves the roll on by `dt` seconds towards what the pilot asks for.
    /// Returns how far the tug rolls in that time, rad, positive to starboard.
    fn roll_on(&mut self, dt: f64) -> f64 {
        let (share, left) = self.tapped;
        let tap = left.min(dt);
        self.tapped.1 -= tap;
        if self.roll != 0.0 || tap > 0.0 {
            self.rolled = true;
        }
        self.ease_to(share * ROLL_RATE, tap) + self.ease_to(self.roll * ROLL_RATE, dt - tap)
    }

    /// Brings the roll's rate towards `wanted`, rad/s, for `dt` seconds.
    /// Returns how far the tug rolls in that time.
    fn ease_to(&mut self, wanted: f64, dt: f64) -> f64 {
        let change = wanted - self.rate;
        // The rate changes evenly, then holds.
        let easing = (change.abs() * ROLL_EASE / ROLL_RATE).min(dt);
        let from = self.rate;
        self.rate = if easing < dt { wanted } else { from + change.signum() * ROLL_RATE / ROLL_EASE * dt };
        (from + self.rate) / 2.0 * easing + self.rate * (dt - easing)
    }

    /// Notes whether the tug got from the attitude `from` to the one it
    /// `turned` to, having ended the tick at `orientation`. A tug that didn't
    /// is against something, which leaves it as much of its roll as it made of
    /// the turn.
    pub(super) fn meet(&mut self, from: DQuat, turned: Option<DQuat>, orientation: DQuat) {
        self.blocked = turned.is_some_and(|to| to.dot(orientation).abs() < 1.0 - 1e-9);
        if let (true, Some(to)) = (self.blocked, turned) {
            let made = (from.angle_between(orientation) / from.angle_between(to).max(1e-9)).min(1.0);
            self.rate *= made;
            self.tapped.1 *= made;
        }
    }
}

impl Ship {
    /// Moves the tug's turn and roll on by `dt` seconds. Returns the attitude
    /// they bring the tug to if nothing is in the way, or `None` when the tug
    /// isn't turning.
    pub(super) fn steer(&mut self, dt: f64) -> Option<DQuat> {
        let roll = self.steering.roll_on(dt);
        let turning = self.steering.turn || self.thrust.dot(self.aim) > MIN_THRUST_TO_TURN;
        let levelling = if self.steering.rolled { 0.0 } else { LEVELLING };
        let onto = if turning { turn_onto(self.aim, self.orientation, levelling) } else { None };
        if onto.is_none() && roll == 0.0 {
            return None;
        }
        let share = 1.0 - (-TURN_RATE * dt).exp();
        let turned = onto.map_or(self.orientation, |to| self.orientation.slerp(to, share));
        Some((turned * DQuat::from_axis_angle(DVec3::NEG_Z, roll)).normalize())
    }
}

/// Rotation whose -Z points along `forward`, keeping the roof (+Y) close to
/// where `current` has it but pulled toward world up by `levelling` (0: not
/// at all). `None` if `forward` is zero.
pub(super) fn turn_onto(forward: DVec3, current: DQuat, levelling: f64) -> Option<DQuat> {
    let f = forward.try_normalize()?;
    let current_up = current * DVec3::Y;
    let right = [current_up + DVec3::Y * levelling, current_up, current * DVec3::X]
        .into_iter()
        .find_map(|up| f.cross(up).try_normalize())?;
    let up = right.cross(f);
    Some(DQuat::from_mat3(&DMat3::from_cols(right, up, -f)))
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::game::field::Rng;
    use crate::game::world::contact::{HULL_SLACK, depth_over, hull_points};
    use crate::game::world::docking::Dock;
    use crate::game::world::test_support::*;
    use crate::game::world::{Controls, World};
    use crate::protocol::{Blocked, DockPhase, PlayerId, Resource, Seat, Vec3};

    /// P1's tug at rest out in the belt, nose along -Z and roof up.
    fn tug_in_the_open() -> World {
        let mut world = world();
        join(&mut world, P1);
        let s = ship_mut(&mut world, P1);
        s.position = DVec3::new(-1500.0, 0.0, 0.0);
        s.orientation = DQuat::IDENTITY;
        world
    }

    fn nose(world: &World, player: PlayerId) -> DVec3 {
        ship(world, player).orientation * DVec3::NEG_Z
    }

    fn roof(world: &World, player: PlayerId) -> DVec3 {
        ship(world, player).orientation * DVec3::Y
    }

    /// Roll at the share `roll` of the full rate, and nothing else.
    fn rolling(roll: f64) -> Controls {
        Controls { roll, ..aimed(DVec3::ZERO, DVec3::ZERO) }
    }

    /// Rolls P1's tug for `seconds`, then lets the roll ease out.
    fn roll_for(world: &mut World, share: f64, seconds: f64) {
        world.set_input(P1, rolling(share));
        steps(world, seconds);
        world.set_input(P1, rolling(0.0));
        steps(world, ROLL_EASE + DT);
    }

    /// How far into the margin round the Meridian's hull `player`'s tug is, m.
    fn depth_in_meridian(world: &World, player: PlayerId) -> f64 {
        depth_over(0.0, world.mothership.local(ship(world, player)))
    }

    #[test]
    fn turning_in_place_points_the_nose_anywhere_and_moves_and_burns_nothing() {
        for way in [DVec3::X, DVec3::Z, DVec3::Y, DVec3::NEG_Y, DVec3::new(-1.0, 2.0, 0.5).normalize()] {
            let mut world = tug_in_the_open();
            let (at, tanks) = (ship(&world, P1).position, ship(&world, P1).propellant);
            world.set_input(P1, turning(way, 0.0));
            steps(&mut world, 3.0);
            let s = ship(&world, P1);
            assert!(nose(&world, P1).dot(way) > 0.9999, "along {way}: the nose points {}", nose(&world, P1));
            assert_eq!((s.position, s.velocity), (at, DVec3::ZERO), "a tug turning in place stays put");
            assert_eq!((s.propellant, s.throttle), (tanks, 0.0), "the jets turn it for nothing, without the drive");
        }
    }

    #[test]
    fn a_tug_stops_turning_when_its_pilot_lets_go_and_never_turns_for_a_look_round() {
        let mut world = tug_in_the_open();
        world.set_input(P1, aimed(DVec3::ZERO, DVec3::X));
        steps(&mut world, 1.0);
        assert_eq!(ship(&world, P1).orientation, DQuat::IDENTITY, "looking round turns nothing");

        world.set_input(P1, turning(DVec3::X, 0.0));
        steps(&mut world, 0.2);
        world.set_input(P1, aimed(DVec3::ZERO, DVec3::X));
        let let_go = ship(&world, P1).orientation;
        steps(&mut world, 1.0);
        assert!(nose(&world, P1).dot(DVec3::X) < 0.9, "the tug was still short of the aim");
        assert_eq!(ship(&world, P1).orientation, let_go);
    }

    #[test]
    fn a_roll_turns_the_tug_about_its_nose_at_the_stated_rate() {
        for share in [1.0, -1.0, 0.5] {
            let mut world = tug_in_the_open();
            world.set_input(P1, rolling(share));
            steps(&mut world, 1.0);
            // Seen from the seats, a roll to starboard takes the roof to starboard (+X).
            let angle = |world: &World| roof(world, P1).x.atan2(roof(world, P1).y);
            let from = angle(&world);
            steps(&mut world, 0.5);
            let rate = (angle(&world) - from) / 0.5;
            assert!((rate - ROLL_RATE * share).abs() < 1e-9, "a share of {share} rolled at {rate} rad/s");
            assert!(nose(&world, P1).dot(DVec3::NEG_Z) > 1.0 - 1e-12, "the nose stays put");
            assert_eq!(ship(&world, P1).velocity, DVec3::ZERO);
        }
    }

    #[test]
    fn a_roll_eases_in_and_out() {
        let mut world = tug_in_the_open();
        let mut last = (ship(&world, P1).orientation, 0.0);
        let mut fastest: f64 = 0.0;
        for tick in 0..60 {
            world.set_input(P1, rolling(if tick < 40 { 1.0 } else { 0.0 }));
            world.step(DT);
            let now = ship(&world, P1).orientation;
            let rate = last.0.angle_between(now) / DT;
            let most = ROLL_RATE / ROLL_EASE * DT;
            assert!((rate - last.1).abs() < most + 1e-6, "tick {tick}: from {} to {rate} rad/s in one tick", last.1);
            fastest = fastest.max(rate);
            last = (now, rate);
        }
        assert!((fastest - ROLL_RATE).abs() < 1e-6);
        assert!(last.1 < 1e-6, "the roll is over a moment after the pilot lets go");
    }

    #[test]
    fn any_tap_rolls_the_tug_by_the_same_degree_and_a_half() {
        // Down to one whose press and release reach the server in the same tick.
        for (ticks, share) in [(0, 1.0), (1, 1.0), (2, -1.0), (3, 1.0)] {
            let mut world = tug_in_the_open();
            let mut rolled = 0.0;
            for tap in 1..=3 {
                roll_for(&mut world, share, f64::from(ticks) * DT);
                steps(&mut world, ROLL_TAP);
                rolled = roof(&world, P1).x.atan2(roof(&world, P1).y).to_degrees();
                let wanted = 1.5 * share * f64::from(tap);
                assert!((rolled - wanted).abs() < 0.01, "tap {tap} of {ticks} ticks: {rolled}°, not {wanted}°");
            }
            assert!(ship(&world, P1).steering.rolled(), "{rolled}");
        }
    }

    #[test]
    fn a_rolled_tug_keeps_its_roof_where_the_pilot_put_it() {
        let mut world = tug_in_the_open();
        roll_for(&mut world, 1.0, 1.5);
        let rolled = roof(&world, P1);
        assert!(rolled.dot(DVec3::X) > 0.99, "a quarter turn to starboard: {rolled}");

        // Pitching about the axis its roof now lies along leaves the roof where it is.
        let aim = DQuat::from_rotation_x(0.7) * DVec3::NEG_Z;
        world.set_input(P1, aimed(aim, aim));
        steps(&mut world, 5.0);
        assert!(nose(&world, P1).dot(aim) > 0.999);
        assert!(roof(&world, P1).dot(rolled) > 0.99, "steering levelled the tug: {}", roof(&world, P1));
        world.set_input(P1, turning(DVec3::NEG_Z, 0.0));
        steps(&mut world, 5.0);
        assert!(roof(&world, P1).dot(rolled) > 0.99, "turning in place levelled it: {}", roof(&world, P1));
        assert!(ship(&world, P1).steering.rolled());
    }

    #[test]
    fn a_tug_nobody_has_rolled_levels_as_it_turns() {
        for control in [aimed(DVec3::NEG_Z, DVec3::NEG_Z), turning(DVec3::NEG_Z, 0.0)] {
            let mut world = tug_in_the_open();
            ship_mut(&mut world, P1).orientation = DQuat::from_rotation_z(1.0);
            world.set_input(P1, control);
            steps(&mut world, 5.0);
            assert!(roof(&world, P1).y > 0.999, "the roof should come up: {}", roof(&world, P1));
            assert!(!ship(&world, P1).steering.rolled());
        }
    }

    #[test]
    fn a_launch_brings_the_levelling_back() {
        let mut world = world();
        world.add_player(P1);
        assert!(world.launch(P1));
        steps(&mut world, 15.0);
        roll_for(&mut world, 1.0, 0.5);
        assert!(ship(&world, P1).steering.rolled());

        ship_mut(&mut world, P1).dock = Dock::Docked;
        world.step(DT);
        assert!(world.launch(P1));
        assert!(!ship(&world, P1).steering.rolled());
        steps(&mut world, 15.0);
        world.set_input(P1, turning(DVec3::X, 0.0));
        steps(&mut world, 5.0);
        assert!(roof(&world, P1).y > 0.999, "level with the belt again: {}", roof(&world, P1));
    }

    #[test]
    fn rolling_strafing_and_turning_work_at_once() {
        let mut world = tug_in_the_open();
        let aim = DVec3::new(0.0, 0.3, -1.0).normalize();
        world.set_input(P1, Controls { thrust: Vec3([0.2, 0.0, 0.0]), ..turning(aim, 1.0) });
        steps(&mut world, 1.0);
        let s = ship(&world, P1);
        assert!(s.velocity.x > 5.0 && s.velocity.y.abs() + s.velocity.z.abs() < 1e-6, "strafing: {}", s.velocity);
        assert!(nose(&world, P1).dot(aim) > 0.99, "turning: {}", nose(&world, P1));
        assert!(roof(&world, P1).x > 0.7, "and rolling: {}", roof(&world, P1));
    }

    #[test]
    fn a_held_tug_neither_turns_nor_rolls() {
        let mut world = world();
        world.add_player(P1);
        steps(&mut world, 0.5);
        let berthed = ship(&world, P1).orientation;
        for _ in 0..60 {
            world.set_input(P1, turning(DVec3::Z, 1.0));
            world.step(DT);
        }
        assert_eq!(dock_phase(&world, P1), DockPhase::Docked);
        assert_eq!(ship(&world, P1).orientation, berthed);
        assert!(!ship(&world, P1).steering.rolled(), "nor does it count as rolled");
    }

    #[test]
    fn a_pilot_turns_their_own_tug_and_nobody_else_does() {
        let mut world = world();
        two_solo_tugs(&mut world);
        world.add_player(P3);
        assert_eq!(world.players[&P3].seat, Seat::Cutter);
        let (mine, theirs) = if tug_of(&world, P3) == tug_of(&world, P1) { (P1, P2) } else { (P2, P1) };
        let before = [mine, theirs].map(|p| ship(&world, p).orientation);
        world.set_input(P3, turning(DVec3::Z, 1.0));
        steps(&mut world, 1.0);
        assert_eq!([mine, theirs].map(|p| ship(&world, p).orientation), before, "a cutter with a pilot turns nothing");
        world.set_input(mine, turning(DVec3::Z, 1.0));
        steps(&mut world, 1.0);
        assert!(ship(&world, mine).orientation.angle_between(before[0]) > 0.5);
        assert_eq!(ship(&world, theirs).orientation, before[1], "a pilot turns no tug but their own");
    }

    #[test]
    fn a_roll_stops_when_its_pilot_leaves_the_seat() {
        // Into the other seat, and out of the game, which leaves nobody aboard.
        for swap in [true, false] {
            let mut world = tug_in_the_open();
            let tug = tug_of(&world, P1);
            world.set_input(P1, rolling(1.0));
            steps(&mut world, 1.0);
            if swap {
                assert!(world.take_seat(P1, tug, Seat::Cutter));
            } else {
                world.remove_player(P1);
            }
            steps(&mut world, ROLL_EASE + DT);
            let stopped = world.ships[&tug].orientation;
            steps(&mut world, 1.0);
            assert_eq!(world.ships[&tug].orientation, stopped);
        }
    }

    #[test]
    fn bad_values_never_reach_the_tug() {
        let mut world = tug_in_the_open();
        for roll in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            world.set_input(P1, rolling(roll));
            steps(&mut world, 0.5);
            assert_eq!(ship(&world, P1).orientation, DQuat::IDENTITY, "a roll of {roll}");
        }
        world.set_input(P1, rolling(1e300));
        steps(&mut world, 1.0);
        let rate = ship(&world, P1).jets.turn_rate().length();
        assert!((rate - ROLL_RATE).abs() < 1e-9, "an oversized roll is a full roll: {rate}");

        let mut world = tug_in_the_open();
        for aim in [[f64::NAN, 0.0, 0.0], [f64::INFINITY, 0.0, 0.0], [0.0; 3]] {
            world.set_input(P1, Controls { aim: Vec3(aim), ..turning(DVec3::X, 0.0) });
            steps(&mut world, 0.5);
            assert_eq!(ship(&world, P1).orientation, DQuat::IDENTITY, "an aim of {aim:?}");
        }
        for long in [50.0, 1e300] {
            world.set_input(P1, turning(DVec3::X * long, 0.0));
            world.step(DT);
            assert!(ship(&world, P1).orientation.is_finite());
        }
        let turned = nose(&world, P1).angle_between(DVec3::NEG_Z);
        assert!(turned < PI / 2.0 * TURN_RATE * DT * 2.0, "a long aim turns no faster: {turned} rad in two ticks");
    }

    #[test]
    fn a_tug_turning_and_rolling_in_the_bay_and_over_its_booms_never_sinks_in_or_sticks() {
        let mut world = world();
        world.add_player(P1);
        let (berth, facing) = world.mothership.berth(1);
        let out = facing * DVec3::NEG_Z;
        let mut rng = Rng::new(11);
        let mut axis = || rng.next_u64() as f64 / u64::MAX as f64 * 2.0 - 1.0;
        let (mut runs, mut blocked) = (0, 0);
        while runs < 60 {
            // Anywhere clear of the walls, from the back of the bay to the booms' far end.
            fly_out(&mut world, P1);
            let s = ship_mut(&mut world, P1);
            s.position = berth + facing * DVec3::new(axis() * 8.0, axis() * 8.0 + 3.0, -14.0 + axis() * 20.0);
            s.orientation = DQuat::from_euler(glam::EulerRot::XYZ, axis() * PI, axis() * PI, axis() * PI);
            if depth_in_meridian(&world, P1) > 0.0 {
                continue;
            }
            runs += 1;
            let from = ship(&world, P1).position;
            for step in 0..120 {
                if step % 30 == 0 {
                    let aim = DVec3::new(axis(), axis(), axis()).normalize_or(DVec3::X);
                    world.set_input(P1, turning(aim, axis().signum()));
                }
                ship_mut(&mut world, P1).dock = Dock::Leaving; // no berth takes it
                world.step(DT);
                let s = ship(&world, P1);
                let depth = depth_in_meridian(&world, P1);
                assert!(depth < HULL_SLACK + 0.05, "run {runs}, step {step}: {depth} m into the wall's margin");
                assert!(s.position.distance(from) < 25.0, "run {runs}, step {step}: thrown to {}", s.position);
                blocked += u32::from(s.steering.blocked());
            }
            // However the turns have wedged it, it can fly out.
            let from = ship(&world, P1).position;
            world.set_input(P1, aimed(out, nose(&world, P1)));
            steps(&mut world, 4.0);
            let gone = (ship(&world, P1).position - from).dot(out);
            assert!(gone > 30.0, "run {runs}: only {gone} m out of the bay");
        }
        assert!(blocked > 100, "the walls should have stopped some turns: {blocked}");
    }

    #[test]
    fn a_berth_takes_over_from_a_pilots_roll_without_a_jolt() {
        for (roll, tail_first) in [(1.0, true), (-1.0, true), (1.0, false), (-1.0, false)] {
            let mut world = world();
            join(&mut world, P1);
            let (berth, facing) = world.mothership.berth(0);
            let out = facing * DVec3::NEG_Z;
            let s = ship_mut(&mut world, P1);
            (s.dock, s.velocity) = (Dock::Free, DVec3::ZERO);
            s.position = berth + facing * DVec3::new(0.0, 4.0, -45.0);
            s.orientation = if tail_first { facing } else { facing * DQuat::from_rotation_y(PI) };
            steps(&mut world, 1.0);
            // The pilot creeps in at 3 m/s with the roll key held all the way.
            world.set_input(P1, Controls { roll, ..aimed(-out * 0.06, DVec3::ZERO) });
            let (mut before, mut last_turn) = (ship(&world, P1).orientation, DVec3::ZERO);
            let (mut caught, mut jolt, mut back) = (None, 0.0_f64, 0.0_f64);
            let mut rate = 0.0;
            for step in 0..900 {
                world.step(DT);
                let s = ship(&world, P1);
                let turn = (before.inverse() * s.orientation).to_scaled_axis() / DT;
                let turn = if turn.length() * DT > PI { DVec3::ZERO } else { turn };
                jolt = jolt.max((turn - last_turn).length() / DT);
                (before, last_turn) = (s.orientation, turn);
                if s.held() && caught.is_none() {
                    caught = Some((step, rate));
                }
                rate = s.steering.rate;
                if caught.is_some_and(|(at, ..)| step < at + 15) {
                    back = back.max(turn.z * roll); // -Z is the way it was rolling to starboard
                }
                if matches!(s.dock, Dock::Docked) {
                    break;
                }
            }
            assert!(matches!(ship(&world, P1).dock, Dock::Docked), "roll {roll}, tail first {tail_first}: {caught:?}");
            assert_eq!(caught.map(|(_, rate)| rate), Some(roll * ROLL_RATE), "caught at full roll");
            assert!(jolt < ROLL_RATE / ROLL_EASE * 1.1, "a jolt of {jolt} rad/s²");
            assert!(back < 0.01, "the berth rolls it back at {back} rad/s before the roll has settled");
        }
    }

    #[test]
    fn a_wall_that_stops_a_roll_takes_its_speed() {
        let mut steering = Steering::default();
        steering.ask(false, 1.0);
        let turned = DQuat::from_rotation_z(steering.roll_on(1.0));
        steering.meet(DQuat::IDENTITY, Some(turned), DQuat::IDENTITY);
        assert!(steering.blocked());
        assert!(steering.roll_on(DT) < 0.01, "a roll the wall stopped starts again from rest");
        steering.meet(DQuat::IDENTITY, Some(turned), turned);
        assert!(!steering.blocked());
    }

    #[test]
    fn a_turning_tug_is_kept_off_a_rock_beside_it() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        world.rocks.parent_mut(rock).unwrap().shape = None; // a sphere, so its surface is easy to measure
        hold_still(&mut world, rock);
        let (centre, radius) = {
            let r = world.rocks.parent(rock).unwrap();
            (r.position, r.radius)
        };
        // Broadside to the rock and close to it, then nose on: 9 m of tug where there was 6.
        let s = ship_mut(&mut world, P1);
        s.orientation = DQuat::IDENTITY;
        s.position = centre - DVec3::X * (radius + 7.0);
        for (seconds, control) in [(3.0, turning(DVec3::X, 0.0)), (4.0, turning(DVec3::X, 1.0))] {
            world.set_input(P1, control);
            steps(&mut world, seconds);
            let s = ship(&world, P1);
            let gaps = hull_points().map(|p| (s.position + s.orientation * p).distance(centre) - radius);
            let gap = gaps.fold(f64::INFINITY, f64::min);
            assert!(gap > -0.05, "the hull is {} m into the rock", -gap);
        }
        assert!(nose(&world, P1).x > 0.99, "it turned all the same");
    }

    #[test]
    fn a_cut_goes_on_through_a_roll_and_waits_while_the_nose_is_out_of_the_beams_arc() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        start_cut(&mut world, P1, rock);
        steps(&mut world, 0.5);
        world.set_input(P1, rolling(1.0));
        for _ in 0..90 {
            world.step(DT);
            let s = ship(&world, P1);
            assert!(s.beam_on, "the beam director holds the spot through a roll ({:?})", s.blocked);
        }
        world.set_input(P1, turning(DVec3::NEG_X, 0.0));
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        assert_eq!((s.beam_on, s.blocked), (false, Some(Blocked::OutOfArc)));
        assert!(s.job_site.is_some(), "the cut waits");
        world.set_input(P1, turning(DVec3::X, 0.0));
        steps(&mut world, 2.0);
        assert!(ship(&world, P1).beam_on, "and goes on once the nose is back");
    }

    #[test]
    fn the_jets_start_and_stop_a_roll_and_rest_in_between() {
        let mut world = tug_in_the_open();
        let turn = |world: &World| DVec3::from(ship(world, P1).jets.state().turn);
        world.set_input(P1, rolling(1.0));
        steps(&mut world, 2.0 * DT);
        let start = turn(&world);
        assert!(start.z < -1.0 && start.x.abs() + start.y.abs() < 1e-6, "a push about the nose, to starboard: {start}");
        steps(&mut world, 1.0);
        assert!(turn(&world).length() < 1e-6, "a steady roll needs no jets: {}", turn(&world));
        world.set_input(P1, rolling(0.0));
        steps(&mut world, 2.0 * DT);
        assert!(turn(&world).z > 1.0, "and a push the other way ends it: {}", turn(&world));
        assert_eq!(DVec3::from(ship(&world, P1).jets.state().push), DVec3::ZERO, "none of it shoves the tug");
    }

    #[test]
    fn a_turn_onto_a_direction_points_the_nose() {
        for levelling in [0.0, LEVELLING] {
            for dir in [DVec3::X, DVec3::NEG_Z, DVec3::Y, DVec3::NEG_Y, DVec3::new(1.0, 2.0, -3.0)] {
                let q = turn_onto(dir, DQuat::IDENTITY, levelling).unwrap();
                let nose = q * DVec3::NEG_Z;
                assert!(nose.dot(dir.normalize()) > 1.0 - 1e-9, "{dir} → {nose}");
                assert!((q.length() - 1.0).abs() < 1e-9);
            }
            assert!(turn_onto(DVec3::ZERO, DQuat::IDENTITY, levelling).is_none());
        }
    }

    /// `turning_script.json`: a pilot's input, stretch by stretch, and where it
    /// leaves the tug. The client's prediction is held to the same numbers.
    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Script {
        about: String,
        /// Seconds a tick.
        tick: f64,
        /// The parts of `Rules` that turning goes by.
        rules: TurningRules,
        stretches: Vec<Stretch>,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct TurningRules {
        turn_rate: f64,
        min_thrust_to_turn: f64,
        roll_rate: f64,
        roll_ease: f64,
        roll_tap: f64,
    }

    #[derive(Serialize, Deserialize)]
    struct Stretch {
        about: String,
        ticks: u32,
        thrust: [f64; 3],
        aim: [f64; 3],
        turn: bool,
        roll: f64,
        /// The attitude at the end of the stretch, `[x, y, z, w]`.
        orientation: [f64; 4],
    }

    #[test]
    fn the_script_shared_with_the_client_still_holds() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/game/world/turning_script.json");
        let mut script: Script = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let rules = World::rules();
        let rules = TurningRules {
            turn_rate: rules.turn_rate,
            min_thrust_to_turn: rules.min_thrust_to_turn,
            roll_rate: rules.roll_rate,
            roll_ease: rules.roll_ease,
            roll_tap: rules.roll_tap,
        };
        let same = script.rules == rules && script.tick == DT;
        (script.rules, script.tick) = (rules, DT);
        let mut world = tug_in_the_open();
        let mut furthest: f64 = 0.0;
        for stretch in &mut script.stretches {
            let Stretch { thrust, aim, turn, roll, .. } = *stretch;
            world.set_input(P1, Controls { thrust: Vec3(thrust), aim: Vec3(aim), turn, roll, boost: false });
            for _ in 0..stretch.ticks {
                world.step(DT);
            }
            let now = ship(&world, P1).orientation;
            furthest = furthest.max(1.0 - now.dot(DQuat::from_array(stretch.orientation)).abs());
            stretch.orientation = now.to_array();
        }
        if std::env::var_os("UPDATE_TURNING_SCRIPT").is_some() {
            std::fs::write(path, serde_json::to_string_pretty(&script).unwrap()).unwrap();
            return;
        }
        assert!(
            same && furthest < 1e-12,
            "the turning rule changed: make client/src/game/attitude.ts follow, then run \
             `UPDATE_TURNING_SCRIPT=1 cargo test turning && bunx vp check --fix`"
        );
    }
}
