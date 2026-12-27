//! The cutting laser: scan, charge window, and the Kerf Line, Despin and Catch, and Crazing modes.
//!
//! The cutter seat runs a beam director on the tug's nose. The beam doesn't
//! vaporise rock into the hold: it cracks, spalls or melts a kerf until a block
//! breaks free, and the pilot catches it. Every variable is physical:
//!
//! - **Spot.** The optics focus the beam no tighter than diffraction and
//!   pointing jitter allow, and a tight spot stays focused over only a short
//!   distance. So the cutter's focus sets how closely the pilot must hold the
//!   standoff.
//! - **Charge.** The face warms by ΔT ≈ 2q√t/(√π·e): absorbed intensity q,
//!   dwell t (spot ÷ sweep speed) and the material's effusivity e. Under its
//!   window the rock soaks the heat away. In it, ice cracks, stone spalls and
//!   metal melts and blows clear. Over it, rock glazes, metal spatters and ice
//!   boils.
//! - **Push.** Ablation shoves what it hits away from the tug, hardest when
//!   overdriven.
//!
//! Each mode is a state machine stepped with the seat's controls and where the
//! beam points. Kerf Line traces a cut along scanned cracks until a block is
//! free. Despin and Catch fires off-centre pulses to stop a freed block
//! tumbling. Crazing times heat pulses on a grid until an ice face cracks open
//! for the harvesters. Outcomes leave as [`Event`]s: the cut and its pushes for
//! the rocks, cracked faces for the harvesters, and heat, fouling, ejecta and
//! current spikes for maintenance. No failure destroys the rock or the haul;
//! the worst is a lost block plus damage.
//!
//! The rocks system owns block physics (seam 3, decided 2026-11-19). The
//! cutter reports the cut that freed a block ([`Event::BlockFreed`]) and the
//! rocks work out how it leaves. While despinning, the cutter reads the block,
//! and the aim the rocks recommend, from the [`BlockView`] it's handed.
//!
//! An empty cutter seat is covered by automation (`Cutter::auto`): an
//! auto-cutter for Kerf Line and Despin and Catch, and an auto-crazer, each at
//! about 60% of a skilled cutter's pace.
//!
//! Cutting is bent by one factor, [`CUT_RATE_BEND`], applied here and nowhere
//! else: the work a cut needs, the beam's push, and the waste heat and optics
//! fouling it makes all come that many times faster than physics allows. It is
//! not a time scale; nothing else runs fast. So a block costs its true share of
//! heat and grime however fast it comes off, and the systems that receive the
//! events (rocks, maintenance) take them as given.
//! Numbers come from docs/research/laser-mining-physics.md, tagged
//! as it tags them: [M] measured, [P] published, [A] arithmetic, [R] recalled,
//! [J] judgement.
//!
//! Design note: docs/design/systems/cutter.md.

#![allow(dead_code)] // The other heads wait for the shop; heat, fouling and ejecta wait for maintenance.

mod forecast;

use std::f64::consts::PI;

use glam::DVec3;

use super::field::Rng;
use super::maintenance::{DERATE_FROM, SINK_CAUTION};
use crate::protocol::{Deposit, EntityId, Resource};

pub use forecast::{CutLimits, steady};

// The beam.
/// The beam director's reach, measured to the spot. The physics note: keep a
/// hard cap of 80–100 m, with each material's sweet spot inside it.
pub const BEAM_RANGE: f64 = 100.0; // m
/// Widest the optics can defocus the spot.
pub const MAX_SPOT: f64 = 1.0; // m
/// The smallest spot the controls ask for; the optics' own limit is often wider.
pub const MIN_SPOT: f64 = 0.0; // m
/// Slowest and fastest the beam director sweeps the spot along a kerf. Tuning.
pub const MIN_SWEEP: f64 = 0.1; // m/s
pub const MAX_SWEEP: f64 = 200.0; // m/s
/// Incident intensity a metal kerf needs in vacuum, where no assist gas blows
/// the melt out: only the vapour's recoil does, at about 10⁶ W/cm² [P]. Any
/// dimmer and the melt refreezes in the kerf.
const METAL_CLEARING_INTENSITY: f64 = 1e10; // W/m²
/// Keeps the 1/distance² hazards finite; nothing is ever this close.
pub const MIN_STANDOFF: f64 = 1.0; // m

/// The cut-rate bend (core loop §10, decided 2026-11-19). The cutter works
/// this many times faster than physics allows, for everything the beam does at
/// the rock: the work a cut needs, its push, and the waste heat and fouling it
/// makes. A stock cutter frees a 25 t block in 20–85 s by material rather than
/// hours, and its coolant loop takes that block's real heat. Accepted fiction,
/// never shown as a rate. Applied only in this module.
pub const CUT_RATE_BEND: f64 = 600.0;

// Kerf Line.
/// Cutting along an existing crack takes this share of the work of cutting
/// solid rock. Tuning.
const CRACK_WORK_SHARE: f64 = 0.25;
/// Share of the absorbed beam that still cuts when overdriven: melting costs
/// 2–3× what spalling does [M].
const OVERDRIVE_EFFICIENCY: f64 = 0.4;
/// A glaze seals its segment, and cutting a bypass adds this share of the
/// segment's work. Tuning.
const GLAZE_BYPASS_SHARE: f64 = 0.5;
/// Overdriving pushes harder: stone spalls at 2–10 N/MW but vaporises at
/// 20–80 [A]. The cheapest regime pushes least.
const OVERDRIVE_PUSH: f64 = 4.0;
/// A pulsed head lifts the top of the window this much, since the gaps
/// between pulses stop melt [M]. Tuning.
const PULSED_WINDOW: f64 = 1.5;
/// Pulses roughly double the push on metal: 20–50 N/MW against 5–30 [P].
const PULSED_METAL_PUSH: f64 = 2.0;
/// The auto-cutter holds mid-window with no look-ahead, at this share of a
/// skilled cutter's speed (core loop §3). The auto-crazer runs at about the
/// same share (decided 2026-11-19).
pub const AUTO_SPEED: f64 = 0.6;
/// The adaptive focus upgrade's share of a standoff drift the optics refocus
/// for (`Head::focus_tracking`). It widens the focal band 1 ÷ (1 − 0.75) = 4×,
/// so metal's ±1.4 m becomes about ±5.6 m stock. Tuning.
pub const ADAPTIVE_FOCUS: f64 = 0.75;
/// Focus tracking never quite follows the whole drift. Keeps the focal band finite.
const MAX_FOCUS_TRACKING: f64 = 0.95;

// Release. How the block leaves is the rocks system's to work out; the cutter
// reports the cut.
/// Seconds of the beam's push a block carries away as it breaks free. Tuning.
const RELEASE_PUSH_TIME: f64 = 2.0; // s
/// The stock 1 µm head shatters ice from inside rather than cutting a clean
/// kerf: the block loses fragments (and tumbles more, which rocks applies).
/// Tuning.
const SHATTER_YIELD: f64 = 0.85;
/// Impulse a burst volatile pocket gives the rock. Tuning (steam bursts throw
/// fragments at tens of m/s [A]).
const BURST_IMPULSE: f64 = 50.0; // kN·s

// Despin and Catch.
const PULSE_TIME: f64 = 0.5; // s of beam per pulse
const PULSE_INTERVAL: f64 = 1.0; // s from the start of one pulse to the next
/// Pulses land within this share of the block's radius of its centre.
const AIM_REACH: f64 = 0.9;
/// How long a shot refused for its aim shows, s: a quick press has to be told too.
const REFUSAL_SHOWN: f64 = 2.0;
/// Below this spin the catch cone can take the block. Tuning.
pub const DESPUN_SPIN: f64 = 0.05; // rad/s

// Crazing.
/// The face is a grid of cells this many on a side, each one spot wide.
pub const GRID: usize = 8;
pub const CELL: f64 = 2.5; // m, so the face is 20 m across
/// Ice cracks under a temperature difference of about 4–6 K [A].
const ICE_CRACK_DT: f64 = 5.0; // K
/// Existing microcracks lower the threshold by up to this share, and each
/// edge varies by this much either way. Tuning.
const MICROCRACK_EASE: f64 = 0.5;
const THRESHOLD_SPREAD: f64 = 0.25;
/// How fast a crack grows, per second, for each multiple its stress is over
/// the threshold. Tuning.
const CRACK_GROWTH: f64 = 0.6; // 1/s
/// Off the beam, a cell's heat soaks into the ice at this rate. Tuning.
const COOLING_RATE: f64 = 0.3; // 1/s
/// A volatile pocket bursts once its cell is this much warmer than the ice
/// around. Tuning.
pub const POCKET_BURST_DT: f64 = 25.0; // K
/// The face counts as cracked open once this share of its cells is loose
/// (decided). The cutter can keep crazing to loosen more, and the face is
/// reported when the cutter calls it done ([`Cutter::finish`]), or by itself
/// once every cell is loose. More loose ice is a richer site for the harvesters.
pub const FACE_CRACKED_SHARE: f64 = 0.75;
/// The auto-cutter stops a cut or a craze once the heat sink is this full, where
/// the laser starts to derate. Firing on would hold the sink at the power its
/// radiators can carry, which is too weak a beam to clear metal.
const AUTO_HOLD_HEAT: f64 = DERATE_FROM;
/// The auto-cutter fires again once the sink is down to this share, where its light goes out.
const AUTO_RESUME_HEAT: f64 = SINK_CAUTION;
/// The auto-crazer calls the face done here: more than the minimum, without
/// chasing the last stubborn cells. Tuning.
pub const AUTO_CRAZE_LOOSE: f64 = 0.85;
/// The auto-crazer works a fixed checkerboard with no look-ahead: a pulse this
/// long on each cell, then a pause to re-aim. Tuning: the pause sets its pace
/// at about `AUTO_SPEED` of a skilled cutter's 2 s checkerboard.
const AUTO_CRAZE_PULSE: f64 = 2.0; // s
const AUTO_CRAZE_PAUSE: f64 = 1.3; // s

// Hazards for maintenance.
/// Optics fouling: share of a clean optic coated per GJ of beam on the face
/// (on the cut-rate bend), at `FOULING_REFERENCE` and a stickiness of 1.
/// It scales as 1/distance², so 16× worse at 20 m than 80 m [A]. Tuning: a
/// stock nickel-iron block cut from 40 m coats about 9% of the window, the
/// pace maintenance's Clean Optics is built around; ice frost is far lighter.
const FOULING_PER_GJ: f64 = 0.029;
const FOULING_REFERENCE: f64 = 20.0; // m
/// Current spikes per second at full power, with fully fouled optics or the
/// coolant loop at its trip point. Tuning.
const SPIKE_RATE: f64 = 0.05; // 1/s

// Scanning.
/// Blocks a scan offers: cut lines that link the cracks it found.
const CANDIDATE_BLOCKS: usize = 3;
/// Block sizes it proposes: two or three fill a 60 t hold (core loop §4).
const BLOCK_TONNES: (f64, f64) = (15.0, 35.0);
/// Segments per block, from the first up to (not including) the second.
const SEGMENTS: (usize, usize) = (4, 8);
const SEGMENT_LENGTH: (f64, f64) = (2.0, 6.0); // m
/// Share of a PGM-ore cut line that crosses metal veins, and the grade a
/// block gains per unit share of its line on veins. Tuning.
const GRAIN_SHARE: f64 = 0.3;
const GRAIN_GRADE: f64 = 0.3;
/// Share of segments or cells holding a volatile pocket, on a face of
/// instability 1. Tuning.
const POCKET_SHARE: f64 = 0.25;
/// A typical face's crack density, instability and grade vary this much
/// either side of its material's usual value. Tuning.
const FACE_SPREAD: f64 = 0.15;

/// The laser source, which sets the head's wavelength.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Laser {
    /// 1.07 µm ytterbium fibre: the stock head, and the only kind really built
    /// at 100 kW–MW.
    Ytterbium,
    /// About 2 µm thulium. Ice absorbs it within 0.1 mm, so it cuts clean ice
    /// kerfs. Fiction at MW scale (the record is about 1.9 kW).
    Thulium,
    /// About 2.9 µm. Ice absorbs it within microns, for the most push. Fiction
    /// at MW scale.
    HydrogenFluoride,
}

impl Laser {
    /// Metres.
    fn wavelength(self) -> f64 {
        match self {
            Self::Ytterbium => 1.07e-6,
            Self::Thulium => 2.0e-6,
            Self::HydrogenFluoride => 2.9e-6,
        }
    }

    /// Wall-plug efficiency on the stock pump diodes [R]. At 45%, a watt of
    /// beam costs 1.2 W of waste heat. The 3 µm chemical laser's waste heat
    /// leaves with its exhaust.
    fn efficiency(self) -> f64 {
        match self {
            Self::Ytterbium => 0.45,
            Self::Thulium => 0.30,
            Self::HydrogenFluoride => 0.45,
        }
    }

    /// Column in the per-material tables.
    fn index(self) -> usize {
        self as usize
    }
}

/// The laser and its optics: what the campaign's upgrades change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Head {
    /// Beam power, MW: 0.15 stock, toward 1 with upgrades.
    pub power: f64,
    pub laser: Laser,
    /// Output optic diameter, m.
    pub aperture: f64,
    /// The pump diodes: multiplies each laser's wall-plug efficiency. 1 stock.
    pub diodes: f64,
    /// Beam quality M²: 1 is a perfect Gaussian beam.
    pub beam_quality: f64,
    /// Pointing jitter, rad (one sigma).
    pub jitter: f64,
    /// Pulsed rather than continuous: widens the window and pushes metal
    /// harder. A campaign upgrade (decided 2026-11-19).
    pub pulsed: bool,
    /// Adaptive focus: the share of a standoff drift the optics refocus for on
    /// their own, 0–0.95. 0 stock; the campaign upgrade sets [`ADAPTIVE_FOCUS`].
    /// It widens the focal band by 1 ÷ (1 − tracking), which matters for metal.
    pub focus_tracking: f64,
}

