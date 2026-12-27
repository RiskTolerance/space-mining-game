//! The way a berth draws a tug in, planned when the berth catches the tug.
//!
//! A tug that fits as it came goes in along one smooth curve, turning as it
//! goes. A tug that doesn't, say one with its nose in the bay's mouth and its
//! wide side across the opening, goes by a place outside the mouth where it has
//! room to turn, backing out to there first if it has to.
//!
//! The berth takes the quickest way that the distance field round the
//! Meridian's hull shows to be clear, and that keeps the tug off the other one.
//! If there's no such way, the berth takes the least bad one rather than leave
//! the tug outside. A clear way may still brush a thin part of the hull that
//! the field doesn't show.

use std::f64::consts::PI;

use glam::{DMat3, DQuat, DVec3};

use super::contact::{depth_over, hull_gap};
use super::turning::{ROLL_EASE, ROLL_RATE};
use crate::game::meridian::Pose;

/// A way in is clear if it goes no deeper than this into the margin round the
/// Meridian's hull, m. The distance field is 2 m coarse, and reads thin parts
/// such as a guide boom or the umbilical arm up to a metre shallower than they
/// are: a way allowed much deeper than this could go right through one.
const DEEPEST: f64 = 0.1;

/// A leg takes `LEG_TIME`, `TURN_TIME` more for turning a tug end for end
/// (less for less of a turn), and a second more for each `HAUL_SPEED` metres
/// past `SHORT_HAUL` that the tug goes, detour included.
const LEG_TIME: f64 = 3.0; // s
const TURN_TIME: f64 = 3.0; // s
const HAUL_SPEED: f64 = 5.0; // m/s
const SHORT_HAUL: f64 = 13.0; // m
/// A leg starts before the last one ends, by this share of the shorter of the
/// two, so that the tug never comes to a stop on the way.
const BLEND: f64 = 0.4;
/// A berth stops the drift a tug came in with over this long, s.
const SETTLE_TIME: f64 = 1.5;
/// A berth stops the roll a tug came in with over this long, s: no harder than
/// the roll stops when its pilot lets go of the key.
const ROLL_SETTLE_TIME: f64 = 2.0 * ROLL_EASE;
/// How far a tug that goes in along one curve may swing off the straight line,
/// halfway along: metres off the berth's floor, out towards the bay's mouth,
/// and away from the other berth.
const DETOURS: [[f64; 3]; 14] = [
    [0.0, 0.0, 0.0],
    [2.0, 0.0, 0.0],
    [4.0, 0.0, 0.0],
    [4.0, 6.0, 0.0],
    [4.0, 12.0, 0.0],
    [4.0, 18.0, 0.0],
    [4.0, 24.0, 0.0],
    [4.0, 30.0, 0.0],
    [2.0, 36.0, 0.0],
    [0.0, 6.0, 4.0],
    [0.0, 12.0, 4.0],
    [0.0, 18.0, 4.0],
    [0.0, 24.0, 4.0],
    [0.0, 30.0, 4.0],
];
/// Places outside the mouth for a tug to turn that can't on its way in, from
/// where it goes straight in: metres off the berth's floor, out from the
/// berth, and away from the other berth.
const TURNING_PLACES: [[f64; 3]; 11] = [
    [1.0, 22.0, 0.0],
    [1.0, 26.0, 0.0],
    [2.0, 30.0, 0.0],
    [4.0, 26.0, 0.0],
    [3.0, 26.0, 3.0],
    [3.0, 30.0, 3.0],
    [5.0, 30.0, 0.0],
    [7.0, 34.0, 0.0],
    [10.0, 40.0, 0.0],
    [6.0, 36.0, 8.0],
    [10.0, 42.0, 14.0],
];
/// Room a berth keeps between two tugs' hulls, m.
const APART: f64 = 0.6;
/// How often on the way in a tug's hull is checked against the other tug's, s.
const LOOK_EVERY: f64 = 0.1;
/// Poses checked along each leg against the Meridian's hull.
const PATH_SAMPLES: u32 = 64;

/// A tug's way from where its berth caught it into the berth, in the
/// Meridian's frame.
pub(super) struct Berthing {
    legs: Vec<Leg>,
    elapsed: f64,
}

/// How a tug moves as a leg starts.
#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    /// m/s, eased off over `SETTLE_TIME`.
    pub velocity: DVec3,
    /// About the tug's own axes, rad/s, eased off over `ROLL_SETTLE_TIME`: a
    /// roll that stopped dead would jolt the crew.
    pub turning: DVec3,
}

/// One smooth move, at rest at its end.
struct Leg {
    from: Pose,
    to: Pose,
    /// The attitude the tug's own turning, easing off, brings it to.
    settled: DQuat,
    /// `settled` laid flat to the berth's floor, its nose turned as little as can be.
    flat: DQuat,
    /// The turn about the floor's normal that then points the nose out, rad.
    spin: f64,
    motion: Motion,
    /// How far the tug swings off the straight line, halfway along, m.
    detour: DVec3,
    duration: f64,
}

