//! First draft, not yet wired in. Rock and block motion: spin, dynamic mass, freed blocks that drift and tumble.
//! Design note: docs/design/systems/rocks.md.
//!
//! Two kinds of body share the belt:
//!
//! - **Parent rocks** are the asteroids the crew cuts. Each spins about a
//!   fixed axis and never drifts (decided, core loop §4). Small monoliths can
//!   spin in a minute; rubble piles can't beat the spin barrier of a couple of
//!   hours. Each has a dynamic mass close to its real mass, kept apart from
//!   the workable tonnage the cutter can take as blocks.
//! - **Blocks** are what the cutter frees: 1–60 t rigid boxes that drift and
//!   tumble. The laser pushes them (coupling × beam power, at a point, so an
//!   off-centre hit also spins them), despin pulses slow them, and a tug
//!   catches one that is slow and calm enough. A caught block goes straight
//!   into the hold.
//!
//! This module owns all block physics (seam 3, decided 2026-11-19). The cutter
//! reports what it did: the cut that freed a block ([`BlockFreed`]: where, the
//! beam's direction and push, how sloppy, how stressed the face), and each
//! [`Push`] and [`DespinPulse`]. The release velocity and tumble are worked out
//! here, and so is the despin aim ([`Block::despin_aim`]), which the world hands
//! the cutter in its `BlockView`. [`Rocks::step`] reports [`RockEvent`]s back.
//! Tug flight stays in the world, which hands each tug in as a [`TugView`].
//!
//! Ice rocks have a finite number of faces to crack for the harvesters, by
//! surface area ([`ParentRock::faces_total`]). Worked-out rocks stay in the
//! field. Days pass only while the docked crew waits; then the swarm really
//! drifts apart, and [`Rocks::relay`] re-lays it at the new spread.
//!
//! Also here: a field generator following the asteroid-belts note (power-law
//! sizes, rubble-pile landmarks, decorative gravel), meant to replace
//! field.rs's layout.
//!
//! Units: metres, seconds, tonnes, kN (t·m/s²), so impulse is kN·s (t·m/s),
//! inertia t·m² and angular momentum t·m²/s.

#![allow(dead_code)] // First draft: not wired into the world yet.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use glam::{DQuat, DVec3};

use super::field::Rng;
use super::shapes;
use crate::protocol::{EntityId, Resource};

// Catching.
/// A stock tug nets a block only below this speed relative to it (decided,
/// core loop §4). The shop's catch cone raises it ([`TugView::catch_speed`]).
pub const CATCH_SPEED: f64 = 0.5; // m/s
/// ...and only while the block's far corners turn slower than this. Contact
/// above about 1 m/s is a crash (research README), so the worst corner
/// contact, `CATCH_SPEED` plus this, stays at 0.75 m/s with a margin. For a
/// 20 t nickel-iron block (1.3 m to its corners) that allows a turn every 30 s;
/// for a 60 t ice block (3.7 m), one every 90 s.
pub const CATCH_TIP_SPEED: f64 = 0.25; // m/s
/// How far the catch cone reaches past a block's surface. Tuning.
pub const CATCH_REACH: f64 = 3.0; // m

// Blocks.
pub const MIN_BLOCK_MASS: f64 = 1.0; // t
/// A full hold.
pub const MAX_BLOCK_MASS: f64 = 60.0; // t
/// Block shape: a box with these relative half-extents, longest first. Freed
/// fragments run 1.2–2.5:1 (asteroid-belts note); this is 1.8:1. Tuning.
const BLOCK_PROPORTIONS: DVec3 = DVec3::new(1.0, 0.75, 0.55);
/// Share of impact speed a block keeps when it hits a rock or a tug (the world
/// uses the same for tugs).
const BLOCK_BOUNCE: f64 = 0.3;

// Release: how a freed block leaves its parent. The cutter reports the cut;
// these turn it into motion.
/// How fast a block pops off its parent as the kerf breaks through, along the
/// face's outward normal, on a face with no stored stress. Tuning: thermal
/// stress throws small fragments at 0.3–3 m/s (laser note), a tonne-scale
/// block far slower.
const RELEASE_KICK: f64 = 0.05; // m/s
/// What stored stress adds to that pop on a face of instability 1. Tuning,
/// from thermal-stress fragments at 0.3–3 m/s (laser note).
const STORED_STRESS_SPEED: f64 = 0.3; // m/s
/// Tumble of a block freed by a clean cut, and what a cut spent wholly out of
/// the charge window adds: a clean cut releases a calm block, a sloppy one a
/// tumbler. Tuning.
const CLEAN_SPIN: f64 = 0.02; // rad/s
const SLOPPY_SPIN: f64 = 0.3; // rad/s
/// The stock 1 µm head shatters ice from inside rather than cutting a clean
/// kerf, and the block it frees tumbles this much harder. Tuning.
const SHATTER_SPIN: f64 = 1.5;
/// The tumble's axis is drawn from the block's id, salted.
const TUMBLE_SALT: u64 = 0x7475_6D62_6C65;

// Ice faces (decided 2026-11-19: finite, by surface area).
/// Surface one crackable face takes up: a patch about 35 m across (1,225 m²)
/// plus the margin between neighbours. Tuning: it gives one or two faces on
/// the smallest ice rocks and up to eight on the biggest.
const FACE_AREA: f64 = 1_700.0; // m²

// Pushing.
// The laser's push arrives as an impulse the cutter has already worked out,
// on its cut-rate bend (cutter::CUT_RATE_BEND). This module applies it
// as given and never scales it again.
/// Despin aims this share of the way to the block's edge, so the beam doesn't
/// graze off it. Tuning.
const DESPIN_LEVER_SHARE: f64 = 0.8;
/// Despin needs the spin axis at least this far off the beam line (sine of the
/// angle, about 12°): a hit can only remove the spin across the beam. Tuning.
const DESPIN_MIN_SINE: f64 = 0.2;

// Parent rocks.
/// The fine-pointing limit: while the beam fires, the tug can hold station
/// only on its fine-pointing thrust, because harder jet firing shakes the beam
/// off the spot (decided 2026-11-19). A real tug's station-keeping (RCS) gives
/// 0.18 m/s² empty and 0.08 laden (flight note). Main thrust is bent for play,
/// and flying is unaffected; the lathe rule only holds because this stays
/// real. The world caps station-keeping at this while the cutter fires, and
/// passes it to [`ParentRock::cut_style`].
pub const FINE_POINTING_ACCEL: f64 = 0.15; // m/s²
/// Gravitational constant, m³/(kg·s²).
const G: f64 = 6.674e-11;

// Field layout. The mothership sits at the origin facing -Z; the swarm lies off
// to +X.
/// The young debris swarm: about 4 × 2 × 0.6 km (along-track × radial ×
/// normal), as the asteroid-belts note proposes. Along-track is Z.
const SWARM: Swarm = Swarm { centre: DVec3::new(1450.0, 0.0, 0.0), semi_axes: DVec3::new(1000.0, 300.0, 2000.0) };
/// A free block this far beyond the swarm's longest semi-axis is lost.
const LOST_MARGIN: f64 = 1000.0; // m
/// Nothing generates closer to the mothership than this (along X). As field.rs.
const MIN_DEPTH: f64 = 420.0; // m
/// Clear space kept between neighbouring rocks so ships can fly between them. As field.rs.
const MIN_GAP: f64 = 18.0; // m
/// Slope q of the cumulative size distribution N(>D) ∝ D^−q. The real slope
/// below 100 m is 2.5–2.7; 1.8 keeps big rocks commoner for play (asteroid-belts note).
const SIZE_SLOPE: f64 = 1.8;
/// Rocks under about 200 m are monoliths and may spin fast; larger ones are rubble piles.
const MONOLITH_PERIOD: (f64, f64) = (60.0, 7200.0); // s, drawn log-uniform
const LANDMARK_DIAMETER: (f64, f64) = (150.0, 800.0); // m
const MAX_LANDMARKS: usize = 3;
/// Rubble-pile bulk density: Bennu and Ryugu (1.19) to Itokawa (1.9).
const RUBBLE_DENSITY: (f64, f64) = (1.19, 1.9); // t/m³
/// Observed rubble-pile periods; never faster than the spin barrier.
const RUBBLE_PERIOD: (f64, f64) = (2.3 * 3600.0, 8.0 * 3600.0); // s
// Decorative gravel: no collisions, never simulated by the server.
const GRAVEL_COUNT: usize = 2500;
const GRAVEL_DIAMETER: (f64, f64) = (0.5, 5.0); // m
const GRAVEL_SLOPE: f64 = 2.7;
const GRAVEL_DRIFT: (f64, f64) = (0.001, 0.01); // m/s
/// Gravel spreads like ice, as a share of the swarm's semi-axes.
const GRAVEL_SPREAD: f64 = 0.45;
/// Gravel draws from its own stream, so the rocks can change without moving it.
const GRAVEL_SALT: u64 = 0x6772_6176_656C;

/// Bulk density of a monolith or block of each resource, t/m³.
fn density(resource: Resource) -> f64 {
    match resource {
        Resource::Ice => 0.92,     // solid water ice
        Resource::Iron => 7.9,     // nickel-iron
        Resource::Platinum => 4.5, // PGM ore in a stony-iron host (4–5)
    }
}

/// One kind of minable monolith in the field.
struct Kind {
    resource: Resource,
    count: usize,
    /// Diameter range, m. Today's per-resource ranges, kept as the note asks.
    diameter: (f64, f64),
    /// Workable tonnage as a share of dynamic mass. Tuning: these keep each
    /// rock's yield about where field.rs's `tonnes_at_10m` puts it, so today's
    /// quotas still balance. Real mass is then 250–1,700× the yield, the
    /// 300–2,000× the research found.
    workable_share: f64,
    /// Spread around the swarm's core, as a share of its semi-axes. Dense core
    /// fragments stay near the centre; icy crust flies furthest.
    spread: f64,
}

/// Densest first: they crowd the core and are the hardest to place.
const KINDS: [Kind; 3] = [
    Kind { resource: Resource::Platinum, count: 18, diameter: (14.0, 26.0), workable_share: 0.0017, spread: 0.22 },
    Kind { resource: Resource::Iron, count: 52, diameter: (20.0, 48.0), workable_share: 0.0006, spread: 0.3 },
    Kind { resource: Resource::Ice, count: 48, diameter: (28.0, 64.0), workable_share: 0.004, spread: 0.45 },
];

/// The swarm's envelope: an ellipsoid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swarm {
    pub centre: DVec3,
    /// m, along X, Y and Z.
    pub semi_axes: DVec3,
}

impl Swarm {
    pub fn contains(&self, point: DVec3) -> bool {
        ((point - self.centre) / self.semi_axes).length() <= 1.0
    }

