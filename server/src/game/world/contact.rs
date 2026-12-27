//! Keeping a tug's hull out of the Meridian's, and sliding it along what it
//! meets.
//!
//! The Meridian's hull is a distance field (meridian.rs) and a tug's is a box,
//! covered here with points half a metre apart. [`move_past_meridian`] moves a
//! tug in short steps. After each step it finds the box's deepest point in the
//! field and pushes the tug out against the faces that point is on, until the
//! hull is clear, and takes the speed into each surface off the tug. What's
//! left of the tug's velocity slides it along. A tug pressed squarely on
//! something narrow, such as the end of a guide boom, slips off towards the
//! nearer edge of its own hull.
//!
//! The berths (berthing.rs) use the same points to plan a tug's way in.

use std::ops::Range;
use std::sync::LazyLock;

use glam::{DMat3, DQuat, DVec3, UVec3};

use super::Mothership;
use super::flight::{BOUNCE, HULL_BOX_CENTRE, HULL_BOX_HALF, HULL_REACH};
use super::impacts::{LEANING, Strike};
use super::ship::Ship;
use crate::game::meridian::{self, Pose};
use crate::protocol::Obstacle;

/// The furthest a step near the Meridian carries any part of a tug's hull, m:
/// less than the thinnest part of the distance field, a radiator panel's 2 m slab.
pub(super) const SWEEP_STEP: f64 = 1.0;
/// The most of the 1.1 m margin round the Meridian's hull that a tug may have
/// as slack, m (see `Ship::hull_slack`): a launched tug has all of it until
/// it's clear of its berth, and a jammed one gains some.
pub(super) const HULL_SLACK: f64 = 0.8;
/// Pushes tried to get a tug's hull clear after a step, and changes of course
/// tried for a step that the pushes can't clear.
const MAX_PUSHES: usize = 8;
const MAX_SLIDES: usize = 3;
/// A hull this deep is clear, m.
const TOUCHING: f64 = 0.0005;
/// How deep a turn, and a move, may leave a hull that was clear before, m.
const TURN_SLOP: f64 = 0.002;
const MOVE_SLOP: f64 = 0.01;
/// The fastest a tug that turns against a wall pushes itself off, m/s: a turn
/// that would take a harder shove goes slower. And how often a turn is tried
/// again, smaller, to keep to that.
const SHOVE: f64 = 3.0;
const MAX_TURNS: usize = 6;
/// A move that's too deep by less than this only rubs, m: the tug's slack grows
/// to let it by, so that no unevenness holds a tug in a gap it flew into.
const RUB: f64 = 0.005;

/// How much of the speed that a leaning tug loses goes into slipping off
/// sideways: at the middle of its hull, and more by the edges.
const SLIP: [f64; 2] = [0.15, 0.35];
/// A leaning tug slips if it's already sliding that way at a speed between
/// these, m/s: neither well under way nor sliding the other way.
const SLIPPING: Range<f64> = -0.5..4.0;
/// Of points about as deep, the tug slips off the one nearest the hull's edge:
/// an edge counts for this much depth, m, and a corner for twice that.
const EDGE_FIRST: f64 = 0.01;

/// Most the hull's points are apart, and the size of the patches they're
/// searched by, m.
const POINT_SPACING: f64 = 0.5;
const PATCH_SIZE: f64 = 4.0;
/// Most the distance field changes over a metre, m: a little over 1, since
/// it's interpolated.
const STEEPEST: f64 = 1.15;
/// Points this near the Meridian's hull are remembered between searches, m.
const NEAR: f64 = 0.25;

/// The middles of the front and back faces of a tug's hull box, ship-local.
pub(super) const HULL_ENDS: [DVec3; 2] = [
    DVec3::new(HULL_BOX_CENTRE.x, HULL_BOX_CENTRE.y, HULL_BOX_CENTRE.z - HULL_BOX_HALF.z),
    DVec3::new(HULL_BOX_CENTRE.x, HULL_BOX_CENTRE.y, HULL_BOX_CENTRE.z + HULL_BOX_HALF.z),
];

/// Points over a tug's hull box, in patches of patches so that a search can
/// skip those far from the Meridian.
struct HullSurface {
    /// Each patch holds a range of `small`.
    large: Vec<Patch>,
    /// Each patch holds a range of `points`.
    small: Vec<Patch>,
    points: Vec<HullPoint>,
}

#[derive(Clone, Copy)]
struct HullPoint {
    /// Ship-local.
    at: DVec3,
    /// Which faces of the box the point is on: -1, 0 or 1 per axis.
    faces: DVec3,
}

