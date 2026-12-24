//! The EEV Meridian as the game model draws it: where its tugs berth and
//! launch, its delivery zone, its drive, and a signed distance field of its
//! hull to collide against.
//!
//! assets/meridian/build.py writes `meridian.json` and `meridian_hull.bin`
//! with the model (client/public/models/meridian.glb); rebuild all three
//! together. Everything here is in the Meridian's own frame: metres, nose -Z,
//! up +Y, origin on the thrust axis.

use std::sync::LazyLock;

use glam::{DQuat, DVec3};
use serde::Deserialize;

static LAYOUT_JSON: &str = include_str!("meridian.json");
static HULL: &[u8] = include_bytes!("meridian_hull.bin");

/// A position and orientation in the Meridian's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub position: DVec3,
    pub orientation: DQuat,
}

pub struct Layout {
    /// Where each tug rides when stowed, by tug number: inside the ventral
    /// bay, nose down out of its mouth.
    pub berths: Vec<Pose>,
    /// The delivery zone: a sphere centred under the bay's mouth, reaching up past the berths.
    pub dock_centre: DVec3,
    pub dock_range: f64,
    /// Where each tug launches, by tug number: inside the zone, nose towards the belt.
    pub launch: Vec<Pose>,
    /// Nothing of the hull is further than this from the origin, m.
    pub reach: f64,
}

impl Layout {
    pub fn berth(&self, tug: u32) -> Pose {
        self.berths[tug as usize % self.berths.len()]
    }

    pub fn launch(&self, tug: u32) -> Pose {
        self.launch[tug as usize % self.launch.len()]
    }
}

pub static LAYOUT: LazyLock<Layout> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct PoseJson {
        position: [f64; 3],
        orientation: [f64; 4],
    }
    #[derive(Deserialize)]
    struct DockJson {
        centre: [f64; 3],
        range: f64,
    }
    #[derive(Deserialize)]
    struct LayoutJson {
        berths: Vec<PoseJson>,
        dock: DockJson,
        launch: Vec<PoseJson>,
        reach: f64,
    }
    let json: LayoutJson = serde_json::from_str(LAYOUT_JSON).expect("meridian.json is the build's");
    let pose = |p: &PoseJson| Pose {
        position: DVec3::from_array(p.position),
        orientation: DQuat::from_array(p.orientation).normalize(),
    };
    Layout {
        berths: json.berths.iter().map(pose).collect(),
        dock_centre: DVec3::from_array(json.dock.centre),
        dock_range: json.dock.range,
        launch: json.launch.iter().map(pose).collect(),
        reach: json.reach,
    }
});

/// The hull's signed distance, sampled on a grid.
struct Field {
    size: [usize; 3],
    origin: DVec3,
    spacing: f64,
    step: f64,
    values: Vec<i8>,
}

static FIELD: LazyLock<Field> = LazyLock::new(|| {
    let bytes = HULL;
    assert_eq!(&bytes[..4], b"MRHL", "meridian_hull.bin is the build's");
    assert_eq!(bytes[4], 1, "meridian_hull.bin version");
    let u16_at = |i: usize| usize::from(u16::from_le_bytes([bytes[i], bytes[i + 1]]));
    let f32_at = |i: usize| f64::from(f32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]));
    let size = [u16_at(8), u16_at(10), u16_at(12)];
    let origin = DVec3::new(f32_at(16), f32_at(20), f32_at(24));
    let (spacing, step) = (f32_at(28), f32_at(32));
    let mut values = Vec::with_capacity(size.iter().product());
    for pair in bytes[36..].as_chunks::<2>().0 {
        values.extend(std::iter::repeat_n(pair[0] as i8, usize::from(pair[1])));
    }
    assert_eq!(values.len(), size.iter().product::<usize>(), "meridian_hull.bin is whole");
    Field { size, origin, spacing, step, values }
});

