//! The asteroid belt for level 1: where the rocks are, what they're made of
//! and how much each holds. Generated from a seed so a level can be replayed.
//!
//! Layout: the mothership sits at the origin facing -Z, its cargo bay opening
//! downward. The belt fills a slab off to +X. Ice clusters closest in,
//! nickel-iron spreads through the middle, and the few platinum-bearing rocks
//! sit deepest, so the rare haul is also the long one. A few rubble-pile
//! landmarks, hundreds of metres across, stand among them: not mined, but
//! solid, and something to steer by.

use std::f64::consts::{PI, TAU};

use glam::{DQuat, DVec3};

use crate::protocol::Resource;

/// An asteroid as generated, before any mining.
#[derive(Debug, Clone, PartialEq)]
pub struct Rock {
    pub resource: Resource,
    pub position: DVec3,
    pub radius: f64,
    pub tonnes: f64,
}

/// A rubble-pile landmark: loose boulders and dust held together by their
/// own gravity. Not mined, but solid. Each takes after a real asteroid (see
/// `landmark_shape`): a squat spinning top like Ryugu, a contact binary like
/// Itokawa, a long bent rock like Eros, or a faceted one like Lutetia. Ships
/// collide with `Shape::surface`; the detail clients add (lumps, boulders,
/// small craters) stays within a couple of percent of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Landmark {
    pub position: DVec3,
    /// Size, m: one unit of `shape`.
    pub radius: f64,
    pub shape: Shape,
    /// The furthest any of it reaches from `position`, m.
    pub reach: f64,
    /// Takes the landmark's local frame (+Y is its spin axis) into the world.
    pub orientation: DQuat,
    /// Picks the surface detail clients draw.
    pub seed: u32,
}

/// A landmark's shape in its own frame, in units of its radius.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    /// The main body: a top with equatorial radius 1 along Z and `stretch`
    /// along X, polar radius `squash`, and an outline that's a superellipse
    /// of exponent `profile` (2 is a spheroid, lower a sharper waist).
    pub squash: f64,
    pub stretch: f64,
    pub profile: f64,
    /// Ellipsoids unioned with the body: a second lobe, the ends of a long
    /// rock, big lumps.
    pub lobes: Vec<Lobe>,
    /// Flat faces sliced through it all.
    pub cuts: Vec<Cut>,
    /// Bowls dented into the result.
    pub craters: Vec<Crater>,
}

/// An axis-aligned ellipsoid.
#[derive(Debug, Clone, PartialEq)]
pub struct Lobe {
    pub centre: DVec3,
    pub radii: DVec3,
}

/// Nothing lies further than `offset` along the unit `normal`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub normal: DVec3,
    pub offset: f64,
}

/// A bowl around the unit direction `centre`: `size` is its angular radius
/// (rad), `depth` how far it dents the surface. Its rim stands a little proud.
#[derive(Debug, Clone, PartialEq)]
pub struct Crater {
    pub centre: DVec3,
    pub size: f64,
    pub depth: f64,
}

impl Shape {
    /// Distance from the centre to the surface along the unit `dir`: the
    /// body, unioned with the lobes, sliced by the cuts, then dented by the
    /// craters. Clients draw the same (`landmarkSurface` in
    /// client/src/render/rock-geometry.ts); keep the two in step.
    pub fn surface(&self, dir: DVec3) -> f64 {
        let across = ((dir.x / self.stretch).powi(2) + dir.z.powi(2)).sqrt();
        let along = (dir.y / self.squash).abs();
        let mut r = (across.powf(self.profile) + along.powf(self.profile)).powf(-1.0 / self.profile);
        for lobe in &self.lobes {
            if let Some(t) = lobe.exit(dir) {
                r = r.max(t);
            }
        }
        for cut in &self.cuts {
            let cos = dir.dot(cut.normal);
            if cos > 1e-6 {
                r = r.min(cut.offset / cos);
            }
        }
        for crater in &self.craters {
            let d = dir.dot(crater.centre).clamp(-1.0, 1.0).acos() / crater.size;
            if d < 1.0 {
                r -= crater.depth * (1.0 - d * d);
            } else if d < 1.3 {
                r += crater.depth * 0.25 * ((d - 1.0) / 0.3 * PI).sin();
            }
        }
        r
    }