/// Part of the hull box's surface: everything within `reach` of `centre`.
struct Patch {
    centre: DVec3,
    reach: f64,
    within: Range<usize>,
}

static HULL: LazyLock<HullSurface> = LazyLock::new(|| {
    let cells = (HULL_BOX_HALF * 2.0 / POINT_SPACING).ceil().as_uvec3();
    let blocks = (HULL_BOX_HALF * 2.0 / PATCH_SIZE).ceil().as_uvec3();
    let mut points = Vec::new();
    for i in 0..=cells.x {
        for j in 0..=cells.y {
            for k in 0..=cells.z {
                let index = UVec3::new(i, j, k);
                let share = index.as_dvec3() / cells.as_dvec3() * 2.0 - 1.0;
                let faces = share.trunc(); // -1 or 1 on a face, and 0 between
                if faces == DVec3::ZERO {
                    continue;
                }
                let large = (index * blocks / (cells + 1)).to_array();
                let small = (index * blocks * 2 / (cells + 1)).to_array();
                points.push((large, small, HullPoint { at: HULL_BOX_CENTRE + share * HULL_BOX_HALF, faces }));
            }
        }
    }
    points.sort_by_key(|&(large, small, _)| (large, small));

    let patch = |points: &[(_, _, HullPoint)], within: Range<usize>| {
        let all = points.iter().map(|(_, _, point)| point.at);
        let low = all.clone().fold(DVec3::INFINITY, DVec3::min);
        let high = all.clone().fold(DVec3::NEG_INFINITY, DVec3::max);
        let centre = (low + high) / 2.0;
        Patch { centre, reach: all.map(|at| at.distance(centre)).fold(0.0, f64::max), within }
    };
    let (mut large, mut small) = (Vec::new(), Vec::new());
    let mut start = 0;
    for block in points.chunk_by(|a, b| a.0 == b.0) {
        let first = small.len();
        for part in block.chunk_by(|a, b| a.1 == b.1) {
            small.push(patch(part, start..start + part.len()));
            start += part.len();
        }
        large.push(patch(block, first..small.len()));
    }
    HullSurface { large, small, points: points.into_iter().map(|(_, _, point)| point).collect() }
});

/// Where a tug's hull is deepest in the Meridian's.
struct Contact {
    /// m.
    depth: f64,
    /// The deepest of the hull's points, and where it is in the Meridian's frame.
    point: HullPoint,
    at: DVec3,
    /// The point nearest the hull's edge of those about as deep.
    edge: HullPoint,
}

/// The points of a tug's hull near the Meridian's, found at `pose`. They serve
/// until the tug has moved far enough for others to reach the hull.
#[derive(Default)]
struct Near {
    points: Vec<HullPoint>,
    pose: Option<Pose>,
    /// Where the hull last met the Meridian's, in the Meridian's frame.
    met: Option<DVec3>,
}

impl Near {
    /// Where the hull of a tug at `pose` (Meridian's frame) is deepest in the
    /// Meridian's. `None`: it's clear.
    fn contact(&mut self, pose: Pose) -> Option<Contact> {
        let turn = DMat3::from_quat(pose.orientation);
        let still_near = self.pose.is_some_and(|last| {
            let turned = pose.orientation.angle_between(last.orientation) * HULL_REACH;
            (pose.position.distance(last.position) + turned) * STEEPEST < NEAR
        });
        if !still_near {
            self.points.clear();
            self.pose = Some(pose);
            let clearance = |at: DVec3| meridian::clearance(pose.position + turn * at);
            let near = |patch: &&Patch| clearance(patch.centre) - patch.reach * STEEPEST < NEAR;
            for large in HULL.large.iter().filter(near) {
                for small in HULL.small[large.within.clone()].iter().filter(near) {
                    let points = &HULL.points[small.within.clone()];
                    self.points.extend(points.iter().filter(|point| clearance(point.at) < NEAR));
                }
            }
        }

        let mut contact: Option<Contact> = None;
        let mut most = 0.0;
        for &point in &self.points {
            let at = pose.position + turn * point.at;
            let depth = -meridian::clearance(at);
            if depth <= 0.0 {
                continue;
            }
            let contact = contact.get_or_insert(Contact { depth, point, at, edge: point });
            if depth > contact.depth {
                (contact.depth, contact.point, contact.at) = (depth, point, at);
            }
            let weight = depth + EDGE_FIRST * point.faces.abs().element_sum();
            if weight > most {
                (contact.edge, most) = (point, weight);
            }
        }
        self.met = contact.as_ref().map(|contact| contact.at).or(self.met);
        contact
    }
}

