//! The way a berth draws a tug in: planned when the berth catches the tug,
//! so that the hull keeps clear of the Meridian's and of the other tug's.
//!
//! A tug that fits as it came goes in along one smooth curve, turning as it
//! goes. A tug that doesn't, say one with its nose in the bay's mouth and its
//! wide side across the opening, first backs out of the mouth, turns there,
//! and then goes straight in.

use std::f64::consts::PI;

use glam::{DMat3, DQuat, DVec3};

use super::contact::{depth_over, hulls_within};
use super::turning::{ROLL_EASE, ROLL_RATE};
use crate::game::meridian::Pose;

/// How far into the margin round the Meridian's hull a berth may take a tug on
/// its way in, m. The margin is 1.1 m, so the hulls don't meet.
const DEEPEST: f64 = 1.0;

/// A leg takes `LEG_TIME`, `TURN_TIME` more for turning a tug end for end
/// (less for less of a turn), and a second more for each `HAUL_SPEED` metres
/// past `SHORT_HAUL` that the tug goes, detour included.
const LEG_TIME: f64 = 3.0; // s
const TURN_TIME: f64 = 3.0; // s
const HAUL_SPEED: f64 = 5.0; // m/s
const SHORT_HAUL: f64 = 13.0; // m
/// A berth stops the drift a tug came in with over this long, s.
const SETTLE_TIME: f64 = 1.5;
/// A berth stops the roll a tug came in with over this long, s: no harder than
/// the roll stops when its pilot lets go of the key.
const ROLL_SETTLE_TIME: f64 = 2.0 * ROLL_EASE;
/// Ways out of the bay's walls while a tug turns on its way straight in, tried
/// in order: metres off the berth's floor and metres out towards the bay's
/// mouth, at the furthest.
const DETOURS: [[f64; 2]; 9] =
    [[0.0, 0.0], [2.0, 0.0], [4.0, 0.0], [4.0, 6.0], [4.0, 12.0], [4.0, 18.0], [4.0, 24.0], [4.0, 30.0], [2.0, 36.0]];
/// Places outside the mouth for a tug to turn that can't on its way in: metres
/// off the berth's floor, out from the berth, and away from the other berth.
const TURNING_PLACES: [[f64; 3]; 5] =
    [[5.0, 30.0, 0.0], [7.0, 34.0, 0.0], [10.0, 40.0, 0.0], [6.0, 36.0, 8.0], [10.0, 42.0, 14.0]];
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
    /// `to`: the most direct way that's clear of the Meridian's hull and of the
    /// other tug's. `aside` points away from the other berth, and `other` says
    /// where the other tug will be some seconds from now, if there is one.
    /// `None`: every way is blocked.
    pub(super) fn plan(
        from: Pose,
        motion: Motion,
        to: Pose,
        aside: DVec3,
        other: Option<impl Fn(f64) -> Pose>,
    ) -> Option<Self> {
        // No tug flies this deep into the margin, but one put there still gets home.
        let inside = depth_over(DEEPEST, from) > DEEPEST;
        ways(from, motion, to, aside).map(|legs| Self { legs, elapsed: 0.0 }).find(|way| {
            let blocked = other.as_ref().is_some_and(|other| way.meets(other));
            !blocked && (inside || way.is_clear())
        })
    }

    /// The tug's pose and velocity `time` seconds after the catch.
    fn at(&self, mut time: f64) -> (Pose, DVec3) {
        let (last, legs) = self.legs.split_last().expect("a way has a leg");
        for leg in legs {
            if time < leg.duration {
                return leg.at(time);
            }
            time -= leg.duration;
        }
        last.at(time)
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
        self.legs.iter().map(|leg| leg.duration).sum()
    }

    /// Whether the tug's hull comes near the other tug's on the way.
    fn meets(&self, other: impl Fn(f64) -> Pose) -> bool {
        let looks = (self.duration() / LOOK_EVERY).ceil() as u32;
        (0..=looks).map(|i| f64::from(i) * LOOK_EVERY).any(|time| {
            // Two tugs that start out closer than `APART` only have to part.
            let room = APART * (time / SETTLE_TIME).min(1.0);
            hulls_within(room, self.at(time).0, other(time))
        })
    }

    /// Whether the tug's hull keeps clear of the Meridian's on the way.
    fn is_clear(&self) -> bool {
        self.legs.iter().all(|leg| {
            (0..=PATH_SAMPLES).all(|i| {
                let (pose, _) = leg.at(leg.duration * f64::from(i) / f64::from(PATH_SAMPLES));
                depth_over(DEEPEST, pose) <= DEEPEST
            })
        })
    }
}

/// The ways from `from` into the berth at `to`, in the order to try them (see
/// `Berthing::plan`).
fn ways(from: Pose, motion: Motion, to: Pose, aside: DVec3) -> impl Iterator<Item = Vec<Leg>> {
    let off = move |lift: f64, out: f64| to.orientation * DVec3::new(0.0, lift, -out);
    let direct = DETOURS.into_iter().map(move |[lift, out]| vec![Leg::new(from, motion, to, off(lift, out))]);

    let out = to.orientation * DVec3::NEG_Z;
    let nose = from.orientation * DVec3::NEG_Z;
    // The tug backs out along its own length, the way it came in, or straight out.
    let along = if nose.dot(out) < 0.0 { -nose } else { nose };
    let by_turning = TURNING_PLACES.into_iter().flat_map(move |[lift, far, away]| {
        let place = Pose { position: to.position + off(lift, far) + aside * away, ..to };
        [along, out].map(|back| {
            let distance = (place.position - from.position).dot(out).max(0.0) / back.dot(out).max(0.5);
            let clear = Pose { position: from.position + back * distance, ..from };
            vec![
                Leg::new(from, motion, clear, DVec3::ZERO),
                Leg::new(clear, Motion::default(), place, DVec3::ZERO),
                Leg::new(place, Motion::default(), to, DVec3::ZERO),
            ]
        })
    });
    direct.chain(by_turning)
}