    /// A free block further than this from the centre is lost.
    pub fn lost_radius(&self) -> f64 {
        self.semi_axes.max_element() + LOST_MARGIN
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RockClass {
    /// Solid rock under about 200 m. Can spin in minutes.
    Monolith,
    /// A gravity-bound aggregate, 150–800 m here. Spins no faster than its spin barrier.
    RubblePile,
}

/// An asteroid. It turns about a fixed axis and never drifts.
#[derive(Debug, Clone, PartialEq)]
pub struct ParentRock {
    pub class: RockClass,
    /// What the cutter gets from it. `None` for rubble-pile landmarks, which
    /// hold nothing to cut in level 1.
    pub resource: Option<Resource>,
    pub position: DVec3,
    /// Collision and drawing radius, m: the client draws the rock at this
    /// scale. Fixed: a hold's worth of blocks is a few metres of a rock tens
    /// of metres across, so cuts scar a rock rather than shrink it.
    pub radius: f64,
    /// Which of the client's asteroid shapes it's drawn as ([`shapes`]), and
    /// so collides as. `None`: a sphere of `radius`.
    pub shape: Option<u8>,
    /// Dynamic mass, t: density × volume, close to the real rock's.
    pub mass: f64,
    /// Workable tonnage at generation, t: the yield the cutter can free as blocks.
    pub workable: f64,
    /// Workable tonnage left, t: clean blocks still to cut. Cracking an ice
    /// face takes that face's share.
    pub remaining: f64,
    /// Ice faces cracked open for the harvesters so far, of [`Self::faces_total`].
    pub faces_cracked: u32,
    /// Unit spin axis, world space. A rock spinning about a principal axis keeps it.
    pub spin_axis: DVec3,
    /// rad/s, always above zero.
    pub spin_rate: f64,
    /// Orientation at spin angle zero.
    pub base_orientation: DQuat,
    /// Spin angle about the axis now, rad, `0..TAU`.
    pub spin_angle: f64,
    /// Where blocks came off, oldest first, in the rock's own (unturned)
    /// frame: the scars the client draws. Only the last [`MAX_CUT_MARKS`] are kept.
    pub cuts: Vec<CutMark>,
    /// Blocks freed from it so far. A fresh scan reads a fresh face.
    pub blocks_taken: u32,
}

/// The scar where a block came off a parent rock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutMark {
    /// Centre of the cut, on the surface, in the rock's unturned frame, m.
    pub at: DVec3,
    /// Roughly how far the scar reaches from its centre, m.
    pub radius: f64,
}

/// Scars a rock keeps; older ones are forgotten.
pub const MAX_CUT_MARKS: usize = 8;

/// How a tug works a spinning rock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutStyle {
    /// Turn with the rock and hold the beam on one spot.
    SpinMatch,
    /// Too fast to turn with: hold still and take one pass per rotation while
    /// the surface moves under the beam at [`ParentRock::velocity_at`] the cut.
    Lathe,
}

impl ParentRock {
    pub fn orientation(&self) -> DQuat {
        (DQuat::from_axis_angle(self.spin_axis, self.spin_angle) * self.base_orientation).normalize()
    }

    pub fn angular_velocity(&self) -> DVec3 {
        self.spin_axis * self.spin_rate
    }

    /// How far out its surface is towards `point`, m: the rock as drawn,
    /// from about a quarter of `radius` on a shard's thin side to a little
    /// past it at its furthest.
    pub fn surface_towards(&self, point: DVec3) -> f64 {
        self.surface_along(point - self.position)
    }

    /// How far out its surface is along `dir` (world space, any length), m.
    pub fn surface_along(&self, dir: DVec3) -> f64 {
        match self.shape {
            Some(shape) => self.radius * shapes::surface(shape, self.orientation().inverse() * dir),
            None => self.radius,
        }
    }

    /// The outward normal of its surface along `dir` (world space), as drawn.
    pub fn normal_along(&self, dir: DVec3) -> DVec3 {
        match self.shape {
            Some(shape) => {
                let turn = self.orientation();
                turn * shapes::normal(shape, turn.inverse() * dir)
            }
            None => dir.try_normalize().unwrap_or(DVec3::Y),
        }
    }

    /// Nothing of it reaches further from its centre than this, m.
    pub fn outer_radius(&self) -> f64 {
        if self.shape.is_some() { self.radius * shapes::OUTER } else { self.radius }
    }

    /// Seconds per turn: also the time between lathe passes.
    pub fn period(&self) -> f64 {
        TAU / self.spin_rate
    }

    /// Velocity of a point turning with the rock: a point on its surface, or a
    /// tug holding station in its frame.
    pub fn velocity_at(&self, point: DVec3) -> DVec3 {
        self.angular_velocity().cross(point - self.position)
    }

    /// Speed of a station `standoff` metres off the equator, turning with the rock: ω(R + L).
    pub fn station_speed(&self, standoff: f64) -> f64 {
        self.spin_rate * (self.radius + standoff)
    }

    /// Acceleration a tug needs to hold that station: ω²(R + L). A 90 s spin
    /// at 60 m from the centre takes 0.29 m/s² (laser note).
    pub fn station_accel(&self, standoff: f64) -> f64 {
        self.spin_rate.powi(2) * (self.radius + standoff)
    }

    /// Whether a tug with `max_accel` of station-keeping thrust can turn with
    /// this rock at `standoff`, or has to cut it like a lathe. While the beam
    /// fires that is [`FINE_POINTING_ACCEL`].
    pub fn cut_style(&self, standoff: f64, max_accel: f64) -> CutStyle {
        if self.station_accel(standoff) <= max_accel { CutStyle::SpinMatch } else { CutStyle::Lathe }
    }

    /// Ice faces the rock offers in all, by surface area: one per
    /// `FACE_AREA`, and at least one (decided 2026-11-19). Zero for anything
    /// but ice: only ice crazes into a face the harvesters can work.
    pub fn faces_total(&self) -> u32 {
        if self.resource != Some(Resource::Ice) {
            return 0;
        }
        let area = 4.0 * PI * self.radius * self.radius;
        ((area / FACE_AREA).round() as u32).max(1)
    }

    /// Ice faces still to crack.
    pub fn faces_left(&self) -> u32 {
        self.faces_total().saturating_sub(self.faces_cracked)
    }

    /// Counts one more face cracked, when the cutter reports one. A cracked
    /// face yields no clean blocks, but the rock's other sides still do, so it
    /// takes its share of the clean ice still on the uncracked sides: with
    /// three faces left, a third of `remaining`. Returns the faces left.
    pub fn crack_face(&mut self) -> Result<u32, FaceRefusal> {
        if self.resource != Some(Resource::Ice) {
            return Err(FaceRefusal::NotIce);
        }
        let left = self.faces_left();
        if left == 0 {
            return Err(FaceRefusal::NoFacesLeft);
        }
        self.remaining *= f64::from(left - 1) / f64::from(left);
        self.faces_cracked += 1;
        Ok(left - 1)
    }

    /// Everything the crew can take from it is gone: no clean tonnage left and
    /// no face left to crack. A worked-out rock stays where it is, still
    /// spinning and still an obstacle, and the scan shows it scarred and dim
    /// (decided 2026-11-19). Never true of a landmark, which held nothing to
    /// begin with.
    pub fn worked_out(&self) -> bool {
        self.resource.is_some() && self.remaining <= 0.0 && self.faces_left() == 0
    }
}

/// Why a face can't be cracked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceRefusal {
    /// No parent rock has that id.
    NoSuchRock,
    /// Only ice crazes into a face the harvesters can work.
    NotIce,
    /// Every face is already cracked.
    NoFacesLeft,
}

/// A freed block: a rigid box that drifts and tumbles until a tug catches it.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub resource: Resource,
    pub mass: f64, // t
    /// Share of the block that is the resource, 0–1, as the cutter graded it.
    pub grade: f64,
    /// Half the box's size along its local X, Y and Z, longest first, m.
    pub half_extents: DVec3,
    pub position: DVec3,
    pub velocity: DVec3,
    pub orientation: DQuat,
    /// World-frame angular momentum, t·m²/s. Kept rather than angular velocity
    /// because with no torque it never changes, so a tumble stays honest.
    pub angular_momentum: DVec3,
    /// The tug carrying it, once caught.
    pub towed_by: Option<EntityId>,
    /// The rock it was cut from.
    pub parent: EntityId,
}

/// Why a tug can or can't catch a block right now, for the HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Catch {
    Ready,
    /// Already caught.
    Towed,
    /// Heavier than the room left in the hold.
    NoRoom,
    OutOfReach,
    /// Moving at the tug's catch speed or more relative to it.
    TooFast,
    /// Its corners turn at `CATCH_TIP_SPEED` or more.
    Tumbling,
}

impl Block {
    /// A block cut loose from `parent` under the id `id`. It keeps the
    /// parent's spin and the velocity of the spot it came from, as any piece of
    /// a turning rigid body does. On top of that:
    ///
    /// - it pops off the face along its outward normal, faster from a
    ///   stressed face;
    /// - it carries the beam's push, push ÷ mass along the beam, except any
    ///   part into the parent: the rock holds a block pressed into its socket
    ///   (and parents ignore pushes);
    /// - it tumbles about an axis across the normal, harder the sloppier the
    ///   cut, and harder again if the stock head shattered it out of ice.
    fn freed(id: EntityId, parent: &ParentRock, resource: Resource, freed: &BlockFreed, mass: f64) -> Self {
        let normal = (freed.point - parent.position)
            .try_normalize()
            .or_else(|| (-freed.direction).try_normalize())
            .unwrap_or(DVec3::Y);
        let half_extents = block_half_extents(mass, density(resource));
        let pop = RELEASE_KICK + freed.instability.clamp(0.0, 1.0) * STORED_STRESS_SPEED;
        let shove = freed.direction.normalize_or_zero() * (freed.push.max(0.0) / mass);
        let shove = shove - normal * shove.dot(normal).min(0.0);
        let shatter = if freed.shattered { SHATTER_SPIN } else { 1.0 };
        let tumble = (CLEAN_SPIN + freed.sloppiness.clamp(0.0, 1.0) * SLOPPY_SPIN) * shatter;
        let turn = Rng::new(u64::from(id.0) ^ TUMBLE_SALT).range(0.0, TAU);
        let axis = DQuat::from_axis_angle(normal, turn) * normal.any_orthonormal_vector();
        let mut block = Self {
            resource,
            mass,
            grade: freed.grade.clamp(0.0, 1.0),
            half_extents,
            // Just clear of the parent's surface, off the face.
            position: parent.position + normal * (parent.surface_along(normal) + half_extents.length()),
            velocity: parent.velocity_at(freed.point) + normal * pop + shove,
            // A slab off the face: thinnest along the normal.
            orientation: DQuat::from_rotation_arc(DVec3::Z, normal),
            angular_momentum: DVec3::ZERO,
            towed_by: None,
            parent: freed.parent,
        };
        block.angular_momentum = block.momentum_for(parent.angular_velocity() + axis * tumble);
        block
    }

    /// Principal moments of inertia of the box, body frame, t·m².
    pub fn inertia(&self) -> DVec3 {
        let h2 = self.half_extents * self.half_extents;
        DVec3::new(h2.y + h2.z, h2.x + h2.z, h2.x + h2.y) * (self.mass / 3.0)
    }

    /// World-frame angular velocity, rad/s. Changes during a tumble even
    /// though the angular momentum doesn't.
    pub fn angular_velocity(&self) -> DVec3 {
        self.spin_at(self.orientation)
    }

    /// Distance from the centre to a corner, m: collision and catch radius.
    pub fn radius(&self) -> f64 {
        self.half_extents.length()
    }

    /// Speed of its corners from spin alone, m/s.
    pub fn tip_speed(&self) -> f64 {
        self.angular_velocity().length() * self.radius()
    }

    pub fn catch_check(&self, tug: &TugView) -> Catch {
        if self.towed_by.is_some() {
            Catch::Towed
        } else if self.mass > tug.hold_space + 1e-9 {
            Catch::NoRoom
        } else if tug.catch_point.distance(self.position) > self.radius() + CATCH_REACH {
            Catch::OutOfReach
        } else if (self.velocity - tug.velocity).length() >= tug.catch_speed {
            Catch::TooFast
        } else if self.tip_speed() >= CATCH_TIP_SPEED {
            Catch::Tumbling
        } else {
            Catch::Ready
        }
    }

    /// Where to aim a despin pulse of `impulse` kN·s that pushes along `push`
    /// (away from the tug), world space: a point whose torque runs straight
    /// against the spin across the beam. Any point along the beam line through
    /// it gives the same torque. The lever is cut short so that one pulse
    /// removes at most the spin there is, and never overshoots into a spin the
    /// other way; a zero or unknown impulse aims at the full lever. The world
    /// passes this to the cutter in its `BlockView`, with the impulse from the
    /// cutter's `pulse_impulse`.
    ///
    /// `None` if the block isn't turning or its spin axis lies too close to the
    /// beam line: no hit from here can slow it, so the tug has to move round.
    pub fn despin_aim(&self, push: DVec3, impulse: f64) -> Option<DVec3> {
        let push = push.try_normalize()?;
        // |L × p| is the angular momentum across the beam, the part a hit can remove.
        let across = self.angular_momentum.cross(push);
        if across.length() < DESPIN_MIN_SINE * self.angular_momentum.length() {
            return None;
        }
        let lever = across.try_normalize()?;
        // The box's reach along the lever (its support distance), so the beam stays on it.
        let body = self.orientation.inverse() * lever;
        let reach = (self.half_extents * body.abs()).element_sum() * DESPIN_LEVER_SHARE;
        let length = if impulse > 0.0 { (across.length() / impulse).min(reach) } else { reach };
        Some(self.position + lever * length)
    }