impl Head {
    /// 150 kW, 1 µm fibre laser, 30 cm optic, continuous, fixed focus (core
    /// loop §4). M² 5 is the physics note's middle case. The jitter is tuning:
    /// the note tabulates 20 and 100 µrad, and 40 puts the nickel-iron
    /// intensity cliff at about 43 m, the core loop's 20–45 m band.
    pub const STOCK: Head = Head {
        power: 0.15,
        laser: Laser::Ytterbium,
        aperture: 0.30,
        diodes: 1.0,
        beam_quality: 5.0,
        jitter: 40e-6,
        pulsed: false,
        focus_tracking: 0.0,
    };

    /// Smallest spot the head can put on a face `distance` away, m:
    /// diffraction, 4M²λL/(πD), plus a pointing-jitter blur of 2σL [A].
    pub fn min_spot(&self, distance: f64) -> f64 {
        let diffraction = 4.0 * self.beam_quality * self.laser.wavelength() / (PI * self.aperture);
        (diffraction + 2.0 * self.jitter) * distance
    }

    /// The spot the optics actually form at `focus` when set to `spot`.
    fn waist(&self, spot: f64, focus: f64) -> f64 {
        spot.max(self.min_spot(focus)).min(MAX_SPOT)
    }

    /// How far either side of focus a spot of diameter `waist` stays within √2
    /// of it: z_R = πd²/(4M²λ). A 1 cm spot holds over ±15 m, a 3 mm one over
    /// ±1.4 m [A].
    pub fn rayleigh(&self, waist: f64) -> f64 {
        PI * waist * waist / (4.0 * self.beam_quality * self.laser.wavelength())
    }

    /// Spot diameter on a face `distance` away with the optics set to `spot`
    /// at `focus`. Off focus it grows like a Gaussian beam, d·√(1 + (Δ/z_R)²).
    /// Adaptive focus follows part of the drift, so Δ shrinks.
    pub fn spot_at(&self, spot: f64, focus: f64, distance: f64) -> f64 {
        let focus = focus + (distance - focus) * self.tracking();
        let waist = self.waist(spot, focus);
        let off = (distance - focus) / self.rayleigh(waist);
        (waist * (1.0 + off * off).sqrt()).max(self.min_spot(distance))
    }

    /// How far the standoff can drift either side of `focus` with the spot
    /// staying within √2 of its size: z_R, widened by adaptive focus. This is
    /// the focal band the pilot holds.
    pub fn focal_depth(&self, spot: f64, focus: f64) -> f64 {
        self.rayleigh(self.waist(spot, focus)) * self.focal_scale()
    }

    fn tracking(&self) -> f64 {
        self.focus_tracking.clamp(0.0, MAX_FOCUS_TRACKING)
    }

    /// How far the head can clear a metal kerf. Past this even its tightest
    /// spot is too dim: the intensity cliff. About 43 m stock, 110 m at 1 MW [A].
    pub fn clearing_reach(&self) -> f64 {
        clearing_spot(self.power) / self.min_spot(1.0)
    }

    /// The material's optimal standoff with this head: the research band,
    /// capped by the beam's reach and, for metal, by the intensity cliff.
    /// Empty (far < near) when the head can't reach the window at all.
    pub fn band(&self, material: Material) -> (f64, f64) {
        let spec = material.spec();
        let far = spec.band.1.min(BEAM_RANGE);
        let far = if spec.metal { far.min(self.clearing_reach()) } else { far };
        (spec.band.0, far)
    }

    /// The material's charge window with this head: surface ΔT, K.
    pub fn window(&self, material: Material) -> (f64, f64) {
        let (lo, hi) = material.spec().window;
        (lo, hi * self.window_scale())
    }

    /// Seconds of full beam to cut a block of `tonnes` free, mid-window, with
    /// no cracks to help.
    pub fn cut_time(&self, material: Material, tonnes: f64) -> f64 {
        let spec = material.spec();
        spec.cut_energy * tonnes / (spec.absorptance[self.laser.index()] * self.power * CUT_RATE_BEND)
    }

    /// Waste heat from cutting a tonne of `material` free, with no cracks to
    /// help, MJ: what it really is, off the cut-rate bend.
    pub fn waste_per_tonne(&self, material: Material) -> f64 {
        let spec = material.spec();
        spec.cut_energy / spec.absorptance[self.laser.index()] * self.waste_per_watt()
    }

    /// Share of an ice block that stays whole as this head frees it.
    pub fn ice_yield(&self) -> f64 {
        if self.laser == Laser::Ytterbium { SHATTER_YIELD } else { 1.0 }
    }

    /// Watts of beam for each watt from the bus, with the fitted diodes. The
    /// 3 µm chemical laser has no diodes.
    pub fn wall_plug(&self) -> f64 {
        let diodes = if self.laser == Laser::HydrogenFluoride { 1.0 } else { self.diodes };
        self.laser.efficiency() * diodes
    }

    /// Waste heat for each watt of beam, W.
    pub fn waste_per_watt(&self) -> f64 {
        1.0 / self.wall_plug() - 1.0
    }

    /// The top of the charge window as a multiple of a continuous beam's.
    pub fn window_scale(&self) -> f64 {
        if self.pulsed { PULSED_WINDOW } else { 1.0 }
    }

    /// The beam's push on metal as a multiple of a continuous beam's.
    pub fn metal_push(&self) -> f64 {
        if self.pulsed { PULSED_METAL_PUSH } else { 1.0 }
    }

    /// How much wider adaptive focus makes the focal band.
    pub fn focal_scale(&self) -> f64 {
        1.0 / (1.0 - self.tracking())
    }

    /// Whether some focus and sweep put the charge in the window at
    /// `standoff`, at full power. The charge falls with both spot and sweep,
    /// so the tightest, slowest setting and the widest, fastest one bound it.
    fn can_reach_window(&self, material: Material, standoff: f64) -> bool {
        let spec = material.spec();
        let tightest = self.min_spot(standoff);
        let widest = if spec.metal { clearing_spot(self.power) } else { MAX_SPOT };
        let absorptance = spec.absorptance[self.laser.index()];
        let charge = |spot: f64, sweep: f64| {
            let intensity = self.power * 1e6 / (PI / 4.0 * spot * spot);
            surface_rise(absorptance * intensity, spot / sweep, spec.effusivity)
        };
        let (lo, hi) = self.window(material);
        widest >= tightest && charge(tightest, MIN_SWEEP) >= lo && charge(widest, MAX_SWEEP) <= hi
    }
}

/// What the beam is cutting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Ice,
    NickelIron,
    PgmOre,
    /// Later stops: volatile-rich rubble.
    Carbonaceous,
}

impl From<Resource> for Material {
    fn from(resource: Resource) -> Self {
        match resource {
            Resource::Ice => Self::Ice,
            Resource::Iron => Self::NickelIron,
            Resource::Platinum => Self::PgmOre,
        }
    }
}

impl Material {
    /// What a block of it adds to the hold. Carbonaceous has no line yet.
    pub fn resource(self) -> Option<Resource> {
        match self {
            Self::Ice => Some(Resource::Ice),
            Self::NickelIron => Some(Resource::Iron),
            Self::PgmOre => Some(Resource::Platinum),
            Self::Carbonaceous => None,
        }
    }

    /// The grade of an average block the scan offers: a typical face's grade,
    /// plus, for PGM ore, the veins an average cut line crosses.
    pub fn typical_grade(self) -> f64 {
        let veins = if self == Self::PgmOre { GRAIN_SHARE * GRAIN_GRADE } else { 0.0 };
        (self.spec().grade + veins).min(1.0)
    }

    /// Share of a typical face's cut line that follows a crack, 0–1.
    pub fn typical_cracks(self) -> f64 {
        self.spec().crack_density
    }

    /// What a block counts for on the departure board: contained tonnes,
    /// restated so a block of typical grade counts its mass (decided
    /// 2026-11-19). A rich veined block counts for more, which pays for its
    /// slower cut. The world applies it to each block rocks reports caught.
    pub fn standard_tonnes(self, tonnes: f64, grade: f64) -> f64 {
        tonnes * grade / self.typical_grade()
    }

    fn spec(self) -> Spec {
        match self {
            Self::Ice => Spec {
                effusivity: 2_050.0, // at 150 K [A]
                // Frost scatters back half or more of 1 µm light [R]; ice
                // absorbs 2 µm within 0.1 mm and 3 µm within microns [A].
                absorptance: [0.4, 0.93, 0.97],
                // Cracks at 4–6 K [A]. Warmed past 273 K (from 150 K) it boils.
                window: (5.0, 123.0),
                band: (35.0, 90.0),
                push: [12.0, 70.0, 110.0], // 5–20 N/MW at 1 µm, 50–120 at 2–3 µm [A]
                cut_energy: 40.0,          // [A] about 40 (decided 2026-11-19: follow the physics)
                crack_density: 0.5,
                instability: 0.4,
                grade: 0.9,
                overdrive: Regime::Steam,
                contaminant: Contaminant::Frost,
                cut_ejecta: None,
                overdrive_ejecta: Some(EjectaKind::SteamBurst),
                auto_spot: 1.0,
                metal: false,
            },
            Self::NickelIron => Spec {
                effusivity: 9_400.0,             // Campo del Cielo [M]
                absorptance: [0.35, 0.25, 0.10], // cold [R]
                // Melt alone doesn't clear a kerf in vacuum: the surface has to
                // boil (about 3,000 K up from 150 K) so the vapour blows the
                // melt out. Past about twice that, the plume shields the spot
                // and throws spatter (tuning).
                window: (3_000.0, 6_000.0),
                band: (20.0, 60.0), // capped by the head's intensity cliff
                push: [15.0; 3],    // 5–30 N/MW continuous [P]
                cut_energy: 125.0,  // [A] about 125: 2.5% kerf at 5 MJ/kg
                crack_density: 0.1,
                instability: 0.1,
                grade: 0.9,
                overdrive: Regime::Spatter,
                contaminant: Contaminant::MetalFilm,
                cut_ejecta: None,
                overdrive_ejecta: Some(EjectaKind::Spatter),
                auto_spot: 0.0, // metal takes the spot that best holds the cliff
                metal: true,
            },
            Self::PgmOre => Spec {
                effusivity: 2_200.0,   // ordinary chondrite [A]
                absorptance: [0.9; 3], // dark rock, 0.85–0.97 [A]
                // Spalls once the surface reaches 400–800 °C [M]; past about
                // 1,350 K it melts and glazes.
                window: (400.0, 1_200.0),
                band: (25.0, 70.0),
                push: [6.0; 3],   // spalling, 2–10 N/MW [A]
                cut_energy: 70.0, // [A] stone spallation about 70
                crack_density: 0.35,
                instability: 0.4,
                grade: 0.5,
                overdrive: Regime::Glaze,
                contaminant: Contaminant::Grit,
                cut_ejecta: Some(EjectaKind::Chips),
                overdrive_ejecta: None,
                auto_spot: 0.2, // the spall window wants 6–30 cm [A]
                metal: false,
            },
            Self::Carbonaceous => Spec {
                effusivity: 880.0,      // CM chondrite [M]
                absorptance: [0.95; 3], // [A]
                // Volatile-driven spalling at low intensity; glazes once dry
                // [M]. The numbers are tuning.
                window: (300.0, 1_000.0),
                band: (50.0, 100.0),
                push: [50.0; 3],  // 20–100 N/MW, very uncertain [J]
                cut_energy: 60.0, // tuning
                crack_density: 0.6,
                instability: 0.8,
                grade: 0.7,
                overdrive: Regime::Glaze,
                contaminant: Contaminant::Soot,
                cut_ejecta: Some(EjectaKind::Chips),
                overdrive_ejecta: Some(EjectaKind::SteamBurst),
                auto_spot: 0.3,
                metal: false,
            },
        }
    }
}

/// How a material takes the beam.
#[derive(Debug, Clone, Copy)]
struct Spec {
    /// Thermal effusivity √(kρc), J m⁻² K⁻¹ s⁻½.
    effusivity: f64,
    /// Share of the beam absorbed, by wavelength (1, 2, 3 µm).
    absorptance: [f64; 3],
    /// Charge window: surface ΔT, K.
    window: (f64, f64),
    /// Optimal standoff, m: hazards below, intensity (metal) or the chase above.
    band: (f64, f64),
    /// Push on what the beam hits, N per MW on the face, by wavelength.
    push: [f64; 3],
    /// MJ of absorbed beam to free a tonne of block along solid rock (tuning).
    cut_energy: f64,
    /// A typical face: share crossed by cracks, stored energy, grade (all 0–1).
    crack_density: f64,
    instability: f64,
    grade: f64,
    /// What overdriving does.
    overdrive: Regime,
    contaminant: Contaminant,
    /// What flies at the tug when cutting in the window, and when overdriven.
    cut_ejecta: Option<EjectaKind>,
    overdrive_ejecta: Option<EjectaKind>,
    /// The auto-cutter's spot, m.
    auto_spot: f64,
    /// Ductile metal: the kerf needs `METAL_CLEARING_INTENSITY`.
    metal: bool,
}

/// What the beam is doing to the face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Regime {
    #[default]
    Off,
    /// The spot is past the beam director's reach.
    OutOfRange,
    /// Under the window: conduction carries the heat away.
    Soak,
    /// Metal melts, but the spot is too dim to blow it out; it refreezes.
    Dross,
    /// In the window: ice cracks, stone spalls, metal melts and blows clear.
    Window,
    /// Over the window on rock: a glassy glaze seals the kerf.
    Glaze,
    /// Over the window on metal: the plume stalls the cut and throws spatter.
    Spatter,
    /// Over the window on ice: the surface boils explosively.
    Steam,
}

impl Regime {
    fn firing(self) -> bool {
        !matches!(self, Self::Off | Self::OutOfRange)
    }

    fn overdriven(self) -> bool {
        matches!(self, Self::Glaze | Self::Spatter | Self::Steam)
    }

    /// Share of the absorbed beam that goes into the cut.
    fn efficiency(self) -> f64 {
        match self {
            Self::Window => 1.0,
            _ if self.overdriven() => OVERDRIVE_EFFICIENCY,
            _ => 0.0,
        }
    }
}

/// What a material's plume leaves on the output optics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contaminant {
    Frost,
    /// The worst: absorbing and bonded.
    MetalFilm,
    Grit,
    /// Sticky dust and salts.
    Soot,
}

impl Contaminant {
    /// What the tug's window shows for it.
    pub fn deposit(self) -> Deposit {
        match self {
            Self::Frost => Deposit::Frost,
            Self::MetalFilm => Deposit::Film,
            Self::Grit | Self::Soot => Deposit::Grit,
        }
    }

