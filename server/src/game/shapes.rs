//! Asteroid shapes as the client draws them, for cutting, freeing blocks and
//! collisions against the rock rather than its bounding sphere.
//!
//! The client builds each shape from a seed (`ASTEROID_SHAPE_SEEDS` in
//! client/src/render/rock-geometry.ts). `rock_shapes.bin` holds how far out
//! each one's surface is in every direction, sampled on a cube map from the
//! same code by `bun run gen:rock-shapes`; `bun run check` fails if it's out
//! of date. The layout is described in client/scripts/gen-rock-shapes.ts.
//! The server picks each rock's shape, as the client used to, so every rock
//! looks as it did.

use glam::DVec3;

use crate::protocol::EntityId;

static TABLE: &[u8] = include_bytes!("rock_shapes.bin");
const HEADER: usize = 12;

/// How many shapes the table holds.
pub fn count() -> usize {
    usize::from(TABLE[5])
}

/// Samples along each edge of a cube face.
fn face_size() -> usize {
    usize::from(u16::from_le_bytes([TABLE[6], TABLE[7]]))
}

fn scale() -> f64 {
    f64::from(f32::from_le_bytes([TABLE[8], TABLE[9], TABLE[10], TABLE[11]]))
}

/// The shape the client draws rock `id` with: the first draw of its
/// per-rock stream (`mulberry32(id * 2654435761)` in asteroids.ts).
pub fn shape_of(id: EntityId) -> u8 {
    let seed = (u64::from(id.0) * 2_654_435_761) as u32;
    let pick = (mulberry32_first(seed) * count() as f64) as usize;
    pick.min(count() - 1) as u8
}

/// How far out shape `shape`'s surface is along `dir` (rock frame, any
/// length), in collision radii: from about 0.24 on a shard's thin side to
/// 1.05 at its furthest point.
pub fn surface(shape: u8, dir: DVec3) -> f64 {
    let a = dir.abs();
    let (axis, b, c) = if a.x >= a.y && a.x >= a.z {
        (0, 1, 2)
    } else if a.y >= a.z {
        (1, 0, 2)
    } else {
        (2, 0, 1)
    };
    let major = a[axis];
    if major <= 0.0 || !major.is_finite() {
        return 1.0;
    }
    let face = axis * 2 + usize::from(dir[axis] < 0.0);
    let n = face_size();
    let last = (n - 1) as f64;
    let x = (((dir[b] / major + 1.0) * 0.5) * n as f64 - 0.5).clamp(0.0, last);
    let y = (((dir[c] / major + 1.0) * 0.5) * n as f64 - 0.5).clamp(0.0, last);
    let (i0, j0) = (x.floor() as usize, y.floor() as usize);
    let (i1, j1) = ((i0 + 1).min(n - 1), (j0 + 1).min(n - 1));
    let (fx, fy) = (x - i0 as f64, y - j0 as f64);
    let base = HEADER + (usize::from(shape) % count()) * 6 * n * n + face * n * n;
    let sample = |i: usize, j: usize| f64::from(TABLE[base + j * n + i]) / 255.0 * scale();
    let top = sample(i0, j0) * (1.0 - fx) + sample(i1, j0) * fx;
    let bottom = sample(i0, j1) * (1.0 - fx) + sample(i1, j1) * fx;
    top * (1.0 - fy) + bottom * fy
}

/// The outward normal of shape `shape`'s surface where `dir` (rock frame,
/// any length) meets it, from the table's slope there. A fracture face's
/// normal can lean well away from the line to the centre.
pub fn normal(shape: u8, dir: DVec3) -> DVec3 {
    /// A step across the surface, rad: about half a table cell.
    const STEP: f64 = 0.025;
    let Some(u) = dir.try_normalize() else { return DVec3::Y };
    let (t1, t2) = u.any_orthonormal_pair();
    let r = surface(shape, u);
    // The surface is r(u)·u; its tangents along t are r'·u + r·t, and their
    // cross product points along u − (r'₁ t₁ + r'₂ t₂) / r.
    let slope = |t: DVec3| (surface(shape, u + t * STEP) - surface(shape, u - t * STEP)) / (2.0 * STEP);
    (u - (t1 * slope(t1) + t2 * slope(t2)) / r).try_normalize().unwrap_or(u)
}

/// The furthest any shape reaches, in collision radii: a safe bound for
/// skipping collision tests.
pub const OUTER: f64 = 1.06;

/// The first number mulberry32 draws from `seed`, as client/src/render/noise.ts
/// computes it.
fn mulberry32_first(seed: u32) -> f64 {
    let mut t = seed.wrapping_add(0x6d2b_79f5);
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    f64::from(t ^ (t >> 14)) / 4_294_967_296.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole() {
        assert_eq!(&TABLE[..4], b"RKSH");
        assert_eq!(TABLE[4], 1, "version");
        assert_eq!(TABLE.len(), HEADER + count() * 6 * face_size() * face_size());
        assert_eq!(count(), 18, "the client's ASTEROID_SHAPE_SEEDS");
    }

    #[test]
    fn every_shape_reaches_about_its_collision_radius_and_no_further() {
        for shape in 0..count() as u8 {
            let mut furthest: f64 = 0.0;
            let mut nearest: f64 = f64::INFINITY;
            for k in 0..400 {
                // A spiral of directions over the sphere.
                let z = 2.0 * (k as f64 + 0.5) / 400.0 - 1.0;
                let phi = k as f64 * 2.399_963;
                let r = (1.0 - z * z).sqrt();
                let s = surface(shape, DVec3::new(r * phi.cos(), r * phi.sin(), z));
                furthest = furthest.max(s);
                nearest = nearest.min(s);
            }
            assert!((0.95..=OUTER).contains(&furthest), "shape {shape} reaches {furthest}");
            assert!(nearest > 0.15, "shape {shape} comes in to {nearest}");
        }
    }

    #[test]
    fn surface_ignores_the_directions_length_and_is_continuous_across_faces() {
        let dir = DVec3::new(0.3, -0.8, 0.5);
        assert!((surface(4, dir) - surface(4, dir * 7.0)).abs() < 1e-12);
        // Either side of the +X/+Y seam.
        let a = surface(9, DVec3::new(1.0, 0.999, 0.2));
        let b = surface(9, DVec3::new(0.999, 1.0, 0.2));
        assert!((a - b).abs() < 0.03, "{a} against {b}");
    }

    #[test]
    fn normals_point_out_and_lean_on_fracture_faces() {
        let mut leaning = 0;
        for k in 0..300 {
            let z = 2.0 * (k as f64 + 0.5) / 300.0 - 1.0;
            let phi = k as f64 * 2.399_963;
            let r = (1.0 - z * z).sqrt();
            let dir = DVec3::new(r * phi.cos(), r * phi.sin(), z);
            let n = normal(7, dir);
            assert!((n.length() - 1.0).abs() < 1e-9);
            assert!(n.dot(dir) > 0.0, "points out");
            if n.dot(dir) < 0.9 {
                leaning += 1;
            }
        }
        assert!(leaning > 30, "shape 7 is a shard: many faces lean off the radial ({leaning})");
    }

    #[test]
    fn shapes_are_picked_as_the_client_did() {
        // Values from client/src/render/noise.ts's mulberry32.
        assert_eq!(mulberry32_first(0), 0.266_429_208_684_712_65);
        let picks = [1, 2, 38, 120, 1000].map(|id| shape_of(EntityId(id)));
        assert_eq!(picks, [9, 15, 16, 7, 10]);
    }
}