    /// Applies `impulse` (kN·s) at `point`: it moves the block and, off
    /// centre, spins it. The lever is capped at the block's radius, since a
    /// beam can't hit outside it.
    pub fn apply_impulse(&mut self, point: DVec3, impulse: DVec3) {
        let lever = (point - self.position).clamp_length_max(self.radius());
        self.velocity += impulse / self.mass;
        self.angular_momentum += lever.cross(impulse);
    }

    /// Free flight: a straight line, and a torque-free tumble integrated at
    /// the midpoint so the spin stays close to its true energy.
    fn advance(&mut self, dt: f64) {
        self.position += self.velocity * dt;
        let half = turn(self.orientation, self.spin_at(self.orientation) * (dt / 2.0));
        self.orientation = turn(self.orientation, self.spin_at(half) * dt);
    }

    /// Bounces off a parent rock. The rock is immovable at its dynamic mass,
    /// and its surface may be moving, so the bounce is against that.
    fn bounce_off(&mut self, rock: &ParentRock) {
        let offset = self.position - rock.position;
        if offset.length() >= rock.outer_radius() + self.radius() {
            return;
        }
        let normal = offset.try_normalize().unwrap_or(DVec3::Y);
        // Its surface below the block, taken as flat across it.
        let below = rock.surface_along(normal);
        let min_distance = below + self.radius();
        if offset.length() >= min_distance {
            return;
        }
        self.position = rock.position + normal * min_distance;
        let surface = rock.velocity_at(rock.position + normal * below);
        // It bounces off the face, which may lean away from the centre.
        let face = rock.normal_along(normal);
        let into = (self.velocity - surface).dot(face);
        if into < 0.0 {
            self.velocity -= face * into * (1.0 + BLOCK_BOUNCE);
        }
    }

    fn spin_at(&self, orientation: DQuat) -> DVec3 {
        orientation * ((orientation.inverse() * self.angular_momentum) / self.inertia())
    }

    /// Angular momentum that gives this block angular velocity `omega` now.
    fn momentum_for(&self, omega: DVec3) -> DVec3 {
        self.orientation * (self.inertia() * (self.orientation.inverse() * omega))
    }
}

/// What the rocks need to know about a tug each tick. The world fills it in;
/// tug flight stays there.
#[derive(Debug, Clone, Copy)]
pub struct TugView {
    pub id: EntityId,
    pub position: DVec3,
    pub velocity: DVec3,
    /// Whole mass, t, including any towed blocks.
    pub mass: f64,
    pub orientation: DQuat,
    /// The hull for blocks to bump into, as boxes in the tug's frame. It
    /// leaves the cargo deck open, so a block can come aboard to be caught.
    pub hull: &'static [HullBox],
    /// Mouth of the catch cone, world space.
    pub catch_point: DVec3,
    /// Tonnes of room left in the hold, with towed blocks already counted.
    pub hold_space: f64,
    /// The fastest a block may move relative to the tug and still be caught, m/s.
    pub catch_speed: f64,
}

/// A free block striking a tug's hull.
#[derive(Debug, Clone, Copy)]
pub struct BlockBump {
    pub block: EntityId,
    /// Where they met, world.
    pub at: DVec3,
    /// Unit vector from the block into the tug.
    pub push: DVec3,
    /// How fast they were closing, m/s.
    pub speed: f64,
    /// What the tug took (and the block, the other way), kN·s.
    pub impulse: f64,
}

/// One axis-aligned box of a tug's hull, in the tug's frame, m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullBox {
    pub centre: DVec3,
    pub half: DVec3,
}

impl HullBox {
    /// How far a sphere at `point` (tug frame) of `radius` clears this box
    /// (negative when they overlap), and the tug-frame direction that moves
    /// the sphere straight out.
    fn clearance(&self, point: DVec3, radius: f64) -> (f64, DVec3) {
        let c = point - self.centre;
        let gap = c - c.clamp(-self.half, self.half);
        let distance = gap.length();
        if distance > 1e-9 {
            return (distance - radius, gap / distance);
        }
        let room = self.half - c.abs();
        let axis = if room.x <= room.y && room.x <= room.z {
            DVec3::X
        } else if room.y <= room.z {
            DVec3::Y
        } else {
            DVec3::Z
        };
        let side = if c.dot(axis) >= 0.0 { 1.0 } else { -1.0 };
        (-(room.dot(axis) + radius), axis * side)
    }
}

// Events in, from the cutter. Each draft keeps its own copy of the events the
// two exchange (systems README, seam 5): the cutter's `Event::BlockFreed`
// maps onto this field by field (rock → parent, tonnes → mass, at → point).

/// The cutter's kerf broke through and a block came free. This is the cut as
/// the cutter saw it; how the block leaves is worked out here.
#[derive(Debug, Clone, Copy)]
pub struct BlockFreed {
    pub parent: EntityId,
    pub mass: f64, // t, 1–60
    /// 0–1.
    pub grade: f64,
    /// World-space centre of the cut, on the parent's surface.
    pub point: DVec3,
    /// The beam's direction, away from the tug.
    pub direction: DVec3,
    /// The beam's push the block carries off, kN·s, already on the cut-rate bend.
    pub push: f64,
    /// Share of the cut's firing time spent out of the charge window, 0–1: a
    /// clean cut releases a calm block, a sloppy one a tumbler.
    pub sloppiness: f64,
    /// The face's stored energy, 0–1, from the scan: volatile pockets, flaws,
    /// spin stress. It pops the block off harder.
    pub instability: f64,
    /// The stock 1 µm head shattered ice rather than cutting it clean.
    pub shattered: bool,
}

/// The beam's push on something this tick, as the cutter reports it.
#[derive(Debug, Clone, Copy)]
pub struct Push {
    pub target: EntityId,
    /// World-space point the beam hits.
    pub point: DVec3,
    /// Direction of the push: along the beam, away from the tug.
    pub direction: DVec3,
    /// kN·s, already on the cut-rate bend.
    pub impulse: f64,
}

/// One short pulse aimed to slow a block's spin. Physically a push; kept
/// apart because it's aimed with [`Block::despin_aim`].
#[derive(Debug, Clone, Copy)]
pub struct DespinPulse {
    pub block: EntityId,
    pub point: DVec3,
    pub direction: DVec3,
    /// kN·s, already on the cut-rate bend.
    pub impulse: f64,
}

// Events out.

#[derive(Debug, Clone, PartialEq)]
pub enum RockEvent {
    Caught(BlockCaught),
    Lost(BlockLost),
    /// Only from [`Rocks::relay`].
    Recovered(BlockRecovered),
}

/// A tug netted a block. The world stows it in the hold at once with
/// [`Rocks::take`] (decided 2026-11-19: the catch cone feeds the hold).
///
/// The board counts standard tonnes, `mass × grade ÷` the material's typical
/// grade (decided 2026-11-19), so a rich block is worth its slower cut and a
/// typical one counts its mass. The typical grade lives with the cutter's
/// materials (`cutter::Material::typical_grade`), which grade the blocks.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockCaught {
    pub block: EntityId,
    pub tug: EntityId,
    pub resource: Resource,
    pub mass: f64,
    pub grade: f64,
    /// Add this to the tug's velocity: the catch shares momentum between tug
    /// and block. Several catches in one tick each report their own share.
    pub tug_velocity_change: DVec3,
}

/// A free block drifted out of the swarm and is gone.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockLost {
    pub block: EntityId,
    pub resource: Resource,
    pub mass: f64,
}

/// A free block the Meridian's drones fetched during a wait. The world
/// delivers it to the Meridian, counted like a caught block.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockRecovered {
    pub block: EntityId,
    pub resource: Resource,
    pub mass: f64,
    pub grade: f64,
}

/// Every parent rock and block in the level.
pub struct Rocks {
    swarm: Swarm,
    // BTreeMaps so iteration, and so catches and events, run in a stable order.
    parents: BTreeMap<EntityId, ParentRock>,
    blocks: BTreeMap<EntityId, Block>,
}

impl Rocks {
    pub fn new(swarm: Swarm) -> Self {
        Self { swarm, parents: BTreeMap::new(), blocks: BTreeMap::new() }
    }

    pub fn add_parent(&mut self, id: EntityId, rock: ParentRock) {
        self.parents.insert(id, rock);
    }

    /// The swarm's envelope now: it grows with each [`Self::relay`].
    pub fn swarm(&self) -> &Swarm {
        &self.swarm
    }

    pub fn parent(&self, id: EntityId) -> Option<&ParentRock> {
        self.parents.get(&id)
    }

    pub fn parents(&self) -> impl Iterator<Item = (EntityId, &ParentRock)> {
        self.parents.iter().map(|(&id, rock)| (id, rock))
    }

    pub fn block(&self, id: EntityId) -> Option<&Block> {
        self.blocks.get(&id)
    }

    pub fn blocks(&self) -> impl Iterator<Item = (EntityId, &Block)> {
        self.blocks.iter().map(|(&id, block)| (id, block))
    }

    /// Frees a block from its parent under the id the world allocated for it,
    /// and works out how it leaves (see `Block::freed`). Its mass comes out of
    /// the parent's workable tonnage (and, negligibly, its dynamic mass); the
    /// last block of a rock may be lighter than asked. The parent stays, even
    /// when that was its last block. Refuses a bad id, a parent with nothing
    /// to cut, a mass outside 1–60 t or non-finite numbers.
    pub fn free_block(&mut self, id: EntityId, freed: &BlockFreed) -> bool {
        let finite = freed.point.is_finite()
            && freed.direction.is_finite()
            && freed.push.is_finite()
            && freed.sloppiness.is_finite()
            && freed.instability.is_finite()
            && freed.grade.is_finite()
            && freed.mass.is_finite();
        if !finite || !(MIN_BLOCK_MASS..=MAX_BLOCK_MASS).contains(&freed.mass) {
            return false;
        }
        if self.blocks.contains_key(&id) || self.parents.contains_key(&id) {
            return false;
        }
        let Some(parent) = self.parents.get_mut(&freed.parent) else { return false };
        let Some(resource) = parent.resource else { return false };
        let mass = freed.mass.min(parent.remaining);
        if mass <= 0.0 {
            return false;
        }
        parent.remaining -= mass;
        if parent.remaining < 1e-6 {
            parent.remaining = 0.0;
        }
        parent.mass -= mass;
        let block = Block::freed(id, parent, resource, freed, mass);
        let at = parent.orientation().inverse() * (freed.point - parent.position);
        let at = at.try_normalize().map_or(at, |dir| dir * parent.surface_along(parent.orientation() * dir));
        parent.cuts.push(CutMark { at, radius: block.half_extents.x * 1.5 });
        if parent.cuts.len() > MAX_CUT_MARKS {
            parent.cuts.remove(0);
        }
        parent.blocks_taken += 1;
        self.blocks.insert(id, block);
        true
    }

    /// A parent to change from outside (tests set up rocks with it).
    pub fn parent_mut(&mut self, id: EntityId) -> Option<&mut ParentRock> {
        self.parents.get_mut(&id)
    }

    /// A block to change from outside, for tests.
    #[cfg(test)]
    pub fn block_mut(&mut self, id: EntityId) -> Option<&mut Block> {
        self.blocks.get_mut(&id)
    }

    /// Counts a face cracked on `rock`, when the cutter's `FaceCracked`
    /// arrives (see [`ParentRock::crack_face`]). Returns the faces left.
    pub fn crack_face(&mut self, rock: EntityId) -> Result<u32, FaceRefusal> {
        self.parents.get_mut(&rock).ok_or(FaceRefusal::NoSuchRock)?.crack_face()
    }