/// How far `local` (the Meridian's frame) is from its hull, m: positive
/// outside, negative inside enclosed space and within about 1.1 m of any
/// part, so the thinnest (a radiator panel) still reads as a solid slab, and
/// a tug keeps that far off. Saturates some 6 m out; further from the sampled
/// box, the distance to it is added, so it keeps growing.
pub fn clearance(local: DVec3) -> f64 {
    let f = &*FIELD;
    let last = DVec3::new((f.size[0] - 1) as f64, (f.size[1] - 1) as f64, (f.size[2] - 1) as f64);
    let at = (local - f.origin) / f.spacing;
    let inside = at.clamp(DVec3::ZERO, last);
    let beyond = (at - inside).length() * f.spacing;
    let base = inside.floor().min(last - DVec3::ONE).max(DVec3::ZERO);
    let t = inside - base;
    let (i, j, k) = (base.x as usize, base.y as usize, base.z as usize);
    let value = |di: usize, dj: usize, dk: usize| {
        let index = (i + di) + f.size[0] * ((j + dj) + f.size[1] * (k + dk));
        f64::from(f.values[index]) * f.step
    };
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let x00 = lerp(value(0, 0, 0), value(1, 0, 0), t.x);
    let x10 = lerp(value(0, 1, 0), value(1, 1, 0), t.x);
    let x01 = lerp(value(0, 0, 1), value(1, 0, 1), t.x);
    let x11 = lerp(value(0, 1, 1), value(1, 1, 1), t.x);
    lerp(lerp(x00, x10, t.y), lerp(x01, x11, t.y), t.z) + beyond
}

/// The way out of the hull at `local`: the distance field's slope.
pub fn normal(local: DVec3) -> DVec3 {
    let h = FIELD.spacing * 0.5;
    let slope = |axis: DVec3| clearance(local + axis * h) - clearance(local - axis * h);
    DVec3::new(slope(DVec3::X), slope(DVec3::Y), slope(DVec3::Z)).try_normalize().unwrap_or(DVec3::Y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_has_two_berths_launches_and_a_zone() {
        assert_eq!(LAYOUT.berths.len(), 2);
        assert_eq!(LAYOUT.launch.len(), 2);
        assert!(LAYOUT.dock_range > 20.0);
        assert!(LAYOUT.reach > 200.0 && LAYOUT.reach < 260.0, "437 m long: {}", LAYOUT.reach);
    }

    #[test]
    fn berthed_tugs_ride_nose_down_in_the_open_bay() {
        for berth in &LAYOUT.berths {
            let nose = berth.orientation * DVec3::NEG_Z;
            assert!(nose.dot(DVec3::NEG_Y) > 0.99, "nose out of the ventral bay: {nose}");
            assert!(clearance(berth.position) > 2.0, "the bay is open round {}", berth.position);
        }
    }

    #[test]
    fn the_zone_and_launch_points_are_clear_of_the_hull() {
        assert!(clearance(LAYOUT.dock_centre) > 6.0);
        for berth in &LAYOUT.berths {
            let out = berth.position.distance(LAYOUT.dock_centre);
            assert!(out < LAYOUT.dock_range, "the zone reaches the berth at {}", berth.position);
        }
        for launch in &LAYOUT.launch {
            assert!(clearance(launch.position) > 6.0, "launch at {} is clear", launch.position);
        }
    }

    #[test]
    fn the_field_reads_inside_outside_and_far() {
        // Far off, it keeps growing; on the thrust axis inside the habitat jacket, enclosed.
        assert!(clearance(DVec3::new(1000.0, 0.0, 0.0)) > 800.0);
        assert!(clearance(DVec3::new(0.0, 0.0, -140.0)) < 0.0, "inside the habitat jacket");
        // Coming down onto the habitat's back, the distance falls to zero and the slope points back up.
        let above = |y: f64| DVec3::new(0.0, y, -140.0);
        let mut previous = clearance(above(150.0));
        let mut y = 150.0;
        while clearance(above(y)) > 0.0 {
            y -= 0.25;
            let now = clearance(above(y));
            assert!(now <= previous + 1e-9, "falls steadily towards the hull");
            previous = now;
        }
        assert!(y > 32.0 && y < 42.0, "the habitat's back is about 37 m up: {y}");
        assert!(normal(above(y + 1.0)).y > 0.9);
    }
}