    /// How much worse than grit it fouls, per unit of plume. Tuning [J].
    fn stickiness(self) -> f64 {
        match self {
            Self::Frost => 0.5,
            Self::MetalFilm => 2.0,
            Self::Grit => 1.0,
            Self::Soot => 1.5,
        }
    }
}

/// Debris the cut throws at the tug.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EjectaKind {
    Chips,
    Spatter,
    SteamBurst,
}

impl EjectaKind {
    /// m/s: chips 1–10, melt spatter several to tens, steam bursts tens [A][P].
    fn speed(self) -> f64 {
        match self {
            Self::Chips => 5.0,
            Self::Spatter => 20.0,
            Self::SteamBurst => 40.0,
        }
    }

    /// Hazards a second reaching the tug at the band's near edge; flux scales
    /// as 1/distance². Tuning.
    fn rate(self) -> f64 {
        match self {
            Self::Chips => 0.1,
            Self::Spatter => 0.5,
            Self::SteamBurst => 0.3,
        }
    }
}

/// A rock face as the rocks system describes it. The face map (where cracks,
/// veins and pockets run) comes from `seed`, the same way on server and client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub material: Material,
    pub seed: u64,
    /// Share of the face crossed by existing fractures, 0–1 (radar).
    pub crack_density: f64,
    /// Stored energy that throws pieces, 0–1: volatile pockets, flaws, spin stress.
    pub instability: f64,
    /// Share of a block that's the resource rather than inert rock, 0–1.
    pub grade: f64,
}

impl Face {
    /// A face with its material's usual flaws, varied by `seed`.
    pub fn typical(material: Material, seed: u64) -> Self {
        let spec = material.spec();
        let mut rng = Rng::new(seed);
        let mut vary = |typical: f64| (typical + rng.range(-FACE_SPREAD, FACE_SPREAD)).clamp(0.0, 1.0);
        Self {
            material,
            seed,
            crack_density: vary(spec.crack_density),
            instability: vary(spec.instability),
            grade: vary(spec.grade),
        }
    }
}

/// One stretch of a cut line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub length: f64, // m
    /// Follows an existing fracture: quick.
    pub crack: bool,
    /// Crosses a metal vein (PGM ore): it cuts like nickel-iron.
    pub grain: bool,
    /// Runs past a volatile pocket: overdrive here and it bursts.
    pub pocket: bool,
    /// MJ of absorbed beam it takes. Set by [`Cutter::plan`].
    pub work: f64,
}

/// A block the scan proposes: a cut line that frees it.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockPlan {
    pub material: Material,
    pub tonnes: f64,
    pub grade: f64,
    pub segments: Vec<Segment>,
    /// Seconds of beam a skilled hand needs to free it: full power, in the
    /// window, with this head. [`Cutter::time_for`] forecasts the time it
    /// takes, with the auto-cutter's pace and the waits for the heat sink.
    pub estimate: f64,
    /// Standoff to hold: the material's band, nearer the cliff if it crosses veins.
    pub band: (f64, f64),
}

impl BlockPlan {
    /// What the beam cuts along `segment`: veins cut like nickel-iron.
    fn under(&self, segment: &Segment) -> Material {
        if segment.grain { Material::NickelIron } else { self.material }
    }
}

/// Whether the kit can do the job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Some focus and sweep hold the window inside the optimal band.
    Ready,
    /// Not with this head: nowhere in the band reaches the window.
    BeyondKit,
}

/// What a scan shows before anyone commits to a cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Scan {
    pub material: Material,
    /// Effusivity ÷ absorptance at this head's wavelength: how hard the face
    /// is to bring into its window. Nickel-iron about 27,000 stock; ice about
    /// 2,200 with a 2 µm head.
    pub resistance: f64,
    pub crack_density: f64,
    pub instability: f64,
    pub grade: f64,
    /// Optimal standoff with this head.
    pub band: (f64, f64),
    pub kit: Verdict,
    pub blocks: Vec<BlockPlan>,
}

/// The cutter seat's settings, from `ClientMsg::Cutter`. Each mode reads the
/// parts it uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    /// Beam on. Despin: fire pulses while held.
    pub firing: bool,
    /// Beam power, MW; clamped to the head's rating.
    pub power: f64,
    /// Kerf Line: speed the spot sweeps along the kerf, m/s.
    pub sweep: f64,
    /// Spot diameter at the focus distance, m: tight cuts metal, wide spalls stone.
    pub spot: f64,
    /// Distance the optics focus at, m.
    pub focus: f64,
    /// Despin: where the line of sight passes the block, as an offset from the
    /// block's centre, m. Pulses land there. An aim further out than the
    /// block's corners is off the block, and fires nothing.
    pub aim: DVec3,
    /// Crazing: the grid cell under the beam, (row, column).
    pub cell: (usize, usize),
}

impl Default for Controls {
    fn default() -> Self {
        Self { firing: false, power: 0.0, sweep: 1.0, spot: 0.1, focus: 50.0, aim: DVec3::ZERO, cell: (0, 0) }
    }
}

/// What the rest of the tug tells the cutter each tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conditions {
    /// Where the beam leaves the tug, world space.
    pub head: DVec3,
    /// Where the spot sits on the face, world space.
    pub target: DVec3,
    /// Share of the beam the output optics pass: 1 clean, less as they foul
    /// (from maintenance).
    pub transmission: f64,
    /// Coolant loop temperature as a share of its trip point, 0–1 (from maintenance).
    pub loop_heat: f64,
    /// Share of rated power the tug's bus, breakers and coolant allow, 0–1
    /// (maintenance's derate).
    pub power_cap: f64,
}

impl Conditions {
    /// Clean optics and a cold loop.
    pub fn clean(head: DVec3, target: DVec3) -> Self {
        Self { head, target, transmission: 1.0, loop_heat: 0.0, power_cap: 1.0 }
    }

    /// The distance the pilot holds, m.
    pub fn standoff(&self) -> f64 {
        self.head.distance(self.target).max(MIN_STANDOFF)
    }

    /// Unit vector along the beam, away from the tug.
    fn beam(&self) -> DVec3 {
        (self.target - self.head).normalize_or_zero()
    }

    /// Share of the beam the optics pass, kept to 0–1.
    fn optics(&self) -> f64 {
        self.transmission.clamp(0.0, 1.0)
    }

    /// MW the laser puts out when set to `power`, under maintenance's cap.
    pub fn capped(&self, head: &Head, power: f64) -> f64 {
        power.min(head.power * self.power_cap.clamp(0.0, 1.0))
    }

    /// MW of that which reaches the face through the optics.
    fn delivered(&self, head: &Head, power: f64) -> f64 {
        self.capped(head, power) * self.optics()
    }
}

/// A freed block as the rocks system sees it, passed in each tick while
/// despinning. The world fills it from `rocks::Block`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockView {
    pub id: EntityId,
    pub material: Material,
    pub position: DVec3,
    /// Angular velocity, rad/s.
    pub spin: DVec3,
    pub radius: f64, // m, centre to corner
    pub tonnes: f64, // its mass for motion
    /// Where the rocks system says a despin pulse should land, world space:
    /// `rocks::Block::despin_aim` along the beam, for a pulse of
    /// [`Cutter::pulse_impulse`]. `None` while the spin lies along the line of
    /// sight, which no pulse from here can touch: the pilot has to move round.
    pub despin_aim: Option<DVec3>,
}

/// The job under way. Plain data, so the world can park a half-cut block on
/// its rock and hand it back later: partial progress always counts.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Job {
    #[default]
    Idle,
    Kerf(Kerf),
    Despin(Despin),
    Crazing(Crazing),
}

/// A Kerf Line in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Kerf {
    rock: EntityId,
    plan: BlockPlan,
    /// From the face, reported with the freed block.
    instability: f64,
    /// Segment under the beam, and MJ put into it.
    segment: usize,
    done: f64,
    /// Extra MJ this segment needs to bypass a glaze.
    bypass: f64,
    glazed: bool,
    burst: bool,
    /// Seconds firing, and how many of them in the window.
    firing_time: f64,
    window_time: f64,
}

impl Kerf {
    /// What the beam is cutting right now: veins cut like nickel-iron.
    fn material(&self) -> Material {
        self.plan.under(&self.plan.segments[self.segment])
    }

    fn quality(&self) -> f64 {
        if self.firing_time > 0.0 { self.window_time / self.firing_time } else { 1.0 }
    }

    fn progress(&self) -> f64 {
        let work = |segments: &[Segment]| segments.iter().map(|s| s.work).sum::<f64>();
        let current = self.plan.segments[self.segment].work;
        let total = work(&self.plan.segments);
        let done = work(&self.plan.segments[..self.segment]) + self.done.min(current);
        if total > 0.0 { (done / total).min(1.0) } else { 1.0 }
    }
}

/// Despin and Catch from the cutter's side: pulses on a freed block.
#[derive(Debug, Clone, PartialEq)]
pub struct Despin {
    block: EntityId,
    /// Spin when the job began, rad/s, for the progress bar.
    initial: Option<f64>,
    /// Seconds left in the current pulse, and until the next may start.
    pulse_left: f64,
    cooldown: f64,
    /// Seconds left to tell the seat that its aim was off the block when it fired.
    refused: f64,
}

impl Despin {
    /// The block being despun.
    pub fn block(&self) -> EntityId {
        self.block
    }
}

/// Crazing in progress: a grid of cells on an ice face.
#[derive(Debug, Clone, PartialEq)]
pub struct Crazing {
    rock: EntityId,
    /// How much warmer than the ice around each cell is, K, row by row.
    temps: Vec<f64>,
    pockets: Vec<bool>,
    edges: Vec<Edge>,
    /// The cell under the beam, and how long it has been there.
    cell: Option<usize>,
    dwell: f64,
    /// Where the spot was last on the face, world space: where the face is reported.
    spot: DVec3,
    /// Steam bursts so far: pockets that burst, and cells heated until they boiled.
    burst: u32,
    /// Seconds the auto-crazer has run, which sets where it is in its pattern.
    auto_time: f64,
}

/// Where two cells meet; a crack grows here while one is hot and the other cold.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Edge {
    a: usize,
    b: usize,
    /// Temperature difference it takes to grow a crack, K.
    threshold: f64,
    /// Cracked at 1.
    damage: f64,
}

impl Crazing {
    fn new(rock: EntityId, face: &Face) -> Self {
        let mut rng = Rng::new(face.seed.wrapping_add(2));
        let scale = ICE_CRACK_DT * (1.0 - MICROCRACK_EASE * face.crack_density.clamp(0.0, 1.0));
        let mut threshold = || scale * rng.range(1.0 - THRESHOLD_SPREAD, 1.0 + THRESHOLD_SPREAD);
        let mut edges = Vec::new();
        for row in 0..GRID {
            for col in 0..GRID {
                let i = row * GRID + col;
                if col + 1 < GRID {
                    edges.push(Edge { a: i, b: i + 1, threshold: threshold(), damage: 0.0 });
                }
                if row + 1 < GRID {
                    edges.push(Edge { a: i, b: i + GRID, threshold: threshold(), damage: 0.0 });
                }
            }
        }
        let pockets = (0..GRID * GRID).map(|_| rng.unit() < face.instability * POCKET_SHARE).collect();
        Self {
            rock,
            temps: vec![0.0; GRID * GRID],
            pockets,
            edges,
            cell: None,
            dwell: 0.0,
            spot: DVec3::ZERO,
            burst: 0,
            auto_time: 0.0,
        }
    }

    /// The face as cracked, at `loose`, for the harvesters.
    fn cracked(&self, loose: f64) -> Event {
        let side = GRID as f64 * CELL;
        let (rock, at, burst, cells) = (self.rock, self.spot, self.burst, self.loose_cells());
        Event::FaceCracked { rock, at, area: side * side, loose, cells, burst }
    }

    /// The cells cracked loose, each held by at most one uncracked edge: a
    /// byte for each row, its lowest bit the first column.
    pub fn loose_cells(&self) -> [u8; GRID] {
        let mut intact = [0u8; GRID * GRID];
        for edge in self.edges.iter().filter(|e| e.damage < 1.0) {
            intact[edge.a] += 1;
            intact[edge.b] += 1;
        }
        rows(|cell| intact[cell] <= 1)
    }

    /// Share of cells cracked loose. The face counts as cracked from
    /// [`FACE_CRACKED_SHARE`].
    pub fn loose_share(&self) -> f64 {
        let loose: u32 = self.loose_cells().iter().map(|row| row.count_ones()).sum();
        f64::from(loose) / (GRID * GRID) as f64
    }

    /// Cell temperatures above the ice around, K, row by row: the heat map.
    pub fn temperatures(&self) -> &[f64] {
        &self.temps
    }

    /// Whether a cell holds a volatile pocket: the scan's instability map.
    pub fn pocket(&self, row: usize, col: usize) -> bool {
        self.pockets[row * GRID + col]
    }

    /// The cells with a volatile pocket left, as [`Self::loose_cells`].
    pub fn pocket_cells(&self) -> [u8; GRID] {
        rows(|cell| self.pockets[cell])
    }

    /// Steam bursts so far.
    pub fn bursts(&self) -> u32 {
        self.burst
    }

    /// Cracked edges, as pairs of cell indices.
    pub fn cracks(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.edges.iter().filter(|e| e.damage >= 1.0).map(|e| (e.a, e.b))
    }
}

/// The cells `has` holds for: a byte for each row, its lowest bit the first column.
fn rows(has: impl Fn(usize) -> bool) -> [u8; GRID] {
    std::array::from_fn(|row| (0..GRID).fold(0, |bits, col| bits | u8::from(has(row * GRID + col)) << col))
}

/// Why a job was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A plan with nothing to cut.
    EmptyPlan,
    /// Only ice crazes into a face the harvesters can work: nickel-iron is
    /// ductile, and nothing harvests crazed stone.
    WontCraze,
    /// Under [`FACE_CRACKED_SHARE`] loose: the face doesn't count yet.
    NotCracked,
    /// Only a crazing job is finished by the cutter's call.
    NothingToFinish,
}