    /// Re-lays the field after the docked crew waits. Days pass only then, and
    /// the swarm really drifts apart while nobody is watching; nothing drifts
    /// in real time (decided 2026-11-19).
    ///
    /// A spread is the swarm's size as a multiple of its size when the window
    /// opened: 1 on day 0, about 2.7 at the close. Every parent's offset from
    /// `fixed` scales by `to_spread / from_spread`, and so do the swarm's
    /// centre and semi-axes, so every distance in the swarm grows evenly and
    /// the lost range with them. Pass the Meridian's position as `fixed`: she
    /// drifts with the debris around her, so the field is laid out as seen
    /// from her deck. Parents keep their spin, axis and angle (after days of
    /// turning, any angle is as good), and none is ever retired.
    ///
    /// Free blocks left in the field are fetched by the Meridian's drones
    /// during the wait. They're removed and reported as
    /// [`RockEvent::Recovered`] for the world to deliver. A towed block stays
    /// with its tug.
    ///
    /// Changes nothing and reports nothing for a spread that isn't finite and
    /// positive, or that shrinks: the swarm only spreads.
    pub fn relay(&mut self, from_spread: f64, to_spread: f64, fixed: DVec3) -> Vec<RockEvent> {
        let valid = from_spread.is_finite() && to_spread.is_finite() && from_spread > 0.0 && fixed.is_finite();
        if !valid || to_spread < from_spread {
            return Vec::new();
        }
        let scale = to_spread / from_spread;
        for rock in self.parents.values_mut() {
            rock.position = fixed + (rock.position - fixed) * scale;
        }
        self.swarm.centre = fixed + (self.swarm.centre - fixed) * scale;
        self.swarm.semi_axes *= scale;

        let free: Vec<EntityId> = self.blocks.iter().filter(|(_, b)| b.towed_by.is_none()).map(|(&id, _)| id).collect();
        free.into_iter()
            .map(|id| {
                let b = self.blocks.remove(&id).expect("listed above");
                RockEvent::Recovered(BlockRecovered { block: id, resource: b.resource, mass: b.mass, grade: b.grade })
            })
            .collect()
    }

    /// The beam pushing on something. Returns whether anything moved. A beam
    /// on a parent rock moves nothing: parents keep their spin and never drift
    /// (decided). In real time that is true anyway (a minute at 1 MW moves even
    /// the smallest, 6,500 t rock under 1 mm/s, laser note); the cut-rate bend
    /// would make it a few cm/s per block on the smallest rocks, and the
    /// decision drops that (accepted fiction, core loop §10).
    pub fn push(&mut self, push: &Push) -> bool {
        self.hit(push.target, push.point, push.direction, push.impulse)
    }

    /// A despin pulse. Aim it with [`Block::despin_aim`].
    pub fn despin(&mut self, pulse: &DespinPulse) -> bool {
        self.hit(pulse.block, pulse.point, pulse.direction, pulse.impulse)
    }

    fn hit(&mut self, target: EntityId, point: DVec3, direction: DVec3, impulse: f64) -> bool {
        let valid = point.is_finite() && impulse.is_finite() && impulse >= 0.0;
        let Some(direction) = direction.try_normalize().filter(|_| valid) else { return false };
        let Some(block) = self.blocks.get_mut(&target).filter(|b| b.towed_by.is_none()) else { return false };
        block.apply_impulse(point, direction * impulse);
        true
    }

    /// Pushes free blocks out of a tug's hull boxes and shares momentum along
    /// the contact normal. Returns the change to the tug's velocity and its
    /// hardest bump; the blocks are moved here. Call it after flying each tug.
    pub fn collide_tug(&mut self, tug: &TugView) -> (DVec3, Option<BlockBump>) {
        let mut tug_dv = DVec3::ZERO;
        let mut hardest: Option<BlockBump> = None;
        let to_tug = tug.orientation.inverse();
        for (&id, block) in self.blocks.iter_mut().filter(|(_, b)| b.towed_by.is_none()) {
            for part in tug.hull {
                let local = to_tug * (block.position - tug.position);
                let (clearance, out) = part.clearance(local, block.radius());
                if clearance >= 0.0 {
                    continue;
                }
                let normal = tug.orientation * -out; // block → tug
                block.position -= normal * -clearance;
                let into = (tug.velocity + tug_dv - block.velocity).dot(normal);
                if into < 0.0 {
                    let impulse = -(1.0 + BLOCK_BOUNCE) * into / (1.0 / tug.mass + 1.0 / block.mass);
                    tug_dv += normal * impulse / tug.mass;
                    block.velocity -= normal * impulse / block.mass;
                    if hardest.is_none_or(|h| impulse > h.impulse) {
                        let at = block.position + normal * block.radius();
                        hardest = Some(BlockBump { block: id, at, push: normal, speed: -into, impulse });
                    }
                }
            }
        }
        (tug_dv, hardest)
    }

    /// Pushes free blocks out of something that doesn't move with them (the
    /// Meridian's hull, a landmark), and bounces them off it. `surface` gives,
    /// for a block's centre, how far it is from that surface (negative
    /// inside), the way out, and the surface's velocity; or `None` where
    /// there's nothing near.
    pub fn push_blocks_out(&mut self, surface: impl Fn(DVec3) -> Option<(f64, DVec3, DVec3)>) {
        for block in self.blocks.values_mut().filter(|b| b.towed_by.is_none()) {
            let Some((clearance, out, velocity)) = surface(block.position) else { continue };
            let depth = block.radius() - clearance;
            if depth <= 0.0 {
                continue;
            }
            block.position += out * depth;
            let into = (block.velocity - velocity).dot(out);
            if into < 0.0 {
                block.velocity -= out * into * (1.0 + BLOCK_BOUNCE);
            }
        }
    }

    /// Advances one tick: parents turn, free blocks fly and bounce off parents
    /// (worked-out ones too), towed blocks ride with their tugs, slow calm
    /// blocks within reach of a tug are caught, and free blocks that left the
    /// swarm are lost. Parents are never removed.
    pub fn step(&mut self, dt: f64, tugs: &[TugView]) -> Vec<RockEvent> {
        for rock in self.parents.values_mut() {
            rock.spin_angle = (rock.spin_angle + rock.spin_rate * dt).rem_euclid(TAU);
        }

        for block in self.blocks.values_mut() {
            match block.towed_by {
                Some(tug) => {
                    // A tug left out of `tugs` (stowed, say) leaves its block where it was.
                    if let Some(t) = tugs.iter().find(|t| t.id == tug) {
                        block.position = t.catch_point;
                        block.velocity = t.velocity;
                    }
                }
                None => {
                    block.advance(dt);
                    for rock in self.parents.values() {
                        block.bounce_off(rock);
                    }
                }
            }
        }

        let mut events = Vec::new();
        // Local copies, so a tug that catches twice in a tick has the room and momentum of the first catch counted.
        let mut tugs = tugs.to_vec();
        for (&id, block) in &mut self.blocks {
            let Some(tug) = tugs.iter_mut().find(|t| block.catch_check(t) == Catch::Ready) else { continue };
            // Perfectly inelastic: momentum is shared, and the net takes up the
            // spin (the tug's attitude control absorbs that).
            let total = tug.mass + block.mass;
            let merged = (tug.velocity * tug.mass + block.velocity * block.mass) / total;
            events.push(RockEvent::Caught(BlockCaught {
                block: id,
                tug: tug.id,
                resource: block.resource,
                mass: block.mass,
                grade: block.grade,
                tug_velocity_change: merged - tug.velocity,
            }));
            tug.velocity = merged;
            tug.mass = total;
            tug.hold_space -= block.mass;
            block.towed_by = Some(tug.id);
            block.position = tug.catch_point;
            block.velocity = merged;
            block.angular_momentum = DVec3::ZERO;
        }

        let (centre, limit) = (self.swarm.centre, self.swarm.lost_radius());
        let lost: Vec<EntityId> = self
            .blocks
            .iter()
            .filter(|(_, b)| b.towed_by.is_none() && b.position.distance(centre) > limit)
            .map(|(&id, _)| id)
            .collect();
        for id in lost {
            let block = self.blocks.remove(&id).expect("listed above");
            events.push(RockEvent::Lost(BlockLost { block: id, resource: block.resource, mass: block.mass }));
        }
        events
    }

    /// Tonnes of blocks `tug` is carrying in its catch cone, for its mass.
    /// Zero once the world has stowed each catch.
    pub fn towed_mass(&self, tug: EntityId) -> f64 {
        self.blocks.values().filter(|b| b.towed_by == Some(tug)).map(|b| b.mass).sum()
    }

    /// Lets a caught block go before it's stowed, drifting at its tug's
    /// velocity with no spin.
    pub fn release(&mut self, block: EntityId) -> bool {
        let Some(block) = self.blocks.get_mut(&block).filter(|b| b.towed_by.is_some()) else { return false };
        block.towed_by = None;
        true
    }

    /// Removes a caught block. The world calls this on each `Caught` to stow
    /// the block in the hold at once (decided 2026-11-19). A caught block left
    /// in the cone rides with its tug, so a brief tow still works.
    pub fn take(&mut self, block: EntityId) -> Option<Block> {
        match self.blocks.get(&block) {
            Some(b) if b.towed_by.is_some() => self.blocks.remove(&block),
            _ => None,
        }
    }
}

/// Half-extents of a block box of `mass` tonnes at `density` t/m³.
fn block_half_extents(mass: f64, density: f64) -> DVec3 {
    let p = BLOCK_PROPORTIONS;
    let volume = mass / density;
    p * (volume / (8.0 * p.x * p.y * p.z)).cbrt()
}

fn turn(orientation: DQuat, rotation: DVec3) -> DQuat {
    (DQuat::from_scaled_axis(rotation) * orientation).normalize()
}

// Field generation.

/// A generated level: the swarm's envelope and its parent rocks, before any cutting.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub swarm: Swarm,
    pub rocks: Vec<ParentRock>,
}

/// A decorative pebble or boulder. The server never simulates gravel; the
/// client draws it with instancing and moves it at its drift velocity.
#[derive(Debug, Clone, PartialEq)]
pub struct Gravel {
    pub position: DVec3,
    pub radius: f64,
    pub velocity: DVec3,
}

/// The field for `seed`: 1–3 rubble-pile landmarks, the largest at the core,
/// then minable monoliths with power-law sizes, dense ones near the core and
/// ice furthest out. Replaces `field::generate`.
pub fn generate_field(seed: u64) -> Field {
    let mut rng = Rng::new(seed);
    let mut rocks = Vec::new();
    place_landmarks(&mut rng, &mut rocks);
    for kind in &KINDS {
        place_monoliths(&mut rng, kind, &mut rocks);
    }
    Field { swarm: SWARM, rocks }
}

/// A parent rock for one of field.rs's rocks, as it lies: same place, size
/// and workable tonnage, so the belt looks and balances as before (decided
/// 2026-11-21: keep today's layout). It gains what the drafts add: a dynamic
/// mass of density × volume, and a spin about a random axis with a period
/// drawn as [`generate_field`] draws a monolith's. `rng` should be its own
/// stream, so these draws never move a rock.
pub fn parent_from(id: EntityId, rock: &super::field::Rock, rng: &mut Rng) -> ParentRock {
    ParentRock {
        class: RockClass::Monolith,
        resource: Some(rock.resource),
        position: rock.position,
        radius: rock.radius,
        shape: Some(shapes::shape_of(id)),
        mass: density(rock.resource) * sphere_volume(rock.radius),
        workable: rock.tonnes,
        remaining: rock.tonnes,
        faces_cracked: 0,
        spin_axis: random_unit(rng),
        spin_rate: TAU / log_uniform(rng, MONOLITH_PERIOD),
        base_orientation: random_orientation(rng),
        spin_angle: rng.range(0.0, TAU),
        cuts: Vec::new(),
        blocks_taken: 0,
    }
}