    /// The furthest the surface gets from the centre, found by sampling it
    /// finely (so very slightly short of the true peak).
    fn extent(&self) -> f64 {
        const SAMPLES: u32 = 4000;
        let golden = PI * (3.0 - 5f64.sqrt());
        (0..SAMPLES)
            .map(|i| {
                let y = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(SAMPLES);
                let ring = (1.0 - y * y).sqrt();
                let a = golden * f64::from(i);
                self.surface(DVec3::new(ring * a.cos(), y, ring * a.sin()))
            })
            .fold(0.0, f64::max)
    }
}

impl Lobe {
    /// How far a ray from the landmark's centre along the unit `dir` goes
    /// before it leaves this lobe, if it meets it at all.
    fn exit(&self, dir: DVec3) -> Option<f64> {
        let q = -self.centre / self.radii;
        let e = dir / self.radii;
        let (a, b, c) = (e.length_squared(), 2.0 * q.dot(e), q.length_squared() - 1.0);
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            return None;
        }
        let t = (-b + disc.sqrt()) / (2.0 * a);
        (t > 0.0).then_some(t)
    }
}

impl Landmark {
    /// See `Shape::surface`.
    pub fn surface(&self, dir: DVec3) -> f64 {
        self.shape.surface(dir)
    }
}

struct Kind {
    resource: Resource,
    count: usize,
    clusters: usize,
    /// Range of cluster centres along +X (distance out from the mothership).
    depth: (f64, f64),
    radius: (f64, f64),
    /// Tonnes for a 10 m radius rock; scales with volume.
    tonnes_at_10m: f64,
}

const KINDS: [Kind; 3] = [
    Kind {
        resource: Resource::Ice,
        count: 48,
        clusters: 5,
        depth: (650.0, 1500.0),
        radius: (14.0, 32.0),
        tonnes_at_10m: 12.0,
    },
    Kind {
        resource: Resource::Iron,
        count: 52,
        clusters: 6,
        depth: (800.0, 2200.0),
        radius: (10.0, 24.0),
        tonnes_at_10m: 16.0,
    },
    Kind {
        resource: Resource::Platinum,
        count: 18,
        clusters: 3,
        depth: (1900.0, 2700.0),
        radius: (7.0, 13.0),
        tonnes_at_10m: 30.0,
    },
];

/// Half-width of the belt along Z, and its half-thickness along Y.
const BELT_HALF_WIDTH: f64 = 1200.0;
const BELT_HALF_THICKNESS: f64 = 140.0;
/// Standard deviation of rocks around their cluster centre.
const CLUSTER_SPREAD: f64 = 140.0;
/// Clear space kept between neighbouring rocks so ships can fly between them.
const MIN_GAP: f64 = 18.0;
/// Nothing generates closer to the mothership than this (along X).
const MIN_DEPTH: f64 = 420.0;

/// Landmarks per level, and their longest diameters (m): one big one, the
/// rest from a power law, so mostly smaller (see docs/design/systems/rocks.md).
const LANDMARK_COUNT: (usize, usize) = (2, 3);
const BIGGEST_LANDMARK: (f64, f64) = (450.0, 900.0);
const LANDMARK_DIAMETER: (f64, f64) = (150.0, 450.0);
const LANDMARK_SIZE_SLOPE: f64 = 1.8;
/// Sampling can miss the very tip of a bump; pad the reach by this much.
const REACH_PADDING: f64 = 1.03;
/// Spin axes lean up to this far off the belt's normal, rad.
const LANDMARK_TILT: f64 = 0.7;
/// Clear space between a landmark and any rock, so tugs can work round both.
const LANDMARK_GAP: f64 = 60.0;
/// And between landmarks.
const LANDMARK_SPACING: f64 = 200.0;
/// No part of a landmark lies further out than this (along X): the edge of the
/// field, which clients fill with dust.
const LANDMARK_MAX_DEPTH: f64 = 3500.0;
/// Landmarks draw from their own stream, so they never move the minable rocks.
const LANDMARK_SALT: u64 = 0x6C61_6E64_6D6B;