impl Contact {
    /// The world direction that takes `ship` out, and how much shallower it
    /// gets for each metre that way. The way out is up the field's slope, but
    /// only against the faces that the point is on: a boom under the hull's
    /// belly lifts the tug, and never shoves it along the boom.
    fn way_out(&self, ship: &Ship, ms: &Mothership) -> (DVec3, f64) {
        let slope = ms.orientation * meridian::slope(self.at);
        let local = ship.orientation.inverse() * slope;
        let against = local * DVec3::select((local * self.point.faces).cmplt(DVec3::ZERO), DVec3::ONE, DVec3::ZERO);
        let way = if against.length() > 0.3 * slope.length() { ship.orientation * against } else { slope };
        let out = way.try_normalize().unwrap_or(DVec3::Y);
        (out, slope.dot(out).max(0.5))
    }

    /// The way for `ship` to slip off the obstacle, along its surface facing
    /// `out`: towards the hull's middle, so that the nearer edge comes clear.
    fn slip(&self, ship: &Ship, out: DVec3) -> DVec3 {
        let HullPoint { at, faces } = self.edge;
        let from_middle = (at - HULL_BOX_CENTRE) / HULL_BOX_HALF;
        let slip = (from_middle.signum() * SLIP[0] + from_middle * SLIP[1]) * (1.0 - faces.abs());
        (ship.orientation * -slip).reject_from_normalized(out)
    }

    /// Takes `ship`'s speed into the surface facing `out` off it, and notes the strike.
    fn stop(&self, ship: &mut Ship, ms: &Mothership, out: DVec3) {
        let velocity = ship.velocity - ms.velocity;
        let speed = -velocity.dot(out);
        if speed <= 0.0 {
            return;
        }
        let bounce = if speed < LEANING { 1.0 } else { 1.0 + BOUNCE };
        ship.velocity += out * speed * bounce;
        if speed < LEANING {
            let slip = self.slip(ship, out);
            let sliding = velocity.dot(slip.normalize_or_zero());
            if SLIPPING.contains(&sliding) {
                // The slip only turns the speed the surface took: it never adds any.
                ship.velocity += (slip * speed).clamp_length_max(sliding.hypot(speed) - sliding);
            }
        }
        if !ship.strikes.scrapes(speed, velocity.reject_from_normalized(out).length()) {
            let at = ms.to_world(self.at) + out * self.depth;
            let impulse = speed * bounce * ship.mass();
            ship.strike(Strike { with: Obstacle::Meridian, other: None, at, push: out, speed, impulse });
        }
    }
}

/// Moves `ship` for a tick near the Meridian, turning it to `turned` on the way.
///
/// The tug goes in steps short enough not to miss a thin part. Each step moves
/// the tug, then turns it where it is. A tug that turns against a wall pushes itself off, and turns no
/// faster than `SHOVE` allows. If a step can't turn without jamming the hull,
/// say with the tail between the bay's walls, the tug flies on without
/// turning. If a step can't move, the tug stays where it was, at rest. A tug
/// may sit up to its `hull_slack` into the margin round the Meridian's hull,
/// until it's clear.
pub(super) fn move_past_meridian(ship: &mut Ship, mut turned: Option<DQuat>, ms: &Mothership, dt: f64) {
    let from = ship.orientation;
    let travel = ship.velocity.length() * dt + turned.map_or(0.0, |to| from.angle_between(to)) * HULL_REACH;
    let steps = (travel / SWEEP_STEP).ceil().max(1.0);
    let h = dt / steps;
    let mut near = Near::default();
    // How much deeper than its slack the hull is, and how far the turn may still push the tug.
    let mut depth = near.contact(ms.local(ship)).map_or(0.0, |contact| (contact.depth - ship.hull_slack).max(0.0));
    let mut shove = SHOVE * dt;

    for step in 1..=steps as usize {
        // Each try starts over from the same place, on the course the last one was left with.
        let position = ship.position;
        let limit = depth.max(MOVE_SLOP);
        let mut least = f64::INFINITY;
        for _ in 0..MAX_SLIDES {
            ship.position = position + ship.velocity * h;
            least = push_out(ship, ms, &mut near).min(least);
            if least <= limit {
                break;
            }
        }
        if least > limit {
            ship.position = position;
            jam(ship, ms, near.met);
            if least < limit + RUB && ship.hull_slack < HULL_SLACK {
                ship.hull_slack += least;
            }
            break;
        }
        depth = least;

        if let Some(to) = turned {
            let next = from.slerp(to, step as f64 / steps).normalize();
            match turn_against(ship, next, ms, &mut near, depth.max(TURN_SLOP), shove) {
                Some((left, pushed)) => (depth, shove) = (left, shove - pushed),
                None => turned = None,
            }
            if ship.orientation != next {
                turned = None;
            }
        }
    }
    if ship.hull_slack > 0.0 && near.contact(ms.local(ship)).is_none() {
        ship.hull_slack = 0.0;
    }
}