/// The smallest axis-aligned ellipsoid round `rocks` that holds their whole
/// bounding box: the swarm for a field.rs layout. It sets how far a free
/// block can drift before it's lost.
pub fn swarm_around(rocks: &[super::field::Rock]) -> Swarm {
    let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for rock in rocks {
        lo = lo.min(rock.position - DVec3::splat(rock.radius));
        hi = hi.max(rock.position + DVec3::splat(rock.radius));
    }
    if rocks.is_empty() {
        return SWARM;
    }
    // An ellipsoid through a box's corners has semi-axes √3 × its half-sizes.
    Swarm { centre: (lo + hi) / 2.0, semi_axes: (hi - lo) / 2.0 * 3.0_f64.sqrt() }
}

/// Gravel for `seed`, spread through `swarm`.
pub fn generate_gravel(seed: u64, swarm: &Swarm) -> Vec<Gravel> {
    let mut rng = Rng::new(seed ^ GRAVEL_SALT);
    let sigma = swarm.semi_axes * GRAVEL_SPREAD;
    let mut gravel = Vec::with_capacity(GRAVEL_COUNT);
    while gravel.len() < GRAVEL_COUNT {
        let position = swarm.centre + gaussian(&mut rng) * sigma;
        let radius = power_law(&mut rng, GRAVEL_DIAMETER.0, GRAVEL_DIAMETER.1, GRAVEL_SLOPE) / 2.0;
        let velocity = random_unit(&mut rng) * rng.range(GRAVEL_DRIFT.0, GRAVEL_DRIFT.1);
        if swarm.contains(position) && position.x - radius >= MIN_DEPTH {
            gravel.push(Gravel { position, radius, velocity });
        }
    }
    gravel
}

fn place_landmarks(rng: &mut Rng, rocks: &mut Vec<ParentRock>) {
    let count = 1 + rng.below(MAX_LANDMARKS);
    let mut diameters: Vec<f64> =
        (0..count).map(|_| power_law(rng, LANDMARK_DIAMETER.0, LANDMARK_DIAMETER.1, SIZE_SLOPE)).collect();
    diameters.sort_by(|a, b| b.total_cmp(a));

    for (i, diameter) in diameters.into_iter().enumerate() {
        let radius = diameter / 2.0;
        let spot = if i == 0 {
            Some(SWARM.centre)
        } else {
            (0..100)
                .map(|_| SWARM.centre + random_unit(rng) * SWARM.semi_axes * rng.range(0.4, 0.85))
                .find(|&p| fits(rocks, p, radius))
        };
        let Some(position) = spot else { continue };
        let density = rng.range(RUBBLE_DENSITY.0, RUBBLE_DENSITY.1);
        let period = log_uniform(rng, RUBBLE_PERIOD).max(spin_barrier_period(density));
        rocks.push(ParentRock {
            class: RockClass::RubblePile,
            resource: None,
            position,
            radius,
            shape: None,
            mass: density * sphere_volume(radius),
            workable: 0.0,
            remaining: 0.0,
            faces_cracked: 0,
            spin_axis: random_unit(rng),
            spin_rate: TAU / period,
            base_orientation: random_orientation(rng),
            spin_angle: rng.range(0.0, TAU),
            cuts: Vec::new(),
            blocks_taken: 0,
        });
    }
}

fn place_monoliths(rng: &mut Rng, kind: &Kind, rocks: &mut Vec<ParentRock>) {
    let sigma = SWARM.semi_axes * kind.spread;
    let mut placed = 0;
    let mut attempts = 0;
    while placed < kind.count && attempts < kind.count * 50 {
        attempts += 1;
        let radius = power_law(rng, kind.diameter.0, kind.diameter.1, SIZE_SLOPE) / 2.0;
        let position = SWARM.centre + gaussian(rng) * sigma;
        if !SWARM.contains(position) || !fits(rocks, position, radius) {
            continue;
        }
        let mass = density(kind.resource) * sphere_volume(radius);
        let workable = (mass * kind.workable_share).round().max(1.0);
        rocks.push(ParentRock {
            class: RockClass::Monolith,
            resource: Some(kind.resource),
            position,
            radius,
            shape: None,
            mass,
            workable,
            remaining: workable,
            faces_cracked: 0,
            spin_axis: random_unit(rng),
            spin_rate: TAU / log_uniform(rng, MONOLITH_PERIOD),
            base_orientation: random_orientation(rng),
            spin_angle: rng.range(0.0, TAU),
            cuts: Vec::new(),
            blocks_taken: 0,
        });
        placed += 1;
    }
}

/// Clear of the mothership and of every rock placed so far.
fn fits(rocks: &[ParentRock], position: DVec3, radius: f64) -> bool {
    position.x - radius >= MIN_DEPTH
        && rocks.iter().all(|r| r.position.distance(position) >= r.radius + radius + MIN_GAP)
}

/// Diameter from a power law truncated to `min..max`, N(>D) ∝ D^−q, by inverse transform.
fn power_law(rng: &mut Rng, min: f64, max: f64, q: f64) -> f64 {
    let u = rng.unit();
    min * (1.0 - u * (1.0 - (min / max).powf(q))).powf(-1.0 / q)
}

/// The fastest a gravity-bound aggregate of `density` t/m³ can spin, s: √(3π/Gρ).
fn spin_barrier_period(density: f64) -> f64 {
    (3.0 * PI / (G * density * 1000.0)).sqrt()
}

fn sphere_volume(radius: f64) -> f64 {
    4.0 / 3.0 * PI * radius.powi(3)
}

fn log_uniform(rng: &mut Rng, (min, max): (f64, f64)) -> f64 {
    rng.range(min.ln(), max.ln()).exp()
}

fn gaussian(rng: &mut Rng) -> DVec3 {
    DVec3::new(rng.normal(), rng.normal(), rng.normal())
}

fn random_unit(rng: &mut Rng) -> DVec3 {
    let z = rng.range(-1.0, 1.0);
    let phi = rng.range(0.0, TAU);
    let r = (1.0 - z * z).sqrt();
    DVec3::new(r * phi.cos(), z, r * phi.sin())
}