pub fn generate(seed: u64) -> Vec<Rock> {
    let mut rng = Rng::new(seed);
    let mut rocks: Vec<Rock> = Vec::new();

    for kind in &KINDS {
        let centres: Vec<DVec3> = (0..kind.clusters)
            .map(|_| {
                DVec3::new(
                    rng.range(kind.depth.0, kind.depth.1),
                    rng.range(-BELT_HALF_THICKNESS, BELT_HALF_THICKNESS) * 0.5,
                    rng.range(-BELT_HALF_WIDTH, BELT_HALF_WIDTH) * 0.85,
                )
            })
            .collect();

        let mut placed = 0;
        let mut attempts = 0;
        while placed < kind.count && attempts < kind.count * 50 {
            attempts += 1;
            let centre = centres[rng.below(centres.len())];
            // Bias toward small rocks: most of a belt is rubble.
            let radius = kind.radius.0 + (kind.radius.1 - kind.radius.0) * rng.unit().powf(1.6);
            let spread = DVec3::new(rng.normal(), rng.normal() * 0.45, rng.normal()) * CLUSTER_SPREAD;
            let position = centre + spread;

            if position.x - radius < MIN_DEPTH
                || position.y.abs() > BELT_HALF_THICKNESS
                || position.z.abs() > BELT_HALF_WIDTH
            {
                continue;
            }
            if rocks.iter().any(|r| r.position.distance(position) < r.radius + radius + MIN_GAP) {
                continue;
            }

            let tonnes = kind.tonnes_at_10m * (radius / 10.0).powi(3);
            rocks.push(Rock { resource: kind.resource, position, radius, tonnes: tonnes.round() });
            placed += 1;
        }
    }
    rocks
}

/// Landmarks for the field `rocks` (as generated from `seed`): the biggest as
/// near the middle of the field as it fits, the others anywhere in the belt
/// clear of the rocks. One that finds no room is left out. The biggest is
/// listed first.
pub fn landmarks(seed: u64, rocks: &[Rock]) -> Vec<Landmark> {
    let mut rng = Rng::new(seed ^ LANDMARK_SALT);
    let count = LANDMARK_COUNT.0 + rng.below(LANDMARK_COUNT.1 - LANDMARK_COUNT.0 + 1);
    let mut diameters = vec![rng.range(BIGGEST_LANDMARK.0, BIGGEST_LANDMARK.1)];
    diameters
        .extend((1..count).map(|_| power_law(&mut rng, LANDMARK_DIAMETER.0, LANDMARK_DIAMETER.1, LANDMARK_SIZE_SLOPE)));
    let centre = rocks.iter().map(|r| r.position).sum::<DVec3>() / rocks.len().max(1) as f64;

    let mut placed: Vec<Landmark> = Vec::new();
    for (i, diameter) in diameters.into_iter().enumerate() {
        let shape = landmark_shape(&mut rng);
        let radius = diameter / 2.0 / shape.extent(); // the longest span is the drawn diameter
        let reach = diameter / 2.0 * REACH_PADDING;
        let fits = |p: DVec3, placed: &[Landmark]| {
            p.x - reach >= MIN_DEPTH + 150.0
                && p.x + reach <= LANDMARK_MAX_DEPTH
                && p.z.abs() <= BELT_HALF_WIDTH
                && rocks.iter().all(|r| r.position.distance(p) >= reach + r.radius + LANDMARK_GAP)
                && placed.iter().all(|l| l.position.distance(p) >= reach + l.reach + LANDMARK_SPACING)
        };
        let mut spot = None;
        for attempt in 0..1000 {
            let p = if i == 0 {
                // Search outward from the middle of the field.
                let reach = 100.0 + f64::from(attempt) * 3.0;
                centre + DVec3::new(rng.normal() * reach, rng.normal() * 30.0, rng.normal() * reach)
            } else {
                DVec3::new(
                    rng.range(MIN_DEPTH + reach + 150.0, LANDMARK_MAX_DEPTH - reach),
                    rng.range(-BELT_HALF_THICKNESS, BELT_HALF_THICKNESS) * 0.7,
                    rng.range(-BELT_HALF_WIDTH, BELT_HALF_WIDTH),
                )
            };
            if fits(p, &placed) {
                spot = Some(p);
                break;
            }
        }
        let Some(position) = spot else { continue };

        let tilt = rng.range(0.0, LANDMARK_TILT);
        let azimuth = rng.range(0.0, TAU);
        let axis = DVec3::new(tilt.sin() * azimuth.cos(), tilt.cos(), tilt.sin() * azimuth.sin());
        placed.push(Landmark {
            position,
            radius,
            shape,
            reach,
            orientation: DQuat::from_rotation_arc(DVec3::Y, axis) * DQuat::from_rotation_y(rng.range(0.0, TAU)),
            seed: (rng.next_u64() >> 32) as u32,
        });
    }
    placed
}

