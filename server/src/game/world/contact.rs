//! Keeping a tug's hull out of the Meridian's (unfinished).
//!
//! The solver searches the hull box's surface for its deepest point in the
//! Meridian's distance field, pushes the tug out against the faces that point
//! is on, and slides the tug along what it meets. The `CALLS` and `POINTS`
//! counters and the `OLD` switch only serve the measurements in `lab.rs`:
//! delete all three with `lab.rs`.

use std::ops::Range;
use std::sync::LazyLock;

use glam::{DMat3, DQuat, DVec3};

use super::Mothership;
use super::flight::{HULL_BOX_CENTRE, HULL_BOX_HALF, HULL_REACH, bounce};
use super::impacts::Strike;
use super::ship::Ship;
use crate::game::meridian;
use crate::protocol::Obstacle;

pub(super) const SWEEP_STEP: f64 = 1.0; // m
const MAX_PUSHES: usize = 8;
const MAX_SLIDES: usize = 3;
pub(super) const TURN_SLOP: f64 = 0.002;
pub(super) const MOVE_SLOP: f64 = 0.01;
const TOUCHING: f64 = 0.0005;

const POINT_SPACING: f64 = 0.5; // m
const PATCH_SIZE: f64 = 4.0; // m
const STEEPEST: f64 = 1.15;

pub(super) struct HullPoint {
    pub(super) at: DVec3,
    /// Which faces of the box the point is on: -1, 0 or 1 per axis.
    faces: DVec3,
}
struct Patch {
    centre: DVec3,
    reach: f64,
    within: Range<usize>,
}
pub(super) struct HullSurface {
    large: Vec<Patch>,
    small: Vec<Patch>,
    pub(super) points: Vec<HullPoint>,
}

pub(super) static HULL: LazyLock<HullSurface> = LazyLock::new(|| {
    let cells = (HULL_BOX_HALF * 2.0 / POINT_SPACING).ceil().as_uvec3();
    let blocks = (HULL_BOX_HALF * 2.0 / PATCH_SIZE).ceil().as_uvec3();
    let mut points = Vec::new();
    for i in 0..=cells.x {
        for j in 0..=cells.y {
            for k in 0..=cells.z {
                let index = glam::UVec3::new(i, j, k);
                let side = |n: u32, last: u32| {
                    if n == 0 {
                        -1.0
                    } else if n == last {
                        1.0
                    } else {
                        0.0
                    }
                };
                let faces = DVec3::new(side(i, cells.x), side(j, cells.y), side(k, cells.z));
                if faces == DVec3::ZERO {
                    continue;
                }
                let at = HULL_BOX_CENTRE + (index.as_dvec3() / cells.as_dvec3() * 2.0 - 1.0) * HULL_BOX_HALF;
                let large = index * blocks / (cells + 1);
                let small = index * blocks * 2 / (cells + 1);
                points.push((large.to_array(), small.to_array(), HullPoint { at, faces }));
            }
        }
    }
    points.sort_by_key(|(large, small, _)| (*large, *small));
    let patch = |range: Range<usize>, within: Range<usize>| {
        let all = points[range].iter().map(|(_, _, p)| p.at);
        let low = all.clone().reduce(DVec3::min).unwrap();
        let high = all.clone().reduce(DVec3::max).unwrap();
        let centre = (low + high) / 2.0;
        Patch { centre, reach: all.map(|p| p.distance(centre)).fold(0.0, f64::max), within }
    };
    let (mut large, mut small) = (Vec::new(), Vec::new());
    let mut from = 0;
    for block in points.chunk_by(|a, b| a.0 == b.0) {
        let first = small.len();
        let mut start = from;
        for part in block.chunk_by(|a, b| a.1 == b.1) {
            small.push(patch(start..start + part.len(), start..start + part.len()));
            start += part.len();
        }
        large.push(patch(from..from + block.len(), first..small.len()));
        from += block.len();
    }
    HullSurface { large, small, points: points.into_iter().map(|(_, _, p)| p).collect() }
});

/// Where a tug's hull is deepest in the Meridian's.
pub(super) struct Contact {
    pub(super) depth: f64,
    point: usize,
    /// The Meridian's frame.
    local: DVec3,
}

pub static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static POINTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
const NEAR: f64 = 0.25;

/// The points of a tug's hull near the Meridian's, as of the last full search.
#[derive(Default)]
pub(super) struct Near {
    points: Vec<usize>,
    pose: Option<(DVec3, DQuat)>,
}

pub(super) fn contact(ship: &Ship, ms: &Mothership) -> Option<Contact> {
    Near::default().contact(ship, ms)
}