/// Uniformly random orientation (Shoemake).
fn random_orientation(rng: &mut Rng) -> DQuat {
    let (u1, u2, u3) = (rng.unit(), rng.unit(), rng.unit());
    let (a, b) = ((1.0 - u1).sqrt(), u1.sqrt());
    DQuat::from_xyzw(a * (TAU * u2).sin(), a * (TAU * u2).cos(), b * (TAU * u3).sin(), b * (TAU * u3).cos())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;
    const PARENT: EntityId = EntityId(1);
    const BLOCK: EntityId = EntityId(2);
    const TUG: EntityId = EntityId(3);
    /// The stock 150 kW cutter's push on nickel-iron (15 N/MW) through the 2 s
    /// of a block's release, on its 600× cut-rate bend, kN·s.
    const RELEASE_PUSH: f64 = 15.0 * 0.15 * 2.0 * 600.0 / 1000.0;
    /// One 0.5 s despin pulse from a 150 kW pulsed head (an upgrade) on
    /// nickel-iron (35 N/MW), on the same scale, kN·s.
    const DESPIN_PULSE: f64 = 35.0 * 0.15 * 0.5 * 600.0 / 1000.0;
    const TEST_SWARM: Swarm = Swarm { centre: DVec3::ZERO, semi_axes: DVec3::splat(1000.0) };

    /// A 40 m nickel-iron monolith at the origin spinning about +Y.
    fn rock(spin_rate: f64) -> ParentRock {
        ParentRock {
            class: RockClass::Monolith,
            resource: Some(Resource::Iron),
            position: DVec3::ZERO,
            radius: 20.0,
            shape: None,
            mass: 7.9 * sphere_volume(20.0),
            workable: 200.0,
            remaining: 200.0,
            faces_cracked: 0,
            spin_axis: DVec3::Y,
            spin_rate,
            base_orientation: DQuat::IDENTITY,
            spin_angle: 0.0,
            cuts: Vec::new(),
            blocks_taken: 0,
        }
    }

    /// An ice monolith of `radius` at the origin, barely turning.
    fn ice_rock(radius: f64) -> ParentRock {
        ParentRock { resource: Some(Resource::Ice), radius, mass: 0.92 * sphere_volume(radius), ..rock(0.001) }
    }

    fn rocks_with(rock: ParentRock) -> Rocks {
        let mut rocks = Rocks::new(TEST_SWARM);
        rocks.add_parent(PARENT, rock);
        rocks
    }

    /// A clean 20 t cut on the parent's +X equator with the beam straight into
    /// the face: no push it can keep, no stress, no sloppiness.
    fn clean_cut() -> BlockFreed {
        BlockFreed {
            parent: PARENT,
            mass: 20.0,
            grade: 0.8,
            point: DVec3::X * 20.0,
            direction: DVec3::NEG_X,
            push: RELEASE_PUSH,
            sloppiness: 0.0,
            instability: 0.0,
            shattered: false,
        }
    }

    /// The tumble a freed block carries on top of its parent's spin, rad/s.
    fn tumble(rocks: &Rocks, block: EntityId) -> DVec3 {
        rocks.block(block).unwrap().angular_velocity() - rocks.parent(PARENT).unwrap().angular_velocity()
    }

    /// A 20 t nickel-iron block at rest at `position`, axis-aligned.
    fn block_at(position: DVec3) -> Block {
        Block {
            resource: Resource::Iron,
            mass: 20.0,
            grade: 0.8,
            half_extents: block_half_extents(20.0, 7.9),
            position,
            velocity: DVec3::ZERO,
            orientation: DQuat::IDENTITY,
            angular_momentum: DVec3::ZERO,
            towed_by: None,
            parent: PARENT,
        }
    }

    /// Rocks holding one free block and no parents.
    fn rocks_with_block(block: Block) -> Rocks {
        let mut rocks = Rocks::new(TEST_SWARM);
        rocks.blocks.insert(BLOCK, block);
        rocks
    }

    /// A tug that's one 12 m cube.
    const TEST_HULL: [HullBox; 1] = [HullBox { centre: DVec3::ZERO, half: DVec3::splat(6.0) }];

    fn tug_at(position: DVec3, velocity: DVec3) -> TugView {
        TugView {
            id: TUG,
            position,
            velocity,
            mass: 50.0,
            orientation: DQuat::IDENTITY,
            hull: &TEST_HULL,
            catch_point: position,
            hold_space: 60.0,
            catch_speed: CATCH_SPEED,
        }
    }

    fn close(a: DVec3, b: DVec3) -> bool {
        a.distance(b) < 1e-9
    }

    #[test]
    fn a_push_through_the_centre_adds_exactly_its_impulse_and_no_spin() {
        let mut rocks = rocks_with_block(block_at(DVec3::ZERO));
        let push = Push { target: BLOCK, point: DVec3::ZERO, direction: DVec3::X * 3.0, impulse: RELEASE_PUSH };
        assert!(rocks.push(&push));
        let b = rocks.block(BLOCK).unwrap();
        assert!(close(b.velocity * b.mass, DVec3::X * RELEASE_PUSH), "momentum gained {}", b.velocity * b.mass);
        assert!((0.1..=0.5).contains(&b.velocity.length()), "a freed block leaves at 0.1–0.5 m/s");
        assert_eq!(b.angular_momentum, DVec3::ZERO);
    }

    #[test]
    fn an_off_centre_push_moves_the_block_the_same_and_also_spins_it() {
        let push = |offset: DVec3| {
            let mut rocks = rocks_with_block(block_at(DVec3::ZERO));
            let p = Push { target: BLOCK, point: offset, direction: DVec3::X, impulse: RELEASE_PUSH };
            rocks.push(&p);
            rocks.block(BLOCK).unwrap().clone()
        };
        let (centred, off) = (push(DVec3::ZERO), push(DVec3::Y * 0.5));
        assert!(close(centred.velocity, off.velocity), "linear push doesn't depend on where it lands");
        let impulse = DVec3::X * RELEASE_PUSH;
        assert!(close(off.angular_momentum, (DVec3::Y * 0.5).cross(impulse)), "L = r × J");
        assert!(off.angular_velocity().z < 0.0, "a push along +X above the centre spins it about -Z");
    }

    #[test]
    fn a_tug_bumping_a_block_conserves_momentum() {
        let mut rocks = rocks_with_block(block_at(DVec3::ZERO));
        let tug = tug_at(DVec3::X * 6.5, DVec3::NEG_X * 2.0);
        let (tug_dv, bump) = rocks.collide_tug(&tug);
        let bump = bump.expect("a bump");
        assert!(close(bump.push * bump.impulse / tug.mass, tug_dv), "the bump is what changed the tug's velocity");
        let b = rocks.block(BLOCK).unwrap();
        let before = tug.velocity * tug.mass;
        let after = (tug.velocity + tug_dv) * tug.mass + b.velocity * b.mass;
        assert!(close(before, after), "momentum {before} became {after}");
        let tug_after = tug.velocity.x + tug_dv.x;
        assert!(b.velocity.x < tug_after && tug_after < 0.0, "the tug slows and the block is shoved ahead of it");
        assert!(TEST_HULL[0].clearance(b.position - tug.position, b.radius()).0 >= -1e-9, "no overlap left");
    }

    #[test]
    fn despin_pulses_at_the_aim_point_calm_a_tumbling_block() {
        let mut block = block_at(DVec3::ZERO);
        block.angular_momentum = block.momentum_for(DVec3::Z * 0.4);
        let mut rocks = rocks_with_block(block);
        let beam = DVec3::X; // the tug sits off -X
        let aim = |rocks: &Rocks| rocks.block(BLOCK).unwrap().despin_aim(beam, DESPIN_PULSE);
        assert_eq!(rocks.block(BLOCK).unwrap().despin_aim(DVec3::Z, DESPIN_PULSE), None, "no despin along the axis");

        // Pulses at the aim until the spin is all but gone: the lever is cut
        // short at the end, so no pulse overshoots into a spin the other way.
        let mut pulses = 0;
        let start = rocks.block(BLOCK).unwrap().angular_momentum.length();
        while rocks.block(BLOCK).unwrap().angular_momentum.length() > 1e-6 * start {
            let spin_before = rocks.block(BLOCK).unwrap().angular_momentum.length();
            let point = aim(&rocks).expect("spin is across the beam");
            assert!(rocks.despin(&DespinPulse { block: BLOCK, point, direction: beam, impulse: DESPIN_PULSE }));
            rocks.step(0.5, &[]);
            let b = rocks.block(BLOCK).unwrap();
            assert!(b.angular_momentum.length() < spin_before, "every pulse slows it");
            pulses += 1;
            assert!(pulses <= 20, "despin should take a handful of pulses, not {pulses}");
        }
        let b = rocks.block(BLOCK).unwrap();
        assert!(b.tip_speed() < CATCH_TIP_SPEED);
        assert!(b.velocity.x > 0.0, "despin pushes the block away from the tug too");
    }

    #[test]
    fn the_despin_aim_stays_on_the_block_and_cuts_its_lever_short_near_the_end() {
        let mut block = block_at(DVec3::ZERO);
        block.angular_momentum = block.momentum_for(DVec3::Z * 0.4);
        let full = block.despin_aim(DVec3::X, 0.0).unwrap();
        assert!(full.length() < block.radius(), "the full lever lands on the box");
        assert!(full.y > 0.0, "a push along +X above the centre turns it about -Z, against the spin");
        assert_eq!(block.despin_aim(DVec3::X, DESPIN_PULSE), Some(full), "a fast tumble takes the full lever");

        // A slow tumble: one pulse at the aim removes it exactly.
        block.angular_momentum = block.momentum_for(DVec3::Z * 0.01);
        let point = block.despin_aim(DVec3::X, DESPIN_PULSE).unwrap();
        assert!(point.length() < full.length() * 0.5, "the lever is cut short");
        block.apply_impulse(point, DVec3::X * DESPIN_PULSE);
        assert!(block.angular_momentum.length() < 1e-9, "left {}", block.angular_momentum);
    }

    #[test]
    fn a_tumble_keeps_its_angular_momentum_and_energy() {
        let mut block = block_at(DVec3::ZERO);
        // Close to the intermediate axis, so it flips over and over (the Dzhanibekov effect).
        block.angular_momentum = block.momentum_for(DVec3::new(0.01, 0.4, 0.01));
        let energy = |b: &Block| 0.5 * b.angular_velocity().dot(b.angular_momentum);
        let (l0, e0) = (block.angular_momentum, energy(&block));
        let mut rocks = rocks_with_block(block);
        // How far the body's Y axis swings from the spin: -1 means it turned upside down.
        let mut lowest = 1.0f64;
        for _ in 0..(120.0 / DT) as usize {
            rocks.step(DT, &[]);
            let b = rocks.block(BLOCK).unwrap();
            lowest = lowest.min((b.orientation * DVec3::Y).dot(l0.normalize()));
        }
        let b = rocks.block(BLOCK).unwrap();
        assert_eq!(b.angular_momentum, l0, "no torque, no change");
        assert!((energy(b) - e0).abs() < 0.01 * e0, "energy drifted from {e0} to {}", energy(b));
        assert!(lowest < -0.5, "it should flip over as it tumbles (lowest {lowest})");
    }

    #[test]
    fn a_tug_catches_only_a_slow_calm_block_within_reach_and_with_room() {
        let block = block_at(DVec3::ZERO);
        let near = DVec3::X * 3.0;
        assert_eq!(block.catch_check(&tug_at(near, DVec3::ZERO)), Catch::Ready);
        assert_eq!(block.catch_check(&TugView { hold_space: 10.0, ..tug_at(near, DVec3::ZERO) }), Catch::NoRoom);
        assert_eq!(block.catch_check(&tug_at(DVec3::X * 10.0, DVec3::ZERO)), Catch::OutOfReach);
        assert_eq!(block.catch_check(&tug_at(near, DVec3::X * CATCH_SPEED)), Catch::TooFast);
        let netted = TugView { catch_speed: 2.0 * CATCH_SPEED, ..tug_at(near, DVec3::X * CATCH_SPEED) };
        assert_eq!(block.catch_check(&netted), Catch::Ready, "a catch cone takes it faster");
        assert_eq!(block.catch_check(&tug_at(near, DVec3::X * 0.45)), Catch::Ready);

        let mut tumbling = block.clone();
        tumbling.angular_momentum = tumbling.momentum_for(DVec3::Z * CATCH_TIP_SPEED / tumbling.radius() * 1.1);
        assert_eq!(tumbling.catch_check(&tug_at(near, DVec3::ZERO)), Catch::Tumbling);
        tumbling.angular_momentum *= 0.8;
        assert_eq!(tumbling.catch_check(&tug_at(near, DVec3::ZERO)), Catch::Ready);
    }

    #[test]
    fn a_catch_shares_momentum_and_the_block_rides_with_the_tug_until_taken() {
        let mut block = block_at(DVec3::ZERO);
        block.velocity = DVec3::X * 0.3;
        let mut rocks = rocks_with_block(block);
        let tug = tug_at(DVec3::X * 3.0, DVec3::ZERO);

        let events = rocks.step(DT, &[tug]);
        let [RockEvent::Caught(caught)] = events.as_slice() else { panic!("expected one catch, got {events:?}") };
        assert_eq!((caught.block, caught.tug, caught.mass), (BLOCK, TUG, 20.0));
        let momentum = (tug.velocity + caught.tug_velocity_change) * (tug.mass + 20.0);
        assert!(close(momentum, DVec3::X * 0.3 * 20.0), "the catch conserves momentum");
        assert_eq!(rocks.towed_mass(TUG), 20.0);

        let moved = tug_at(DVec3::new(100.0, 5.0, 0.0), DVec3::Y);
        assert!(rocks.step(DT, &[moved]).is_empty(), "a towed block is never caught again or lost");
        let b = rocks.block(BLOCK).unwrap();
        assert_eq!((b.position, b.velocity, b.towed_by), (moved.catch_point, moved.velocity, Some(TUG)));
        let at = b.position;
        assert!(!rocks.push(&Push { target: BLOCK, point: at, direction: DVec3::X, impulse: RELEASE_PUSH }));

        assert_eq!(rocks.take(BLOCK).map(|b| b.mass), Some(20.0));
        assert!(rocks.block(BLOCK).is_none());
        assert_eq!(rocks.towed_mass(TUG), 0.0);
    }

    #[test]
    fn a_freed_block_keeps_the_parents_spin_and_the_speed_of_its_spot() {
        let mut rocks = rocks_with(rock(0.1));
        let freed = clean_cut();
        assert!(rocks.free_block(BLOCK, &freed));
        let b = rocks.block(BLOCK).unwrap();
        // ω × r = (0, 0.1, 0) × (20, 0, 0): the equator moves at 2 m/s along -Z.
        // The beam pressed the block into its socket, so only the pop is left.
        assert!(close(b.velocity, DVec3::new(RELEASE_KICK, 0.0, -2.0)), "velocity {}", b.velocity);
        let extra = tumble(&rocks, BLOCK);
        assert!((extra.length() - CLEAN_SPIN).abs() < 1e-9, "a clean cut adds only a little tumble: {extra}");
        assert!(extra.dot(DVec3::X).abs() < 1e-9, "about an axis across the face's normal");
        assert!((b.position.length() - (20.0 + b.radius())).abs() < 1e-9, "it starts just clear of the parent");
        assert_eq!(rocks.parent(PARENT).unwrap().remaining, 180.0, "its mass leaves the workable tonnage");

        for mass in [0.5, 70.0, f64::NAN] {
            assert!(!rocks.free_block(EntityId(9), &BlockFreed { mass, ..freed }), "mass {mass} refused");
        }
        assert!(!rocks.free_block(BLOCK, &freed), "ids are unique");
        rocks.parents.get_mut(&PARENT).unwrap().remaining = 12.0;
        assert!(rocks.free_block(EntityId(9), &freed));
        assert_eq!(rocks.block(EntityId(9)).unwrap().mass, 12.0, "the last block takes what's left");
        assert!(!rocks.free_block(EntityId(10), &freed), "a worked-out rock frees nothing");
    }

    #[test]
    fn the_release_adds_the_push_stored_stress_and_a_tumble_from_a_sloppy_cut() {
        let release = |freed: BlockFreed| {
            let mut rocks = rocks_with(rock(0.0));
            assert!(rocks.free_block(BLOCK, &freed));
            (rocks.block(BLOCK).unwrap().velocity, tumble(&rocks, BLOCK).length())
        };
        // A beam across the face (here along -Z at the +X equator) keeps all its push.
        let across = BlockFreed { direction: DVec3::NEG_Z, ..clean_cut() };
        let (v, _) = release(across);
        assert!(close(v, DVec3::new(RELEASE_KICK, 0.0, -RELEASE_PUSH / 20.0)), "velocity {v}");
        assert!((0.1..=0.5).contains(&v.length()), "the stock push sends a freed block off at 0.1–0.5 m/s");

        // A stressed face pops it off harder, along the normal.
        let (v, _) = release(BlockFreed { instability: 1.0, ..clean_cut() });
        assert!(close(v, DVec3::X * (RELEASE_KICK + STORED_STRESS_SPEED)), "velocity {v}");

        // Sloppiness tumbles it, and a shattered ice block tumbles harder still.
        let (_, sloppy) = release(BlockFreed { sloppiness: 1.0, ..clean_cut() });
        assert!((sloppy - (CLEAN_SPIN + SLOPPY_SPIN)).abs() < 1e-9, "tumble {sloppy}");
        let (_, shattered) = release(BlockFreed { sloppiness: 1.0, shattered: true, ..clean_cut() });
        assert!((shattered - sloppy * SHATTER_SPIN).abs() < 1e-9, "tumble {shattered}");
        let mut rocks = rocks_with(rock(0.0));
        rocks.free_block(BLOCK, &BlockFreed { sloppiness: 1.0, ..clean_cut() });
        assert_eq!(
            rocks.block(BLOCK).unwrap().catch_check(&tug_at(DVec3::X * 23.0, DVec3::X * RELEASE_KICK)),
            Catch::Tumbling,
            "a sloppy cut needs despinning before the catch"
        );

        for bad in [f64::NAN, f64::INFINITY] {
            let mut rocks = rocks_with(rock(0.0));
            assert!(!rocks.free_block(BLOCK, &BlockFreed { push: bad, ..clean_cut() }));
            assert!(!rocks.free_block(BLOCK, &BlockFreed { sloppiness: bad, ..clean_cut() }));
            assert!(!rocks.free_block(BLOCK, &BlockFreed { instability: bad, ..clean_cut() }));
        }
    }

    #[test]
    fn ice_faces_follow_surface_area_and_each_crack_takes_its_share_of_the_clean_ice() {
        assert_eq!(rock(0.0).faces_total(), 0, "only ice has faces to crack");
        let small = ice_rock(14.0);
        let big = ice_rock(32.0);
        assert!((1..=2).contains(&small.faces_total()), "a 28 m rock has {}", small.faces_total());
        assert!((6..=8).contains(&big.faces_total()), "a 64 m rock has {}", big.faces_total());

        let mut rocks = rocks_with(ParentRock { workable: 300.0, remaining: 300.0, ..ice_rock(20.0) });
        let total = rocks.parent(PARENT).unwrap().faces_total();
        assert_eq!(total, 3, "a 40 m ice rock");
        assert_eq!(rocks.crack_face(PARENT), Ok(2));
        assert!((rocks.parent(PARENT).unwrap().remaining - 200.0).abs() < 1e-9, "a third of the clean ice goes");
        // Cutting a clean block off another side, then cracking the next face.
        assert!(rocks.free_block(BLOCK, &clean_cut()));
        assert_eq!(rocks.crack_face(PARENT), Ok(1));
        assert!((rocks.parent(PARENT).unwrap().remaining - 90.0).abs() < 1e-9, "half of the 180 t left");
        assert!(!rocks.parent(PARENT).unwrap().worked_out(), "one side still holds clean ice");
        assert_eq!(rocks.crack_face(PARENT), Ok(0));
        assert_eq!(rocks.parent(PARENT).unwrap().remaining, 0.0, "every side cracked: no clean blocks");
        assert_eq!(rocks.crack_face(PARENT), Err(FaceRefusal::NoFacesLeft));
        assert!(rocks.parent(PARENT).unwrap().worked_out());

        assert_eq!(rocks_with(rock(0.0)).crack_face(PARENT), Err(FaceRefusal::NotIce));
        assert_eq!(rocks.crack_face(EntityId(99)), Err(FaceRefusal::NoSuchRock));
    }

    #[test]
    fn worked_out_rocks_stay_spinning_and_in_the_way() {
        let mut rocks = rocks_with(ParentRock { remaining: 20.0, ..rock(0.05) });
        assert!(!rocks.parent(PARENT).unwrap().worked_out());
        assert!(rocks.free_block(BLOCK, &clean_cut()), "the last block");
        let r = rocks.parent(PARENT).unwrap();
        assert!(r.worked_out() && r.remaining == 0.0, "metal has no faces, so no clean tonnage is the end");
        rocks.blocks.remove(&BLOCK);

        // Still there after ticks and a wait, still turning, and blocks still bounce off it.
        let mut block = block_at(DVec3::X * 30.0);
        block.velocity = DVec3::NEG_X;
        rocks.blocks.insert(EntityId(7), block);
        for _ in 0..(30.0 / DT) as usize {
            rocks.step(DT, &[]);
        }
        let b = rocks.block(EntityId(7)).unwrap();
        assert!(b.velocity.x > 0.0, "it bounced off the worked-out rock");
        rocks.relay(1.0, 1.5, DVec3::ZERO);
        let r = rocks.parent(PARENT).unwrap();
        assert!(r.worked_out() && r.spin_rate == 0.05 && rocks.parents().count() == 1);
        let landmark =
            ParentRock { class: RockClass::RubblePile, resource: None, workable: 0.0, remaining: 0.0, ..rock(0.0) };
        assert!(!landmark.worked_out(), "a landmark held nothing to work out");
    }

    #[test]
    fn a_wait_spreads_the_swarm_and_the_drones_fetch_free_blocks() {
        let swarm = Swarm { centre: DVec3::new(1000.0, 0.0, 0.0), semi_axes: DVec3::new(500.0, 200.0, 800.0) };
        let mut rocks = Rocks::new(swarm);
        let offset = DVec3::new(100.0, -20.0, 300.0);
        rocks.add_parent(PARENT, ParentRock { position: swarm.centre + offset, spin_angle: 1.0, ..rock(0.05) });
        rocks.blocks.insert(BLOCK, block_at(DVec3::new(900.0, 0.0, 0.0)));
        let mut towed = block_at(DVec3::new(950.0, 0.0, 0.0));
        towed.towed_by = Some(TUG);
        rocks.blocks.insert(EntityId(8), towed);

        // Day 0 (spread 1) to a spread of 1.8.
        let ship = DVec3::new(-200.0, 30.0, 0.0);
        let out = swarm.centre + offset - ship;
        let events = rocks.relay(1.0, 1.8, ship);
        assert_eq!(
            events,
            [RockEvent::Recovered(BlockRecovered { block: BLOCK, resource: Resource::Iron, mass: 20.0, grade: 0.8 })]
        );
        assert!(rocks.block(BLOCK).is_none(), "the drones took it");
        assert!(rocks.block(EntityId(8)).is_some(), "a towed block stays with its tug");
        let r = rocks.parent(PARENT).unwrap();
        assert!(close(r.position, ship + out * 1.8), "moved out from the ship to {}", r.position);
        let centre = ship + (swarm.centre - ship) * 1.8;
        assert!(close(rocks.swarm().centre, centre) && close(r.position - centre, offset * 1.8), "evenly");
        assert_eq!((r.spin_rate, r.spin_angle), (0.05, 1.0), "it keeps its spin");
        assert!(close(rocks.swarm().semi_axes, swarm.semi_axes * 1.8));
        assert!((rocks.swarm().lost_radius() - (800.0 * 1.8 + LOST_MARGIN)).abs() < 1e-9, "lost range follows");

        // Spread is relative to window open, so a second wait scales by the ratio.
        rocks.relay(1.8, 2.7, ship);
        assert!(close(rocks.parent(PARENT).unwrap().position, ship + out * 2.7));
        // Spreads that shrink or aren't numbers change nothing.
        for (from, to) in [(2.7, 2.0), (0.0, 1.0), (f64::NAN, 3.0), (2.7, f64::INFINITY)] {
            assert!(rocks.relay(from, to, ship).is_empty());
            assert!(close(rocks.parent(PARENT).unwrap().position, ship + out * 2.7), "{from} → {to}");
        }
    }

    #[test]
    fn parent_rocks_keep_their_spin_and_never_drift() {
        let mut rocks = rocks_with(rock(0.05));
        // A minute of a 1 MW beam on carbonaceous rock (30 N/MW), on the 600× cut-rate bend.
        let push = Push { target: PARENT, point: DVec3::X * 20.0, direction: DVec3::Z, impulse: 30.0 * 60.0 * 0.6 };
        assert!(!rocks.push(&push), "the beam doesn't move a parent");
        for _ in 0..(600.0 / DT) as usize {
            rocks.step(DT, &[]);
        }
        let r = rocks.parent(PARENT).unwrap();
        assert_eq!((r.position, r.spin_axis, r.spin_rate), (DVec3::ZERO, DVec3::Y, 0.05));
        let expected = (0.05 * 600.0f64).rem_euclid(TAU);
        assert!((r.spin_angle - expected).abs() < 1e-6, "it turned to {} not {expected}", r.spin_angle);
        // In real time that minute is worth under a millimetre a second even on the
        // smallest rock; on the cut-rate bend it would be centimetres a second.
        // Parents ignoring it is the decided rule, and on the accepted-fiction list.
    }

    #[test]
    fn fast_spinners_are_cut_like_a_lathe() {
        let fast = rock(TAU / 90.0);
        assert!((fast.station_accel(40.0) - 0.29).abs() < 0.01, "the laser note's 90 s rock at 60 m");
        assert_eq!(fast.cut_style(40.0, FINE_POINTING_ACCEL), CutStyle::Lathe);
        assert!((fast.velocity_at(DVec3::X * 20.0).length() - fast.station_speed(0.0)).abs() < 1e-9);

        let slow = rock(TAU / 1800.0);
        assert_eq!(slow.cut_style(40.0, FINE_POINTING_ACCEL), CutStyle::SpinMatch);
        assert!((slow.period() - 1800.0).abs() < 1e-9);
    }

    #[test]
    fn a_block_comes_free_off_the_rock_as_drawn_and_rests_there() {
        // The thinnest side of any shape, along an axis: drawn well inside its sphere.
        let axes = [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z];
        let (shape, dir) = (0..shapes::count() as u8)
            .flat_map(|s| axes.map(|d| (s, d)))
            .min_by(|a, b| shapes::surface(a.0, a.1).total_cmp(&shapes::surface(b.0, b.1)))
            .unwrap();
        let rock = ParentRock { shape: Some(shape), ..rock(1e-6) };
        let surface = rock.surface_along(dir);
        assert!(surface < 0.5 * rock.radius, "a thin side: {surface} m of {}", rock.radius);

        let mut rocks = rocks_with(rock);
        let freed = BlockFreed { point: dir * surface, direction: -dir, ..clean_cut() };
        assert!(rocks.free_block(BLOCK, &freed));
        let block = rocks.block(BLOCK).unwrap();
        let gap = block.position.dot(dir) - block.radius() - surface;
        assert!(gap.abs() < 1e-9, "it starts {gap} m off the face, not off the sphere");
        let scar = rocks.parent(PARENT).unwrap().cuts[0].at;
        assert!((scar.length() - surface).abs() < 1e-9, "the scar is on the face");

        // Held against the face, it stays there rather than being thrown out
        // to the collision sphere.
        rocks.block_mut(BLOCK).unwrap().velocity = -dir * 0.01;
        for _ in 0..30 {
            rocks.step(DT, &[]);
        }
        let block = rocks.block(BLOCK).unwrap();
        let out = block.position.dot(dir) - block.radius();
        assert!((out - surface).abs() < 0.05, "it rests {out} m out on a {surface} m face");
        assert!(block.velocity.dot(dir) < 0.05, "and isn't thrown off it");
    }

    #[test]
    fn blocks_bounce_off_parent_rocks_and_drift_out_of_the_swarm() {
        let mut rocks = rocks_with(rock(0.0));
        let mut block = block_at(DVec3::X * 30.0);
        block.velocity = DVec3::NEG_X;
        rocks.blocks.insert(BLOCK, block);
        for _ in 0..(30.0 / DT) as usize {
            rocks.step(DT, &[]);
        }
        let b = rocks.block(BLOCK).unwrap();
        assert!(b.position.length() >= 20.0 + b.radius() - 1e-9, "it went inside the rock");
        assert!((b.velocity.x - BLOCK_BOUNCE).abs() < 1e-9, "it bounced back at {}", b.velocity);

        rocks.blocks.get_mut(&BLOCK).unwrap().position = DVec3::X * (TEST_SWARM.lost_radius() - 1.0);
        rocks.blocks.get_mut(&BLOCK).unwrap().velocity = DVec3::X;
        let events: Vec<_> = (0..60).flat_map(|_| rocks.step(DT, &[])).collect();
        assert_eq!(events, [RockEvent::Lost(BlockLost { block: BLOCK, resource: Resource::Iron, mass: 20.0 })]);
        assert!(rocks.block(BLOCK).is_none());
    }

    #[test]
    fn same_seed_same_field_and_gravel() {
        assert_eq!(generate_field(7), generate_field(7));
        assert_ne!(generate_field(7), generate_field(8));
        let swarm = generate_field(7).swarm;
        assert_eq!(generate_gravel(7, &swarm), generate_gravel(7, &swarm));
        assert_ne!(generate_gravel(7, &swarm), generate_gravel(8, &swarm));
    }

    #[test]
    fn power_law_sizes_follow_their_distribution() {
        let (min, max, q) = (28.0, 64.0, SIZE_SLOPE);
        let mut rng = Rng::new(3);
        let draws: Vec<f64> = (0..20_000).map(|_| power_law(&mut rng, min, max, q)).collect();
        assert!(draws.iter().all(|d| (min..=max).contains(d)));
        // P(D > d) for the truncated power law.
        let above = |d: f64| ((d / min).powf(-q) - (max / min).powf(-q)) / (1.0 - (max / min).powf(-q));
        for d in [32.0, 40.0, 50.0, 60.0] {
            let seen = draws.iter().filter(|&&x| x > d).count() as f64 / draws.len() as f64;
            assert!((seen - above(d)).abs() < 0.015, "P(D > {d}): saw {seen}, expected {}", above(d));
        }
    }

    #[test]
    fn the_field_follows_the_research_recipe() {
        // The world's BASE_QUOTA, which the field has to cover with room to spare.
        let quota = |r: Resource| match r {
            Resource::Ice => 1200.0,
            Resource::Iron => 900.0,
            Resource::Platinum => 240.0,
        };
        for seed in 0..10 {
            let field = generate_field(seed);
            let landmarks: Vec<_> = field.rocks.iter().filter(|r| r.class == RockClass::RubblePile).collect();
            assert!((1..=MAX_LANDMARKS).contains(&landmarks.len()), "seed {seed}: {} landmarks", landmarks.len());
            assert_eq!(landmarks[0].position, field.swarm.centre, "the largest landmark sits at the core");
            for r in &landmarks {
                assert!((75.0..=400.0).contains(&r.radius) && r.resource.is_none() && r.workable == 0.0);
                let density = r.mass / sphere_volume(r.radius);
                let slowest_allowed = spin_barrier_period(density).max(RUBBLE_PERIOD.0);
                assert!(r.period() >= slowest_allowed * (1.0 - 1e-9), "a rubble pile beats the spin barrier");
            }

            for kind in &KINDS {
                let placed: Vec<_> = field.rocks.iter().filter(|r| r.resource == Some(kind.resource)).collect();
                assert!(placed.len() * 10 >= kind.count * 9, "seed {seed}: {} {:?} rocks", placed.len(), kind.resource);
                let workable: f64 = placed.iter().map(|r| r.workable).sum();
                assert!(workable >= 1.5 * quota(kind.resource), "seed {seed}: {workable} t of {:?}", kind.resource);
                if kind.resource == Resource::Ice {
                    // One face per 35 m patch or so: one or two on small rocks, six to eight on big ones.
                    let faces: Vec<u32> = placed.iter().map(|r| r.faces_total()).collect();
                    assert!(faces.iter().all(|f| (1..=8).contains(f)), "seed {seed}: faces {faces:?}");
                    assert!(*faces.iter().max().unwrap() >= 6, "seed {seed}: no big ice rock ({faces:?})");
                    let small = placed.iter().filter(|r| r.radius < 15.0);
                    assert!(small.into_iter().all(|r| r.faces_total() <= 2), "seed {seed}: small rocks have 1–2");
                }
                for r in placed {
                    assert_eq!(r.faces_cracked, 0);
                    assert!((kind.diameter.0..=kind.diameter.1 + 1e-9).contains(&(r.radius * 2.0)));
                    assert!(r.mass >= 200.0 * r.workable, "dynamic mass is near-real, far above the yield");
                    assert!((MONOLITH_PERIOD.0 - 1e-6..=MONOLITH_PERIOD.1 + 1e-6).contains(&r.period()));
                    assert!(field.swarm.contains(r.position));
                }
            }

            for (i, a) in field.rocks.iter().enumerate() {
                assert!(a.position.x - a.radius >= MIN_DEPTH, "rock too close to the mothership");
                for b in &field.rocks[i + 1..] {
                    let gap = a.position.distance(b.position) - a.radius - b.radius;
                    assert!(gap >= MIN_GAP - 1e-9, "seed {seed}: rocks overlap (gap {gap})");
                }
            }

            let gravel = generate_gravel(seed, &field.swarm);
            assert_eq!(gravel.len(), GRAVEL_COUNT);
            assert!(gravel.iter().all(|g| (0.25..=2.5 + 1e-9).contains(&g.radius)
                && (GRAVEL_DRIFT.0 - 1e-12..=GRAVEL_DRIFT.1 + 1e-12).contains(&g.velocity.length())));
        }
    }
}