/// Outcomes of a tick, for the systems that act on them.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The beam's push on what it hit, for the rocks system: the parent rock
    /// while cutting (its near-real mass barely moves), the block while
    /// despinning. `direction` is a unit vector; `impulse` is in kN·s.
    Push { target: EntityId, at: DVec3, direction: DVec3, impulse: f64 },
    /// A kerf segment broke through.
    SegmentCut { rock: EntityId, segment: usize, of: usize },
    /// Overdriving glazed a segment: it now needs a bypass.
    Glazed { rock: EntityId, segment: usize },
    /// The block is free. This is the cut as the cutter saw it; the rocks
    /// system works out how the block leaves (`rocks::BlockFreed`, the same
    /// fields with rock → parent, tonnes → mass and at → point).
    BlockFreed {
        rock: EntityId,
        material: Material,
        /// After any shatter losses.
        tonnes: f64,
        grade: f64,
        /// Where the cut is centred, on the face, world space.
        at: DVec3,
        /// The beam's direction, a unit vector away from the tug.
        direction: DVec3,
        /// The beam's push the block carries off, kN·s, on the cut-rate bend.
        push: f64,
        /// Share of the cut's firing time spent out of the charge window, 0–1.
        sloppiness: f64,
        /// The face's stored energy, 0–1, from the scan.
        instability: f64,
        /// The stock 1 µm head shattered ice rather than cutting it clean.
        shattered: bool,
    },
    /// The block's spin is under the catch limit: over to the pilot.
    Despun { block: EntityId },
    /// The block drifted out of the beam's reach before it was despun. The
    /// pilot can still chase it.
    OutOfReach { block: EntityId },
    /// A crazed ice face, `area` m² centred on `at`, ready for the
    /// harvesters. They decide what it's worth, from `loose`, the share of the
    /// face cracked loose when it was reported (0.75–1), and `burst`, the steam
    /// bursts during the job (each blew some ice away). `cells` are the loose
    /// ones, as [`Crazing::loose_cells`].
    FaceCracked { rock: EntityId, at: DVec3, area: f64, loose: f64, cells: [u8; GRID], burst: u32 },
    /// Waste heat into the coolant loop this tick, MJ: the laser's own, plus
    /// what dirty optics absorb. On the cut-rate bend, like the cut.
    WasteHeat { megajoules: f64 },
    /// Deposits on the output optics this tick, as a share of a clean optic.
    /// On the cut-rate bend, like the cut.
    Fouling { amount: f64, contaminant: Contaminant },
    /// Debris thrown at the tug.
    Ejecta { kind: EjectaKind, speed: f64 },
    /// A current spike on the laser bus.
    CurrentSpike,
}

/// What the job is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Idle,
    Kerf,
    Despin,
    Crazing,
}

/// The cutter's gauges after the last tick, for the cutter seat's screens and
/// the pilot's standoff cue. Every number is the simulation's own.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Readout {
    pub mode: Mode,
    pub regime: Regime,
    /// Surface temperature rise, K, and the window it has to sit in.
    pub charge: f64,
    pub window: (f64, f64),
    /// Line energy, power ÷ sweep, J/m, and the band that puts the charge in
    /// the window at this power and spot: the cut gauge.
    pub line_energy: f64,
    pub line_band: (f64, f64),
    /// Spot on the face, m, and the standoffs that keep it within √2 of focus.
    pub spot: f64,
    pub focal_band: (f64, f64),
    pub standoff: f64,
    /// Optimal standoff for this job.
    pub band: (f64, f64),
    /// Share of the job done, 0–1. Crazing: the share of the face loose,
    /// which counts as cracked from [`FACE_CRACKED_SHARE`].
    pub progress: f64,
    /// Kerf Line: segment under the beam, of how many.
    pub segment: (usize, usize),
    /// Kerf Line: share of firing time in the window.
    pub quality: f64,
    /// 1 µm light scattered off frost at the tug, W/m² (sunlight at 2.7 AU is 187).
    pub glare: f64,
    /// Despin: the block's spin, the part about the line of sight (which
    /// pushes from here can't touch), and the spin one pulse would leave.
    pub spin: f64,
    pub axial_spin: f64,
    pub spin_after_pulse: f64,
    /// Despin: the rocks system's aim, as an offset from the block's centre
    /// (the reticle). `None` means move round.
    pub aim: Option<DVec3>,
}

/// One tug's cutter: the head fitted, the seat's controls, and the job under way.
#[derive(Debug, Clone, PartialEq)]
pub struct Cutter {
    /// The head on the beam now. Each job fits the one its material absorbs
    /// best ([`Cutter::head_for`]).
    pub head: Head,
    /// The head the tug always has.
    stock: Head,
    /// Other lasers in the rack, which take the stock head's place on the
    /// same optics, at the same power.
    rack: Vec<Laser>,
    /// The auto-cutter is covering the seat (solo).
    pub auto: bool,
    /// The beam is resting while the heat sink cools (see [`AUTO_HOLD_HEAT`]).
    /// The auto-cutter holds its fire by this, and forecasts take a hand on
    /// the beam to do the same until the hand fires again.
    resting: bool,
    controls: Controls,
    job: Job,
    /// Ejecta and current spikes owed, as fractions. Deterministic, so hazards
    /// follow from how the crew cuts rather than a roll.
    ejecta_due: f64,
    spikes_due: f64,
    readout: Readout,
}

impl Cutter {
    pub fn new(head: Head) -> Self {
        Self {
            head,
            stock: head,
            rack: Vec::new(),
            auto: false,
            resting: false,
            controls: Controls::default(),
            job: Job::Idle,
            ejecta_due: 0.0,
            spikes_due: 0.0,
            readout: Readout::default(),
        }
    }

    /// Fits the campaign's upgrades: the tug's own head, and the other lasers
    /// in its rack.
    pub fn fit_out(&mut self, stock: Head, rack: Vec<Laser>) {
        (self.head, self.stock, self.rack) = (stock, stock, rack);
        self.set_controls(self.controls);
    }

    /// The head a job on `material` runs on: the one whose light it absorbs
    /// best, or the stock one where they tie.
    pub fn head_for(&self, material: Material) -> Head {
        let absorbs = |laser: Laser| material.spec().absorptance[laser.index()];
        let laser = self.rack.iter().fold(
            self.stock.laser,
            |best, &laser| {
                if absorbs(laser) > absorbs(best) { laser } else { best }
            },
        );
        Head { laser, ..self.stock }
    }

    pub fn controls(&self) -> &Controls {
        &self.controls
    }

    /// Whether the auto-cutter is holding a cut or a craze until the heat sink has cooled.
    pub fn cooling(&self) -> bool {
        self.auto && self.resting
    }

    /// Ignores non-finite settings and clamps the rest to what the head can do.
    pub fn set_controls(&mut self, controls: Controls) {
        let numbers = [controls.power, controls.sweep, controls.spot, controls.focus];
        if !numbers.iter().all(|v| v.is_finite()) || !controls.aim.is_finite() {
            return;
        }
        self.controls = Controls {
            power: controls.power.clamp(0.0, self.head.power),
            sweep: controls.sweep.clamp(MIN_SWEEP, MAX_SWEEP),
            spot: controls.spot.clamp(MIN_SPOT, MAX_SPOT),
            focus: controls.focus.clamp(MIN_STANDOFF, BEAM_RANGE),
            cell: (controls.cell.0.min(GRID - 1), controls.cell.1.min(GRID - 1)),
            ..controls
        };
    }

    /// Whether a shot at the block being despun was refused just now, for an
    /// aim off the block.
    pub fn off_target(&self) -> bool {
        matches!(&self.job, Job::Despin(despin) if despin.refused > 0.0)
    }

    pub fn job(&self) -> &Job {
        &self.job
    }

    /// Hands the job over, leaving the cutter idle.
    pub fn take_job(&mut self) -> Job {
        std::mem::take(&mut self.job)
    }

    /// Picks up a job taken earlier, where it left off.
    pub fn resume(&mut self, job: Job) {
        self.job = job;
    }

    pub fn readout(&self) -> &Readout {
        &self.readout
    }

    /// Reads a face: its resistance, flaws and grade, the band to hold, whether
    /// this kit can do it, and blocks to choose from.
    pub fn scan(&self, face: &Face) -> Scan {
        let spec = face.material.spec();
        let head = self.head_for(face.material);
        let band = head.band(face.material);
        let middle = (band.0 + band.1) / 2.0;
        let ready = band.0 <= band.1 && head.can_reach_window(face.material, middle);
        let mut rng = Rng::new(face.seed.wrapping_add(1));
        let blocks = (0..CANDIDATE_BLOCKS)
            .map(|_| {
                let tonnes = rng.range(BLOCK_TONNES.0, BLOCK_TONNES.1).round();
                let count = SEGMENTS.0 + rng.below(SEGMENTS.1 - SEGMENTS.0);
                let segments = (0..count)
                    .map(|_| Segment {
                        length: rng.range(SEGMENT_LENGTH.0, SEGMENT_LENGTH.1),
                        crack: rng.unit() < face.crack_density,
                        grain: face.material == Material::PgmOre && rng.unit() < GRAIN_SHARE,
                        pocket: rng.unit() < face.instability * POCKET_SHARE,
                        work: 0.0,
                    })
                    .collect();
                self.plan(face.material, tonnes, face.grade, segments)
            })
            .collect();
        Scan {
            material: face.material,
            resistance: spec.effusivity / spec.absorptance[head.laser.index()],
            crack_density: face.crack_density,
            instability: face.instability,
            grade: face.grade,
            band,
            kit: if ready { Verdict::Ready } else { Verdict::BeyondKit },
            blocks,
        }
    }

    /// Lays out a block's cut: its cut energy spread along the line by length,
    /// with stretches along cracks at `CRACK_WORK_SHARE`. Veins make the block
    /// richer, slower to cut and pull the band in to the metal cliff.
    pub fn plan(&self, material: Material, tonnes: f64, grade: f64, mut segments: Vec<Segment>) -> BlockPlan {
        let head = self.head_for(material);
        let length: f64 = segments.iter().map(|s| s.length).sum();
        let per_metre = if length > 0.0 { material.spec().cut_energy * tonnes / length } else { 0.0 };
        let (mut veins, mut estimate) = (0.0, 0.0);
        for s in &mut segments {
            s.work = per_metre * s.length * if s.crack { CRACK_WORK_SHARE } else { 1.0 };
            let under = if s.grain { Material::NickelIron } else { material };
            if s.grain {
                veins += s.length;
            }
            let absorbed = under.spec().absorptance[head.laser.index()] * head.power;
            estimate += s.work / (absorbed * CUT_RATE_BEND);
        }
        let mut band = head.band(material);
        if veins > 0.0 {
            band.1 = band.1.min(head.clearing_reach());
        }
        let grade = (grade + GRAIN_GRADE * veins / length.max(f64::EPSILON)).min(1.0);
        BlockPlan { material, tonnes, grade, segments, estimate, band }
    }

    /// Starts cutting `plan` out of `rock`'s face.
    pub fn start_kerf(&mut self, rock: EntityId, face: &Face, plan: BlockPlan) -> Result<(), Refusal> {
        if plan.segments.is_empty() {
            return Err(Refusal::EmptyPlan);
        }
        self.head = self.head_for(plan.material);
        self.job = Job::Kerf(Kerf {
            rock,
            plan,
            instability: face.instability,
            segment: 0,
            done: 0.0,
            bypass: 0.0,
            glazed: false,
            burst: false,
            firing_time: 0.0,
            window_time: 0.0,
        });
        Ok(())
    }

    /// Starts despinning a freed block.
    pub fn start_despin(&mut self, block: EntityId) {
        // A trigger still held from the cut has to be aimed at the block first.
        self.controls.firing = false;
        self.job = Job::Despin(Despin { block, initial: None, pulse_left: 0.0, cooldown: 0.0, refused: 0.0 });
    }

    /// Starts crazing `rock`'s face. The world checks first that the rock has a
    /// face left to crack (`rocks::ParentRock::faces_left`).
    pub fn start_crazing(&mut self, rock: EntityId, face: &Face) -> Result<(), Refusal> {
        if face.material != Material::Ice {
            return Err(Refusal::WontCraze);
        }
        self.head = self.head_for(Material::Ice);
        self.job = Job::Crazing(Crazing::new(rock, face));
        Ok(())
    }

    /// The cutter calls the job done (the `Finish` job request). Only crazing
    /// ends on the cutter's call: the face is reported at the share loose now,
    /// so crazing on past 75% buys a richer site for more beam time and heat.
    /// Refused under [`FACE_CRACKED_SHARE`], when the crazing carries on.
    pub fn finish(&mut self) -> Result<Event, Refusal> {
        let Job::Crazing(craze) = &self.job else { return Err(Refusal::NothingToFinish) };
        let loose = craze.loose_share();
        if loose < FACE_CRACKED_SHARE {
            return Err(Refusal::NotCracked);
        }
        let event = craze.cracked(loose);
        self.job = Job::Idle;
        self.readout =
            Readout { mode: Mode::Idle, progress: 1.0, standoff: self.readout.standoff, ..Readout::default() };
        Ok(event)
    }

    /// What the auto-cutter would set right now for a Kerf Line: mid-window,
    /// full power, focused at the standoff.
    pub fn auto_controls(&self, at: &Conditions) -> Option<Controls> {
        let Job::Kerf(kerf) = &self.job else { return None };
        Some(auto_settings(&self.head, kerf.material(), at.standoff(), at.delivered(&self.head, self.head.power)))
    }

    /// The impulse of one full-power despin pulse on `material` under these
    /// conditions, kN·s, on the cut-rate bend. The world passes it to
    /// `rocks::Block::despin_aim`, so the aim it hands back in the
    /// [`BlockView`] doesn't overshoot.
    pub fn pulse_impulse(&self, material: Material, at: &Conditions) -> f64 {
        let head = self.head_for(material);
        push_force(&head, material, at.delivered(&head, head.power), Regime::Window) * PULSE_TIME
    }

