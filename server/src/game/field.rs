//! The asteroid belt for level 1: where the rocks are, what they're made of
//! and how much each holds. Generated from a seed so a level can be replayed.
//!
//! Layout: the mothership sits at the origin facing -Z with its cargo bay on
//! the +X side. The belt fills a slab off to +X. Ice clusters closest in,
//! nickel-iron spreads through the middle, and the few platinum-bearing rocks
//! sit deepest, so the rare haul is also the long one.

use glam::DVec3;

use crate::protocol::Resource;

/// An asteroid as generated, before any mining.
#[derive(Debug, Clone, PartialEq)]
pub struct Rock {
    pub resource: Resource,
    pub position: DVec3,
    pub radius: f64,
    pub tonnes: f64,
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
            if rocks
                .iter()
                .any(|r| r.position.distance(position) < r.radius + radius + MIN_GAP)
            {
                continue;
            }

            let tonnes = kind.tonnes_at_10m * (radius / 10.0).powi(3);
            rocks.push(Rock { resource: kind.resource, position, radius, tonnes: tonnes.round() });
            placed += 1;
        }
    }
    rocks
}

/// SplitMix64: tiny, fast, and good enough for level layout. Not for anything secret.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * self.unit()
    }

    fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }

    /// Standard normal (Box–Muller).
    fn normal(&mut self) -> f64 {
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