/// The seam with the cutter (systems README, seam 3), built only when both
/// drafts are. Each keeps its own copy of the events they exchange, so these
/// check that the copies agree end to end, the way the world will route them.
#[cfg(test)]
mod seam_with_cutter {
    use super::super::cutter::{BlockView, Conditions, Controls, Cutter, Event, Face, Head, Job, Material, Segment};
    use super::*;

    const DT: f64 = 1.0 / 30.0;
    const PARENT: EntityId = EntityId(1);
    const BLOCK: EntityId = EntityId(2);
    const TUG: EntityId = EntityId(3);

    /// The cutter's freed block, as rocks takes it.
    fn as_freed(event: &Event) -> Option<BlockFreed> {
        match *event {
            Event::BlockFreed {
                rock, tonnes, grade, at, direction, push, sloppiness, instability, shattered, ..
            } => Some(BlockFreed {
                parent: rock,
                mass: tonnes,
                grade,
                point: at,
                direction,
                push,
                sloppiness,
                instability,
                shattered,
            }),
            _ => None,
        }
    }

    /// What the world hands the cutter about a block while it despins it.
    fn view(id: EntityId, block: &Block, cutter: &Cutter, at: &Conditions) -> BlockView {
        let material = Material::from(block.resource);
        BlockView {
            id,
            material,
            position: block.position,
            spin: block.angular_velocity(),
            radius: block.radius(),
            tonnes: block.mass,
            despin_aim: block.despin_aim(block.position - at.head, cutter.pulse_impulse(material, at)),
        }
    }