/// A landmark's shape, after one of four real asteroids.
fn landmark_shape(rng: &mut Rng) -> Shape {
    match rng.below(4) {
        // A squat spinning top with a sharp waist, like Ryugu or Bennu, with
        // a big lump or two and plenty of craters.
        0 => {
            let lumps = rng.below(3);
            Shape {
                squash: rng.range(0.78, 0.9),
                stretch: rng.range(1.0, 1.15),
                profile: rng.range(1.5, 1.75),
                lobes: (0..lumps)
                    .map(|_| {
                        let r = rng.range(0.25, 0.4);
                        Lobe { centre: random_unit(rng) * rng.range(0.6, 0.75), radii: DVec3::new(r, r * 0.85, r) }
                    })
                    .collect(),
                cuts: Vec::new(),
                craters: craters(rng, (4, 7), (0.15, 0.5), (0.03, 0.08)),
            }
        }
        // A contact binary like Itokawa: a long body with a smaller head.
        1 => Shape {
            squash: rng.range(0.7, 0.85),
            stretch: rng.range(1.2, 1.4),
            profile: 2.0,
            lobes: vec![Lobe {
                centre: DVec3::new(-rng.range(0.95, 1.15), rng.range(-0.1, 0.1), rng.range(-0.15, 0.15)),
                radii: DVec3::new(rng.range(0.65, 0.8), rng.range(0.55, 0.7), rng.range(0.6, 0.75)),
            }],
            cuts: cuts(rng, (0, 2), (0.85, 1.0)),
            craters: craters(rng, (2, 5), (0.15, 0.4), (0.03, 0.07)),
        },
        // Long and bent, like Eros: a body with a lobe at each end, both
        // pushed to the same side.
        2 => {
            let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
            Shape {
                squash: rng.range(0.55, 0.7),
                stretch: rng.range(1.6, 1.9),
                profile: 2.0,
                lobes: [-1.0, 1.0]
                    .into_iter()
                    .map(|end| Lobe {
                        centre: DVec3::new(
                            end * rng.range(1.0, 1.25),
                            rng.range(-0.1, 0.1),
                            side * rng.range(0.22, 0.38),
                        ),
                        radii: DVec3::new(rng.range(0.55, 0.7), rng.range(0.4, 0.5), rng.range(0.45, 0.55)),
                    })
                    .collect(),
                cuts: cuts(rng, (1, 3), (0.8, 1.1)),
                craters: craters(rng, (3, 6), (0.12, 0.35), (0.03, 0.07)),
            }
        }
        // Faceted, like Lutetia: big flat faces where pieces broke away.
        _ => Shape {
            squash: rng.range(0.8, 0.95),
            stretch: rng.range(1.1, 1.3),
            profile: 1.9,
            lobes: Vec::new(),
            cuts: cuts(rng, (4, 7), (0.72, 0.9)),
            craters: craters(rng, (2, 4), (0.15, 0.4), (0.03, 0.07)),
        },
    }
}

/// Between `count.0` and `count.1` craters (inclusive).
fn craters(rng: &mut Rng, count: (usize, usize), size: (f64, f64), depth: (f64, f64)) -> Vec<Crater> {
    let n = count.0 + rng.below(count.1 - count.0 + 1);
    (0..n)
        .map(|_| Crater {
            centre: random_unit(rng),
            size: rng.range(size.0, size.1),
            depth: rng.range(depth.0, depth.1),
        })
        .collect()
}