/// Turns `ship` towards `next` where it is, as far as it gets while its hull
/// is pushed out of the Meridian's by no more than `shove` metres. Returns how
/// deep that leaves the hull and how far it was pushed, m. `None`: the hull
/// would jam deeper than `limit`, so the turn never happened.
fn turn_against(
    ship: &mut Ship,
    next: DQuat,
    ms: &Mothership,
    near: &mut Near,
    limit: f64,
    shove: f64,
) -> Option<(f64, f64)> {
    let (position, orientation, velocity, struck) =
        (ship.position, ship.orientation, ship.velocity, ship.strikes.hardest());
    let mut share = 1.0;
    for _ in 0..MAX_TURNS {
        ship.orientation = if share < 1.0 { orientation.slerp(next, share).normalize() } else { next };
        let left = push_out(ship, ms, near);
        let pushed = ship.position.distance(position);
        if left <= limit && pushed <= shove {
            return Some((left, pushed));
        }
        (ship.position, ship.orientation, ship.velocity) = (position, orientation, velocity);
        ship.strikes.set_hardest(struck);
        share *= (0.9 * shove / pushed.max(1e-9)).clamp(0.1, 0.5);
    }
    None
}

/// Stops `ship` dead against the Meridian's hull, which it met at `met`
/// (Meridian's frame), and notes the strike.
fn jam(ship: &mut Ship, ms: &Mothership, met: Option<DVec3>) {
    let lost = ms.velocity - ship.velocity;
    if let (Some(push), Some(met)) = (lost.try_normalize(), met) {
        let speed = lost.length();
        let strike = Strike {
            with: Obstacle::Meridian,
            other: None,
            at: ms.to_world(met),
            push,
            speed,
            impulse: speed * ship.mass(),
        };
        ship.strike(strike);
    }
    ship.velocity = ms.velocity;
}

/// Pushes `ship`'s hull out of the Meridian's, down to its slack, and takes its
/// speed into each surface off it. Returns how much deeper than its slack the
/// hull still is at best, m: 0 unless the hull is jammed between walls.
fn push_out(ship: &mut Ship, ms: &Mothership, near: &mut Near) -> f64 {
    let mut best = (f64::INFINITY, ship.position);
    let mut last = DVec3::ZERO;
    for push in 0..=MAX_PUSHES {
        let Some(contact) = near.contact(ms.local(ship)) else { return 0.0 };
        let depth = contact.depth - ship.hull_slack;
        if depth <= TOUCHING {
            return depth.max(0.0);
        }
        if depth < best.0 {
            best = (depth, ship.position);
        }
        if push == MAX_PUSHES {
            break;
        }
        let (out, gain) = contact.way_out(ship, ms);
        // Between two walls, half a push back settles in the middle. Whole ones go to and fro.
        let share = if out.dot(last) < -0.5 { 0.5 } else { 1.0 };
        ship.position += out * (depth / gain * share);
        contact.stop(ship, ms, out);
        last = out;
    }
    ship.position = best.1;
    best.0
}

/// How far the hull of a tug at `pose` (Meridian's frame) is into the margin
/// round the Meridian's, m, or `least` if that's more.
pub(super) fn depth_over(least: f64, pose: Pose) -> f64 {
    let turn = DMat3::from_quat(pose.orientation);
    let depth = |at: DVec3| -meridian::clearance(pose.position + turn * at);
    let mut deepest = least;
    for large in &HULL.large {
        if depth(large.centre) + large.reach * STEEPEST <= deepest {
            continue;
        }
        for small in &HULL.small[large.within.clone()] {
            if depth(small.centre) + small.reach * STEEPEST > deepest {
                deepest = HULL.points[small.within.clone()].iter().map(|p| depth(p.at)).fold(deepest, f64::max);
            }
        }
    }
    deepest
}