    /// A slow 20 m monolith of `resource` at the origin.
    fn parent(resource: Resource) -> ParentRock {
        ParentRock {
            class: RockClass::Monolith,
            resource: Some(resource),
            position: DVec3::ZERO,
            radius: 10.0,
            shape: None,
            mass: density(resource) * sphere_volume(10.0),
            workable: 400.0,
            remaining: 400.0,
            faces_cracked: 0,
            spin_axis: DVec3::Y,
            spin_rate: TAU / 1800.0,
            base_orientation: DQuat::IDENTITY,
            spin_angle: 0.0,
            cuts: Vec::new(),
            blocks_taken: 0,
        }
    }

    #[test]
    fn a_sloppy_cut_is_released_here_despun_at_this_aim_and_caught_into_the_hold() {
        let mut rocks = Rocks::new(Swarm { centre: DVec3::ZERO, semi_axes: DVec3::splat(1000.0) });
        rocks.add_parent(PARENT, parent(Resource::Platinum));

        // A 20 t block cut from 40 m off the +Z face, overdriven all the way: the sweep is far too slow.
        let mut cutter = Cutter::new(Head::STOCK);
        let face = Face::typical(Material::PgmOre, 11);
        let segments = (0..5).map(|_| Segment { length: 4.0, crack: false, grain: false, pocket: false, work: 0.0 });
        let plan = cutter.plan(Material::PgmOre, 20.0, face.grade, segments.collect());
        cutter.start_kerf(PARENT, &face, plan).unwrap();
        let cut = Conditions::clean(DVec3::Z * 50.0, DVec3::Z * 10.0);
        let mid = cutter.auto_controls(&cut).unwrap();
        cutter.set_controls(Controls { sweep: mid.sweep / 20.0, ..mid });
        let mut freed = None;
        for _ in 0..(600.0 / DT) as usize {
            for event in cutter.step(DT, &cut, None) {
                if let Event::Push { target, at, direction, impulse } = event {
                    let push = Push { target, point: at, direction, impulse };
                    assert!(!rocks.push(&push), "the beam never moves a parent");
                }
                freed = freed.or(as_freed(&event));
            }
            if *cutter.job() == Job::Idle {
                break;
            }
        }
        let freed = freed.expect("a block came free");
        assert!(freed.sloppiness > 0.9, "overdriven throughout: {freed:?}");
        assert!(rocks.free_block(BLOCK, &freed));
        assert_eq!(rocks.parent(PARENT).unwrap().remaining, 380.0);
        let b = rocks.block(BLOCK).unwrap();
        assert!(b.velocity.z > 0.0, "it pops off the face; the push into its socket is held by the rock");
        let alongside = TugView {
            id: TUG,
            position: b.position + DVec3::X * 8.0,
            velocity: b.velocity,
            mass: 50.0,
            orientation: DQuat::IDENTITY,
            hull: &[],
            catch_point: b.position + DVec3::X * 2.0,
            hold_space: 60.0,
            catch_speed: CATCH_SPEED,
        };
        assert_eq!(b.catch_check(&alongside), Catch::Tumbling, "a sloppy cut needs despinning");

        // The pilot moves round to put the spin across the beam, clear of the
        // parent, and the auto-cutter despins at rocks' aim.
        let sight = b.angular_momentum.cross(DVec3::Z).normalize();
        cutter.auto = true;
        cutter.start_despin(BLOCK);
        let (mut despun, mut pulses, mut t) = (false, 0, 0.0);
        while *cutter.job() != Job::Idle && t < 120.0 {
            let b = rocks.block(BLOCK).unwrap();
            let at = Conditions::clean(b.position - sight * 40.0, b.position);
            let v = view(BLOCK, b, &cutter, &at);
            assert!(v.despin_aim.is_some(), "the spin is across the beam");
            for event in cutter.step(DT, &at, Some(&v)) {
                match event {
                    Event::Push { target, at, direction, impulse } => {
                        assert!(rocks.despin(&DespinPulse { block: target, point: at, direction, impulse }));
                        pulses += 1;
                    }
                    Event::Despun { block } => despun = block == BLOCK,
                    _ => {}
                }
            }
            rocks.step(DT, &[]);
            t += DT;
        }
        assert!(
            despun,
            "still spinning at {} rad/s after {t} s",
            rocks.block(BLOCK).unwrap().angular_velocity().length()
        );
        assert!(pulses > 0 && t < 60.0, "took {t} s");

        // The pilot matches its drift and nets it; it goes straight into the hold.
        let b = rocks.block(BLOCK).unwrap();
        let tug = TugView {
            position: b.position + DVec3::X * 8.0,
            velocity: b.velocity,
            catch_point: b.position + DVec3::X * 2.0,
            ..alongside
        };
        let events = rocks.step(DT, &[tug]);
        let [RockEvent::Caught(caught)] = events.as_slice() else { panic!("expected a catch, got {events:?}") };
        let stowed = rocks.take(BLOCK).expect("stowed at once");
        assert_eq!((stowed.mass, stowed.grade), (caught.mass, caught.grade));
        let standard = Material::PgmOre.standard_tonnes(caught.mass, caught.grade);
        assert!((standard - 20.0 * freed.grade / Material::PgmOre.typical_grade()).abs() < 1e-9);
        assert!(rocks.parent(PARENT).is_some(), "the parent stays");
    }

    #[test]
    fn a_crazed_face_counts_against_its_rock() {
        let mut rocks = Rocks::new(Swarm { centre: DVec3::ZERO, semi_axes: DVec3::splat(1000.0) });
        rocks.add_parent(PARENT, ParentRock { radius: 20.0, ..parent(Resource::Ice) });
        let faces = rocks.parent(PARENT).unwrap().faces_total();

        let mut cutter = Cutter::new(Head::STOCK);
        cutter.auto = true;
        cutter.start_crazing(PARENT, &Face::typical(Material::Ice, 4)).unwrap();
        let at = Conditions::clean(DVec3::Z * 70.0, DVec3::Z * 20.0);
        let mut cracked = None;
        for _ in 0..(300.0 / DT) as usize {
            cracked = cracked.or(cutter.step(DT, &at, None).into_iter().find_map(|e| match e {
                Event::FaceCracked { rock, loose, .. } => Some((rock, loose)),
                _ => None,
            }));
        }
        let (rock, loose) = cracked.expect("the auto-crazer cracks the face");
        assert!(loose >= 0.85);
        assert_eq!(rocks.crack_face(rock), Ok(faces - 1));
        assert!(
            (rocks.parent(PARENT).unwrap().remaining - 400.0 * f64::from(faces - 1) / f64::from(faces)).abs() < 1e-9
        );
    }
}