impl Near {
    fn contact(&mut self, ship: &Ship, ms: &Mothership) -> Option<Contact> {
        CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let to_local = ms.orientation.inverse();
        let turn = DMat3::from_quat(to_local * ship.orientation);
        let place = to_local * (ship.position - ms.position);
        let hull = &*HULL;
        let near = self.pose.is_some_and(|(position, orientation)| {
            let moved = ship.position.distance(position) + ship.orientation.angle_between(orientation) * HULL_REACH;
            moved * STEEPEST < NEAR
        });
        if !near {
            self.points.clear();
            self.pose = Some((ship.position, ship.orientation));
            let far = |patch: &Patch| meridian::clearance(place + turn * patch.centre) - patch.reach * STEEPEST >= NEAR;
            for large in hull.large.iter().filter(|patch| !far(patch)) {
                for small in hull.small[large.within.clone()].iter().filter(|patch| !far(patch)) {
                    self.points.extend(small.within.clone());
                }
            }
            POINTS.fetch_add(self.points.len(), std::sync::atomic::Ordering::Relaxed);
            self.points.retain(|&i| meridian::clearance(place + turn * hull.points[i].at) < NEAR);
        }
        let mut deepest: Option<Contact> = None;
        POINTS.fetch_add(self.points.len(), std::sync::atomic::Ordering::Relaxed);
        for &point in &self.points {
            let local = place + turn * hull.points[point].at;
            let depth = -meridian::clearance(local);
            if depth > deepest.as_ref().map_or(0.0, |d| d.depth) {
                deepest = Some(Contact { depth, point, local });
            }
        }
        deepest
    }
}

impl Contact {
    pub(super) fn at(&self, ms: &Mothership) -> DVec3 {
        ms.to_world(self.local)
    }

    /// World direction that takes the tug out, and how far along it clears `depth` metres.
    pub(super) fn way_out(&self, ship: &Ship, ms: &Mothership) -> (DVec3, f64) {
        let slope = ms.orientation * meridian::slope(self.local);
        let faces = HULL.points[self.point].faces;
        let inward = ship.orientation.inverse() * slope;
        // Only against the faces the point is on.
        let clamp = |s: f64, face: f64| if s * face < 0.0 { s } else { 0.0 };
        let cone = DVec3::new(clamp(inward.x, faces.x), clamp(inward.y, faces.y), clamp(inward.z, faces.z));
        let raw = slope.try_normalize().unwrap_or(DVec3::Y);
        let out = if cone.length() > 0.3 * slope.length() {
            (ship.orientation * cone).try_normalize().unwrap_or(raw)
        } else {
            raw
        };
        (out, slope.dot(out).max(0.5))
    }
}

pub(super) fn move_past_meridian(ship: &mut Ship, turned: Option<DQuat>, ms: &Mothership, dt: f64) {
    #[cfg(test)] // LAB
    if super::lab::OLD.load(std::sync::atomic::Ordering::Relaxed) {
        return super::lab::old::move_past_meridian(ship, turned, ms, dt);
    } // LAB
    let from = ship.orientation;
    let mut turned = turned;
    let travel = ship.velocity.length() * dt + turned.map_or(0.0, |to| from.angle_between(to)) * HULL_REACH;
    let steps = (travel / SWEEP_STEP).ceil().max(1.0);
    let h = dt / steps;
    let mut near = Near::default();
    let mut now = near.contact(ship, ms).map_or(0.0, |c| (c.depth - ship.hull_slack).max(0.0));
    for step in 1..=steps as usize {
        let (position, orientation, velocity) = (ship.position, ship.orientation, ship.velocity);
        let struck = ship.strikes.hardest();
        if let Some(to) = turned {
            ship.position += ship.velocity * h;
            ship.orientation = from.slerp(to, step as f64 / steps).normalize();
            let left = push_out(ship, ms, &mut near);
            if left <= now.max(TURN_SLOP) {
                now = left;
                continue;
            }
            // The turn never happened, nor what it struck.
            (ship.position, ship.orientation, ship.velocity) = (position, orientation, velocity);
            ship.strikes.set_hardest(struck);
            turned = None;
        }
        let mut moved = false;
        for _ in 0..MAX_SLIDES {
            ship.position = position + ship.velocity * h;
            let left = push_out(ship, ms, &mut near);
            moved = left <= now.max(MOVE_SLOP);
            if moved {
                now = left;
                break;
            }
        }
        if !moved {
            ship.position = position;
            let lost = ms.velocity - ship.velocity;
            if let (Some(push), Some(contact)) = (lost.try_normalize(), near.contact(ship, ms)) {
                let (speed, impulse) = (lost.length(), lost.length() * ship.mass());
                ship.strike(Strike { with: Obstacle::Meridian, other: None, at: contact.at(ms), push, speed, impulse });
            }
            ship.velocity = ms.velocity;
            break;
        }
    }
    if ship.hull_slack > 0.0 && near.contact(ship, ms).is_none() {
        ship.hull_slack = 0.0;
    }
}

fn push_out(ship: &mut Ship, ms: &Mothership, near: &mut Near) -> f64 {
    let mut best = (f64::INFINITY, ship.position);
    let mut last = DVec3::ZERO;
    for push in 0..=MAX_PUSHES {
        let Some(contact) = near.contact(ship, ms) else { return 0.0 };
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
        let (out, slope) = contact.way_out(ship, ms);
        let share = if out.dot(last) < -0.5 { 0.5 } else { 1.0 };
        ship.position += out * (depth / slope * share);
        bounce(ship, Obstacle::Meridian, None, contact.at(ms) + out * depth, out, ms.velocity);
        last = out;
    }
    ship.position = best.1;
    best.0
}