    /// Advances the job by `dt` seconds. `block` is the freed block's state
    /// while despinning.
    pub fn step(&mut self, dt: f64, at: &Conditions, block: Option<&BlockView>) -> Vec<Event> {
        let mut events = Vec::new();
        let fired_early = !self.auto && self.controls.firing;
        let limit = if self.resting && !fired_early { AUTO_RESUME_HEAT } else { AUTO_HOLD_HEAT };
        self.resting = matches!(self.job, Job::Kerf(_) | Job::Crazing(_)) && at.loop_heat >= limit;
        self.job = match std::mem::take(&mut self.job) {
            Job::Idle => {
                self.readout = Readout { standoff: at.standoff(), ..Readout::default() };
                Job::Idle
            }
            Job::Kerf(kerf) => self.step_kerf(kerf, dt, at, &mut events),
            Job::Despin(despin) => self.step_despin(despin, dt, at, block, &mut events),
            Job::Crazing(crazing) => self.step_crazing(crazing, dt, at, &mut events),
        };
        events
    }

    fn step_kerf(&mut self, mut kerf: Kerf, dt: f64, at: &Conditions, events: &mut Vec<Event>) -> Job {
        let segment = kerf.plan.segments[kerf.segment];
        let material = kerf.material();
        if self.auto {
            let mid = auto_settings(&self.head, material, at.standoff(), at.delivered(&self.head, self.head.power));
            self.controls = Controls { firing: mid.firing && !self.resting, ..mid };
        }
        let hit = hit(&self.head, material, &self.controls, at);

        if hit.regime.firing() {
            kerf.firing_time += dt;
            if hit.regime == Regime::Window {
                kerf.window_time += dt;
            }
            let speed = if self.auto { AUTO_SPEED } else { 1.0 };
            kerf.done += hit.absorbed * hit.regime.efficiency() * CUT_RATE_BEND * speed * dt;

            if hit.regime == Regime::Glaze && !kerf.glazed {
                kerf.glazed = true;
                kerf.bypass = GLAZE_BYPASS_SHARE * segment.work;
                events.push(Event::Glazed { rock: kerf.rock, segment: kerf.segment });
            }
            if segment.pocket && hit.regime.overdriven() && !kerf.burst {
                kerf.burst = true;
                burst(kerf.rock, at, events);
            }
            let force = push_force(&self.head, material, hit.power, hit.regime);
            if force > 0.0 {
                events.push(Event::Push {
                    target: kerf.rock,
                    at: at.target,
                    direction: at.beam(),
                    impulse: force * dt,
                });
            }
            self.side_effects(dt, hit.regime, hit.power, material, at, events);
        }

        let of = kerf.plan.segments.len();
        if kerf.done >= segment.work + kerf.bypass {
            events.push(Event::SegmentCut { rock: kerf.rock, segment: kerf.segment, of });
            kerf.done -= segment.work + kerf.bypass;
            kerf.segment += 1;
            kerf.bypass = 0.0;
            kerf.glazed = false;
            kerf.burst = false;
            if kerf.segment == of {
                events.push(self.release(&kerf, at));
                self.readout = Readout { mode: Mode::Idle, progress: 1.0, ..self.beam_readout(material, &hit, at) };
                return Job::Idle;
            }
        }

        self.readout = Readout {
            mode: Mode::Kerf,
            band: kerf.plan.band,
            progress: kerf.progress(),
            segment: (kerf.segment, of),
            quality: kerf.quality(),
            ..self.beam_readout(material, &hit, at)
        };
        Job::Kerf(kerf)
    }

    /// The cut that freed the block, for the rocks system to release it: the
    /// push it carries off, how sloppy the cut was, and whether the stock
    /// head shattered ice (losing some of the block).
    fn release(&self, kerf: &Kerf, at: &Conditions) -> Event {
        let material = kerf.plan.material;
        let shattered = material == Material::Ice && self.head.ice_yield() < 1.0;
        let push = push_force(&self.head, material, at.delivered(&self.head, self.controls.power), Regime::Window);
        Event::BlockFreed {
            rock: kerf.rock,
            material,
            tonnes: kerf.plan.tonnes * if shattered { self.head.ice_yield() } else { 1.0 },
            grade: kerf.plan.grade,
            at: at.target,
            direction: at.beam(),
            push: push * RELEASE_PUSH_TIME,
            sloppiness: 1.0 - kerf.quality(),
            instability: kerf.instability,
            shattered,
        }
    }

    fn step_despin(
        &mut self,
        mut despin: Despin,
        dt: f64,
        at: &Conditions,
        block: Option<&BlockView>,
        events: &mut Vec<Event>,
    ) -> Job {
        // Caught, lost or gone: nothing left to despin.
        let Some(view) = block.filter(|b| b.id == despin.block) else { return Job::Idle };
        let sight = view.position - at.head;
        if sight.length() - view.radius > BEAM_RANGE {
            events.push(Event::OutOfReach { block: view.id });
            return Job::Idle;
        }
        self.head = self.head_for(view.material);
        let spin = view.spin.length();
        let initial = *despin.initial.get_or_insert(spin);
        if spin <= DESPUN_SPIN {
            events.push(Event::Despun { block: view.id });
            return Job::Idle;
        }

        if self.auto {
            // Fire at the rocks system's aim, and hold fire while there is
            // none: the spin lies along the line of sight until the pilot moves round.
            self.controls.power = self.head.power;
            self.controls.firing = view.despin_aim.is_some();
            if let Some(aim) = view.despin_aim {
                self.controls.aim = aim - view.position;
            }
        }
        let on_block = self.auto || self.controls.aim.length() <= view.radius;
        despin.refused = match (on_block, self.controls.firing) {
            (true, _) => 0.0,
            (false, true) => REFUSAL_SHOWN,
            (false, false) => (despin.refused - dt).max(0.0),
        };
        if !on_block {
            despin.pulse_left = 0.0;
        }
        despin.cooldown -= dt;
        if self.controls.firing && on_block && despin.cooldown <= 0.0 {
            despin.pulse_left = PULSE_TIME;
            despin.cooldown = PULSE_INTERVAL;
        }
        let point = aim_point(view, at.head, self.controls.aim);
        let at = Conditions { target: point, ..*at };
        let power = at.delivered(&self.head, self.controls.power);
        let force = push_force(&self.head, view.material, power, Regime::Window);
        if despin.pulse_left > 0.0 {
            let t = dt.min(despin.pulse_left);
            despin.pulse_left -= t;
            events.push(Event::Push { target: view.id, at: point, direction: at.beam(), impulse: force * t });
            self.side_effects(dt, Regime::Window, power, view.material, &at, events);
        }

        // A shot off the block changes nothing.
        let force = if on_block { force } else { 0.0 };
        let (_, turn) = push_response(view, point, at.beam() * force * PULSE_TIME);
        self.readout = Readout {
            mode: Mode::Despin,
            regime: if despin.pulse_left > 0.0 { Regime::Window } else { Regime::Off },
            standoff: at.standoff(),
            band: self.head.band(view.material),
            progress: ((initial - spin) / (initial - DESPUN_SPIN)).clamp(0.0, 1.0),
            spin,
            axial_spin: view.spin.dot(sight.normalize_or_zero()).abs(),
            spin_after_pulse: (view.spin + turn).length(),
            aim: view.despin_aim.map(|aim| aim - view.position),
            ..Readout::default()
        };
        Job::Despin(despin)
    }

    fn step_crazing(&mut self, mut craze: Crazing, dt: f64, at: &Conditions, events: &mut Vec<Event>) -> Job {
        let ice = Material::Ice.spec();
        if self.auto {
            let (cell, due) = auto_craze(craze.auto_time);
            let firing = due && !self.resting;
            // Heat goes with power and the root of the time, so a weak beam
            // has to dwell longer for the same crack, and none waits.
            let share = at.delivered(&self.head, self.head.power) / self.head.power;
            craze.auto_time += match (due, firing) {
                (true, true) => dt * share.powi(2),
                (true, false) => 0.0,
                (false, _) => dt,
            };
            self.controls = Controls { firing, power: self.head.power, cell, ..self.controls };
        }
        craze.spot = at.target;
        let (row, col) = self.controls.cell;
        let cell = row.min(GRID - 1) * GRID + col.min(GRID - 1);
        let power = at.delivered(&self.head, self.controls.power);
        let firing = self.controls.firing && power > 0.0 && at.standoff() <= BEAM_RANGE;

        // Heat the cell under the beam. The formula already carries the heat
        // that conducts into the ice, so this cell doesn't cool as well.
        if firing {
            if craze.cell != Some(cell) {
                craze.cell = Some(cell);
                craze.dwell = 0.0;
            }
            let absorptance = ice.absorptance[self.head.laser.index()];
            let q = absorptance * power * 1e6 / (PI / 4.0 * CELL * CELL);
            let rise = surface_rise(q, craze.dwell + dt, ice.effusivity) - surface_rise(q, craze.dwell, ice.effusivity);
            craze.temps[cell] += rise;
            craze.dwell += dt;
        } else {
            craze.cell = None;
        }
        let cooling = (-COOLING_RATE * dt).exp();
        for (i, t) in craze.temps.iter_mut().enumerate() {
            if craze.cell != Some(i) {
                *t *= cooling;
            }
        }

        // Cracks grow where hot meets cold, faster the more the stress beats
        // the edge's toughness.
        for edge in &mut craze.edges {
            let gradient = (craze.temps[edge.a] - craze.temps[edge.b]).abs();
            if gradient > edge.threshold {
                edge.damage += CRACK_GROWTH * (gradient / edge.threshold - 1.0) * dt;
            }
        }

        // A warmed pocket bursts, and ice warmed past the window boils.
        let (_, boil) = self.head.window(Material::Ice);
        for (t, pocket) in craze.temps.iter_mut().zip(&mut craze.pockets) {
            if (*pocket && *t > POCKET_BURST_DT) || *t > boil {
                *pocket = false;
                *t = 0.0; // vented
                craze.burst += 1;
                burst(craze.rock, at, events);
            }
        }

        let charge = craze.temps[cell];
        let regime = match firing {
            false => Regime::Off,
            true if charge < ice.window.0 => Regime::Soak,
            true => Regime::Window,
        };
        if firing {
            let force = push_force(&self.head, Material::Ice, power, Regime::Window);
            events.push(Event::Push { target: craze.rock, at: at.target, direction: at.beam(), impulse: force * dt });
            self.side_effects(dt, regime, power, Material::Ice, at, events);
        }

        // The face reports itself once every cell is loose, or when the
        // auto-crazer is satisfied. Otherwise the cutter calls it with `finish`.
        let loose = craze.loose_share();
        if loose >= 1.0 || (self.auto && loose >= AUTO_CRAZE_LOOSE) {
            events.push(craze.cracked(loose));
            self.readout = Readout { mode: Mode::Idle, progress: 1.0, standoff: at.standoff(), ..Readout::default() };
            return Job::Idle;
        }
        self.readout = Readout {
            mode: Mode::Crazing,
            regime,
            charge,
            window: self.head.window(Material::Ice),
            spot: CELL,
            standoff: at.standoff(),
            band: self.head.band(Material::Ice),
            progress: loose,
            ..Readout::default()
        };
        Job::Crazing(craze)
    }

    /// Heat, fouling, ejecta and current spikes from firing `power` MW onto
    /// the face this tick, for maintenance.
    fn side_effects(
        &mut self,
        dt: f64,
        regime: Regime,
        power: f64,
        material: Material,
        at: &Conditions,
        events: &mut Vec<Event>,
    ) {
        let spec = material.spec();
        let beam = at.capped(&self.head, self.controls.power);
        // Heat and fouling follow the cut onto the cut-rate bend.
        let waste = beam * self.head.waste_per_watt() + beam * (1.0 - at.optics());
        events.push(Event::WasteHeat { megajoules: waste * CUT_RATE_BEND * dt });

        let standoff = at.standoff();
        if regime.efficiency() > 0.0 {
            let plume = if regime.overdriven() { 2.0 } else { 1.0 };
            let amount = fouling(material, power * dt, standoff) * plume;
            events.push(Event::Fouling { amount, contaminant: spec.contaminant });
        }

        let ejecta = match regime {
            Regime::Window => spec.cut_ejecta,
            _ if regime.overdriven() => spec.overdrive_ejecta,
            _ => None,
        };
        if let Some(kind) = ejecta {
            self.ejecta_due += kind.rate() * (spec.band.0 / standoff).powi(2) * dt;
            if self.ejecta_due >= 1.0 {
                self.ejecta_due -= 1.0;
                events.push(Event::Ejecta { kind, speed: kind.speed() });
            }
        }

        let strain = (beam / self.head.power) * ((1.0 - at.optics()) + at.loop_heat.clamp(0.0, 1.0));
        self.spikes_due += SPIKE_RATE * strain * dt;
        if self.spikes_due >= 1.0 {
            self.spikes_due -= 1.0;
            events.push(Event::CurrentSpike);
        }
    }

    /// The gauges common to every beam-on-face mode.
    fn beam_readout(&self, material: Material, hit: &Hit, at: &Conditions) -> Readout {
        let spec = material.spec();
        let absorptance = spec.absorptance[self.head.laser.index()];
        let watts = hit.power * 1e6;
        let line = |charge: f64| line_energy(charge, hit.spot, absorptance, watts, spec.effusivity);
        let focus = self.controls.focus;
        let depth = self.head.focal_depth(self.controls.spot, focus);
        let standoff = at.standoff();
        let frosty = material == Material::Ice && self.head.laser == Laser::Ytterbium;
        Readout {
            regime: hit.regime,
            charge: hit.charge,
            window: hit.window,
            line_energy: watts / self.controls.sweep.max(MIN_SWEEP),
            line_band: if watts > 0.0 { (line(hit.window.0), line(hit.window.1)) } else { (0.0, 0.0) },
            spot: hit.spot,
            focal_band: ((focus - depth).max(0.0), (focus + depth).min(BEAM_RANGE)),
            standoff,
            band: self.head.band(material),
            // Lambertian frost returns about 0.6·P/(πL²) [A].
            glare: if frosty && hit.regime.firing() { 0.6 * watts / (PI * standoff * standoff) } else { 0.0 },
            ..Readout::default()
        }
    }
}

/// What the beam does to the face this tick.
#[derive(Debug, Clone, Copy)]
struct Hit {
    regime: Regime,
    /// Spot diameter on the face, m.
    spot: f64,
    /// MW reaching the face, and MW of that absorbed.
    power: f64,
    absorbed: f64,
    /// Surface ΔT, K, and the window.
    charge: f64,
    window: (f64, f64),
}