/// Between `count.0` and `count.1` flat cuts (inclusive).
fn cuts(rng: &mut Rng, count: (usize, usize), offset: (f64, f64)) -> Vec<Cut> {
    let n = count.0 + rng.below(count.1 - count.0 + 1);
    (0..n).map(|_| Cut { normal: random_unit(rng), offset: rng.range(offset.0, offset.1) }).collect()
}

fn random_unit(rng: &mut Rng) -> DVec3 {
    let z = rng.range(-1.0, 1.0);
    let a = rng.range(0.0, TAU);
    let s = (1.0 - z * z).sqrt();
    DVec3::new(s * a.cos(), s * a.sin(), z)
}

/// A draw from a power law truncated to `[min, max]`: N(>x) ∝ x^-q.
fn power_law(rng: &mut Rng, min: f64, max: f64, q: f64) -> f64 {
    min * (1.0 - rng.unit() * (1.0 - (min / max).powf(q))).powf(-1.0 / q)
}

/// SplitMix64: tiny, fast, and good enough for level layout. Not for anything secret.
/// Shared with the other game modules that need repeatable randomness.
#[derive(Clone)]
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(super) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub(super) fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub(super) fn range(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * self.unit()
    }

    pub(super) fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }

    /// Standard normal (Box–Muller).
    pub(super) fn normal(&mut self) -> f64 {
        let u = 1.0 - self.unit(); // (0, 1], so ln is finite
        let v = self.unit();
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_field() {
        assert_eq!(generate(7), generate(7));
        assert_ne!(generate(7), generate(8));
    }

    #[test]
    fn landmarks_are_big_clear_of_everything_and_repeatable() {
        for seed in 0..50 {
            let rocks = generate(seed);
            let landmarks = landmarks(seed, &rocks);
            assert_eq!(landmarks, super::landmarks(seed, &rocks));
            assert!(landmarks.len() >= LANDMARK_COUNT.0, "seed {seed}: only {} landmarks", landmarks.len());
            for (i, l) in landmarks.iter().enumerate() {
                let diameter = 2.0 * l.radius * l.shape.extent();
                let range = if i == 0 { BIGGEST_LANDMARK } else { LANDMARK_DIAMETER };
                assert!((range.0 - 1e-6..=range.1 + 1e-6).contains(&diameter), "seed {seed}: {diameter} m across");
                assert!(l.position.x - l.reach >= MIN_DEPTH, "landmark too close to the mothership");
                assert!(l.position.x + l.reach <= LANDMARK_MAX_DEPTH, "landmark past the field");
                for r in &rocks {
                    let gap = l.position.distance(r.position) - l.reach - r.radius;
                    assert!(gap >= LANDMARK_GAP - 1e-9, "seed {seed}: landmark {gap} m from a rock");
                }
                for other in &landmarks[i + 1..] {
                    assert!(l.position.distance(other.position) >= l.reach + other.reach + LANDMARK_SPACING);
                }
                // Nothing pokes out past the reach used to keep things apart.
                let mut rng = Rng::new(seed);
                for _ in 0..2000 {
                    let r = l.radius * l.surface(random_unit(&mut rng));
                    assert!(r > 0.0 && r <= l.reach, "seed {seed}: surface at {r} m, reach {}", l.reach);
                }
                assert!((l.orientation.length() - 1.0).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn rocks_are_spaced_and_inside_the_belt() {
        for seed in 0..10 {
            let rocks = generate(seed);
            for (i, a) in rocks.iter().enumerate() {
                assert!(a.position.x - a.radius >= MIN_DEPTH, "rock too close to the mothership");
                assert!(a.tonnes > 0.0);
                for b in &rocks[i + 1..] {
                    let gap = a.position.distance(b.position) - a.radius - b.radius;
                    assert!(gap >= MIN_GAP - 1e-9, "rocks overlap (gap {gap})");
                }
            }
        }
    }

    #[test]
    fn every_resource_is_plentiful_enough() {
        for seed in 0..10 {
            let rocks = generate(seed);
            for kind in &KINDS {
                let placed: Vec<_> = rocks.iter().filter(|r| r.resource == kind.resource).collect();
                assert!(
                    placed.len() * 10 >= kind.count * 9,
                    "seed {seed}: only {} of {} {:?} rocks placed",
                    placed.len(),
                    kind.count,
                    kind.resource
                );
            }
        }
    }
}