/// A value from 0 to 1 as `t` goes from 0 to 1, starting and ending at rest,
/// and its slope.
fn ease(t: f64) -> (f64, f64) {
    let t = t.clamp(0.0, 1.0);
    (t * t * t * (t * (t * 6.0 - 15.0) + 10.0), 30.0 * t * t * (1.0 - t) * (1.0 - t))
}

impl Leg {
    fn new(from: Pose, motion: Motion, to: Pose, detour: DVec3) -> Self {
        let motion = Motion { turning: motion.turning.clamp_length_max(ROLL_RATE), ..motion };
        let floor = to.orientation * DVec3::Y;
        let settled = (from.orientation * DQuat::from_scaled_axis(motion.turning * ROLL_SETTLE_TIME / 3.0)).normalize();
        let (nose, out) = (settled * DVec3::NEG_Z, to.orientation * DVec3::NEG_Z);
        let ahead = nose.reject_from(floor).try_normalize().unwrap_or(out);
        let flat = DQuat::from_mat3(&DMat3::from_cols(ahead.cross(floor), floor, -ahead));
        let spin = ahead.cross(out).dot(floor).atan2(ahead.dot(out));
        let turn = settled.angle_between(flat) + spin.abs();
        let haul = (from.position.distance(to.position) - SHORT_HAUL).max(0.0) + detour.length();
        let duration = LEG_TIME + TURN_TIME * turn / PI + haul / HAUL_SPEED;
        Self { from, to, settled, flat, spin, motion, detour, duration }
    }

    /// How long after this leg starts the `next` one does, s.
    fn time_to(&self, next: &Self) -> f64 {
        self.duration - BLEND * self.duration.min(next.duration)
    }

    /// The tug's pose and velocity `time` seconds into the leg.
    fn at(&self, time: f64) -> (Pose, DVec3) {
        let t = (time / self.duration).clamp(0.0, 1.0);
        let (share, slope) = ease(t);
        // Out and back again, at rest at both ends.
        let swing = 16.0 * t * t * (1.0 - t) * (1.0 - t);
        let swing_slope = 32.0 * t * (1.0 - t) * (1.0 - 2.0 * t);
        // The leg starts from the tug's own drift, which comes to nothing.
        let s = (time / SETTLE_TIME).min(1.0);
        let drift = s * (1.0 - s) * (1.0 - s) * SETTLE_TIME;
        let drift_slope = (1.0 - s) * (1.0 - 3.0 * s);
        // The tug turns on at its own rate, slowing to rest in `settled`.
        let to_go = (1.0 - time / ROLL_SETTLE_TIME).max(0.0).powi(3) * ROLL_SETTLE_TIME / 3.0;
        let way = self.to.position - self.from.position;
        let pose = Pose {
            position: self.from.position + way * share + self.detour * swing + self.motion.velocity * drift,
            orientation: (DQuat::from_axis_angle(self.to.orientation * DVec3::Y, self.spin * share)
                * self.settled.slerp(self.flat, share)
                * DQuat::from_scaled_axis(-self.motion.turning * to_go))
            .normalize(),
        };
        let velocity = (way * slope + self.detour * swing_slope) / self.duration + self.motion.velocity * drift_slope;
        (pose, velocity)
    }
}