/// The charge window at work: the spot the optics form, the intensity it
/// carries, how far that warms the face in one sweep's dwell, and what follows.
fn hit(head: &Head, material: Material, controls: &Controls, at: &Conditions) -> Hit {
    let spec = material.spec();
    let standoff = at.standoff();
    let spot = head.spot_at(controls.spot, controls.focus, standoff);
    let power = at.delivered(head, controls.power);
    let intensity = power * 1e6 / (PI / 4.0 * spot * spot);
    let absorptance = spec.absorptance[head.laser.index()];
    let dwell = spot / controls.sweep.max(MIN_SWEEP);
    let charge = surface_rise(absorptance * intensity, dwell, spec.effusivity);
    let window = head.window(material);
    let regime = if !controls.firing || power <= 0.0 {
        Regime::Off
    } else if standoff > BEAM_RANGE {
        Regime::OutOfRange
    } else if spec.metal && intensity < METAL_CLEARING_INTENSITY {
        Regime::Dross
    } else if charge < window.0 {
        Regime::Soak
    } else if charge <= window.1 {
        Regime::Window
    } else {
        spec.overdrive
    };
    Hit { regime, spot, power, absorbed: absorptance * power, charge, window }
}

/// Surface temperature rise of a semi-infinite solid, K: ΔT = 2q√t/(√π·e)
/// for absorbed intensity `q` (W/m²) over `dwell` (s) on a material of
/// effusivity `e` [P].
fn surface_rise(q: f64, dwell: f64, effusivity: f64) -> f64 {
    2.0 * q * dwell.max(0.0).sqrt() / (PI.sqrt() * effusivity)
}

/// Line energy (power ÷ sweep, J/m) that gives `charge` with this spot and
/// power: ΔT = 8AP/(π^1.5·e·d^1.5·√v) solved for P/v.
fn line_energy(charge: f64, spot: f64, absorptance: f64, watts: f64, effusivity: f64) -> f64 {
    PI.powi(3) * (effusivity * charge).powi(2) * spot.powi(3) / (64.0 * absorptance * absorptance * watts)
}

/// Share of a clean window that `megajoules` of beam on `material` coats from
/// `standoff`, on the cut-rate bend: the plume thins out with distance.
fn fouling(material: Material, megajoules: f64, standoff: f64) -> f64 {
    let closeness = (FOULING_REFERENCE / standoff).powi(2);
    FOULING_PER_GJ * megajoules * CUT_RATE_BEND / 1000.0 * closeness * material.spec().contaminant.stickiness()
}

/// Widest spot that still clears a metal kerf at `power` MW, m.
fn clearing_spot(power: f64) -> f64 {
    (4.0 * power * 1e6 / (PI * METAL_CLEARING_INTENSITY)).sqrt()
}

/// The beam's push on what it hits, kN, time-compressed like the cut. Only a
/// face giving off material pushes; photon pressure is a fraction of a mN.
fn push_force(head: &Head, material: Material, power: f64, regime: Regime) -> f64 {
    let spec = material.spec();
    if regime.efficiency() <= 0.0 {
        return 0.0;
    }
    let pulsed = if spec.metal { head.metal_push() } else { 1.0 };
    let overdrive = if regime.overdriven() { OVERDRIVE_PUSH } else { 1.0 };
    spec.push[head.laser.index()] * pulsed * overdrive * power * CUT_RATE_BEND / 1000.0
}

/// Settings that hold the charge mid-window at `standoff` at full power
/// (`delivered` MW reaching the face), as the auto-cutter runs. Metal takes the spot with the widest focal band that
/// still clears its kerf (the clearing spot ÷ √2), everything else its usual
/// defocus; the sweep then puts the charge at the window's geometric middle.
fn auto_settings(head: &Head, material: Material, standoff: f64, delivered: f64) -> Controls {
    let spec = material.spec();
    let power = delivered;
    let spot = if spec.metal { clearing_spot(power) / 2.0_f64.sqrt() } else { spec.auto_spot };
    let spot = spot.max(head.min_spot(standoff)).min(MAX_SPOT);
    let (lo, hi) = head.window(material);
    let q = spec.absorptance[head.laser.index()] * power * 1e6 / (PI / 4.0 * spot * spot);
    // Invert ΔT = 2q√t/(√π·e) for the dwell, and so the sweep.
    let dwell = ((lo * hi).sqrt() * PI.sqrt() * spec.effusivity / (2.0 * q)).powi(2);
    let sweep = (spot / dwell).clamp(MIN_SWEEP, MAX_SWEEP);
    Controls { firing: true, power: head.power, sweep, spot, focus: standoff, ..Controls::default() }
}

/// Where the auto-crazer is `time` seconds of full beam into its pattern: the cell it
/// works, and whether the beam is on or it's pausing to re-aim. It works the
/// checkerboard's 32 cells row by row, round and round.
fn auto_craze(time: f64) -> ((usize, usize), bool) {
    let period = AUTO_CRAZE_PULSE + AUTO_CRAZE_PAUSE;
    let turn = (time / period).floor();
    let n = turn as usize % (GRID * GRID / 2);
    let row = n / (GRID / 2);
    let col = 2 * (n % (GRID / 2)) + row % 2;
    ((row, col), time - turn * period < AUTO_CRAZE_PULSE)
}

/// A volatile pocket bursting under the beam: steam at the tug, and a kick to the rock.
fn burst(rock: EntityId, at: &Conditions, events: &mut Vec<Event>) {
    let kind = EjectaKind::SteamBurst;
    events.push(Event::Ejecta { kind, speed: kind.speed() });
    events.push(Event::Push { target: rock, at: at.target, direction: at.beam(), impulse: BURST_IMPULSE });
}

/// Where a pulse aimed at `aim` lands: the offset across the line of sight,
/// kept on the block.
fn aim_point(view: &BlockView, head: DVec3, aim: DVec3) -> DVec3 {
    let sight = (view.position - head).normalize_or_zero();
    let across = aim - sight * aim.dot(sight);
    view.position + across.clamp_length_max(AIM_REACH * view.radius)
}