/// The gap between the hulls of two tugs at `a` and `b`, m, or less where they
/// face each other corner to corner. Below 0, the hulls overlap by that much.
/// Two boxes are as far apart as they are along the best of their faces'
/// normals and the lines square to an edge of each.
pub(super) fn hull_gap(a: Pose, b: Pose) -> f64 {
    let centre = |pose: Pose| pose.position + pose.orientation * HULL_BOX_CENTRE;
    let between = centre(b) - centre(a);
    if between.length() > 3.0 * HULL_REACH {
        return between.length() - 2.0 * HULL_REACH;
    }
    let boxes = [DMat3::from_quat(a.orientation), DMat3::from_quat(b.orientation)];
    let along = |axis: DVec3| {
        let reach: f64 = boxes.iter().map(|turn| (turn.transpose() * axis).abs().dot(HULL_BOX_HALF)).sum();
        between.dot(axis).abs() - reach
    };
    let [a, b] = boxes.map(|turn| [turn.x_axis, turn.y_axis, turn.z_axis]);
    let edges = a.iter().flat_map(|x| b.iter().filter_map(move |y| x.cross(*y).try_normalize()));
    a.iter().chain(&b).copied().chain(edges).map(along).fold(f64::NEG_INFINITY, f64::max)
}

/// The points a tug's hull is tested at, ship-local.
#[cfg(test)]
pub(super) fn hull_points() -> impl Iterator<Item = DVec3> {
    HULL.points.iter().map(|point| point.at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::field::Rng;
    use crate::game::world::docking::Dock;
    use crate::game::world::test_support::*;
    use crate::game::world::{Controls, World};
    use crate::protocol::MiningEvent;

    /// A number from 0 to 1.
    fn share(rng: &mut Rng) -> f64 {
        rng.next_u64() as f64 / u64::MAX as f64
    }

    /// A direction, any as likely as another.
    fn direction(rng: &mut Rng) -> DVec3 {
        loop {
            let v = DVec3::new(share(rng), share(rng), share(rng)) * 2.0 - 1.0;
            if (0.05..1.0).contains(&v.length()) {
                return v.normalize();
            }
        }
    }

    /// Directions spread evenly all round.
    fn all_round(count: u32) -> impl Iterator<Item = DVec3> {
        (0..count).map(move |i| {
            let z = 2.0 * (f64::from(i) + 0.5) / f64::from(count) - 1.0;
            let (sin, cos) = (f64::from(i) * 2.399_963).sin_cos();
            DVec3::new(cos, sin, 0.0) * (1.0 - z * z).sqrt() + DVec3::Z * z
        })
    }

    /// Puts P1's tug at `position`, flying at `velocity` with its nose along `nose`.
    fn put(world: &mut World, position: DVec3, nose: DVec3, velocity: DVec3) {
        let s = ship_mut(world, P1);
        s.dock = Dock::Free;
        (s.position, s.velocity, s.drift, s.hull_slack) = (position, velocity, None, 0.0);
        s.orientation = look_rotation(nose, DQuat::IDENTITY).unwrap();
        s.propellant = 18.0;
    }

    /// A tick of flight and nothing else. The berths don't work, so no catch
    /// can hide a tug that's stuck.
    fn tick(world: &mut World) {
        world.tick += 1;
        world.fly_ships(DT);
    }

    /// Flies P1's tug on `stick` for `seconds`. Returns the furthest it got
    /// from where it was, m.
    fn furthest(world: &mut World, stick: DVec3, aim: DVec3, seconds: f64) -> f64 {
        let start = ship(world, P1).position;
        world.set_input(P1, aimed(stick, aim));
        let mut furthest: f64 = 0.0;
        for _ in 0..(seconds / DT) as usize {
            tick(world);
            furthest = furthest.max(ship(world, P1).position.distance(start));
        }
        furthest
    }

    #[test]
    fn a_search_finds_the_hulls_deepest_point() {
        let mut rng = Rng::new(3);
        let mut found = 0;
        for _ in 0..400 {
            let at = DVec3::new(0.0, -50.0, 55.0) + direction(&mut rng) * 45.0 * share(&mut rng);
            let mut pose = Pose {
                position: at,
                orientation: look_rotation(direction(&mut rng), DQuat::from_rotation_z(share(&mut rng) * 6.0)).unwrap(),
            };
            let mut near = Near::default();
            // The second look, a little further on, uses what the first one found.
            for _ in 0..2 {
                let depths = HULL.points.iter().map(|p| -meridian::clearance(pose.position + pose.orientation * p.at));
                let deepest = depths.fold(0.0, f64::max);
                let searched = near.contact(pose).map_or(0.0, |contact| contact.depth);
                assert!((searched - deepest).abs() < 1e-9, "{searched} m, not {deepest}, at {}", pose.position);
                assert!((depth_over(0.0, pose) - deepest).abs() < 1e-9, "at {}", pose.position);
                found += usize::from(deepest > 0.0);
                pose.position += direction(&mut rng) * 0.05;
                pose.orientation *= DQuat::from_axis_angle(direction(&mut rng), 0.005);
            }
        }
        assert!(found > 100, "most of these tugs should be in a wall, not {found}");
    }

    #[test]
    fn two_hulls_overlap_only_where_they_share_a_point() {
        let mut rng = Rng::new(5);
        let inside = |pose: Pose, at: DVec3| {
            let local = pose.orientation.inverse() * (at - pose.position) - HULL_BOX_CENTRE;
            local.abs().cmplt(HULL_BOX_HALF).all()
        };
        let mut overlaps = 0;
        for _ in 0..300 {
            let mut pose = || Pose {
                position: direction(&mut rng) * 11.0 * share(&mut rng),
                orientation: look_rotation(direction(&mut rng), DQuat::IDENTITY).unwrap(),
            };
            let (a, b) = (pose(), pose());
            let shared = |a: Pose, b: Pose| HULL.points.iter().any(|p| inside(b, a.position + a.orientation * p.at));
            let share = shared(a, b) || shared(b, a);
            // The points are half a metre apart, so boxes that only just cross may share none.
            assert!(!share || hull_gap(a, b) <= 0.0, "{a:?} and {b:?} share a point");
            assert!(share || hull_gap(a, b) > -1.0, "{a:?} and {b:?} share no point");
            overlaps += usize::from(share);
        }
        assert!((50..290).contains(&overlaps), "{overlaps}");
    }

    /// Tugs thrown at the bay, or turned about in it after a launch, whose
    /// pilots then hold one stick: `check` sees each tug every tick, with the
    /// velocity it had the tick before, and `rest` each tug 15 s on, with its
    /// stick and where its pilot looks.
    fn hold_a_stick_about_the_bay(
        seed: u64,
        runs: u32,
        mut check: impl FnMut(&World, DVec3),
        mut rest: impl FnMut(&mut World, DVec3, DVec3),
    ) {
        let mut world = world();
        world.add_player(P1);
        let mut rng = Rng::new(seed);
        for run in 0..runs {
            if run % 3 == 0 {
                ship_mut(&mut world, P1).dock = Dock::Docked;
                world.carry_docked_ships();
                assert!(world.launch(P1));
                for _ in 0..(share(&mut rng) * 10.0 / DT) as usize {
                    tick(&mut world);
                }
            } else {
                let bay = DVec3::new(0.0, -50.0, 55.0);
                loop {
                    let away = direction(&mut rng);
                    let nose = if run % 3 == 1 { -away } else { direction(&mut rng) };
                    put(&mut world, bay + away * (25.0 + 25.0 * share(&mut rng)), nose, -away * 40.0 * share(&mut rng));
                    if margin_cut(&world, P1) == 0.0 {
                        break;
                    }
                }
            }
            let nose = ship(&world, P1).orientation * DVec3::NEG_Z;
            let aim = if run % 2 == 0 { nose } else { direction(&mut rng) };
            let stick = [aim, aim, -aim, direction(&mut rng)][(share(&mut rng) * 3.99) as usize];
            world.set_input(P1, aimed(stick, aim));
            for _ in 0..(15.0 / DT) as usize {
                let velocity = ship(&world, P1).velocity;
                tick(&mut world);
                check(&world, velocity);
            }
            rest(&mut world, stick, aim);
        }
    }

    #[test]
    fn a_tug_thrown_about_the_bay_stays_out_of_the_hull_and_gains_no_speed_from_it() {
        let mut met = 0;
        hold_a_stick_about_the_bay(
            11,
            45,
            |world, before| {
                let s = ship(world, P1);
                let cut = margin_cut(world, P1);
                met += u32::from(cut > 0.0);
                assert!(cut <= s.hull_slack + MOVE_SLOP + 1e-9, "{cut} m into the hull at {}", s.position);
                // The most its thrust adds in a tick, tanks low: 45 m/s².
                let gained = s.velocity.length() - before.length();
                assert!(gained < 45.0 * DT, "it gained {gained} m/s in a tick at {}", s.position);
            },
            |_, _, _| {},
        );
        assert!(met > 200, "these tugs should spend a while against the hull: {met} ticks");
    }

    #[test]
    fn a_tug_at_rest_against_the_hull_leaves_it_on_most_other_sticks() {
        let mut resting = 0;
        hold_a_stick_about_the_bay(
            23,
            30,
            |_, _| {},
            |world, stick, aim| {
                let start = ship(world, P1).position;
                if furthest(world, stick, aim, 1.0) > 0.5 {
                    return; // it's still under way
                }
                resting += 1;
                let (position, orientation) = (ship(world, P1).position, ship(world, P1).orientation);
                let slack = ship(world, P1).hull_slack;
                let mut ways_off = 0;
                for way in all_round(20) {
                    let s = ship_mut(world, P1);
                    s.dock = Dock::Free;
                    (s.position, s.orientation, s.velocity) = (position, orientation, DVec3::ZERO);
                    s.hull_slack = slack;
                    ways_off += u32::from(furthest(world, way, aim, 3.0) > 1.0);
                }
                assert!(ways_off >= 13, "from {start}, only {ways_off} of 20 ways to thrust move the tug");
            },
        );
        assert!(resting >= 3, "some of these tugs should end up at rest, not {resting}");
    }

    /// Where `side`, `lift` and `out` metres from tug 1's berth is: across the
    /// bay, off the berth's floor and out towards the mouth.
    fn from_berth(world: &World, side: f64, lift: f64, out: f64) -> DVec3 {
        let (berth, facing) = world.mothership.berth(0);
        berth + facing * DVec3::new(side, lift, -out)
    }

    #[test]
    fn a_tug_pressed_squarely_on_the_guide_booms_slips_off_them() {
        let mut world = world();
        world.add_player(P1);
        let inwards = world.mothership.berth(0).1 * DVec3::Z;
        for (side, lift) in [(0.0, -5.0), (-3.0, -4.0), (3.0, -6.0), (-8.0, -3.0)] {
            // The booms' ends are about 31 m out, with a bar across them.
            let start = from_berth(&world, side, lift, 46.0);
            put(&mut world, start, inwards, DVec3::ZERO);
            let got = furthest(&mut world, inwards, inwards, 30.0);
            // The tug's nose meets the bar after about 5 m.
            assert!(got > 12.0, "from {side}, {lift} the tug gets {got} m and stops at the booms");
        }
    }

    /// A place off the flat plate at the Meridian's bow, which faces -Z, for a tug broadside to the plate.
    const OFF_THE_PLATE: DVec3 = DVec3::new(20.0, -8.0, -227.0);

    /// A tick of flight. Returns the fastest blow it reports, m/s: 0 for none.
    fn blow(world: &mut World) -> f64 {
        world.events.clear();
        tick(world);
        world.report_impacts(DT);
        let speeds = world.events.iter().map(|event| match event {
            MiningEvent::Impact { speed, .. } => *speed,
            _ => 0.0,
        });
        speeds.fold(0.0, f64::max)
    }

    #[test]
    fn a_tug_that_slides_fast_still_reports_a_hard_blow() {
        let mut world = world();
        world.add_player(P1);
        put(&mut world, OFF_THE_PLATE, DVec3::X, DVec3::ZERO);
        world.set_input(P1, aimed(DVec3::Z, DVec3::X));
        for _ in 0..60 {
            blow(&mut world);
        }
        assert!(ship(&world, P1).strikes.in_touch(), "the tug leans on the plate");
        ship_mut(&mut world, P1).assist = false;
        ship_mut(&mut world, P1).velocity = DVec3::new(-99.0, 0.0, 15.0);
        let told = blow(&mut world);
        assert!(told > 14.0, "a blow of 15 m/s at 99 m/s along the plate is reported as {told} m/s");
    }

    #[test]
    fn a_tug_that_the_hull_stops_dead_reports_the_blow() {
        let mut world = world();
        world.add_player(P1);
        let mut rng = Rng::new(17);
        let mut stopped = 0;
        for run in 0..1600 {
            // Coasting, however the tug lies, at the clutter by the neck or by the stern, which jams some tugs.
            let clutter = [DVec3::new(20.0, 0.0, 0.0), DVec3::new(15.0, 0.0, 105.0)][run % 2];
            let at = clutter + direction(&mut rng) * 44.0;
            let course = (clutter + direction(&mut rng) * 14.0 * share(&mut rng) - at).normalize();
            put(&mut world, at, direction(&mut rng), course * (30.0 + 80.0 * share(&mut rng)));
            if margin_cut(&world, P1) > 0.0 {
                continue;
            }
            let s = ship_mut(&mut world, P1);
            (s.assist, s.strikes) = (false, Default::default());
            let nose = s.orientation * DVec3::NEG_Z;
            world.set_input(P1, aimed(DVec3::ZERO, nose));
            for _ in 0..45 {
                let before = ship(&world, P1).velocity.length();
                if before < 12.0 {
                    break;
                }
                let told = blow(&mut world);
                if ship(&world, P1).velocity == world.mothership.velocity {
                    stopped += 1;
                    assert!(told > 0.0, "run {run}: stopped dead from {before} m/s without a word");
                    break;
                }
            }
        }
        assert!(stopped >= 5, "the hull should stop some of these tugs dead, not {stopped}");
    }

    #[test]
    fn a_light_tug_on_boost_leans_on_the_hull_without_bouncing() {
        let mut world = world();
        world.add_player(P1);
        put(&mut world, OFF_THE_PLATE, DVec3::X, DVec3::ZERO);
        let push = Controls { boost: true, ..aimed(DVec3::Z, DVec3::X) };
        for i in 0..150 {
            ship_mut(&mut world, P1).propellant = 1.0;
            world.set_input(P1, push);
            let told = blow(&mut world);
            if i > 60 {
                assert_eq!(told, 0.0, "tick {i}: leaning is not a blow");
                assert!(ship(&world, P1).velocity.z > -0.01, "tick {i}: the plate throws the tug back");
            }
        }
        assert!(ship(&world, P1).strikes.in_touch());
    }

    #[test]
    fn a_tug_turning_against_a_wall_pushes_itself_off_smoothly() {
        let mut world = world();
        world.add_player(P1);
        // From broadside to the plate, nose to it and then tail to it.
        for way in [DVec3::Z, DVec3::NEG_Z] {
            put(&mut world, OFF_THE_PLATE, DVec3::X, DVec3::ZERO);
            world.set_input(P1, aimed(DVec3::Z, DVec3::X));
            for _ in 0..60 {
                tick(&mut world);
            }
            world.set_input(P1, turning(way, 0.0));
            let start = ship(&world, P1).position;
            for i in 0..150 {
                let s = ship(&world, P1);
                let (from, coasting) = (s.position, s.velocity.length() * DT);
                tick(&mut world);
                let step = ship(&world, P1).position.distance(from);
                assert!(step < 0.12 + coasting, "towards {way}, tick {i}: the tug jumps {step} m");
                let cut = margin_cut(&world, P1);
                assert!(cut < ship(&world, P1).hull_slack + MOVE_SLOP, "towards {way}, tick {i}: {cut} m in");
            }
            let s = ship(&world, P1);
            assert!((s.orientation * DVec3::NEG_Z).dot(way) > 0.99, "towards {way}: the tug gets round in 5 s");
            assert!(s.position.distance(start) > 2.0, "towards {way}: it had to push itself off");
        }
    }

    #[test]
    fn a_tug_sliding_along_the_hull_neither_shakes_nor_strikes_it_again() {
        let mut world = world();
        world.add_player(P1);
        // Broadside to the flat plate at the Meridian's bow, pushed against it at a slant.
        for slant in [0.3, 1.0, 3.0] {
            put(&mut world, OFF_THE_PLATE, DVec3::X, DVec3::ZERO);
            world.set_input(P1, aimed(DVec3::new(-slant, 0.0, 1.0).normalize(), DVec3::X));
            let (mut blows, mut last) = (0, DVec3::ZERO);
            for i in 0..60 {
                let from = ship(&world, P1).position;
                world.events.clear();
                tick(&mut world);
                world.report_impacts(DT);
                blows += world.events.iter().filter(|event| matches!(event, MiningEvent::Impact { .. })).count();
                let step = ship(&world, P1).position - from;
                // The tug bounces off the plate, comes back to it, and has settled by now.
                if i > 35 {
                    assert!(world.events.is_empty(), "slant {slant}, tick {i}: a sliding tug strikes the plate");
                    assert!(step.z.abs() < 0.005, "slant {slant}, tick {i}: the tug shakes by {} m", step.z);
                    assert!(step.x < last.x && step.y.abs() < 0.001, "slant {slant}, tick {i}: from {last} to {step}");
                }
                last = step;
            }
            assert!((1..=2).contains(&blows), "slant {slant}: {blows} blows");
        }
    }
}