impl Berthing {
    /// Plans a tug's way from `from`, where it has `motion`, into its berth at
    /// `to`: the quickest way that's clear of the Meridian's hull and of the
    /// other tug's, or the one that comes nearest to being clear. `aside` points away
    /// from the other berth. Each of `other` is where the other tug may be some
    /// seconds from now, and `it_stays` is whether that's its own berth.
    /// `None`: the other tug is in every way, and will move on.
    pub(super) fn plan(
        from: Pose,
        motion: Motion,
        to: Pose,
        aside: DVec3,
        other: &[&dyn Fn(f64) -> Pose],
        it_stays: bool,
    ) -> Option<Self> {
        // No way is any clearer than the place it starts from.
        let clear = depth_over(DEEPEST, from) + 0.01;
        let crowding = |way: &Self, enough| other.iter().map(|other| way.crowding(other, enough)).fold(0.0, f64::max);
        let mut ways: Vec<_> = ways(from, motion, to, aside).map(Self::new).collect();
        ways.sort_by(|a, b| a.duration().total_cmp(&b.duration()));
        // How bad each way is at least, m, and which it is.
        let mut faults = Vec::new();
        for (i, way) in ways.iter().enumerate() {
            let crowding = crowding(way, 0.0);
            if crowding > 0.0 {
                if it_stays {
                    faults.push((crowding, i));
                }
                continue;
            }
            let depth = way.deepest(clear);
            if depth <= clear {
                return Some(ways.swap_remove(i));
            }
            faults.push((depth, i));
        }
        faults.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut least, mut best) = (f64::INFINITY, None);
        for (at_least, i) in faults {
            if at_least >= least {
                break;
            }
            let crowding = crowding(&ways[i], least);
            let fault = crowding + ways[i].deepest(least - crowding);
            if fault < least {
                (least, best) = (fault, Some(i));
            }
        }
        best.map(|i| ways.swap_remove(i))
    }

    fn new(legs: Vec<Leg>) -> Self {
        Self { legs, elapsed: 0.0 }
    }

    /// The tug's pose and velocity `time` seconds after the catch. Each leg
    /// adds its move and its turn to those before, which are all but over.
    fn at(&self, mut time: f64) -> (Pose, DVec3) {
        let (first, legs) = self.legs.split_first().expect("a way has a leg");
        let (mut pose, mut velocity) = first.at(time);
        for (last, leg) in self.legs.iter().zip(legs) {
            time -= last.time_to(leg);
            let (there, more) = leg.at(time.max(0.0));
            pose.position += there.position - leg.from.position;
            pose.orientation = (pose.orientation * leg.from.orientation.inverse() * there.orientation).normalize();
            velocity += more;
        }
        (pose, velocity)
    }

    /// Draws the tug on for `dt` seconds. Returns its pose and velocity, and
    /// whether it's in its berth.
    pub(super) fn draw_in(&mut self, dt: f64) -> (Pose, DVec3, bool) {
        self.elapsed += dt;
        let (pose, velocity) = self.at(self.elapsed);
        (pose, velocity, self.elapsed >= self.duration())
    }

    /// Where the tug will be `time` seconds from now.
    pub(super) fn ahead(&self, time: f64) -> Pose {
        self.at(self.elapsed + time).0
    }

    fn duration(&self) -> f64 {
        let before_last: f64 = self.legs.windows(2).map(|legs| legs[0].time_to(&legs[1])).sum();
        before_last + self.legs.last().expect("a way has a leg").duration
    }

    /// How far the tug's hull comes into the room it should leave the other
    /// tug's on the rest of the way, m, or something over `enough` if that's
    /// less. Tugs that start out closer than `APART`, or one in the other,
    /// have to part and never close in again.
    pub(super) fn crowding(&self, other: impl Fn(f64) -> Pose, enough: f64) -> f64 {
        let looks = ((self.duration() - self.elapsed) / LOOK_EVERY).ceil() as u32;
        let mut widest = f64::NEG_INFINITY;
        let mut crowding: f64 = 0.0;
        for time in (0..=looks).map(|i| f64::from(i) * LOOK_EVERY) {
            let gap = hull_gap(self.ahead(time), other(time));
            widest = widest.max(gap);
            crowding = crowding.max(widest.min(APART * (time / SETTLE_TIME).min(1.0)) - gap);
            if crowding > enough {
                break;
            }
        }
        crowding
    }

    /// How deep the way takes the tug's hull into the margin round the
    /// Meridian's, m, or something over `enough` if that's less.
    fn deepest(&self, enough: f64) -> f64 {
        let samples = PATH_SAMPLES * self.legs.len() as u32;
        // A few poses all along the way first: they rule most bad ways out.
        let order = [0, 4, 2, 6, 1, 3, 5, 7].into_iter().flat_map(|first| (first..=samples).step_by(8));
        let mut deepest = 0.0;
        for i in order {
            deepest = depth_over(deepest, self.at(self.duration() * f64::from(i) / f64::from(samples)).0);
            if deepest > enough {
                break;
            }
        }
        deepest
    }
}

/// The ways to try from `from` into the berth at `to` (see `Berthing::plan`).
fn ways(from: Pose, motion: Motion, to: Pose, aside: DVec3) -> impl Iterator<Item = Vec<Leg>> {
    let off = move |[lift, out, away]: [f64; 3]| to.orientation * DVec3::new(0.0, lift, -out) + aside * away;
    let direct = DETOURS.into_iter().map(move |detour| vec![Leg::new(from, motion, to, off(detour))]);

    let out = to.orientation * DVec3::NEG_Z;
    let nose = from.orientation * DVec3::NEG_Z;
    // The tug backs out along its own length, the way it came in, or straight out.
    let along = if nose.dot(out) < 0.0 { -nose } else { nose };
    let by_turning = TURNING_PLACES.into_iter().flat_map(move |place| {
        let place = Pose { position: to.position + off(place), ..to };
        let there = |from: Pose, motion: Motion| {
            [Leg::new(from, motion, place, DVec3::ZERO), Leg::new(place, Motion::default(), to, DVec3::ZERO)]
        };
        let backing_out = [along, out].map(|back| {
            let distance = (place.position - from.position).dot(out).max(0.0) / back.dot(out).max(0.5);
            let clear = Pose { position: from.position + back * distance, ..from };
            let mut legs = vec![Leg::new(from, motion, clear, DVec3::ZERO)];
            legs.extend(there(clear, Motion::default()));
            legs
        });
        [Vec::from(there(from, motion))].into_iter().chain(backing_out)
    });
    direct.chain(by_turning)
}