/// How a block answers an `impulse` (a vector, kN·s) at `at`: its change in
/// velocity and spin, as a solid sphere (moment of inertia 0.4·m·R²). The
/// rocks system owns motion and aims the pulses; this is only the readout's
/// rough ghost of what the cutter's own aim would do.
pub fn push_response(view: &BlockView, at: DVec3, impulse: DVec3) -> (DVec3, DVec3) {
    let inertia = 0.4 * view.tonnes * view.radius * view.radius;
    (impulse / view.tonnes, (at - view.position).cross(impulse) / inertia)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;
    const ROCK: EntityId = EntityId(5);
    const BLOCK: EntityId = EntityId(9);

    fn face(material: Material) -> Face {
        Face { material, seed: 7, crack_density: 0.5, instability: 0.0, grade: 0.8 }
    }

    /// The head at the origin, the spot `standoff` metres ahead along -Z;
    /// clean optics, cold loop.
    fn at(standoff: f64) -> Conditions {
        Conditions::clean(DVec3::ZERO, DVec3::new(0.0, 0.0, -standoff))
    }

    /// Six 4 m segments: the first `cracks` along cracks, the next `veins`
    /// across metal veins, the rest solid.
    fn plan(cutter: &Cutter, material: Material, tonnes: f64, cracks: usize, veins: usize) -> BlockPlan {
        let segments = (0..6)
            .map(|i| Segment {
                length: 4.0,
                crack: i < cracks,
                grain: i >= cracks && i < cracks + veins,
                pocket: false,
                work: 0.0,
            })
            .collect();
        cutter.plan(material, tonnes, 0.8, segments)
    }

    /// Steps until the job ends or `limit` seconds pass, letting `steer` set
    /// the controls each tick. Returns the seconds taken and every event.
    fn run(cutter: &mut Cutter, at: &Conditions, limit: f64, mut steer: impl FnMut(&mut Cutter)) -> (f64, Vec<Event>) {
        let (mut t, mut events) = (0.0, Vec::new());
        while t < limit && *cutter.job() != Job::Idle {
            steer(cutter);
            events.extend(cutter.step(DT, at, None));
            t += DT;
        }
        (t, events)
    }

    /// A skilled cutter: mid-window, full power, every tick.
    fn skilled(cutter: &mut Cutter, at: &Conditions) {
        if let Some(c) = cutter.auto_controls(at) {
            cutter.set_controls(c);
        }
    }

    fn freed(events: &[Event]) -> Option<&Event> {
        events.iter().find(|e| matches!(e, Event::BlockFreed { .. }))
    }

    fn sloppiness_of(event: &Event) -> f64 {
        let Event::BlockFreed { sloppiness, .. } = event else { panic!("not a freed block: {event:?}") };
        *sloppiness
    }

    #[test]
    fn the_charge_window_sorts_soak_cut_and_overdrive_per_material() {
        let head = Head::STOCK;
        let cases = [
            (Material::Ice, Regime::Steam),
            (Material::NickelIron, Regime::Spatter),
            (Material::PgmOre, Regime::Glaze),
            (Material::Carbonaceous, Regime::Glaze),
        ];
        for (material, overdrive) in cases {
            let standoff = (head.band(material).0 + head.band(material).1) / 2.0;
            let mid = auto_settings(&head, material, standoff, head.power);
            let regime = |sweep: f64| hit(&head, material, &Controls { sweep, ..mid }, &at(standoff)).regime;
            assert_eq!(regime(mid.sweep), Regime::Window, "{material:?} mid-window");
            // A hundred times the dwell is ten times the charge, and a hundredth a tenth.
            assert_eq!(regime(mid.sweep / 100.0), overdrive, "{material:?} dwelling too long");
            assert_eq!(regime(mid.sweep * 100.0), Regime::Soak, "{material:?} sweeping too fast");
        }

        // The cut gauge tells the same story: the needle is in the band exactly when the charge is in the window.
        let mut cutter = Cutter::new(head);
        cutter.start_kerf(ROCK, &face(Material::PgmOre), plan(&cutter, Material::PgmOre, 20.0, 0, 0)).unwrap();
        for factor in [0.3, 1.0, 3.0] {
            let mid = cutter.auto_controls(&at(40.0)).unwrap();
            cutter.set_controls(Controls { sweep: mid.sweep * factor, ..mid });
            cutter.step(DT, &at(40.0), None);
            let r = cutter.readout();
            let in_band = r.line_energy >= r.line_band.0 && r.line_energy <= r.line_band.1;
            assert_eq!(in_band, r.regime == Regime::Window, "sweep ×{factor}: {r:?}");
        }
    }

    #[test]
    fn metal_needs_a_bright_spot_and_falls_off_a_cliff_past_its_band() {
        let head = Head::STOCK;
        let (near, far) = head.band(Material::NickelIron);
        assert_eq!(near, 20.0);
        assert!((40.0..46.0).contains(&far), "the stock cliff sits near 45 m, at {far}");

        let regime = |head: &Head, standoff: f64, controls: Controls| {
            hit(head, Material::NickelIron, &controls, &at(standoff)).regime
        };
        let tight = auto_settings(&head, Material::NickelIron, 30.0, head.power);
        assert_eq!(regime(&head, 30.0, tight), Regime::Window);
        let loose = Controls { spot: 0.05, ..tight };
        assert_eq!(regime(&head, 30.0, loose), Regime::Dross, "a wide spot only melts metal; it refreezes");

        // Past the cliff no focus is bright enough, until an upgrade moves it out.
        let beyond = auto_settings(&head, Material::NickelIron, 55.0, head.power);
        assert_eq!(regime(&head, 55.0, beyond), Regime::Dross);
        let megawatt = Head { power: 1.0, ..head };
        let beyond = auto_settings(&megawatt, Material::NickelIron, 55.0, megawatt.power);
        assert_eq!(regime(&megawatt, 55.0, beyond), Regime::Window);
    }

    #[test]
    fn a_tight_focus_narrows_the_band_the_pilot_must_hold() {
        let head = Head::STOCK;
        // Metal: focused at 30 m, a few metres of drift defocuses it into dross.
        let metal = auto_settings(&head, Material::NickelIron, 30.0, head.power);
        let depth = head.rayleigh(metal.spot);
        assert!(depth < 3.0, "a metal spot holds focus over only ±{depth} m");
        let at_drift = |drift: f64| hit(&head, Material::NickelIron, &metal, &at(30.0 + drift)).regime;
        assert_eq!(at_drift(0.0), Regime::Window);
        assert_eq!(at_drift(3.0 * depth), Regime::Dross);
        assert_eq!(at_drift(-3.0 * depth), Regime::Dross, "too close defocuses too");

        // Stone: a wide spalling spot doesn't care where the pilot sits in the band.
        let stone = auto_settings(&head, Material::PgmOre, 45.0, head.power);
        for standoff in [25.0, 45.0, 70.0] {
            assert_eq!(hit(&head, Material::PgmOre, &stone, &at(standoff)).regime, Regime::Window);
        }
    }

    #[test]
    fn adaptive_focus_widens_the_metal_focal_band() {
        let stock = Head::STOCK;
        let adaptive = Head { focus_tracking: ADAPTIVE_FOCUS, ..stock };
        let metal = auto_settings(&stock, Material::NickelIron, 30.0, stock.power);
        let depth = stock.focal_depth(metal.spot, 30.0);
        assert!((1.2..1.6).contains(&depth), "stock holds metal over ±{depth} m");
        assert!((adaptive.focal_depth(metal.spot, 30.0) / depth - 4.0).abs() < 1e-9, "4× wider");

        let drift = 2.0 * depth;
        let regime = |head: &Head| hit(head, Material::NickelIron, &metal, &at(30.0 + drift)).regime;
        assert_eq!(regime(&stock), Regime::Dross, "stock: drifting 2 focal depths defocuses metal");
        assert_eq!(regime(&adaptive), Regime::Window, "adaptive focus follows the drift");

        // The pilot's bracket on the standoff tape widens with it.
        let readout = |head: Head| {
            let mut cutter = Cutter::new(head);
            cutter
                .start_kerf(ROCK, &face(Material::NickelIron), plan(&cutter, Material::NickelIron, 25.0, 0, 0))
                .unwrap();
            cutter.set_controls(metal);
            cutter.step(DT, &at(30.0), None);
            let (near, far) = cutter.readout().focal_band;
            far - near
        };
        assert!((readout(adaptive) / readout(stock) - 4.0).abs() < 1e-6);
    }

    #[test]
    fn standard_tonnes_count_a_typical_block_at_its_mass() {
        // The typical grade is what an average scanned block grades.
        let cutter = Cutter::new(Head::STOCK);
        for material in [Material::Ice, Material::NickelIron, Material::PgmOre] {
            let grades: Vec<f64> = (0..400)
                .flat_map(|seed| cutter.scan(&Face::typical(material, seed)).blocks)
                .map(|block| block.grade)
                .collect();
            let mean = grades.iter().sum::<f64>() / grades.len() as f64;
            assert!((mean - material.typical_grade()).abs() < 0.01, "{material:?}: {mean}");
        }
        let typical = Material::PgmOre.typical_grade();
        assert!((Material::PgmOre.standard_tonnes(20.0, typical) - 20.0).abs() < 1e-9);
        assert!(Material::PgmOre.standard_tonnes(20.0, 0.8) > 25.0, "a rich veined block counts for more");
    }

    #[test]
    fn the_scan_reads_the_rock_and_says_whether_the_kit_can_do_it() {
        let cutter = Cutter::new(Head::STOCK);
        let iron = Face::typical(Material::NickelIron, 3);
        let scan = cutter.scan(&iron);
        assert!((scan.resistance - 26_857.0).abs() < 1.0, "Fe-Ni e/A at 1 µm: {}", scan.resistance);
        assert_eq!(scan.kit, Verdict::Ready);
        assert_eq!(scan.blocks.len(), CANDIDATE_BLOCKS);
        assert_eq!(cutter.scan(&iron), scan, "the same face scans the same");
        for block in &scan.blocks {
            assert!((BLOCK_TONNES.0..=BLOCK_TONNES.1).contains(&block.tonnes));
            assert!(block.estimate > 0.0);
        }

        // A 2 µm head makes ice easy to bring into the window.
        let thulium = Cutter::new(Head { laser: Laser::Thulium, ..Head::STOCK });
        assert!((thulium.scan(&face(Material::Ice)).resistance - 2_204.0).abs() < 1.0);

        // A weak laser can't clear a metal kerf anywhere in the band.
        let weak = Cutter::new(Head { power: 0.02, ..Head::STOCK });
        assert_eq!(weak.scan(&iron).kit, Verdict::BeyondKit);

        // Veins make a block richer, and pull its band in to the metal cliff.
        let plain = plan(&cutter, Material::PgmOre, 20.0, 2, 0);
        let veined = plan(&cutter, Material::PgmOre, 20.0, 2, 2);
        assert!(veined.grade > plain.grade);
        assert!(veined.band.1 < plain.band.1 && veined.band.1 <= Head::STOCK.clearing_reach());
        // Cutting along cracks is quick.
        assert!(plan(&cutter, Material::PgmOre, 20.0, 4, 0).estimate < plain.estimate);
    }

    #[test]
    fn a_kerf_line_frees_the_block_away_from_the_tug() {
        let mut cutter = Cutter::new(Head::STOCK);
        let block = plan(&cutter, Material::NickelIron, 25.0, 1, 0);
        cutter.start_kerf(ROCK, &face(Material::NickelIron), block).unwrap();
        let here = at(30.0);

        // Half the cut, then park the job (the tug leaves) and pick it up again.
        let (_, first) = run(&mut cutter, &here, 30.0, |c| skilled(c, &here));
        let parked = cutter.take_job();
        assert_eq!(*cutter.job(), Job::Idle);
        cutter.resume(parked);
        let (_, second) = run(&mut cutter, &here, 120.0, |c| skilled(c, &here));
        let events: Vec<_> = first.into_iter().chain(second).collect();

        let cuts: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::SegmentCut { segment, .. } => Some(*segment),
                _ => None,
            })
            .collect();
        assert_eq!(cuts, (0..6).collect::<Vec<_>>(), "every segment once, in order");
        let Some(&Event::BlockFreed {
            rock,
            material,
            tonnes,
            grade,
            at,
            direction,
            push,
            sloppiness,
            instability,
            shattered,
        }) = freed(&events)
        else {
            panic!("no block freed")
        };
        assert_eq!((rock, material, tonnes, grade), (ROCK, Material::NickelIron, 25.0, 0.8));
        assert_eq!((at, instability, shattered), (here.target, 0.0, false));
        assert!(direction.dot(DVec3::NEG_Z) > 0.999, "the beam points away from the tug");
        // 2 s of the stock push on nickel-iron, 15 N/MW at 150 kW, on the bend.
        assert!((push - 15.0 * 0.15 * 2.0 * CUT_RATE_BEND / 1000.0).abs() < 1e-9, "push {push} kN·s");
        assert!((0.05..0.6).contains(&(push / tonnes)), "on its own it would move the block {} m/s", push / tonnes);
        assert!(sloppiness < 0.01, "a skilled cut stays in the window: {sloppiness}");
        let pushes = events.iter().filter_map(|e| match e {
            Event::Push { direction, .. } => Some(*direction),
            _ => None,
        });
        assert!(pushes.into_iter().all(|d| d.dot(here.beam()) > 0.999), "the beam pushes the rock away");
    }

    #[test]
    fn overdriving_glazes_but_never_loses_the_block() {
        let cutter = Cutter::new(Head::STOCK);
        let block = plan(&cutter, Material::PgmOre, 20.0, 2, 0);
        let here = at(40.0);

        let mut clean = cutter.clone();
        clean.start_kerf(ROCK, &face(Material::PgmOre), block.clone()).unwrap();
        let (clean_time, clean_events) = run(&mut clean, &here, 300.0, |c| skilled(c, &here));

        let mut hot = cutter.clone();
        hot.start_kerf(ROCK, &face(Material::PgmOre), block).unwrap();
        let mid = hot.auto_controls(&here).unwrap();
        hot.set_controls(Controls { sweep: mid.sweep / 20.0, ..mid });
        let (hot_time, hot_events) = run(&mut hot, &here, 600.0, |_| {});

        let glazes = hot_events.iter().filter(|e| matches!(e, Event::Glazed { .. })).count();
        assert_eq!(glazes, 6, "each segment glazes once and needs a bypass");
        assert!(hot_time > clean_time * 3.0, "overdriving is slow: {hot_time} s against {clean_time} s");
        let (clean_block, hot_block) = (freed(&clean_events).unwrap(), freed(&hot_events).unwrap());
        assert!(sloppiness_of(clean_block) < 0.01, "clean: {clean_block:?}");
        assert!(sloppiness_of(hot_block) > 0.9, "a sloppy cut, which rocks releases as a tumbler: {hot_block:?}");
    }

    #[test]
    fn the_stock_head_shatters_ice_blocks_and_a_2_micron_head_cuts_them_clean() {
        let here = at(60.0);
        let cut = |head: Head| {
            let mut cutter = Cutter::new(head);
            let block = plan(&cutter, Material::Ice, 25.0, 3, 0);
            cutter.start_kerf(ROCK, &face(Material::Ice), block).unwrap();
            let (_, events) = run(&mut cutter, &here, 300.0, |c| skilled(c, &here));
            match freed(&events) {
                Some(&Event::BlockFreed { tonnes, shattered, .. }) => (tonnes, shattered),
                other => panic!("no block freed: {other:?}"),
            }
        };
        assert_eq!(cut(Head::STOCK), (25.0 * SHATTER_YIELD, true));
        assert_eq!(cut(Head { laser: Laser::Thulium, ..Head::STOCK }), (25.0, false));
    }

    #[test]
    fn stock_cut_times_follow_the_physics() {
        // Cut energy and absorptance both follow the physics (decided 2026-11-19):
        // dark PGM ore absorbs 0.9 of the beam and metal 0.35, so ice and ore come
        // off in seconds and nickel-iron takes about a minute and a half.
        let cases = [
            (Material::Ice, 25.0, 3, 0, 35.0, 12.0..=25.0),
            (Material::NickelIron, 25.0, 1, 0, 30.0, 75.0..=100.0),
            (Material::PgmOre, 20.0, 2, 2, 40.0, 15.0..=30.0),
        ];
        for (material, tonnes, cracks, veins, standoff, expected) in cases {
            let mut cutter = Cutter::new(Head::STOCK);
            let block = plan(&cutter, material, tonnes, cracks, veins);
            let estimate = block.estimate;
            cutter.start_kerf(ROCK, &face(material), block).unwrap();
            let here = at(standoff);
            let (seconds, events) = run(&mut cutter, &here, 200.0, |c| skilled(c, &here));
            assert!(freed(&events).is_some());
            assert!(expected.contains(&seconds), "{material:?} took {seconds} s");
            assert!((seconds - estimate).abs() < 1.0, "{material:?}: the scan estimated {estimate} s");
        }
    }

    #[test]
    fn the_auto_cutter_runs_mid_band_at_sixty_percent() {
        let here = at(60.0);
        let time = |auto: bool| {
            let mut cutter = Cutter::new(Head::STOCK);
            cutter.auto = auto;
            let block = plan(&cutter, Material::Ice, 25.0, 3, 0);
            cutter.start_kerf(ROCK, &face(Material::Ice), block).unwrap();
            run(&mut cutter, &here, 300.0, |c| {
                if !c.auto {
                    skilled(c, &here)
                }
            })
            .0
        };
        let (skilled_time, auto_time) = (time(false), time(true));
        assert!((skilled_time / auto_time - AUTO_SPEED).abs() < 0.02, "{skilled_time} s against {auto_time} s");
    }

    #[test]
    fn cutting_close_fouls_more_and_the_beam_makes_heat() {
        let totals = |standoff: f64, transmission: f64, loop_heat: f64, power_cap: f64, seconds: f64| {
            let mut cutter = Cutter::new(Head::STOCK);
            cutter.start_kerf(ROCK, &face(Material::Ice), plan(&cutter, Material::Ice, 1000.0, 0, 0)).unwrap();
            let here = Conditions { transmission, loop_heat, power_cap, ..at(standoff) };
            let (_, events) = run(&mut cutter, &here, seconds, |c| skilled(c, &here));
            let (mut heat, mut fouling, mut spikes) = (0.0, 0.0, 0);
            for event in &events {
                match event {
                    Event::WasteHeat { megajoules } => heat += megajoules,
                    Event::Fouling { amount, contaminant } => {
                        assert_eq!(*contaminant, Contaminant::Frost);
                        fouling += amount;
                    }
                    Event::CurrentSpike => spikes += 1,
                    _ => {}
                }
            }
            (heat, fouling, spikes)
        };

        let (heat, near, spikes) = totals(35.0, 1.0, 0.0, 1.0, 10.0);
        let (_, far, _) = totals(70.0, 1.0, 0.0, 1.0, 10.0);
        assert!((near / far - 4.0).abs() < 0.01, "fouling goes as 1/distance²: {near} against {far}");
        let real_rate = heat / 10.0 / CUT_RATE_BEND;
        assert!((real_rate - 0.183).abs() < 0.002, "150 kW sheds about 183 kW of waste heat, got {real_rate} MW");
        assert_eq!(spikes, 0, "clean optics and a cold loop don't spike");
        let (derated, _, _) = totals(35.0, 1.0, 0.0, 0.5, 10.0);
        assert!((derated / heat - 0.5).abs() < 0.01, "maintenance's derate caps the beam, and its heat");
        let (_, _, spikes) = totals(35.0, 0.5, 0.8, 1.0, 60.0);
        assert!(spikes >= 3, "pushing power through dirty optics on a hot loop spikes: {spikes}");
    }

    /// A 25 t nickel-iron block 40 m ahead, tumbling across the line of sight.
    fn tumbling_block() -> BlockView {
        BlockView {
            id: BLOCK,
            material: Material::NickelIron,
            position: DVec3::new(0.0, 0.0, -40.0),
            spin: DVec3::new(0.0, 0.2, 0.0),
            radius: 2.0,
            tonnes: 25.0,
            despin_aim: None,
        }
    }

    /// The aim the rocks system would give, standing in for
    /// `rocks::Block::despin_aim` with the block as a solid sphere: across the
    /// line of sight on the side that turns against the spin, the lever cut
    /// short so one pulse of `impulse` doesn't overshoot. The real thing is
    /// tested against this cutter in rocks.rs (`seam_with_cutter`).
    fn rocks_aim(view: &BlockView, head: DVec3, impulse: f64) -> Option<DVec3> {
        let sight = (view.position - head).try_normalize()?;
        let across = view.spin - sight * view.spin.dot(sight);
        if across.length() < 0.2 * view.spin.length() {
            return None;
        }
        let lever = view.spin.cross(sight).try_normalize()?;
        let inertia = 0.4 * view.tonnes * view.radius * view.radius;
        Some(view.position + lever * (across.length() * inertia / impulse).min(0.8 * view.radius))
    }

    /// Despins `view` for up to `limit` seconds, standing in for the rocks
    /// system: it hands the cutter `rocks_aim` each tick, and each push moves
    /// and turns the block. `aim` sets the cutter's controls from the view,
    /// unless the auto-cutter has the seat.
    fn despin(
        cutter: &mut Cutter,
        mut view: BlockView,
        limit: f64,
        aim: impl Fn(&BlockView) -> DVec3,
    ) -> (BlockView, Vec<Event>) {
        let here = Conditions::clean(DVec3::ZERO, view.position);
        cutter.start_despin(view.id);
        let (mut t, mut velocity, mut events) = (0.0, DVec3::ZERO, Vec::new());
        while t < limit && *cutter.job() != Job::Idle {
            view.despin_aim = rocks_aim(&view, here.head, cutter.pulse_impulse(view.material, &here));
            if !cutter.auto {
                let controls =
                    Controls { firing: true, power: cutter.head.power, aim: aim(&view), ..Controls::default() };
                cutter.set_controls(controls);
            }
            for event in cutter.step(DT, &here, Some(&view)) {
                if let Event::Push { at, direction, impulse, .. } = event {
                    let (dv, dw) = push_response(&view, at, direction * impulse);
                    velocity += dv;
                    view.spin += dw;
                }
                events.push(event);
            }
            view.position += velocity * DT;
            t += DT;
        }
        (view, events)
    }

    /// The cutter's aim offset at the rocks system's aim.
    fn on_aim(view: &BlockView) -> DVec3 {
        view.despin_aim.map_or(DVec3::ZERO, |aim| aim - view.position)
    }

    #[test]
    fn off_centre_pulses_at_the_rocks_aim_stop_a_tumble() {
        for auto in [false, true] {
            let mut cutter = Cutter::new(Head::STOCK);
            cutter.auto = auto;
            let (view, events) = despin(&mut cutter, tumbling_block(), 20.0, on_aim);
            assert!(events.contains(&Event::Despun { block: BLOCK }), "auto {auto}: spin left {}", view.spin.length());
            assert!(view.spin.length() <= DESPUN_SPIN);
            assert!(view.position.z < -40.0, "the pulses also push it away: a chase for the pilot");
        }
    }

    #[test]
    fn pulses_on_the_wrong_side_spin_it_up_and_a_drifting_block_gets_away() {
        let mut cutter = Cutter::new(Head::STOCK);
        let (view, events) = despin(&mut cutter, tumbling_block(), 10.0, |v| -on_aim(v));
        assert!(view.spin.length() > 0.3, "it tumbles faster: {}", view.spin.length());
        assert!(!events.contains(&Event::Despun { block: BLOCK }));

        let far = BlockView { position: DVec3::new(0.0, 0.0, -110.0), ..tumbling_block() };
        let (_, events) = despin(&mut cutter, far, 1.0, |_| DVec3::ZERO);
        assert_eq!(events, vec![Event::OutOfReach { block: BLOCK }]);
        assert_eq!(*cutter.job(), Job::Idle, "the pilot can still chase it, but the beam can't reach");
    }

    #[test]
    fn a_shot_aimed_off_the_block_does_not_fire_and_says_so() {
        let mut cutter = Cutter::new(Head::STOCK);
        // Looking the other way: the nearest point on the line of sight is the eye.
        let (view, events) = despin(&mut cutter, tumbling_block(), 5.0, |v| -v.position);
        assert_eq!((view.spin, events), (tumbling_block().spin, vec![]), "no pulse, no push, no heat");
        assert!(cutter.off_target());

        // The corners bound the block: an aim inside them fires, one past them doesn't.
        for (miss, fires) in [(0.99, true), (1.01, false)] {
            let aim = |v: &BlockView| DVec3::X * v.radius * miss;
            let (_, events) = despin(&mut cutter, tumbling_block(), 1.0, aim);
            assert_eq!(events.iter().any(|e| matches!(e, Event::Push { .. })), fires, "aimed {miss} radii out");
            assert_eq!(cutter.off_target(), !fires);
        }
    }

    #[test]
    fn a_pulse_stops_when_the_aim_leaves_the_block() {
        let mut cutter = Cutter::new(Head::STOCK);
        let (view, here) = (tumbling_block(), at(40.0));
        cutter.start_despin(BLOCK);
        let pushes = |cutter: &mut Cutter, aim: DVec3| {
            cutter.set_controls(Controls { firing: true, power: cutter.head.power, aim, ..Controls::default() });
            cutter.step(DT, &here, Some(&view)).iter().filter(|e| matches!(e, Event::Push { .. })).count()
        };
        assert_eq!(pushes(&mut cutter, DVec3::ZERO), 1);
        assert_eq!(pushes(&mut cutter, DVec3::X * 30.0), 0);
        assert_eq!(pushes(&mut cutter, DVec3::ZERO), 0, "the next pulse waits its turn");
    }

    #[test]
    fn a_trigger_held_from_the_cut_fires_no_pulse_until_the_seat_aims() {
        let mut cutter = Cutter::new(Head::STOCK);
        cutter.set_controls(Controls { firing: true, power: 0.15, ..Controls::default() });
        cutter.start_despin(BLOCK);
        assert_eq!(cutter.step(DT, &at(40.0), Some(&tumbling_block())), vec![]);
    }

    #[test]
    fn with_no_aim_the_auto_cutter_holds_fire_until_the_pilot_moves_round() {
        // Spinning about the line of sight: no pulse from here can slow it.
        let mut cutter = Cutter::new(Head::STOCK);
        cutter.auto = true;
        let axial = BlockView { spin: DVec3::new(0.0, 0.0, 0.2), ..tumbling_block() };
        let (view, events) = despin(&mut cutter, axial, 5.0, on_aim);
        assert!(!events.iter().any(|e| matches!(e, Event::Push { .. })), "no wasted pulses");
        assert_eq!(view.spin, axial.spin);
        let r = cutter.readout();
        assert_eq!((r.mode, r.aim), (Mode::Despin, None), "the readout says to move round");
        assert!((r.axial_spin - 0.2).abs() < 1e-9);
    }

    /// Crazes for up to `limit` seconds, dwelling `dwell` seconds per cell in
    /// the order `cells` gives, round and round, until `until` of the face is
    /// loose or the face reports itself. Returns the seconds taken and every event.
    fn craze(cutter: &mut Cutter, cells: &[(usize, usize)], dwell: f64, limit: f64, until: f64) -> (f64, Vec<Event>) {
        let here = at(50.0);
        let (mut t, mut events) = (0.0, Vec::new());
        while t < limit && matches!(cutter.job(), Job::Crazing(c) if c.loose_share() < until) {
            let cell = cells[(t / dwell) as usize % cells.len()];
            cutter.set_controls(Controls { firing: true, power: cutter.head.power, cell, ..Controls::default() });
            events.extend(cutter.step(DT, &here, None));
            t += DT;
        }
        (t, events)
    }

    fn checkerboard() -> Vec<(usize, usize)> {
        (0..GRID).flat_map(|r| (0..GRID).map(move |c| (r, c))).filter(|(r, c)| (r + c) % 2 == 0).collect()
    }

    fn cracked(events: &[Event]) -> Option<&Event> {
        events.iter().find(|e| matches!(e, Event::FaceCracked { .. }))
    }

    #[test]
    fn crazing_cracks_an_ice_face_and_the_cutter_calls_it_done() {
        let mut cutter = Cutter::new(Head::STOCK);
        cutter.start_crazing(ROCK, &face(Material::Ice)).unwrap();
        assert_eq!(cutter.finish(), Err(Refusal::NotCracked), "nothing loose yet");
        let (seconds, events) = craze(&mut cutter, &checkerboard(), 2.0, 120.0, FACE_CRACKED_SHARE);
        assert!(seconds < 75.0, "a checkerboard of 2 s pulses took {seconds} s");
        assert_eq!(cracked(&events), None, "it waits for the cutter's call");
        assert!(!events.iter().any(|e| matches!(e, Event::Ejecta { .. })), "no pockets, no bursts");
        assert!(cutter.readout().progress >= FACE_CRACKED_SHARE, "the gauge shows the loose share");

        let Ok(Event::FaceCracked { rock, at: spot, area, loose, cells, burst }) = cutter.finish() else {
            panic!("the face counts at 75% loose")
        };
        assert_eq!((rock, spot, area, burst), (ROCK, at(50.0).target, 400.0, 0));
        assert_eq!(f64::from(cells.iter().map(|row| row.count_ones()).sum::<u32>()) / 64.0, loose);
        assert!((FACE_CRACKED_SHARE..0.85).contains(&loose), "loose {loose}");
        assert_eq!(*cutter.job(), Job::Idle);
        assert_eq!(cutter.finish(), Err(Refusal::NothingToFinish));

        let iron = cutter.start_crazing(ROCK, &face(Material::NickelIron));
        assert_eq!(iron, Err(Refusal::WontCraze), "ductile metal won't craze");
    }

    #[test]
    fn crazing_on_loosens_more_until_the_whole_face_reports_itself() {
        let mut cutter = Cutter::new(Head::STOCK);
        cutter.start_crazing(ROCK, &face(Material::Ice)).unwrap();
        let (to_count, _) = craze(&mut cutter, &checkerboard(), 2.0, 600.0, FACE_CRACKED_SHARE);
        let (more, events) = craze(&mut cutter, &checkerboard(), 2.0, 600.0, 1.0);
        let Some(&Event::FaceCracked { loose, burst, .. }) = cracked(&events) else {
            panic!("no report after {more} s more; loose {:?}", cutter.readout().progress)
        };
        assert_eq!((loose, burst), (1.0, 0), "every cell loose");
        assert!(more > to_count * 0.2, "the last quarter costs beam time: {to_count} s, then {more} s");
    }

    #[test]
    fn the_auto_crazer_runs_at_about_sixty_percent_and_stops_at_85() {
        let mut skilled = Cutter::new(Head::STOCK);
        skilled.start_crazing(ROCK, &face(Material::Ice)).unwrap();
        let (skilled_time, _) = craze(&mut skilled, &checkerboard(), 2.0, 600.0, AUTO_CRAZE_LOOSE);
        let Ok(Event::FaceCracked { loose: skilled_loose, .. }) = skilled.finish() else { panic!("not cracked") };

        let mut auto = Cutter::new(Head::STOCK);
        auto.auto = true;
        auto.start_crazing(ROCK, &face(Material::Ice)).unwrap();
        let (auto_time, events) = run(&mut auto, &at(50.0), 600.0, |_| {});
        let Some(&Event::FaceCracked { loose, .. }) = cracked(&events) else {
            panic!("the auto-crazer never finished")
        };
        assert_eq!(loose, skilled_loose, "both stop at the first share past 85%");
        let pace = skilled_time / auto_time;
        assert!((pace - AUTO_SPEED).abs() < 0.05, "pace {pace}: {skilled_time} s against {auto_time} s");
    }

    /// Every head the shop can put on a tug.
    fn outfits() -> impl Iterator<Item = (Head, Vec<Laser>)> {
        [0.15, 0.4, 1.0].into_iter().flat_map(|power| {
            [false, true].into_iter().flat_map(move |pulsed| {
                [vec![], vec![Laser::Thulium]].map(|rack| (Head { power, pulsed, ..Head::STOCK }, rack))
            })
        })
    }

    #[test]
    fn each_job_fits_the_head_its_material_absorbs_best() {
        let mut cutter = Cutter::new(Head::STOCK);
        cutter.fit_out(Head { power: 0.4, ..Head::STOCK }, vec![Laser::Thulium]);
        let start = |cutter: &mut Cutter, material| {
            let face = face(material);
            let plan = cutter.scan(&face).blocks.remove(0);
            cutter.start_kerf(ROCK, &face, plan).unwrap();
            cutter.head
        };
        for (material, laser) in [
            (Material::Ice, Laser::Thulium),
            (Material::NickelIron, Laser::Ytterbium),
            (Material::PgmOre, Laser::Ytterbium),
        ] {
            assert_eq!(start(&mut cutter, material), Head { power: 0.4, laser, ..Head::STOCK }, "{material:?}");
        }
    }

    #[test]
    fn the_auto_cutter_holds_the_window_with_every_head_the_shop_sells() {
        for (head, rack) in outfits() {
            for material in [Material::Ice, Material::NickelIron, Material::PgmOre] {
                let mut cutter = Cutter::new(Head::STOCK);
                cutter.auto = true;
                cutter.fit_out(head, rack.clone());
                let face = face(material);
                let scan = cutter.scan(&face);
                assert_eq!(scan.kit, Verdict::Ready, "{head:?} on {material:?}");
                let plan = scan.blocks[0].clone();
                let standoff = (plan.band.0 + plan.band.1) / 2.0;
                cutter.start_kerf(ROCK, &face, plan).unwrap();
                let (_, events) = run(&mut cutter, &at(standoff), 600.0, |_| {});
                let freed = events.iter().find_map(|e| match e {
                    Event::BlockFreed { sloppiness, .. } => Some(*sloppiness),
                    _ => None,
                });
                assert!(freed.is_some_and(|s| s < 1e-9), "{head:?}, {rack:?} on {material:?}: {freed:?}");
            }
        }
    }

    #[test]
    fn the_auto_crazer_finishes_on_whatever_beam_the_tug_can_give() {
        for (power_cap, transmission) in [(1.0, 1.0), (1.0, 0.8), (0.7, 1.0), (0.6, 0.9), (0.45, 1.0), (0.35, 0.9)] {
            let mut cutter = Cutter::new(Head::STOCK);
            cutter.auto = true;
            cutter.start_crazing(ROCK, &face(Material::Ice)).unwrap();
            let weak = Conditions { power_cap, transmission, ..at(50.0) };
            let (seconds, events) = run(&mut cutter, &weak, 1200.0, |_| {});
            assert!(
                cracked(&events).is_some(),
                "cap {power_cap}, optics {transmission}: not cracked in {seconds:.0} s"
            );
            // A weaker beam takes longer, but never more than its heat accounts for.
            let share: f64 = power_cap * transmission;
            assert!((90.0..95.0 / share.powi(2)).contains(&seconds), "{seconds:.0} s with {share:.2} of the beam");
        }
    }

    #[test]
    fn crazing_too_fast_only_warms_the_face_and_a_pocket_bursts() {
        // A raster at a tenth of a second per cell never lets a gradient build.
        let raster: Vec<_> = (0..GRID).flat_map(|r| (0..GRID).map(move |c| (r, c))).collect();
        let mut cutter = Cutter::new(Head::STOCK);
        cutter.start_crazing(ROCK, &face(Material::Ice)).unwrap();
        let (_, events) = craze(&mut cutter, &raster, 0.1, 120.0, 1.0);
        assert_eq!(cracked(&events), None);
        let Job::Crazing(crazing) = cutter.job() else { panic!("still crazing") };
        assert_eq!(crazing.cracks().count(), 0, "heat soak: warm ice, no cracks");

        // The scan shows the pockets; dwell on one and it bursts, which the face's report counts.
        let mut cutter = Cutter::new(Head::STOCK);
        cutter.start_crazing(ROCK, &Face { instability: 1.0, ..face(Material::Ice) }).unwrap();
        let Job::Crazing(crazing) = cutter.job() else { panic!("crazing") };
        let pocket = raster.iter().copied().find(|&(r, c)| crazing.pocket(r, c)).expect("a pocket somewhere");
        let (_, events) = craze(&mut cutter, &[pocket], 30.0, 20.0, 1.0);
        assert!(events.contains(&Event::Ejecta { kind: EjectaKind::SteamBurst, speed: 40.0 }));
        let Job::Crazing(crazing) = cutter.job() else { panic!("crazing") };
        assert_eq!(crazing.burst, 1);
    }
}
