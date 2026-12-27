//! The campaign: the voyage from Earth through five belt stops to Titan, and
//! what the expedition carries between them.
//!
//! Each stage is one stop. The crew works the swarm until the Meridian leaves
//! on its departure burn; the burn window draft runs the stop itself (the
//! waits, the votes and the board). This module owns everything around the
//! stops: the stage table and the plan each stop starts from (its floors,
//! targets and swarm), the ledger (stock, gaps, spares, the shield loan, the
//! voyage clock and the history), research and the upgrade shop, what leaving
//! below a target costs, the mission projection, saves, and the ending, where
//! the final ledger becomes the colony's starting kit.
//!
//! It is a small state machine. `Shop` (briefing and upgrades) →
//! `begin_stage` → `Stage` → `depart` → `Shop` again, by way of `Choosing`
//! when the water line came up short of its target, until the Meridian has
//! `Arrived` at Titan or the expedition has `Ended`. Everything is plain data
//! and deterministic: no I/O, no wall clock, no randomness. Saves are JSON
//! strings; where they live is the server's business.
//!
//! The voyage runs to fixed arrival dates (about 6.6 years). Days spent at a
//! stop come off the next leg, which is what the water line's rise prices;
//! only the long way round adds days.
//!
//! Improvements come in two tiers. Research (know-how: fabrication tiers,
//! laser modes, drive tuning) costs in-world days, worked one project at a
//! time from a queue the crew sets. Shop upgrades (hardware) cost banked stock
//! and spares. Days pass only on the legs and in the waits the crew votes
//! for, so the research done by a stop is fixed by the arrival dates, plus
//! any long way round, less any hurry.
//!
//! Units: water in kilotonnes (the harvesters' scale), everything else in
//! standard tonnes, days on the voyage clock. A standard tonne is a hauled
//! tonne × its grade ÷ the material's typical grade, so a rich block counts
//! for more and the targets keep their old numbers at a typical grade. The
//! world does that conversion. Carbon and nitrogen count hauled feedstock
//! tonnes, and clean ice the tugs haul counts toward water (t → kt).
//!
//! Co-op: anyone can buy an upgrade or queue research, and the campaign
//! records who did. Starting a
//! stage, the failure choice and aborting are unanimous votes of the connected
//! players (a solo player decides alone); the world counts the votes and calls
//! this module once they're in.
//!
//! Design note: docs/design/systems/campaign.md.
//!
//! The world runs the stage plan, the departure, the shop, research, spares
//! and saves (world/shop.rs and world/window.rs), with the mid belt's own
//! prices (mid_belt.rs). The projection, the hurry, lost tugs, the final leg
//! and the ending wait for the stops after stage 2, so nothing outside this
//! module's tests calls them.
#![allow(dead_code)] // The projection, the hurry, lost tugs, the final leg and the ending have no caller yet.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Add, AddAssign, Index, IndexMut, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

pub use crate::protocol::{CrewSlot, Line, ResearchId, Spare, Spares, Standing, UpgradeId};

/// Bumped when a change to the campaign state would break old saves.
pub const SAVE_VERSION: u32 = 4;

// The voyage.
/// Earth to the inner belt, before the first stage: 11.3 km/s in 300 days.
const EARTH_LEG_DAYS: f64 = 300.0;
const DAYS_PER_YEAR: f64 = 365.25;

// The water line.
/// How the water a leg needs grows with lateness. One fit covers every leg:
/// R(x) ≈ R₀(1 + 0.93x + 2.3x²), with x = days late ÷ the leg's flight time.
/// Good to about 5% up to x = 0.5 (time-gate note: a Lambert solver with the
/// arrival date fixed, normalised across four legs).
const LATE_LINEAR: f64 = 0.93;
const LATE_QUADRATIC: f64 = 2.3;

// The swarm.
/// How much wider each swarm is at its window's close than at window day 0
/// (decided 2026-11-19). Each stop's drift is set from it, so a wait costs
/// about the same share of reach at every stage.
pub const CLOSE_SPREAD: f64 = 2.7;
/// Hurrying can't arrive before the swarm is this wide, as a share of its
/// size at window day 0: halfway from the break-up to the window's opening.
/// Earlier, the fragments are still a tight rubble cloud. Tuning.
const MIN_ARRIVAL_SPREAD: f64 = 0.5;

// Floors.
/// Metal, ore, carbon and nitrogen floors as a share of the stop's base
/// target. Tuning.
pub const FLOOR_SHARE: f64 = 0.6;

// The radiation jacket: static water around the habitat drums.
/// About 6 t/m² over 30,600 m² of hull (mothership note).
const JACKET_KT: f64 = 180.0;
/// Loans can't take the jacket below this: about 4.9 t/m², just above the
/// 1970s studies' 4.5 t/m² that the mothership note calls too thin. Tuning.
const JACKET_FLOOR_KT: f64 = 150.0;
/// The most one shield loan can take (decided 2026-11-19: cap the loan, so
/// water's floor bites at every stop). Draining more of the jacket at once
/// would leave a thin band over the habitat for the whole leg. With it, the
/// water floor is R₀ less 10 kt: 9.6 kt at the mid belt, 16.4 at the outer
/// belt, 19.4 at the Hildas and 30.5 at the Trojans. Tuning.
pub const MAX_LOAN_KT: f64 = 10.0;

// Arriving late.
/// The long way round is offered only if it reaches the next stop with at
/// least this many days of its window left. Not a softening: later than that,
/// the Meridian would arrive after the next window had closed.
const MIN_WINDOW_LEFT_DAYS: f64 = 1.0;

// What an open gap degrades (core-loop §7). Tuning.
/// Radiator panels out while a nickel-iron gap is open: one of maintenance's three.
const GAP_PANELS_DOWN: u32 = 1;
/// Refinery throughput while a PGM ore gap is open: catalyst runs low.
const GAP_REFINERY_SCALE: f64 = 0.75;
/// Upgrade prices in metal, ore and carbon while a carbon gap is open:
/// slower refining and fabrication waste more stock.
const GAP_FABRICATION_COST: f64 = 1.25;

/// The refinery's share of its rate with `ore_owed` t of platinum ore open.
pub fn refinery_share(ore_owed: f64) -> f64 {
    if ore_owed > MET_EPSILON { GAP_REFINERY_SCALE } else { 1.0 }
}

// The mission projection.
/// A stop is comfortable when its best case clears the water target by at
/// least this share of it. The best case keeps the refinery fed every day,
/// which real drones only manage while there are cracked faces close in, so
/// the margin stands for the faces running dry. Tuning.
const COMFORT_MARGIN: f64 = 0.25;

// What the Meridian carries from Earth.
/// The finite stock of parts the belt can't make. Tuning: the shop alone needs
/// 3 / 5 / 1, and maintenance draws crystals and electronics from the same
/// stock, so buying everything leaves one electronics spare for repairs.
/// Nothing but drive thrust uses a superconductor.
const STARTING_SPARES: Spares = Spares { laser_crystals: 3, electronics: 6, superconductors: 1 };
/// What the Meridian's workshop can strip out of her own equipment over the
/// whole voyage, for a crew that has run out: a last resort at a painful
/// price. Tuning.
const SALVAGE: Spares = Spares { laser_crystals: 2, electronics: 4, superconductors: 0 };
/// Spare tug hulls in the bay. Tuning.
const SPARE_TUGS: u32 = 2;
/// t of nickel-iron to fit out a spare hull when a tug is lost. Tuning.
const TUG_REPLACEMENT_IRON: f64 = 60.0;

// The final leg.
/// kt to leave the Trojans when the capture at Titan burns jacket water instead
/// of tank water: departure only (time-gate note, "Stage 5").
const SHIELD_CAPTURE_WATER: f64 = 15.0;
/// kt of jacket that capture burns, on the 15 km/s profile. Titan's air
/// (about 110 t/m²) takes over the shielding.
const SHIELD_CAPTURE_SPEND: f64 = 22.0;
/// kt to leave the Trojans for a ring orbit: about 4 km/s more than Titan's
/// orbit, so 19 km/s: 250 kt × (e^0.19 − 1) [C]. The other 9 of the rings'
/// 13 km/s is the climb to Titan, paid at the rings.
const RINGS_ROUTE_WATER: f64 = 52.3;

/// kg of platinum-group metal per tonne of PGM ore: about 50 ppm, so 240 t of
/// ore refines to about 12 kg (asteroid-resources note).
const PGM_KG_PER_TONNE: f64 = 0.05;

/// Shortfalls smaller than this count as met: float noise, not tonnes.
const MET_EPSILON: f64 = 1e-6;

/// An amount on each line: a stock, a target, a floor, a gap or a cost. The
/// one stock type: the burn window uses it too.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lines {
    /// kt. Clean ice the tugs haul counts here, at 1 kt per 1,000 t.
    pub water: f64,
    /// Standard tonnes, for repairs: radiators, bumpers, hull.
    pub nickel_iron: f64,
    /// Standard tonnes of ore (about 50 ppm metal at a typical grade), for refinery catalysts.
    pub pgm_ore: f64,
    /// t of carbon-bearing feedstock (carbonaceous rubble), as hauled.
    pub carbon: f64,
    /// t of nitrogen-bearing feedstock (ammonia ice), as hauled.
    pub nitrogen: f64,
}

impl Lines {
    pub const ZERO: Lines = Lines { water: 0.0, nickel_iron: 0.0, pgm_ore: 0.0, carbon: 0.0, nitrogen: 0.0 };

    fn zip(self, other: Lines, f: impl Fn(f64, f64) -> f64) -> Lines {
        Lines {
            water: f(self.water, other.water),
            nickel_iron: f(self.nickel_iron, other.nickel_iron),
            pgm_ore: f(self.pgm_ore, other.pgm_ore),
            carbon: f(self.carbon, other.carbon),
            nitrogen: f(self.nitrogen, other.nitrogen),
        }
    }

    /// Each line floored at zero: the surplus half of a balance.
    pub fn positive(self) -> Lines {
        self.zip(Lines::ZERO, f64::max)
    }

    pub fn is_valid(&self) -> bool {
        Line::ALL.iter().all(|&line| self[line].is_finite() && self[line] >= 0.0)
    }
}

impl Index<Line> for Lines {
    type Output = f64;
    fn index(&self, line: Line) -> &f64 {
        match line {
            Line::Water => &self.water,
            Line::NickelIron => &self.nickel_iron,
            Line::PgmOre => &self.pgm_ore,
            Line::Carbon => &self.carbon,
            Line::Nitrogen => &self.nitrogen,
        }
    }
}

impl IndexMut<Line> for Lines {
    fn index_mut(&mut self, line: Line) -> &mut f64 {
        match line {
            Line::Water => &mut self.water,
            Line::NickelIron => &mut self.nickel_iron,
            Line::PgmOre => &mut self.pgm_ore,
            Line::Carbon => &mut self.carbon,
            Line::Nitrogen => &mut self.nitrogen,
        }
    }
}

impl Add for Lines {
    type Output = Lines;
    fn add(self, other: Lines) -> Lines {
        self.zip(other, |a, b| a + b)
    }
}

impl Sub for Lines {
    type Output = Lines;
    fn sub(self, other: Lines) -> Lines {
        self.zip(other, |a, b| a - b)
    }
}

impl Neg for Lines {
    type Output = Lines;
    fn neg(self) -> Lines {
        Lines::ZERO - self
    }
}

impl AddAssign for Lines {
    fn add_assign(&mut self, other: Lines) {
        *self = *self + other;
    }
}

impl SubAssign for Lines {
    fn sub_assign(&mut self, other: Lines) {
        *self = *self - other;
    }
}

impl Spare {
    pub const ALL: [Spare; 3] = [Spare::LaserCrystal, Spare::Electronics, Spare::Superconductor];

    /// What the Meridian's workshop asks for one of her own.
    pub fn strip_price(self) -> Lines {
        SPARE_PRICES[self as usize]
    }
}

impl Spares {
    pub const NONE: Spares = Spares { laser_crystals: 0, electronics: 0, superconductors: 0 };
}

impl Index<Spare> for Spares {
    type Output = u32;
    fn index(&self, spare: Spare) -> &u32 {
        match spare {
            Spare::LaserCrystal => &self.laser_crystals,
            Spare::Electronics => &self.electronics,
            Spare::Superconductor => &self.superconductors,
        }
    }
}

impl IndexMut<Spare> for Spares {
    fn index_mut(&mut self, spare: Spare) -> &mut u32 {
        match spare {
            Spare::LaserCrystal => &mut self.laser_crystals,
            Spare::Electronics => &mut self.electronics,
            Spare::Superconductor => &mut self.superconductors,
        }
    }
}

/// The stops, in route order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StageId {
    InnerBelt,
    MidBelt,
    OuterBelt,
    Hildas,
    Trojans,
    /// Optional, between the Trojans and Titan.
    SaturnRings,
}

impl StageId {
    pub const ALL: [StageId; 6] = [
        StageId::InnerBelt,
        StageId::MidBelt,
        StageId::OuterBelt,
        StageId::Hildas,
        StageId::Trojans,
        StageId::SaturnRings,
    ];

    pub fn info(self) -> &'static Stage {
        &STAGES[self as usize]
    }

    /// 1 to 6, as the design numbers them.
    pub fn number(self) -> u32 {
        self as u32 + 1
    }

    /// Voyage day this stop's window opens, its fixed arrival date: the leg
    /// from Earth plus every leg before it on the route.
    pub fn window_opens(self) -> f64 {
        EARTH_LEG_DAYS + StageId::ALL.iter().take_while(|&&s| s != self).map(|s| s.info().next_leg_days).sum::<f64>()
    }
}

/// Something the briefing can point at: a research project or a shop upgrade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Research(ResearchId),
    Upgrade(UpgradeId),
}

/// One stop's fixed facts. Upgrades, gaps and late arrivals adjust them in
/// the `StagePlan` the stage actually starts from.
#[derive(Debug)]
pub struct Stage {
    pub id: StageId,
    pub name: &'static str,
    pub distance_au: f64,
    /// What the swarm is.
    pub content: &'static str,
    /// What makes it hard: the briefing line that names the problem.
    pub problem: &'static str,
    /// Research and upgrades that answer the problem, for the briefing to point at.
    pub answered_by: &'static [Answer],
    /// The lines on the departure board here.
    pub lines: &'static [Line],
    /// Clean-cut, carbon and nitrogen targets, standard t: the old minimums.
    /// Water's target is R(x) from `water_open`.
    pub targets: Lines,
    /// kt of water to leave on window day 0 (R₀): the next leg's rocket
    /// equation, 250 kt × (e^(Δv/vₑ) − 1) at vₑ 100 km/s.
    pub water_open: f64,
    /// kt already in the tanks on arrival, beyond what the ledger carries.
    pub water_aboard: f64,
    pub window_days: f64,
    /// Flight time of the next leg, days: x = days late ÷ this.
    pub next_leg_days: f64,
    /// The crew can wait here. Stage 1 has no drones, so no waiting.
    pub waits: bool,
    pub optional: bool,
}

impl Stage {
    /// Sunlight as a share of Earth's.
    pub fn sunlight(&self) -> f64 {
        1.0 / (self.distance_au * self.distance_au)
    }

    /// How fast the swarm spreads, as a share of its window-day-0 size per
    /// day: it reaches CLOSE_SPREAD at the close of the stock window. A drive
    /// upgrade moves the close, not the swarm.
    pub fn spread_per_day(&self) -> f64 {
        (CLOSE_SPREAD - 1.0) / self.window_days
    }

    /// Days since the swarm broke up, at window day 0: the age the briefing
    /// gives. Spread grows linearly from nothing at the break-up.
    pub fn swarm_age_days(&self) -> f64 {
        1.0 / self.spread_per_day()
    }
}

/// The stage table: core-loop §1 and §8. Clean-cut, carbon and nitrogen
/// targets are tuning values, except stage 2's 900 / 240 t, which are today's
/// quotas.
const STAGES: [Stage; 6] = [
    Stage {
        id: StageId::InnerBelt,
        name: "Inner belt",
        distance_au: 2.3,
        content: "Tutorial: clean cuts only. Dry stony rock with metal grains and little ice.",
        problem: "Learn the cut and the board. The first hop's water came from cislunar space and is already aboard. Queue research for the leg ahead: machining unlocks most of the shop.",
        answered_by: &[Answer::Research(ResearchId::Machining)],
        lines: &[Line::Water, Line::NickelIron, Line::PgmOre],
        targets: Lines { nickel_iron: 700.0, pgm_ore: 160.0, ..Lines::ZERO },
        water_open: 19.3,
        // Covers the target at the close (26.6 kt), so the line is always met.
        water_aboard: 27.0,
        window_days: 45.0,
        next_leg_days: 180.0,
        waits: false,
        optional: false,
    },
    Stage {
        id: StageId::MidBelt,
        name: "Mid belt",
        distance_au: 2.7,
        content: "Today's level 1: stony and icy rock with metal-rich fragments. Ice faces start.",
        problem: "The water line starts. A hold can't move kilotonnes: crack ice faces and wait while the drones work them.",
        answered_by: &[
            Answer::Upgrade(UpgradeId::Refinery1),
            Answer::Upgrade(UpgradeId::DroneFlight),
            Answer::Upgrade(UpgradeId::Head2um),
        ],
        lines: &[Line::Water, Line::NickelIron, Line::PgmOre],
        targets: Lines { nickel_iron: 900.0, pgm_ore: 240.0, ..Lines::ZERO },
        water_open: 19.6,
        water_aboard: 0.0,
        window_days: 60.0,
        next_leg_days: 180.0,
        waits: true,
        optional: false,
    },
    Stage {
        id: StageId::OuterBelt,
        name: "Outer belt",
        distance_au: 3.1,
        content: "Carbonaceous rubble: hydrated clays, carbon and salts, with frost on fresh faces.",
        problem: "Loose rubble, sticky dust and a carbon line of hauled feedstock. The next leg is ten months.",
        answered_by: &[
            Answer::Upgrade(UpgradeId::VolatilesStill),
            Answer::Upgrade(UpgradeId::CatchNet),
            Answer::Upgrade(UpgradeId::Optics),
            Answer::Upgrade(UpgradeId::TugTankage),
        ],
        lines: &[Line::Water, Line::NickelIron, Line::PgmOre, Line::Carbon],
        targets: Lines { nickel_iron: 1000.0, pgm_ore: 240.0, carbon: 300.0, ..Lines::ZERO },
        water_open: 26.4,
        water_aboard: 0.0,
        window_days: 90.0,
        next_leg_days: 300.0,
        waits: true,
        optional: false,
    },
    Stage {
        id: StageId::Hildas,
        name: "Hildas",
        distance_au: 4.0,
        content: "Dark red, volatile-rich rubble locked in resonance with Jupiter.",
        problem: "Dark and cold. Nitrogen comes from ammonia ice, which outgasses out of an open hold.",
        answered_by: &[
            Answer::Upgrade(UpgradeId::Floodlights),
            Answer::Upgrade(UpgradeId::SealedHold),
            Answer::Upgrade(UpgradeId::Cutter400),
            Answer::Research(ResearchId::AdaptiveFocus),
        ],
        lines: &Line::ALL,
        targets: Lines { nickel_iron: 1100.0, pgm_ore: 300.0, carbon: 300.0, nitrogen: 200.0, ..Lines::ZERO },
        water_open: 29.4,
        water_aboard: 0.0,
        window_days: 110.0,
        next_leg_days: 365.0,
        waits: true,
        optional: false,
    },
    Stage {
        id: StageId::Trojans,
        name: "Jupiter Trojans",
        distance_au: 5.2,
        content: "The darkest, most volatile-rich swarm, 60° ahead of Jupiter.",
        problem: "Near-dark, metal brittle with cold, radiation, and the voyage's biggest water line for the three-year fall to Saturn.",
        answered_by: &[
            Answer::Research(ResearchId::DriveTuning),
            Answer::Upgrade(UpgradeId::Refinery2),
            Answer::Upgrade(UpgradeId::Cutter1000),
            Answer::Upgrade(UpgradeId::HeatSink),
            Answer::Research(ResearchId::PulsedMode),
            Answer::Upgrade(UpgradeId::CabShielding),
        ],
        lines: &Line::ALL,
        targets: Lines { nickel_iron: 1200.0, pgm_ore: 300.0, carbon: 400.0, nitrogen: 300.0, ..Lines::ZERO },
        // 15 km/s to Titan with a low-thrust capture and a few Titan flybys.
        water_open: 40.5,
        water_aboard: 0.0,
        window_days: 120.0,
        next_leg_days: 1096.0,
        waits: true,
        optional: false,
    },
    Stage {
        id: StageId::SaturnRings,
        name: "Saturn's rings",
        distance_au: 9.55,
        content: "Optional. Over 90% water ice, bright everywhere, deep in Saturn's gravity well.",
        problem: "Saturn's inner radiation belt, and a 9 km/s climb to Titan.",
        answered_by: &[
            Answer::Research(ResearchId::DriveTuning),
            Answer::Upgrade(UpgradeId::DriveThrust),
            Answer::Upgrade(UpgradeId::CatchNet),
            Answer::Upgrade(UpgradeId::CabShielding),
        ],
        lines: &[Line::Water],
        targets: Lines::ZERO,
        // 9 km/s: 250 kt × (e^0.09 − 1) [C].
        water_open: 23.5,
        water_aboard: 0.0,
        // Window and leg are tuning: R(x) was fitted to belt hops, not a climb inside Saturn's system.
        window_days: 60.0,
        next_leg_days: 120.0,
        waits: true,
        optional: true,
    },
];

/// Which part of the expedition an upgrade fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Both tugs.
    Tug,
    Meridian,
}

/// Laser heads beyond the stock 1 µm one, which is always in the rack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    /// Clean kerfs in ice.
    Micron2,
    /// Maximum push on volatiles (fictional at MW scale).
    Micron3,
}

impl UpgradeId {
    pub const ALL: [UpgradeId; 17] = [
        UpgradeId::Cutter400,
        UpgradeId::Cutter1000,
        UpgradeId::Head2um,
        UpgradeId::Head3um,
        UpgradeId::Optics,
        UpgradeId::HeatSink,
        UpgradeId::CatchNet,
        UpgradeId::SealedHold,
        UpgradeId::Floodlights,
        UpgradeId::CabShielding,
        UpgradeId::TugTankage,
        UpgradeId::VolatilesStill,
        UpgradeId::Refinery1,
        UpgradeId::Refinery2,
        UpgradeId::DroneFlight,
        UpgradeId::DriveThrust,
        UpgradeId::ShieldJacket,
    ];

    pub fn info(self) -> &'static Upgrade {
        &UPGRADES[self as usize]
    }
}

/// What an upgrade spends: banked stock and spares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    pub lines: Lines,
    pub spares: Spares,
}

/// One parameter change that other systems read through `Loadout`, from an
/// upgrade or a research project. Levels keep the best, scales multiply and
/// amounts add, so the order they're applied in doesn't matter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    /// Sets beam power, kW.
    CutterPower(f64),
    /// Multiplies the lasers' wall-plug efficiency: the cutter's `Head::diodes`.
    Diodes(f64),
    /// Adds a head to the rack.
    Head(Head),
    /// Pulsed rather than continuous beam: the cutter's `Head::pulsed`.
    Pulsed,
    /// The head refocuses itself on the range to the face.
    AdaptiveFocus,
    /// Adds t to each tug's dry mass.
    TugMass(f64),
    /// Multiplies how fast the optics foul.
    Fouling(f64),
    /// Multiplies the share of time the beam can fire.
    BeamDuty(f64),
    /// Multiplies the stock heat sink (maintenance's `Fit`).
    SinkScale(f64),
    /// Multiplies the stock radiators (maintenance's `Fit`).
    RadiatorScale(f64),
    /// Sets the fastest catch, m/s.
    CatchSpeed(f64),
    SealedHold,
    /// Multiplies hold capacity.
    HoldCapacity(f64),
    /// Adds floodlights that draw this many kW from the cutter's budget.
    Floodlights(f64),
    /// Sets lidar and assay range, m.
    ScanRange(f64),
    /// Multiplies the crew's dose and radiation-hit electronics faults.
    Radiation(f64),
    /// Multiplies the tug's propellant capacity.
    PropellantScale(f64),
    /// Multiplies the tug engine's exhaust speed.
    ExhaustScale(f64),
    /// Sets the fabrication tier.
    FabricationTier(u8),
    VolatilesStill,
    /// Adds kt/day of refinery throughput (negative takes some).
    Refinery(f64),
    /// Adds harvester drones to the stock fleet.
    Drones(u32),
    /// Adds this share of the base PGM ore target at every later stop.
    PgmTarget(f64),
    /// Multiplies the water every leg needs.
    WaterPerLeg(f64),
    /// Multiplies every window's length.
    Window(f64),
    /// Adds kt to the radiation jacket.
    Jacket(f64),
}

/// One upgrade in the shop.
#[derive(Debug)]
pub struct Upgrade {
    pub id: UpgradeId,
    pub name: &'static str,
    pub part: Part,
    pub summary: &'static str,
    /// The honest cost beyond the price.
    pub trade_off: &'static str,
    pub cost: Cost,
    /// Upgrades that must be owned first.
    pub requires: &'static [UpgradeId],
    /// Research that must be known first.
    pub research: &'static [ResearchId],
    pub effects: &'static [Effect],
}

/// Every price in the shop, in one table: what each upgrade costs for both
/// tugs, in [`UpgradeId`]'s order. The amounts suit the stage table's targets.
/// A stop on smaller ones charges a share of them (mid_belt.rs).
///
/// Drone flight and the refinery upgrades cost water where the first table
/// asked for platinum ore: a crew that meets its targets has water over and
/// hardly any ore, and the melters' catalyst already raises the ore targets.
#[rustfmt::skip]
const PRICES: [Cost; 17] = [
    //                water kt, nickel-iron t, platinum ore t, carbon t, [crystals, electronics, superconductors]
    /* Cutter400      */ cost( 0.0, 160.0, 35.0,  0.0, [0, 1, 0]),
    /* Cutter1000     */ cost( 0.0, 240.0, 70.0,  0.0, [0, 2, 0]),
    /* Head2um        */ cost( 0.0,  50.0, 45.0,  0.0, [1, 0, 0]),
    /* Head3um        */ cost( 0.0,  60.0, 60.0,  0.0, [2, 0, 0]),
    /* Optics         */ cost( 0.0,  40.0, 35.0,  0.0, [0, 0, 0]),
    /* HeatSink       */ cost( 0.0, 180.0, 15.0,  0.0, [0, 0, 0]),
    /* CatchNet       */ cost( 0.0,  90.0,  0.0,  0.0, [0, 0, 0]),
    /* SealedHold     */ cost( 0.0,  70.0,  0.0, 30.0, [0, 0, 0]),
    /* Floodlights    */ cost( 0.0,  40.0, 20.0,  0.0, [0, 1, 0]),
    /* CabShielding   */ cost( 0.0,  60.0,  0.0, 40.0, [0, 0, 0]),
    /* TugTankage     */ cost( 0.0, 100.0, 20.0,  0.0, [0, 0, 0]),
    /* VolatilesStill */ cost( 0.0, 150.0, 35.0,  0.0, [0, 0, 0]),
    /* Refinery1      */ cost( 3.0, 230.0,  0.0,  0.0, [0, 0, 0]),
    /* Refinery2      */ cost( 6.0, 280.0,  0.0,  0.0, [0, 0, 0]),
    /* DroneFlight    */ cost( 2.0, 140.0,  0.0,  0.0, [0, 1, 0]),
    /* DriveThrust    */ cost( 3.0, 240.0,  0.0,  0.0, [0, 0, 1]),
    /* ShieldJacket   */ cost(10.0,   0.0,  0.0,  0.0, [0, 0, 0]),
];
/// What the Meridian's workshop asks for a spare stripped out of her own
/// equipment, on the same scale: more than most upgrades, and for a crew with
/// nothing banked, a debt. The one superconductor stays in the drive.
#[rustfmt::skip]
const SPARE_PRICES: [Lines; 3] = [
    /* LaserCrystal   */ Lines { nickel_iron: 110.0, pgm_ore: 55.0, ..Lines::ZERO },
    /* Electronics    */ Lines { nickel_iron:  75.0, pgm_ore: 35.0, ..Lines::ZERO },
    /* Superconductor */ Lines::ZERO,
];

/// A row of [`PRICES`].
const fn cost(water: f64, nickel_iron: f64, pgm_ore: f64, carbon: f64, spares: [u32; 3]) -> Cost {
    let [laser_crystals, electronics, superconductors] = spares;
    Cost {
        lines: Lines { water, nickel_iron, pgm_ore, carbon, nitrogen: 0.0 },
        spares: Spares { laser_crystals, electronics, superconductors },
    }
}

/// The 400 kW cutter's pump diodes take the laser's wall-plug efficiency from
/// 45% to 52%, so a watt of beam sheds 0.92 W of waste heat rather than 1.2, and
/// each tonne of metal sheds a quarter less. On the stock diodes the 400 kW
/// cutter would cut a hold of nickel-iron no sooner than the stock cutter: the
/// radiators set the pace, and the same metal would shed the same heat
/// (core-loop.md §6). The 1 MW cutter drives the same diodes past their best
/// current, back to 45%.
const COOL_DIODES: f64 = 0.52 / 0.45;

/// §6's tug and Meridian hardware. Prices are tuning values, set so a crew on
/// the research curve (about 50% over the targets at stage 1, 30–35% after),
/// researching sensibly, can afford about two-thirds of them by stage 5.
const UPGRADES: [Upgrade; 17] = [
    Upgrade {
        id: UpgradeId::Cutter400,
        name: "Cutter 400 kW",
        part: Part::Tug,
        summary: "A stronger laser cuts ice and ore in under half the time and stops a tumbling block sooner. Cooler diodes shed a quarter less heat for each tonne, so a hold of nickel-iron takes at least a third less time to cut.",
        trade_off: "The laser sheds twice the waste heat while it fires, so on nickel-iron the beam still waits for the stock heat sink to cool. With the bigger heat sink as well, a hold of nickel-iron takes about three quarters less time.",
        cost: PRICES[UpgradeId::Cutter400 as usize],
        requires: &[],
        research: &[ResearchId::Machining],
        effects: &[Effect::CutterPower(400.0), Effect::Diodes(COOL_DIODES), Effect::TugMass(1.5)],
    },
    Upgrade {
        id: UpgradeId::Cutter1000,
        name: "Cutter 1 MW",
        part: Part::Tug,
        summary: "The strongest laser cuts everything fastest, cold metal included.",
        trade_off: "At 1 MW the diodes run past their best, and the laser sheds 1.2 MW of waste heat: more than a stock heat sink can take for one nickel-iron block.",
        cost: PRICES[UpgradeId::Cutter1000 as usize],
        requires: &[UpgradeId::Cutter400, UpgradeId::HeatSink],
        research: &[ResearchId::Carbonyl],
        effects: &[Effect::CutterPower(1000.0), Effect::Diodes(1.0 / COOL_DIODES), Effect::TugMass(3.0)],
    },
    Upgrade {
        id: UpgradeId::Head2um,
        name: "2 µm head",
        part: Part::Tug,
        summary: "Ice absorbs 2 µm light more than twice as well, so ice blocks come free sooner and whole. The tug still cuts metal with its stock head, and swaps heads by itself.",
        trade_off: "The 2 µm laser turns more of its power into waste heat, and the head uses up a laser crystal.",
        cost: PRICES[UpgradeId::Head2um as usize],
        requires: &[],
        research: &[ResearchId::Machining],
        effects: &[Effect::Head(Head::Micron2)],
    },
    Upgrade {
        id: UpgradeId::Head3um,
        name: "3 µm head",
        part: Part::Tug,
        summary: "Maximum push on volatile rubble, near water's 2.94 µm absorption peak.",
        trade_off: "Useless on metal, and it spends two of the rare-earth gain crystals.",
        cost: PRICES[UpgradeId::Head3um as usize],
        requires: &[UpgradeId::Head2um],
        research: &[ResearchId::GlassFibre],
        effects: &[Effect::Head(Head::Micron3)],
    },
    Upgrade {
        id: UpgradeId::Optics,
        name: "Optics package",
        part: Part::Tug,
        summary: "Shutters and self-cleaning windows keep the laser's optics clear for longer.",
        trade_off: "The shutters close for part of every second, so a cut takes about a tenth longer.",
        cost: PRICES[UpgradeId::Optics as usize],
        requires: &[],
        research: &[],
        effects: &[Effect::Fouling(0.4), Effect::BeamDuty(0.9)],
    },
    Upgrade {
        id: UpgradeId::HeatSink,
        name: "Heat sink and radiators",
        part: Part::Tug,
        summary: "A bigger heat sink and bigger radiators let a tug cut nickel-iron for much longer before its laser has to rest.",
        trade_off: "Each tug is 6 t heavier, so it accelerates more slowly.",
        cost: PRICES[UpgradeId::HeatSink as usize],
        requires: &[],
        research: &[ResearchId::Machining],
        effects: &[Effect::SinkScale(3.0), Effect::RadiatorScale(3.0), Effect::TugMass(6.0)],
    },
    Upgrade {
        id: UpgradeId::CatchNet,
        name: "Catch cone and net",
        part: Part::Tug,
        summary: "A wider cone and a net catch freed blocks that drift twice as fast.",
        trade_off: "Each tug is 2 t heavier, so it accelerates a little more slowly.",
        cost: PRICES[UpgradeId::CatchNet as usize],
        requires: &[],
        research: &[],
        effects: &[Effect::CatchSpeed(1.0), Effect::TugMass(2.0)],
    },
    Upgrade {
        id: UpgradeId::SealedHold,
        name: "Sealed volatile hold",
        part: Part::Tug,
        summary: "Carries ammonia and CO₂ ice home without losing it to outgassing.",
        trade_off: "The insulated liner takes 10% of the hold.",
        cost: PRICES[UpgradeId::SealedHold as usize],
        requires: &[UpgradeId::VolatilesStill],
        research: &[ResearchId::Carbonyl],
        effects: &[Effect::SealedHold, Effect::HoldCapacity(0.9)],
    },
    Upgrade {
        id: UpgradeId::Floodlights,
        name: "Lidar and floodlights",
        part: Part::Tug,
        summary: "Lidar reads a rock's face from 600 m, so the crew can choose a rock without flying to it. The floodlights stay off in the mid belt's sunlight.",
        trade_off: "The lidar uses up an electronics spare that a repair may need later.",
        cost: PRICES[UpgradeId::Floodlights as usize],
        requires: &[],
        research: &[],
        effects: &[Effect::Floodlights(40.0), Effect::ScanRange(600.0)],
    },
    Upgrade {
        id: UpgradeId::CabShielding,
        name: "Cab shielding",
        part: Part::Tug,
        summary: "About 20 g/cm² of polyethylene and water around the cab: half the crew's dose, and half the radiation-hit electronics faults.",
        trade_off: "4 t heavier per tug: a laden tug accelerates about 4% slower.",
        cost: PRICES[UpgradeId::CabShielding as usize],
        requires: &[UpgradeId::VolatilesStill],
        research: &[ResearchId::Carbonyl],
        effects: &[Effect::Radiation(0.5), Effect::TugMass(4.0)],
    },
    Upgrade {
        id: UpgradeId::TugTankage,
        name: "Tug tankage and engine",
        part: Part::Tug,
        summary: "Bigger tanks and a longer nozzle take a tug farther on one fill as the belt spreads.",
        trade_off: "A fuelled tug is about a fifth heavier, so it accelerates more slowly.",
        cost: PRICES[UpgradeId::TugTankage as usize],
        requires: &[],
        research: &[ResearchId::Machining],
        effects: &[Effect::PropellantScale(26.0 / 18.0), Effect::ExhaustScale(4.6 / 4.4), Effect::TugMass(1.5)],
    },
    Upgrade {
        id: UpgradeId::VolatilesStill,
        name: "Volatiles still",
        part: Part::Meridian,
        summary: "Separates ammonia, CO₂ and organics, so hauled carbon becomes spendable: the sealed hold's liner and cab shielding. The lines count feedstock without it.",
        trade_off: "Shares the refinery's power: 0.1 kt a day less water.",
        cost: PRICES[UpgradeId::VolatilesStill as usize],
        requires: &[],
        research: &[ResearchId::Machining],
        effects: &[Effect::VolatilesStill, Effect::Refinery(-0.1)],
    },
    Upgrade {
        id: UpgradeId::Refinery1,
        name: "Refinery +5 MW",
        part: Part::Meridian,
        summary: "More melters turn ice into water twice as fast, so the crew can leave days sooner, if the drones bring enough ice.",
        trade_off: "The extra melters use up more catalyst: every later stop asks for a quarter more platinum ore.",
        cost: PRICES[UpgradeId::Refinery1 as usize],
        requires: &[],
        research: &[ResearchId::Machining],
        effects: &[Effect::Refinery(0.7), Effect::PgmTarget(0.25)],
    },
    Upgrade {
        id: UpgradeId::Refinery2,
        name: "Refinery +10 MW",
        part: Part::Meridian,
        summary: "A third bank of melters adds as much water a day again, if the drones bring enough ice.",
        trade_off: "The extra melters use up more catalyst: every later stop asks for another quarter of platinum ore.",
        cost: PRICES[UpgradeId::Refinery2 as usize],
        requires: &[UpgradeId::Refinery1],
        research: &[ResearchId::Carbonyl],
        effects: &[Effect::Refinery(0.7), Effect::PgmTarget(0.25)],
    },
    Upgrade {
        id: UpgradeId::DroneFlight,
        name: "Drone flight",
        part: Part::Meridian,
        summary: "Four more drones fetch ice, so the refinery stays busy while the crew's ice faces drift farther out.",
        trade_off: "Eight drones already bring the stock refinery all the ice it can melt from about 1.5 km, so four more pay off best with a bigger refinery.",
        cost: PRICES[UpgradeId::DroneFlight as usize],
        requires: &[],
        research: &[ResearchId::Machining],
        effects: &[Effect::Drones(4)],
    },
    Upgrade {
        id: UpgradeId::DriveThrust,
        name: "Drive thrust",
        part: Part::Meridian,
        summary: "Shorter burns: every window closes 25% later.",
        trade_off: "Bigger hot radiator fins: 3% more water on every leg.",
        cost: PRICES[UpgradeId::DriveThrust as usize],
        requires: &[],
        research: &[ResearchId::Machining],
        effects: &[Effect::Window(1.25), Effect::WaterPerLeg(1.03)],
    },
    Upgrade {
        id: UpgradeId::ShieldJacket,
        name: "Thicker jacket",
        part: Part::Meridian,
        summary: "10 kt more water in the radiation jacket: a lower colony dose, room for another loan before the floor, more water at Titan.",
        trade_off: "A heavier ship: 4% more water on every leg.",
        cost: PRICES[UpgradeId::ShieldJacket as usize],
        requires: &[],
        research: &[],
        effects: &[Effect::Jacket(10.0), Effect::WaterPerLeg(1.04)],
    },
];

impl ResearchId {
    pub const ALL: [ResearchId; 6] = [
        ResearchId::Machining,
        ResearchId::Carbonyl,
        ResearchId::GlassFibre,
        ResearchId::PulsedMode,
        ResearchId::AdaptiveFocus,
        ResearchId::DriveTuning,
    ];

    pub fn info(self) -> &'static Research {
        &RESEARCH[self as usize]
    }
}

/// One research project.
#[derive(Debug)]
pub struct Research {
    pub id: ResearchId,
    pub name: &'static str,
    pub summary: &'static str,
    /// The honest cost beyond the days.
    pub trade_off: &'static str,
    /// In-world days of work. Tuning.
    pub days: f64,
    /// Projects that must be known, or queued ahead of this one.
    pub requires: &'static [ResearchId],
    pub effects: &'static [Effect],
}

impl Research {
    /// Whether it closes windows sooner. Only drive tuning does.
    fn shortens_window(&self) -> bool {
        self.effects.iter().any(|effect| matches!(effect, Effect::Window(scale) if *scale < 1.0))
    }
}

/// Research days earned by each day the crew waits at a stop (decided
/// 2026-11-19: waiting contributes to research). At a stop the lab works on
/// fresh samples and live trials with the whole crew to hand; in transit, a
/// day is a day. Arrival dates are fixed, so a day waited comes out of the
/// next leg, and each one buys `STOP_RESEARCH_RATE − 1` extra days. Tuning.
pub const STOP_RESEARCH_RATE: f64 = 2.0;

/// The research table. Durations are tuning values, set so research never all
/// fits before the stage 5 shop: 1,025 days pass between the inner belt's
/// arrival date and the Trojans', waiting to every close at stages 2–4 adds
/// at most 260 more at `STOP_RESEARCH_RATE`, and the six take 1,800. Queued in
/// briefing order, a crew that never waits knows four by the Trojans' shop;
/// one that waits most of each window knows five.
const RESEARCH: [Research; 6] = [
    Research {
        id: ResearchId::Machining,
        name: "Machining",
        summary: "The crew learns to machine tug parts from belt metal.",
        trade_off: "Machining changes nothing by itself: it unlocks parts in the shop.",
        days: 90.0,
        requires: &[],
        effects: &[Effect::FabricationTier(1)],
    },
    Research {
        id: ResearchId::Carbonyl,
        name: "Carbonyl chemistry",
        summary: "The crew learns to refine nickel and iron through their carbonyls, for the finest parts.",
        trade_off: "Carbonyl chemistry changes nothing by itself: it unlocks parts in the shop.",
        days: 300.0,
        requires: &[ResearchId::Machining],
        effects: &[Effect::FabricationTier(2)],
    },
    Research {
        id: ResearchId::GlassFibre,
        name: "Glass and fibre",
        summary: "Fabrication tier 3: glass and basalt fibre for optics and liners.",
        trade_off: "Does nothing by itself; it unlocks parts.",
        days: 360.0,
        requires: &[ResearchId::Carbonyl],
        effects: &[Effect::FabricationTier(3)],
    },
    Research {
        id: ResearchId::PulsedMode,
        name: "Pulsed mode",
        summary: "The laser fires in pulses, and metal cools between them, so the charge window is half as wide again.",
        trade_off: "Pulses push metal about twice as hard, so freed nickel-iron blocks fly off faster and are harder to catch.",
        days: 150.0,
        requires: &[],
        effects: &[Effect::Pulsed],
    },
    Research {
        id: ResearchId::AdaptiveFocus,
        name: "Adaptive focus",
        summary: "The mirror keeps the spot in focus while the tug drifts, so the range to the face matters far less.",
        trade_off: "Adaptive focus steadies the spot only: a cut takes as long as before.",
        days: 150.0,
        requires: &[],
        effects: &[Effect::AdaptiveFocus],
    },
    Research {
        id: ResearchId::DriveTuning,
        name: "Drive tuning",
        summary: "The Meridian's drive runs a faster, thinner exhaust, so every leg needs 17% less water.",
        trade_off: "The drive pushes more gently, so every burn window closes 10% sooner.",
        days: 750.0,
        requires: &[],
        effects: &[Effect::WaterPerLeg(0.83), Effect::Window(0.9)],
    },
];

/// Everything upgrades, research and open gaps change, as parameters the other systems
/// read. Both tugs carry the same fit. Scales are multiples of the owning
/// system's stock value, so the campaign doesn't copy their constants.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loadout {
    // Tugs.
    /// Beam power. The stock diodes shed about 1.2 W of waste heat per W of beam.
    pub cutter_power_kw: f64,
    /// The cutter's `Head::diodes`. A save from before the 400 kW cutter had
    /// diodes of its own holds none, and `Campaign::of_this_version` adds them.
    #[serde(default = "stock_diodes")]
    pub diodes: f64,
    pub head_2um: bool,
    pub head_3um: bool,
    /// The cutter's `Head::pulsed`.
    pub pulsed: bool,
    /// The head refocuses itself on the range to the face.
    pub adaptive_focus: bool,
    /// t added to each tug's dry mass by fittings.
    pub tug_extra_mass: f64,
    /// Multiplies how fast the optics foul: maintenance's `Fit::fouling_scale`.
    pub fouling_scale: f64,
    /// Share of time the beam can fire.
    pub beam_duty: f64,
    /// Multiplies maintenance's stock heat sink (8.5 GJ on the cut-rate bend).
    pub sink_scale: f64,
    /// Multiplies maintenance's stock radiators (50 MW on the cut-rate bend).
    pub radiator_scale: f64,
    /// Radiator panels out of action: damage left unrepaired while a
    /// nickel-iron gap is open. Maintenance has three.
    pub radiator_panels_down: u32,
    /// m/s: the fastest a freed block can be caught.
    pub catch_speed: f64,
    pub sealed_hold: bool,
    /// Multiplies hold capacity.
    pub hold_scale: f64,
    /// Draw from the cutter's budget while the floodlights are lit; 0 means none fitted.
    pub floodlight_kw: f64,
    /// m: lidar and laser-spark assay range.
    pub scan_range: f64,
    /// Multiplies the crew's dose and radiation-hit electronics faults.
    pub radiation_scale: f64,
    /// Multiplies the tug's propellant capacity (18 t stock).
    pub propellant_scale: f64,
    /// Multiplies the tug engine's exhaust speed (4.4 km/s stock).
    pub exhaust_scale: f64,
    // The Meridian.
    pub fabrication_tier: u8,
    pub volatiles_still: bool,
    /// kt of water a day the refinery processes. Slower while a PGM ore gap is open.
    pub refinery_rate: f64,
    /// Harvester drones beyond the stock fleet.
    pub extra_drones: u32,
    /// Multiplies PGM ore targets.
    pub pgm_target_scale: f64,
    /// Multiplies the water every leg needs.
    pub water_per_leg_scale: f64,
    /// Multiplies every window's length.
    pub window_scale: f64,
    /// kt added to the radiation jacket.
    pub jacket_bonus: f64,
    /// Multiplies upgrade prices in metal, ore and carbon: above 1 while a
    /// carbon gap slows refining and fabrication.
    pub fabrication_cost_scale: f64,
    /// Air and garden on rations: a nitrogen gap is open. The epilogue reads it.
    pub rations: bool,
}

const fn stock_diodes() -> f64 {
    1.0
}

impl Loadout {
    /// The fit the expedition leaves Earth with: core-loop §4 and §5.
    pub fn stock() -> Self {
        Self {
            cutter_power_kw: 150.0,
            diodes: stock_diodes(),
            head_2um: false,
            head_3um: false,
            pulsed: false,
            adaptive_focus: false,
            tug_extra_mass: 0.0,
            fouling_scale: 1.0,
            beam_duty: 1.0,
            sink_scale: 1.0,
            radiator_scale: 1.0,
            radiator_panels_down: 0,
            catch_speed: 0.5,
            sealed_hold: false,
            hold_scale: 1.0,
            floodlight_kw: 0.0,
            scan_range: 100.0, // as far as the beam reaches
            radiation_scale: 1.0,
            propellant_scale: 1.0,
            exhaust_scale: 1.0,
            fabrication_tier: 0,
            volatiles_still: false,
            refinery_rate: 0.7,
            extra_drones: 0,
            pgm_target_scale: 1.0,
            water_per_leg_scale: 1.0,
            window_scale: 1.0,
            jacket_bonus: 0.0,
            fabrication_cost_scale: 1.0,
            rations: false,
        }
    }

    /// The stock fit with `upgrades` bought, for tests.
    #[cfg(test)]
    pub fn having(upgrades: &[UpgradeId]) -> Self {
        Self::with(&upgrades.iter().copied().collect(), &BTreeSet::new(), &Lines::ZERO)
    }

    /// The owned upgrades and installed research, then what each open gap degrades.
    fn with(owned: &BTreeSet<UpgradeId>, research: &BTreeSet<ResearchId>, gaps: &Lines) -> Self {
        let mut loadout = Self::stock();
        let upgrades = owned.iter().flat_map(|id| id.info().effects);
        for &effect in upgrades.chain(research.iter().flat_map(|id| id.info().effects)) {
            loadout.apply(effect);
        }
        if gaps.nickel_iron > MET_EPSILON {
            loadout.radiator_panels_down += GAP_PANELS_DOWN;
        }
        loadout.refinery_rate *= refinery_share(gaps.pgm_ore);
        if gaps.carbon > MET_EPSILON {
            loadout.fabrication_cost_scale *= GAP_FABRICATION_COST;
        }
        if gaps.nitrogen > MET_EPSILON {
            loadout.rations = true;
        }
        loadout
    }

    fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::CutterPower(kw) => self.cutter_power_kw = self.cutter_power_kw.max(kw),
            Effect::Diodes(scale) => self.diodes *= scale,
            Effect::Head(Head::Micron2) => self.head_2um = true,
            Effect::Head(Head::Micron3) => self.head_3um = true,
            Effect::Pulsed => self.pulsed = true,
            Effect::AdaptiveFocus => self.adaptive_focus = true,
            Effect::TugMass(t) => self.tug_extra_mass += t,
            Effect::Fouling(scale) => self.fouling_scale *= scale,
            Effect::BeamDuty(scale) => self.beam_duty *= scale,
            Effect::SinkScale(scale) => self.sink_scale *= scale,
            Effect::RadiatorScale(scale) => self.radiator_scale *= scale,
            Effect::CatchSpeed(speed) => self.catch_speed = self.catch_speed.max(speed),
            Effect::SealedHold => self.sealed_hold = true,
            Effect::HoldCapacity(scale) => self.hold_scale *= scale,
            Effect::Floodlights(kw) => self.floodlight_kw += kw,
            Effect::ScanRange(m) => self.scan_range = self.scan_range.max(m),
            Effect::Radiation(scale) => self.radiation_scale *= scale,
            Effect::PropellantScale(scale) => self.propellant_scale *= scale,
            Effect::ExhaustScale(scale) => self.exhaust_scale *= scale,
            Effect::FabricationTier(tier) => self.fabrication_tier = self.fabrication_tier.max(tier),
            Effect::VolatilesStill => self.volatiles_still = true,
            Effect::Refinery(rate) => self.refinery_rate += rate,
            Effect::Drones(count) => self.extra_drones += count,
            Effect::PgmTarget(share) => self.pgm_target_scale += share,
            Effect::WaterPerLeg(scale) => self.water_per_leg_scale *= scale,
            Effect::Window(scale) => self.window_scale *= scale,
            Effect::Jacket(kt) => self.jacket_bonus += kt,
        }
    }
}

/// A research project queued or known, and who queued it, for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchOrder {
    pub research: ResearchId,
    pub queued_by: CrewSlot,
}

/// The crew's research: what's known, the queue, and the days put in. Days
/// come only from the voyage: the waits at a stop and the legs between.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lab {
    /// Finished projects, in the order they finished.
    pub known: Vec<ResearchOrder>,
    /// Worked one at a time from the front. A project's prerequisites are
    /// always known or ahead of it.
    pub queue: Vec<ResearchOrder>,
    /// Days put into each unfinished project. Kept when a project leaves the
    /// queue, so reordering costs nothing.
    pub progress: BTreeMap<ResearchId, f64>,
    /// Days a hurried leg took back after they were credited: the next days
    /// researched pay them first.
    pub owed_days: f64,
    /// Days at the end of the last stretch credited that found the queue
    /// empty. Hurrying takes these back first, at no cost.
    idle_days: f64,
}

impl Lab {
    pub fn knows(&self, id: ResearchId) -> bool {
        self.known.iter().any(|order| order.research == id)
    }

    pub fn queued(&self, id: ResearchId) -> bool {
        self.queue.iter().any(|order| order.research == id)
    }

    /// Days put into `id`: all of them once it's known.
    pub fn progress(&self, id: ResearchId) -> f64 {
        if self.knows(id) { id.info().days } else { self.progress.get(&id).copied().unwrap_or(0.0) }
    }

    fn known_set(&self) -> BTreeSet<ResearchId> {
        self.known.iter().map(|order| order.research).collect()
    }

    /// Works `days` through the queue: owed days first, then the head
    /// project, the next starting the moment it finishes. Days that find the
    /// queue empty are lost. Returns the projects finished, in order.
    fn advance(&mut self, days: f64) -> Vec<ResearchId> {
        let mut left = days.max(0.0);
        let paid = left.min(self.owed_days);
        self.owed_days -= paid;
        left -= paid;
        let mut finished = Vec::new();
        while let Some(&head) = self.queue.first() {
            let need = head.research.info().days - self.progress(head.research);
            if left + MET_EPSILON < need {
                *self.progress.entry(head.research).or_insert(0.0) += left;
                left = 0.0;
                break;
            }
            left = (left - need).max(0.0);
            self.progress.remove(&head.research);
            self.queue.remove(0);
            self.known.push(head);
            finished.push(head.research);
        }
        self.idle_days = left;
        finished
    }
}

/// The project at the head of the queue, for the research panel and the wait screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResearchProgress {
    pub research: ResearchId,
    /// Days put in.
    pub done_days: f64,
    /// Days still to go, with any owed days, which are paid first.
    pub days_left: f64,
}

/// Where the voyage goes after the Trojans. Chosen in the shop before stage 5,
/// because it sets stage 5's water line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FinalLeg {
    /// Three years to Titan, captured on tank water.
    Direct,
    /// The same leg, captured on jacket water: a far smaller water line at the
    /// Trojans, and 22 kt less water in the colony's kit.
    SpendShield,
    /// Through Saturn's rings, an extra stop, for a heavily upgraded Meridian.
    ViaRings,
}

/// What a stop starts from: everything the burn window, the harvesters, the
/// field generator and the briefing read. Days here are window days: day 0 is
/// the stop's fixed arrival date. Fixed for the stage, except that
/// `replace_tug` adds to `owed`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagePlan {
    pub stage: StageId,
    /// Voyage day of window day 0: the stop's fixed arrival date.
    pub window_opens: f64,
    /// Window day the Meridian arrives on: 0 on time, the days late after the
    /// long way round, negative when the crew hurried.
    pub arrival_offset_days: f64,
    /// Window day the window closes, after drive upgrades.
    pub window_days: f64,
    /// Flight time of the next leg, days, for x.
    pub next_leg_days: f64,
    /// kt the next leg needs on window day 0 (R₀), after drive upgrades and
    /// the final-leg choice.
    pub water_open: f64,
    /// Metal, ore, carbon and nitrogen targets before anything owed: the
    /// stage table's, PGM ore scaled by refinery upgrades. Water's is R(x).
    pub base_targets: Lines,
    /// Added to this stop's targets, never its floors: open gaps from
    /// earlier stops, the outstanding shield loan (water), and any lost tug's
    /// fit-out.
    pub owed: Lines,
    /// kt the radiation jacket can lend for this leg: what it holds above
    /// its floor, but never more than MAX_LOAN_KT.
    pub shield_lendable: f64,
    /// The last window day on which the long way round (on R₀) still reaches
    /// the next stop with at least MIN_WINDOW_LEFT_DAYS of its window left.
    /// The close when it always does (or the next leg ends at Titan).
    pub long_way_until: f64,
    /// Swarm spread added per window day, as a share of its size at day 0.
    pub spread_per_day: f64,
    /// The crew can wait here.
    pub waits: bool,
    /// What the Meridian arrives with, counted on each line from arrival:
    /// the ledger's banked stock, plus any water already aboard.
    pub carried: Lines,
    pub loadout: Loadout,
}

impl StagePlan {
    /// The plan for `stage` reached on time by a stock expedition with
    /// nothing banked: for tests, previews and starting at a given stage.
    pub fn on_time(stage: StageId) -> StagePlan {
        let leg = Leg { from: None, left_on_day: 0.0, opens: stage.window_opens(), late_days: 0.0, hurry_days: 0.0 };
        Campaign::new().build_plan(stage, &leg, Lines::ZERO, Lines::ZERO, 0.0, &BTreeSet::new())
    }

    pub fn info(&self) -> &'static Stage {
        self.stage.info()
    }

    /// The lines on this stop's board, in board order.
    pub fn lines(&self) -> &'static [Line] {
        self.info().lines
    }

    pub fn on_board(&self, line: Line) -> bool {
        self.lines().contains(&line)
    }

    /// Voyage day the Meridian arrives.
    pub fn arrival_day(&self) -> f64 {
        self.window_opens + self.arrival_offset_days
    }

    /// kt the next leg needs if the Meridian leaves on window `day`: R(x),
    /// with x = days late ÷ the leg's flight time. Leaving early (a hurried
    /// arrival) costs R₀; the fit isn't good for early departures.
    pub fn water_needed(&self, day: f64) -> f64 {
        late_water(self.water_open, day, self.next_leg_days)
    }

    /// How fast `water_needed` rises on `day`, kt per day.
    pub fn water_needed_per_day(&self, day: f64) -> f64 {
        late_water_per_day(self.water_open, day, self.next_leg_days)
    }

    /// The target on `line` for leaving on `day`: what gets the Meridian
    /// there on time and intact. Water's is R(x) plus any loan to refill;
    /// the others are the base target plus anything owed. Zero off the board.
    pub fn target(&self, line: Line, day: f64) -> f64 {
        if !self.on_board(line) {
            return 0.0;
        }
        let base = if line == Line::Water { self.water_needed(day) } else { self.base_targets[line] };
        base + self.owed[line]
    }

    /// How fast `line`'s target rises on `day`, per day. Only water's does.
    pub fn target_per_day(&self, line: Line, day: f64) -> f64 {
        if line == Line::Water && self.on_board(line) { self.water_needed_per_day(day) } else { 0.0 }
    }

    /// The floor on `line` for leaving on `day`: what the trip can't be made
    /// without. Zero off the board.
    ///
    /// Water's floor is what the long way round needs, less what the jacket
    /// can lend: max(0, R₀ − lendable). The long way round flies the same
    /// leg on the day-0 water and arrives late, and a loan can top the tanks
    /// up to R₀. Past `long_way_until` the long way round would miss the next
    /// window, so only a loan is left: max(0, R(x) − lendable).
    ///
    /// The others are FLOOR_SHARE of the base target; anything owed raises
    /// the target only.
    pub fn floor(&self, line: Line, day: f64) -> f64 {
        if !self.on_board(line) {
            return 0.0;
        }
        match line {
            Line::Water => {
                let needs = if day <= self.long_way_until { self.water_open } else { self.water_needed(day) };
                (needs - self.shield_lendable).max(0.0)
            }
            _ => FLOOR_SHARE * self.base_targets[line],
        }
    }

    /// How `held` stands on `line` for leaving on `day`.
    pub fn standing(&self, line: Line, day: f64, held: f64) -> Standing {
        if held >= self.target(line, day) - MET_EPSILON {
            Standing::MetTarget
        } else if held >= self.floor(line, day) - MET_EPSILON {
            Standing::BetweenFloorAndTarget
        } else {
            Standing::BelowFloor
        }
    }

    /// How wide the swarm is on window `day`, as a multiple of its size at
    /// day 0. It grows linearly, reaching CLOSE_SPREAD at the stock window's
    /// close; each rock's offset from the swarm's centre scales with it.
    pub fn spread(&self, day: f64) -> f64 {
        1.0 + self.spread_per_day * day
    }

    /// Swarm density on `day`, as a share of day 0's: spread⁻³.
    pub fn density(&self, day: f64) -> f64 {
        self.spread(day).powi(-3)
    }

    /// Days since the swarm broke up, at window day 0.
    pub fn swarm_age_days(&self) -> f64 {
        1.0 / self.spread_per_day
    }
}

/// What the burn window reports when the Meridian leaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Departure {
    /// Window day of the burn.
    pub day: f64,
    /// What the Meridian held on each line at the burn, tug holds included:
    /// the plan's `carried` plus everything delivered.
    pub held: Lines,
}

/// How the crew covers water between floor and target (core-loop §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureChoice {
    /// A cheaper, slower transfer: arrive late, at a wider swarm, with every
    /// day late taken off the next window.
    LongWayRound,
    /// Burn water from the radiation jacket, refilled at the next stop as
    /// extra water target.
    ShieldLoan,
}

/// The long way round, as offered.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LongWayRound {
    /// Days late at the next stop: taken off its window, added to its swarm's age.
    pub late_days: f64,
    /// kt borrowed from the jacket to bring the tanks up to R₀, if they're below it.
    pub loan: f64,
}

/// Why the expedition ended early. Either way the Meridian diverts to a rescue rendezvous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EndReason {
    /// The Meridian left below a floor: the first such line, in board order.
    FloorMissed(Line),
    /// The crew voted to abort.
    Aborted,
}

/// What the departure meant, for the summary screen.
#[derive(Debug, Clone, PartialEq)]
pub struct DepartureReport {
    pub stage: StageId,
    /// Each line on the board, in board order.
    pub standings: Vec<(Line, Standing)>,
    pub met_targets: bool,
    /// Banked in the ledger.
    pub surplus: Lines,
    /// Metal and ore gaps open after this departure, owed at the next stop.
    pub gaps: Lines,
    /// kt of an earlier shield loan refilled here.
    pub repaid: f64,
    /// kt short of the next leg's on-time water. The failure choices cover it.
    pub water_short: f64,
    /// Offered when the water came up short of the leg.
    pub long_way_round: Option<LongWayRound>,
    /// kt borrowed from the jacket if the crew takes the loan, if offered.
    pub shield_loan: Option<f64>,
    /// Set if this departure ended the expedition.
    pub ended: Option<EndReason>,
}

/// Where the campaign is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Between stages: the briefing is up and the shop is open. `stage()` is the next stop.
    Shop,
    /// The crew is working `stage()`.
    Stage,
    /// The Meridian left `stage()` short of the next leg's water, and the
    /// crew picks how to cover it.
    Choosing,
    /// At Titan: `epilogue()` reads the ledger.
    Arrived,
    Ended(EndReason),
}

/// An upgrade bought, and who bought it, for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Purchase {
    pub upgrade: UpgradeId,
    pub buyer: CrewSlot,
}

/// One stop, as it went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageRecord {
    pub stage: StageId,
    /// Voyage day.
    pub arrival_day: f64,
    pub arrival_offset_days: f64,
    /// Window day of the burn; `None` until the Meridian leaves.
    pub left_on_day: Option<f64>,
    pub held: Lines,
    pub targets: Lines,
    pub floors: Lines,
    pub met_targets: bool,
    /// Gaps open after this departure: what the next leg flew degraded.
    pub gaps: Lines,
    pub choice: Option<FailureChoice>,
    pub tugs_lost: u32,
    /// Days waited here, which research worked through.
    pub waited_days: f64,
    /// Research finished here and on the leg after.
    pub researched: Vec<ResearchId>,
    /// Bought in the shop after this stop.
    pub bought: Vec<Purchase>,
    /// Days early bought with water for the leg after this stop.
    pub hurry_days: f64,
}

/// What the expedition carries between stages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ledger {
    /// Banked surplus. It pays for upgrades, and whatever is left counts
    /// toward the next stop's lines from arrival, on every line.
    pub stock: Lines,
    pub spares: Spares,
    /// Spares stripped out of the Meridian's own equipment so far.
    pub salvaged: Spares,
    pub spare_tugs: u32,
    /// Metal and ore left below a target, owed at the next stop on top of its
    /// target. Each open gap degrades a system (see `Loadout`) until a stop
    /// makes it up. Never water.
    pub gaps: Lines,
    /// kt borrowed from the jacket and not yet refilled.
    pub shield_loan: f64,
    /// kt of jacket gone for good: a loan at the last stop, or burned for capture at Titan.
    pub shield_spent: f64,
    /// Days since the Meridian left Earth.
    pub voyage_day: f64,
    pub history: Vec<StageRecord>,
}

/// Why a campaign call was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum CampaignError {
    /// The call doesn't fit the campaign's phase.
    WrongPhase,
    Owned(UpgradeId),
    /// The shop doesn't deal in it: nothing in today's game would show it.
    NotSold(UpgradeId),
    NotTaught(ResearchId),
    Requires(UpgradeId),
    /// An upgrade needs this research known; a project needs it known or
    /// queued ahead of it.
    NeedsResearch(ResearchId),
    Known(ResearchId),
    Queued(ResearchId),
    NotQueued(ResearchId),
    Short(Line),
    NoSpare(Spare),
    NoSpareTug,
    /// That failure choice isn't on offer for this departure.
    NotOffered(FailureChoice),
    /// No leg to shorten, past the earliest arrival, or after the long way round.
    CantHurry,
    /// Stage 5 has begun, so the route is set.
    RouteLocked,
    /// Non-finite or negative numbers.
    BadDeparture,
    /// Non-finite or negative days.
    BadDays,
    BadSave(String),
}

/// The leg being flown to `Campaign::stage`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Leg {
    /// The stop it left; `None` for the leg out from Earth.
    from: Option<StageId>,
    /// Window day it left `from` on.
    left_on_day: f64,
    /// Voyage day the destination's window opens: its fixed arrival date.
    opens: f64,
    /// Days late from the long way round.
    late_days: f64,
    /// Days early bought with water.
    hurry_days: f64,
}

/// What a stop started with that its own days change, so that the stop can be
/// started again (`Campaign::restart_stage`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Arrival {
    lab: Lab,
    spares: Spares,
    salvaged: Spares,
    /// Before anything stripped out of the Meridian during the stop.
    owed: Lines,
}

/// A departure waiting for the crew's failure choice.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    left_on_day: f64,
    long_way_round: Option<LongWayRound>,
    shield_loan: Option<f64>,
}

/// How a stop, or the run, looks from here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// The best case clears the water target with room to spare.
    Comfortable,
    /// The best case barely reaches the water target, or can't: expect to
    /// leave between floor and target.
    Tight,
    /// Even the best case can't reach the water floor, or the window closes
    /// before the Meridian arrives.
    Unrecoverable,
}

/// One stop ahead, as the mission projection sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct StopForecast {
    pub stage: StageId,
    /// Voyage day.
    pub arrival_day: f64,
    /// Window day of arrival: positive when late.
    pub arrival_offset_days: f64,
    /// Window day the window closes.
    pub window_days: f64,
    /// Days of window left on arrival.
    pub days_left: f64,
    /// Swarm spread on arrival.
    pub spread: f64,
    /// Targets and floors on arrival.
    pub targets: Lines,
    pub floors: Lines,
    /// Water's target at the close.
    pub water_target_at_close: f64,
    pub carried: Lines,
    /// What the tugs still have to haul to meet the metal, ore, carbon and
    /// nitrogen targets: target less carried. They have no clock.
    pub to_haul: Lines,
    /// The most water surplus the best case reaches, kt (negative if it
    /// never meets the target), and the window day it peaks.
    pub best_surplus: f64,
    pub best_day: f64,
    pub verdict: Verdict,
    /// Queued research that finishes before this stop's shop, in order: known
    /// in that shop and installed in this stop's plan. Empty for a stop whose
    /// shop is now or past.
    pub research: Vec<ResearchId>,
}

/// The stops still ahead (core-loop §7): enough for the crew to see a run it
/// can't recover, and abort.
///
/// The estimate is deliberately simple. Water is the only line with a clock,
/// so it judges water: the best case has the refinery running at the
/// loadout's rate every day from arrival (enough faces cracked close in) and
/// the crew leaving on the day the surplus peaks. Metal and ore are limited by
/// the field and the crew's time, which the campaign can't see, so they're
/// listed as tonnes to haul. The first stop is forecast from the ledger
/// (banked stock, lateness, open gaps, the shield loan); later ones as reached
/// on time with nothing banked and everything repaid, with today's upgrades
/// and the research the queue finishes by each one's shop.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionProjection {
    pub stops: Vec<StopForecast>,
    /// Voyage day of arrival at Titan, if no stop is left by the long way round.
    pub titan_day: f64,
    /// The worst stop's.
    pub verdict: Verdict,
}

/// The whole campaign state: everything a save holds. The loadout isn't
/// stored; it's rebuilt from the owned upgrades, known research and open
/// gaps, so retuning an upgrade doesn't break saves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Campaign {
    version: u32,
    phase: Phase,
    /// The stop being worked, or in the shop the next one.
    stage: StageId,
    final_leg: FinalLeg,
    owned: BTreeSet<UpgradeId>,
    lab: Lab,
    ledger: Ledger,
    leg: Leg,
    /// The plan the current stage began with.
    active: Option<StagePlan>,
    /// The lab and the spares as the current stage began.
    arrival: Option<Arrival>,
    pending: Option<Pending>,
}

impl Default for Campaign {
    fn default() -> Self {
        Self::new()
    }
}

impl Campaign {
    /// A new expedition on its way to the inner belt, 300 days out from
    /// Earth: the briefing is up, there's nothing yet to spend, and no
    /// research is known or credited for the leg from Earth.
    pub fn new() -> Self {
        Self {
            version: SAVE_VERSION,
            phase: Phase::Shop,
            stage: StageId::InnerBelt,
            final_leg: FinalLeg::Direct,
            owned: BTreeSet::new(),
            lab: Lab::default(),
            ledger: Ledger {
                stock: Lines::ZERO,
                spares: STARTING_SPARES,
                salvaged: Spares::NONE,
                spare_tugs: SPARE_TUGS,
                gaps: Lines::ZERO,
                shield_loan: 0.0,
                shield_spent: 0.0,
                voyage_day: 0.0,
                history: Vec::new(),
            },
            leg: Leg { from: None, left_on_day: 0.0, opens: EARTH_LEG_DAYS, late_days: 0.0, hurry_days: 0.0 },
            active: None,
            arrival: None,
            pending: None,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn stage(&self) -> StageId {
        self.stage
    }

    pub fn final_leg(&self) -> FinalLeg {
        self.final_leg
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn owns(&self, id: UpgradeId) -> bool {
        self.owned.contains(&id)
    }

    /// Who bought `id`, for the shop's cards.
    pub fn buyer(&self, id: UpgradeId) -> Option<CrewSlot> {
        self.ledger.history.iter().flat_map(|r| &r.bought).find(|p| p.upgrade == id).map(|p| p.buyer)
    }

    pub fn lab(&self) -> &Lab {
        &self.lab
    }

    pub fn known(&self, id: ResearchId) -> bool {
        self.lab.knows(id)
    }

    pub fn research_queue(&self) -> &[ResearchOrder] {
        &self.lab.queue
    }

    /// Who queued `id`, queued or known, for the research panel.
    pub fn queued_by(&self, id: ResearchId) -> Option<CrewSlot> {
        self.lab.known.iter().chain(&self.lab.queue).find(|order| order.research == id).map(|order| order.queued_by)
    }

    /// The project being worked, and how far along it is.
    pub fn research_head(&self) -> Option<ResearchProgress> {
        let research = self.lab.queue.first()?.research;
        let done_days = self.lab.progress(research);
        Some(ResearchProgress { research, done_days, days_left: research.info().days - done_days + self.lab.owed_days })
    }

    /// The loadout as it stands. During a stage it's the plan's: research
    /// finished at the stop waits for the next plan. In the shop it's the
    /// next stop's. Otherwise the owned upgrades, known research and open gaps.
    pub fn loadout(&self) -> Loadout {
        match (self.phase, &self.active) {
            (Phase::Stage, Some(plan)) => plan.loadout,
            (Phase::Shop, _) => self.next_plan().loadout,
            _ => Loadout::with(&self.owned, &self.lab.known_set(), &self.ledger.gaps),
        }
    }

    /// kt of water in the radiation jacket now.
    pub fn jacket(&self) -> f64 {
        JACKET_KT + self.loadout().jacket_bonus - self.ledger.shield_loan - self.ledger.shield_spent
    }

    /// The expedition as it would be at `stage` with nothing banked and
    /// nothing owed. The game starts at stage 2 this way until stage 1 is built.
    pub fn starting_at(stage: StageId) -> Self {
        let mut campaign = Self::new();
        campaign.visit(stage);
        campaign.leg.opens = stage.window_opens();
        campaign
    }

    /// Makes `stage` the next stop, whatever the route says, keeping what the
    /// ledger holds and owes. Only in the shop; ignored otherwise. The game
    /// goes round stage 2 this way until the stops after it are built.
    pub fn visit(&mut self, stage: StageId) {
        if self.phase == Phase::Shop {
            self.stage = stage;
        }
    }

    /// The current stage's plan, or in the shop a preview of the next one
    /// (the briefing), which changes as the crew buys. `None` once the voyage is over.
    pub fn plan(&self) -> Option<StagePlan> {
        match self.phase {
            Phase::Shop => Some(self.next_plan()),
            Phase::Stage | Phase::Choosing => self.active.clone(),
            Phase::Arrived | Phase::Ended(_) => None,
        }
    }

    /// Arrives at the next stop and starts it. The ledger's stock moves into
    /// the plan as `carried`; gaps and the loan stay in the ledger until the
    /// departure settles them. A unanimous vote, counted by the world.
    pub fn begin_stage(&mut self) -> Result<StagePlan, CampaignError> {
        self.begin_stage_with(|_| {})
    }

    /// `begin_stage`, with `adjust` setting the plan's numbers first: how the
    /// game runs a stage on interim numbers (mid_belt.rs).
    pub fn begin_stage_with(&mut self, adjust: impl FnOnce(&mut StagePlan)) -> Result<StagePlan, CampaignError> {
        self.require(Phase::Shop)?;
        let mut plan = self.next_plan();
        adjust(&mut plan);
        self.ledger.stock = Lines::ZERO;
        self.ledger.voyage_day = plan.arrival_day();
        self.ledger.history.push(StageRecord {
            stage: self.stage,
            arrival_day: plan.arrival_day(),
            arrival_offset_days: plan.arrival_offset_days,
            left_on_day: None,
            held: Lines::ZERO,
            targets: Lines::ZERO,
            floors: Lines::ZERO,
            met_targets: false,
            gaps: Lines::ZERO,
            choice: None,
            tugs_lost: 0,
            waited_days: 0.0,
            researched: Vec::new(),
            bought: Vec::new(),
            hurry_days: 0.0,
        });
        self.active = Some(plan.clone());
        self.arrival = Some(Arrival {
            lab: self.lab.clone(),
            spares: self.ledger.spares,
            salvaged: self.ledger.salvaged,
            owed: plan.owed,
        });
        self.phase = Phase::Stage;
        Ok(plan)
    }

    /// Puts the campaign back to the start of the current stage, for a stop
    /// that begins again from its stored plan: the server restarted, and with
    /// it the belt, the tugs and the window. The days waited so far and the
    /// spares used and stripped out are given back, so nothing counts twice. The crew's
    /// research queue stands, with any project finished during the stop back
    /// at its front.
    pub fn restart_stage(&mut self) -> Result<StagePlan, CampaignError> {
        self.require(Phase::Stage)?;
        let mut plan = self.active.clone().expect("a stage in progress has a plan");
        if let Some(arrival) = self.arrival.clone() {
            plan.owed = arrival.owed;
            self.active = Some(plan.clone());
            self.ledger.salvaged = arrival.salvaged;
            let undone = self.lab.known.iter().filter(|order| !arrival.lab.knows(order.research));
            let queue = undone.chain(&self.lab.queue).copied().collect();
            self.lab = Lab { queue, ..arrival.lab };
            self.ledger.spares = arrival.spares;
        }
        if let Some(record) = self.ledger.history.last_mut() {
            record.waited_days = 0.0;
            record.researched.clear();
        }
        Ok(plan)
    }

    /// A tug was lost: a spare hull replaces it, and fitting it out adds to
    /// this stop's nickel-iron target (not its floor). Re-read `plan()` afterwards.
    pub fn replace_tug(&mut self) -> Result<(), CampaignError> {
        self.require(Phase::Stage)?;
        if self.ledger.spare_tugs == 0 {
            return Err(CampaignError::NoSpareTug);
        }
        self.ledger.spare_tugs -= 1;
        if let Some(plan) = &mut self.active {
            plan.owed.nickel_iron += TUG_REPLACEMENT_IRON;
        }
        if let Some(record) = self.ledger.history.last_mut() {
            record.tugs_lost += 1;
        }
        Ok(())
    }

    /// Takes one spare from the stock, for a repair.
    pub fn use_spare(&mut self, spare: Spare) -> Result<(), CampaignError> {
        if !matches!(self.phase, Phase::Stage | Phase::Shop) {
            return Err(CampaignError::WrongPhase);
        }
        let left = &mut self.ledger.spares[spare];
        if *left == 0 {
            return Err(CampaignError::NoSpare(spare));
        }
        *left -= 1;
        Ok(())
    }

    /// The Meridian has left. A line below its floor ends the expedition.
    /// Otherwise every line's surplus over its target is banked, metal and
    /// ore below a target leave gaps, water over the leg's need refills any
    /// loan, and water short of the leg waits for `choose`.
    pub fn depart(&mut self, departure: Departure) -> Result<DepartureReport, CampaignError> {
        self.require(Phase::Stage)?;
        if !departure.day.is_finite() || !departure.held.is_valid() {
            return Err(CampaignError::BadDeparture);
        }
        let plan = self.active.clone().expect("a stage in progress has a plan");
        let (day, held) = (departure.day, departure.held);
        let mut targets = Lines::ZERO;
        let mut floors = Lines::ZERO;
        for &line in plan.lines() {
            targets[line] = plan.target(line, day);
            floors[line] = plan.floor(line, day);
        }
        let standings: Vec<(Line, Standing)> =
            plan.lines().iter().map(|&line| (line, plan.standing(line, day, held[line]))).collect();
        let met_targets = standings.iter().all(|&(_, s)| s == Standing::MetTarget);
        self.ledger.voyage_day = plan.window_opens + day;
        if let Some(record) = self.ledger.history.last_mut() {
            record.left_on_day = Some(day);
            record.held = held;
            record.targets = targets;
            record.floors = floors;
            record.met_targets = met_targets;
        }
        let mut report = DepartureReport {
            stage: self.stage,
            standings: standings.clone(),
            met_targets,
            surplus: Lines::ZERO,
            gaps: self.ledger.gaps,
            repaid: 0.0,
            water_short: 0.0,
            long_way_round: None,
            shield_loan: None,
            ended: None,
        };
        if let Some(&(line, _)) = standings.iter().find(|&&(_, s)| s == Standing::BelowFloor) {
            report.ended = Some(self.end(EndReason::FloorMissed(line)));
            return Ok(report);
        }

        // Bank every surplus. A line asked for here settles its gap; a line
        // not on this board banks everything and keeps any gap open.
        let mut gaps = self.ledger.gaps;
        for line in Line::ALL {
            report.surplus[line] = (held[line] - targets[line]).max(0.0);
            if line != Line::Water && plan.on_board(line) {
                let gap = targets[line] - held[line];
                gaps[line] = if gap > MET_EPSILON { gap } else { 0.0 };
            }
        }
        self.ledger.stock += report.surplus;
        self.ledger.gaps = gaps;
        report.gaps = gaps;
        if let Some(record) = self.ledger.history.last_mut() {
            record.gaps = gaps;
        }

        // Water pays for the leg first, then refills the jacket.
        let need = plan.water_needed(day);
        let short = need - held.water;
        if short <= MET_EPSILON {
            report.repaid = (held.water - need).clamp(0.0, plan.owed.water);
            self.ledger.shield_loan = (self.ledger.shield_loan - report.repaid).max(0.0);
            self.finish_departure(day, 0.0);
            return Ok(report);
        }

        // Short of the leg, above the floor: the long way round or a loan.
        report.water_short = short;
        let lendable = plan.shield_lendable + MET_EPSILON;
        let rise = need - plan.water_open;
        let share = if held.water >= plan.water_open && rise > MET_EPSILON { (short / rise).min(1.0) } else { 1.0 };
        let late_days = long_way_late_days(day, plan.next_leg_days) * share;
        let loan = (plan.water_open - held.water).max(0.0);
        let reaches = self.long_way_allowance(plan.stage, &plan.loadout).is_none_or(|a| late_days <= a + 1e-9);
        if reaches && loan <= lendable {
            report.long_way_round = Some(LongWayRound { late_days, loan });
        }
        if short <= lendable {
            report.shield_loan = Some(short);
        }
        if report.long_way_round.is_none() && report.shield_loan.is_none() {
            // The water floor guarantees an option, so this is only float noise at the floor.
            report.ended = Some(self.end(EndReason::FloorMissed(Line::Water)));
            return Ok(report);
        }
        self.pending =
            Some(Pending { left_on_day: day, long_way_round: report.long_way_round, shield_loan: report.shield_loan });
        self.phase = Phase::Choosing;
        Ok(report)
    }

    /// Settles a water shortfall with one of the choices `depart` offered.
    /// A unanimous vote, counted by the world.
    pub fn choose(&mut self, choice: FailureChoice) -> Result<(), CampaignError> {
        self.require(Phase::Choosing)?;
        let pending = self.pending.expect("choosing has a pending departure");
        let (loan, late_days) = match choice {
            FailureChoice::LongWayRound => {
                let offer = pending.long_way_round.ok_or(CampaignError::NotOffered(choice))?;
                (offer.loan, offer.late_days)
            }
            FailureChoice::ShieldLoan => (pending.shield_loan.ok_or(CampaignError::NotOffered(choice))?, 0.0),
        };
        if self.next_stage(self.stage).is_some() {
            self.ledger.shield_loan += loan;
        } else {
            // No stop left to refill it at: the jacket stays thin until Titan's air takes over.
            self.ledger.shield_spent += loan;
        }
        if let Some(record) = self.ledger.history.last_mut() {
            record.choice = Some(choice);
        }
        self.pending = None;
        self.finish_departure(pending.left_on_day, late_days);
        Ok(())
    }

    /// What the run would look like after `choice`, for the failure dialog.
    pub fn preview_choice(&self, choice: FailureChoice) -> Result<MissionProjection, CampaignError> {
        let mut after = self.clone();
        after.choose(choice)?;
        Ok(after.project().expect("a choice leads to the shop or Titan"))
    }

    /// Ends the expedition early: the Meridian diverts to a rescue
    /// rendezvous. A unanimous vote, counted by the world.
    pub fn abort(&mut self) -> Result<(), CampaignError> {
        match self.phase {
            Phase::Shop | Phase::Stage | Phase::Choosing => {
                self.end(EndReason::Aborted);
                Ok(())
            }
            Phase::Arrived | Phase::Ended(_) => Err(CampaignError::WrongPhase),
        }
    }

    /// What `id` costs now, by the upgrade table.
    pub fn cost(&self, id: UpgradeId) -> Cost {
        self.cost_at(id.info().cost)
    }

    /// `list` as it stands now, with metal, ore and carbon raised while a
    /// carbon gap slows fabrication. The game passes the mid belt's interim
    /// prices (mid_belt.rs) instead of the table's.
    pub fn cost_at(&self, list: Cost) -> Cost {
        let scale = self.loadout().fabrication_cost_scale;
        let mut lines = list.lines;
        for line in [Line::NickelIron, Line::PgmOre, Line::Carbon] {
            lines[line] *= scale;
        }
        Cost { lines, ..list }
    }

    /// Everything that stops the crew from buying `id` at `list`, in the
    /// order to clear it: for the shop's cards. Empty when `buy_at` would work.
    pub fn refusals(&self, id: UpgradeId, list: Cost) -> Vec<CampaignError> {
        if self.owns(id) {
            return vec![CampaignError::Owned(id)];
        }
        let mut refusals = Vec::new();
        if self.phase != Phase::Shop {
            refusals.push(CampaignError::WrongPhase);
        }
        let upgrade = id.info();
        refusals.extend(upgrade.requires.iter().filter(|&&r| !self.owns(r)).map(|&r| CampaignError::Requires(r)));
        refusals.extend(upgrade.research.iter().filter(|&&r| !self.known(r)).map(|&r| CampaignError::NeedsResearch(r)));
        let cost = self.cost_at(list);
        let short = |&line: &Line| self.ledger.stock[line] + MET_EPSILON < cost.lines[line];
        refusals.extend(Line::ALL.into_iter().filter(short).map(CampaignError::Short));
        let missing = |&spare: &Spare| self.ledger.spares[spare] < cost.spares[spare];
        refusals.extend(Spare::ALL.into_iter().filter(missing).map(CampaignError::NoSpare));
        refusals
    }

    /// Why `buy` would refuse, or `Ok` if it wouldn't.
    pub fn can_buy(&self, id: UpgradeId) -> Result<(), CampaignError> {
        self.can_buy_at(id, id.info().cost)
    }

    pub fn can_buy_at(&self, id: UpgradeId, list: Cost) -> Result<(), CampaignError> {
        self.refusals(id, list).into_iter().next().map_or(Ok(()), Err)
    }

    /// Buys `id` from the banked stock, by the upgrade table's price.
    pub fn buy(&mut self, id: UpgradeId, buyer: CrewSlot) -> Result<(), CampaignError> {
        self.buy_at(id, id.info().cost, buyer)
    }

    /// Buys `id` for `list` from the banked stock. Anyone can buy; `buyer` is
    /// recorded for display.
    pub fn buy_at(&mut self, id: UpgradeId, list: Cost, buyer: CrewSlot) -> Result<(), CampaignError> {
        self.can_buy_at(id, list)?;
        let cost = self.cost_at(list);
        self.ledger.stock = (self.ledger.stock - cost.lines).positive();
        for spare in Spare::ALL {
            self.ledger.spares[spare] -= cost.spares[spare];
        }
        self.owned.insert(id);
        if let Some(record) = self.ledger.history.last_mut() {
            record.bought.push(Purchase { upgrade: id, buyer });
        }
        Ok(())
    }

    /// How many of `spare` the Meridian can strip out of her own equipment
    /// now. In the shop, whatever is left of `SALVAGE`. With none in the
    /// stores there is always one more, at a stop too: a cutter dead for want
    /// of a part is never dead for good.
    pub fn salvage_left(&self, spare: Spare) -> u32 {
        let last_resort = u32::from(SALVAGE[spare] > 0 && self.ledger.spares[spare] == 0);
        match self.phase {
            Phase::Shop => SALVAGE[spare].saturating_sub(self.ledger.salvaged[spare]).max(last_resort),
            Phase::Stage => last_resort,
            _ => 0,
        }
    }

    /// The part of `price` that `salvage` would put on a stop's targets: in
    /// the shop what the banked stock can't cover, on the next stop's; at a
    /// stop all of it, on that stop's.
    pub fn salvage_debt(&self, price: Lines) -> Lines {
        if self.phase == Phase::Shop { (price - self.ledger.stock).positive() } else { price }
    }

    /// Strips a spare out of the Meridian for `price`. A crew whose cutters
    /// are both dead has often banked nothing, so what the stock can't pay is
    /// owed (`salvage_debt`). At a stop it raises the targets, never the
    /// floors, and the world adds it to its copy of the plan. In the shop it
    /// is a gap like any other, which degrades what an open gap degrades until
    /// a stop makes it up. Water can't be owed this way, so `price` holds none.
    pub fn salvage(&mut self, spare: Spare, price: Lines) -> Result<(), CampaignError> {
        if self.salvage_left(spare) == 0 {
            return Err(CampaignError::NoSpare(spare));
        }
        let debt = self.salvage_debt(price);
        match &mut self.active {
            Some(plan) if self.phase == Phase::Stage => plan.owed += debt,
            _ => {
                self.ledger.gaps += debt;
                self.ledger.stock = (self.ledger.stock - price).positive();
            }
        }
        self.ledger.salvaged[spare] += 1;
        self.ledger.spares[spare] += 1;
        Ok(())
    }

    /// Spends banked nickel-iron on the tugs' repairs, in the shop.
    pub fn spend_iron(&mut self, tonnes: f64) -> Result<(), CampaignError> {
        self.require(Phase::Shop)?;
        self.ledger.stock.nickel_iron = (self.ledger.stock.nickel_iron - tonnes).max(0.0);
        Ok(())
    }

    /// The loadout without `id` and with it, on top of everything owned and
    /// what `id` requires: what the shop's card compares.
    pub fn compare_upgrade(&self, id: UpgradeId) -> (Loadout, Loadout) {
        let mut owned = self.owned.clone();
        owned.extend(id.info().requires);
        owned.remove(&id);
        let known = self.lab.known_set();
        let without = Loadout::with(&owned, &known, &self.ledger.gaps);
        owned.insert(id);
        (without, Loadout::with(&owned, &known, &self.ledger.gaps))
    }

    /// The loadout without project `id` and with it, on top of everything else known.
    pub fn compare_research(&self, id: ResearchId) -> (Loadout, Loadout) {
        let mut known = self.lab.known_set();
        known.remove(&id);
        let without = Loadout::with(&self.owned, &known, &self.ledger.gaps);
        known.insert(id);
        (without, Loadout::with(&self.owned, &known, &self.ledger.gaps))
    }

    /// The crew waited `days` at the stop, and research works through them at
    /// `STOP_RESEARCH_RATE`: the world calls this on the burn window's
    /// `Waited`. A project finished
    /// here is known at once, for the queue and the next shop, but its
    /// effects wait for the next stage plan: the crew installs and trains on
    /// the leg, so this stop's loadout doesn't change. Returns the projects
    /// finished, in order.
    pub fn research_days(&mut self, days: f64) -> Result<Vec<ResearchId>, CampaignError> {
        self.require(Phase::Stage)?;
        if !days.is_finite() || days < 0.0 {
            return Err(CampaignError::BadDays);
        }
        let finished = self.lab.advance(days * STOP_RESEARCH_RATE);
        if let Some(record) = self.ledger.history.last_mut() {
            record.waited_days += days;
            record.researched.extend(&finished);
        }
        Ok(finished)
    }

    /// What waiting `days` more at this stop would finish, for the wait
    /// screen: the queue run forward at `STOP_RESEARCH_RATE`, changing nothing.
    pub fn preview_research(&self, days: f64) -> Vec<ResearchId> {
        if self.phase != Phase::Stage || !days.is_finite() || days <= 0.0 {
            return Vec::new();
        }
        self.lab.clone().advance(days * STOP_RESEARCH_RATE)
    }

    /// Why `queue_research` would refuse, or `Ok` if it wouldn't: for the
    /// research panel's flags.
    pub fn can_queue(&self, id: ResearchId) -> Result<(), CampaignError> {
        self.require_underway()?;
        if self.lab.knows(id) {
            return Err(CampaignError::Known(id));
        }
        if self.lab.queued(id) {
            return Err(CampaignError::Queued(id));
        }
        if let Some(&missing) = id.info().requires.iter().find(|&&r| !self.lab.knows(r) && !self.lab.queued(r)) {
            return Err(CampaignError::NeedsResearch(missing));
        }
        Ok(())
    }

    /// Adds `id` to the end of the research queue. Anyone can, at any time
    /// before the voyage ends; `player` is recorded for display.
    pub fn queue_research(&mut self, id: ResearchId, player: CrewSlot) -> Result<(), CampaignError> {
        self.can_queue(id)?;
        self.lab.queue.push(ResearchOrder { research: id, queued_by: player });
        Ok(())
    }

    /// Moves a queued project to position `to` (past the end means last).
    /// Refused if a project would then come before something it needs.
    pub fn move_research(&mut self, id: ResearchId, to: usize) -> Result<(), CampaignError> {
        self.require_underway()?;
        let from = self.lab.queue.iter().position(|order| order.research == id).ok_or(CampaignError::NotQueued(id))?;
        let mut queue = self.lab.queue.clone();
        let order = queue.remove(from);
        queue.insert(to.min(queue.len()), order);
        for (i, order) in queue.iter().enumerate() {
            let ahead = |r: ResearchId| self.lab.knows(r) || queue[..i].iter().any(|o| o.research == r);
            if let Some(&missing) = order.research.info().requires.iter().find(|&&r| !ahead(r)) {
                return Err(CampaignError::NeedsResearch(missing));
            }
        }
        self.lab.queue = queue;
        Ok(())
    }

    /// Takes `id` off the queue, with anything queued that needs it. Days put
    /// in are kept. Returns what left the queue, in queue order.
    pub fn unqueue_research(&mut self, id: ResearchId) -> Result<Vec<ResearchId>, CampaignError> {
        self.require_underway()?;
        if !self.lab.queued(id) {
            return Err(CampaignError::NotQueued(id));
        }
        // Prerequisites come first, so one pass catches everything that needs a removed project.
        let mut removed = Vec::new();
        for order in std::mem::take(&mut self.lab.queue) {
            if order.research == id || order.research.info().requires.iter().any(|r| removed.contains(r)) {
                removed.push(order.research);
            } else {
                self.lab.queue.push(order);
            }
        }
        Ok(removed)
    }

    /// Water is time: spends banked water to fly the current leg `days`
    /// faster, arriving earlier at a denser swarm with a longer window.
    /// Shortening the leg costs what leaving that much later would have:
    /// R(x) at the departure day plus the days bought, less R(x) at the
    /// departure day. The days come off the end of the leg, and off its
    /// research: days that found the queue empty first, then owed, paid from
    /// the next days researched. Returns the kt spent. Calls add up, to
    /// `max_hurry_days`.
    pub fn hurry(&mut self, days: f64) -> Result<f64, CampaignError> {
        self.require(Phase::Shop)?;
        let leg = self.leg;
        let Some(from) = leg.from else { return Err(CampaignError::CantHurry) };
        let total = leg.hurry_days + days;
        if !days.is_finite() || days <= 0.0 || leg.late_days > 0.0 || total > self.max_hurry_days() + 1e-9 {
            return Err(CampaignError::CantHurry);
        }
        let r0 = self.leg_water(from) * self.loadout().water_per_leg_scale;
        let flight = from.info().next_leg_days;
        let cost =
            late_water(r0, leg.left_on_day + total, flight) - late_water(r0, leg.left_on_day + leg.hurry_days, flight);
        if self.ledger.stock.water < cost {
            return Err(CampaignError::Short(Line::Water));
        }
        self.ledger.stock.water -= cost;
        let idle = self.lab.idle_days;
        self.lab.owed_days += (total - idle).max(0.0) - (leg.hurry_days - idle).max(0.0);
        self.leg.hurry_days = total;
        if let Some(record) = self.ledger.history.last_mut() {
            record.hurry_days = total;
        }
        Ok(cost)
    }

    /// The most days early the current leg can arrive: until the swarm is no
    /// tighter than MIN_ARRIVAL_SPREAD.
    pub fn max_hurry_days(&self) -> f64 {
        (1.0 - MIN_ARRIVAL_SPREAD) / self.stage.info().spread_per_day()
    }

    /// Sets where the voyage goes after the Trojans. Open in the shop until stage 5 begins.
    pub fn set_final_leg(&mut self, final_leg: FinalLeg) -> Result<(), CampaignError> {
        self.require(Phase::Shop)?;
        if self.stage > StageId::Trojans {
            return Err(CampaignError::RouteLocked);
        }
        self.final_leg = final_leg;
        Ok(())
    }

    /// The stops still ahead, from the next arrival on (in a stage, from the
    /// current stop as it began). Empty at Titan; `None` while choosing (see
    /// `preview_choice`) or once the expedition has ended.
    ///
    /// Research runs the queue as it stands. Waits and leg together fill the
    /// time between arrival dates, so the days before each later stop's shop
    /// don't depend on when the crew leaves.
    pub fn project(&self) -> Option<MissionProjection> {
        let (first, mut day) = match self.phase {
            Phase::Shop => {
                let plan = self.next_plan();
                let day = plan.arrival_day();
                (plan, day)
            }
            Phase::Stage => {
                let plan = self.active.clone()?;
                let waited = self.ledger.history.last().map_or(0.0, |r| r.waited_days);
                let day = plan.arrival_day() + waited;
                (plan, day)
            }
            Phase::Arrived => {
                let titan_day = self.ledger.voyage_day;
                return Some(MissionProjection { stops: Vec::new(), titan_day, verdict: Verdict::Comfortable });
            }
            Phase::Choosing | Phase::Ended(_) => return None,
        };
        let mut lab = self.lab.clone();
        let mut stops = vec![forecast(&first)];
        let (mut stage, mut opens) = (first.stage, first.window_opens);
        while let Some(next) = self.next_stage(stage) {
            opens += stage.info().next_leg_days;
            let research = lab.advance(opens - day);
            day = opens;
            let leg = Leg { from: Some(stage), left_on_day: 0.0, opens, late_days: 0.0, hurry_days: 0.0 };
            let plan = self.build_plan(next, &leg, Lines::ZERO, Lines::ZERO, 0.0, &lab.known_set());
            stops.push(StopForecast { research, ..forecast(&plan) });
            stage = next;
        }
        let verdict = stops.iter().map(|s| s.verdict).max().unwrap_or(Verdict::Comfortable);
        Some(MissionProjection { stops, titan_day: opens + stage.info().next_leg_days, verdict })
    }

    /// At Titan, the colony's starting kit and the voyage that brought it.
    pub fn epilogue(&self) -> Option<Epilogue> {
        if self.phase != Phase::Arrived {
            return None;
        }
        let history = &self.ledger.history;
        let kit = self.ledger.stock - self.ledger.gaps;
        Some(Epilogue {
            voyage_days: self.ledger.voyage_day,
            voyage_years: self.ledger.voyage_day / DAYS_PER_YEAR,
            final_leg: self.final_leg,
            stops: history.iter().map(|r| r.stage).collect(),
            stops_below_target: history.iter().filter(|r| !r.met_targets).count() as u32,
            rationed_legs: history.iter().filter(|r| r.gaps.nitrogen > MET_EPSILON).count() as u32,
            kit,
            shortages: self.ledger.gaps,
            pgm_metal_kg: kit.pgm_ore.max(0.0) * PGM_KG_PER_TONNE,
            jacket: self.jacket(),
            spares: self.ledger.spares,
            spare_tugs: self.ledger.spare_tugs,
            upgrades: self.owned.iter().copied().collect(),
            research: self.lab.known.iter().map(|order| order.research).collect(),
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("campaign state is plain data")
    }

    pub fn from_json(json: &str) -> Result<Self, CampaignError> {
        let campaign: Campaign = serde_json::from_str(json).map_err(|e| CampaignError::BadSave(e.to_string()))?;
        campaign.of_this_version()
    }

    /// The campaign, if this version of the game saved it.
    pub fn of_this_version(mut self) -> Result<Self, CampaignError> {
        if self.version == SAVE_VERSION {
            // Upgrades are bought between stages, so a stage under way flies on every one owned.
            if let Some(plan) = &mut self.active {
                plan.loadout.diodes = Loadout::with(&self.owned, &BTreeSet::new(), &Lines::ZERO).diodes;
            }
            Ok(self)
        } else {
            Err(CampaignError::BadSave(format!("version {}, expected {SAVE_VERSION}", self.version)))
        }
    }

    fn require(&self, phase: Phase) -> Result<(), CampaignError> {
        if self.phase == phase { Ok(()) } else { Err(CampaignError::WrongPhase) }
    }

    /// The voyage is still going: the shop, a stage or the failure choice.
    fn require_underway(&self) -> Result<(), CampaignError> {
        match self.phase {
            Phase::Shop | Phase::Stage | Phase::Choosing => Ok(()),
            Phase::Arrived | Phase::Ended(_) => Err(CampaignError::WrongPhase),
        }
    }

    fn end(&mut self, reason: EndReason) -> EndReason {
        self.phase = Phase::Ended(reason);
        self.active = None;
        self.arrival = None;
        self.pending = None;
        reason
    }

    /// The stop after `from`, or `None` if the next leg ends at Titan.
    fn next_stage(&self, from: StageId) -> Option<StageId> {
        match from {
            StageId::InnerBelt => Some(StageId::MidBelt),
            StageId::MidBelt => Some(StageId::OuterBelt),
            StageId::OuterBelt => Some(StageId::Hildas),
            StageId::Hildas => Some(StageId::Trojans),
            StageId::Trojans if self.final_leg == FinalLeg::ViaRings => Some(StageId::SaturnRings),
            StageId::Trojans | StageId::SaturnRings => None,
        }
    }

    /// kt to leave `stage` on window day 0, before drive upgrades.
    fn leg_water(&self, stage: StageId) -> f64 {
        match (stage, self.final_leg) {
            (StageId::Trojans, FinalLeg::SpendShield) => SHIELD_CAPTURE_WATER,
            (StageId::Trojans, FinalLeg::ViaRings) => RINGS_ROUTE_WATER,
            _ => stage.info().water_open,
        }
    }

    /// The most days late the long way round from `stage` can arrive at the
    /// next stop with its window still open; `None` when the next leg ends at
    /// Titan, where lateness only adds days.
    fn long_way_allowance(&self, stage: StageId, loadout: &Loadout) -> Option<f64> {
        let next = self.next_stage(stage)?;
        Some((next.info().window_days * loadout.window_scale - MIN_WINDOW_LEFT_DAYS).max(0.0))
    }

    /// The plan for `stage` reached by `leg`, with `stock` banked, `gaps`
    /// open, `loan` kt owed to the jacket and `known` research installed.
    ///
    /// A project that shortens the window (drive tuning) waits for a later
    /// plan if installing it would close this window before a late arrival:
    /// the long way round was offered on the old window.
    fn build_plan(
        &self,
        stage: StageId,
        leg: &Leg,
        stock: Lines,
        gaps: Lines,
        loan: f64,
        known: &BTreeSet<ResearchId>,
    ) -> StagePlan {
        let info = stage.info();
        let arrival_offset_days = leg.late_days - leg.hurry_days;
        let mut loadout = Loadout::with(&self.owned, known, &gaps);
        if arrival_offset_days > info.window_days * loadout.window_scale - MIN_WINDOW_LEFT_DAYS {
            let installed = known.iter().copied().filter(|r| !r.info().shortens_window()).collect();
            loadout = Loadout::with(&self.owned, &installed, &gaps);
        }
        let window_days = info.window_days * loadout.window_scale;
        let jacket = JACKET_KT + loadout.jacket_bonus - loan - self.ledger.shield_spent;
        // Inverts long_way_late_days: d(1 + d/2L) = allowance.
        let leg_days = info.next_leg_days;
        let long_way_until = match self.long_way_allowance(stage, &loadout) {
            Some(allowance) => (leg_days * ((1.0 + 2.0 * allowance / leg_days).sqrt() - 1.0)).min(window_days),
            None => window_days,
        };
        StagePlan {
            stage,
            window_opens: leg.opens,
            arrival_offset_days,
            window_days,
            next_leg_days: leg_days,
            water_open: self.leg_water(stage) * loadout.water_per_leg_scale,
            base_targets: Lines {
                water: 0.0,
                pgm_ore: info.targets.pgm_ore * loadout.pgm_target_scale,
                ..info.targets
            },
            owed: Lines { water: loan, ..gaps },
            shield_lendable: (jacket - JACKET_FLOOR_KT).clamp(0.0, MAX_LOAN_KT),
            long_way_until,
            spread_per_day: info.spread_per_day(),
            waits: info.waits,
            carried: stock + Lines { water: info.water_aboard, ..Lines::ZERO },
            loadout,
        }
    }

    /// The plan for the next stop as it would begin now.
    fn next_plan(&self) -> StagePlan {
        let (stock, gaps, loan) = (self.ledger.stock, self.ledger.gaps, self.ledger.shield_loan);
        self.build_plan(self.stage, &self.leg, stock, gaps, loan, &self.lab.known_set())
    }

    /// Sets off on the leg after the stop just left, or arrives at Titan.
    /// Arrival dates are fixed, so the days at the stop came off this leg.
    /// Research works through the leg as flown, from the burn to the next
    /// arrival, so what it finishes is known in the next shop.
    fn finish_departure(&mut self, left_on_day: f64, late_days: f64) {
        let plan = self.active.take().expect("a stage in progress has a plan");
        self.arrival = None;
        let from = self.stage;
        let opens = plan.window_opens + plan.next_leg_days;
        let finished = self.lab.advance(plan.next_leg_days + late_days - left_on_day);
        if let Some(record) = self.ledger.history.last_mut() {
            record.researched.extend(&finished);
        }
        match self.next_stage(from) {
            Some(next) => {
                self.stage = next;
                self.leg = Leg { from: Some(from), left_on_day, opens, late_days, hurry_days: 0.0 };
                self.phase = Phase::Shop;
            }
            None => {
                self.ledger.voyage_day = opens + late_days;
                if self.final_leg == FinalLeg::SpendShield {
                    self.ledger.shield_spent += SHIELD_CAPTURE_SPEND * plan.loadout.water_per_leg_scale;
                }
                self.phase = Phase::Arrived;
            }
        }
    }
}

/// The ending: what reaches Titan becomes the colony's starting kit.
#[derive(Debug, Clone, PartialEq)]
pub struct Epilogue {
    pub voyage_days: f64,
    pub voyage_years: f64,
    pub final_leg: FinalLeg,
    pub stops: Vec<StageId>,
    /// Stops left below a target on some line.
    pub stops_below_target: u32,
    /// Legs flown with air and garden on rations.
    pub rationed_legs: u32,
    /// Banked stock less open gaps. A negative line is a shortage the colony starts with.
    pub kit: Lines,
    /// The gaps still open at Titan.
    pub shortages: Lines,
    /// What the PGM ore refines to.
    pub pgm_metal_kg: f64,
    /// kt of jacket water, which Titan's air frees for the colony.
    pub jacket: f64,
    pub spares: Spares,
    pub spare_tugs: u32,
    pub upgrades: Vec<UpgradeId>,
    /// Research known at Titan, in the order it finished.
    pub research: Vec<ResearchId>,
}

/// R(x) = R₀(1 + 0.93x + 2.3x²), x = days late ÷ flight time, kt. Days before
/// day 0 cost R₀.
fn late_water(r0: f64, day: f64, flight_days: f64) -> f64 {
    let x = day.max(0.0) / flight_days;
    r0 * (1.0 + LATE_LINEAR * x + LATE_QUADRATIC * x * x)
}

/// dR/d(day), kt per day.
fn late_water_per_day(r0: f64, day: f64, flight_days: f64) -> f64 {
    if day < 0.0 {
        return 0.0;
    }
    let x = day / flight_days;
    r0 * (LATE_LINEAR + 2.0 * LATE_QUADRATIC * x) / flight_days
}

/// Days late at the next stop by the long way round, after leaving `slip`
/// days into the window on the day-0 water: 70, 112 and 160 days for 60, 90
/// and 120 days of slip on a 180-day leg, against the research note's Lambert
/// figures of 70, 114 and 164 [C, fitted]. Scaling by the leg's length (long
/// legs forgive a slip) is a guess.
fn long_way_late_days(slip: f64, leg_days: f64) -> f64 {
    let slip = slip.max(0.0);
    slip * (1.0 + slip / (2.0 * leg_days))
}

/// The best case at one stop: the refinery at the loadout's rate every day
/// from arrival (none where the crew can't wait), and leaving on the day the
/// surplus peaks. Sampled daily, plus the close.
fn forecast(plan: &StagePlan) -> StopForecast {
    let (arrive, close) = (plan.arrival_offset_days, plan.window_days);
    let rate = if plan.waits { plan.loadout.refinery_rate } else { 0.0 };
    let water = |day: f64| plan.carried.water + rate * (day - arrive);
    let mut days: Vec<f64> = (0..).map(|i| arrive + i as f64).take_while(|&d| d < close).collect();
    days.push(close.max(arrive));
    let surplus = |day: f64| water(day) - plan.target(Line::Water, day);
    let best_day = days.iter().copied().max_by(|&a, &b| surplus(a).total_cmp(&surplus(b))).unwrap_or(arrive);
    let best_surplus = surplus(best_day);
    let floor_reachable = days.iter().any(|&d| water(d) >= plan.floor(Line::Water, d) - MET_EPSILON);
    let verdict = if close <= arrive || !floor_reachable {
        Verdict::Unrecoverable
    } else if best_surplus < COMFORT_MARGIN * plan.target(Line::Water, best_day) {
        Verdict::Tight
    } else {
        Verdict::Comfortable
    };
    let mut targets = Lines::ZERO;
    let mut floors = Lines::ZERO;
    for &line in plan.lines() {
        targets[line] = plan.target(line, arrive);
        floors[line] = plan.floor(line, arrive);
    }
    StopForecast {
        stage: plan.stage,
        arrival_day: plan.arrival_day(),
        arrival_offset_days: arrive,
        window_days: close,
        days_left: close - arrive,
        spread: plan.spread(arrive),
        targets,
        floors,
        water_target_at_close: plan.target(Line::Water, close),
        carried: plan.carried,
        to_haul: Lines { water: 0.0, ..(targets - plan.carried).positive() },
        best_surplus,
        best_day,
        verdict,
        research: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P1: CrewSlot = CrewSlot(1);

    /// Starts the current stage, waits until `day` where the stop allows it,
    /// and leaves on `day` holding every target on top of what it carried
    /// in, after `adjust` changes what was held.
    fn leave(c: &mut Campaign, day: f64, adjust: impl FnOnce(&StagePlan, &mut Lines)) -> DepartureReport {
        let plan = c.begin_stage().unwrap();
        if plan.waits {
            c.research_days((day - plan.arrival_offset_days).max(0.0)).unwrap();
        }
        let mut held = plan.carried;
        for &line in plan.lines() {
            held[line] += plan.target(line, day);
        }
        adjust(&plan, &mut held);
        c.depart(Departure { day, held }).unwrap()
    }

    /// A crew that leaves `day_share` of the way through the window, mining
    /// `extra` over each clean-cut target and keeping `water_extra` kt ahead
    /// of the water target as it rises.
    fn play(c: &mut Campaign, day_share: f64, extra: f64, water_extra: f64) -> DepartureReport {
        let day = c.plan().unwrap().window_days * day_share;
        leave(c, day, |plan, held| {
            for line in [Line::NickelIron, Line::PgmOre, Line::Carbon, Line::Nitrogen] {
                held[line] += plan.target(line, day) * extra;
            }
            held.water = plan.carried.water.max(plan.target(Line::Water, day)) + water_extra;
        })
    }

    /// Marks `ids` known, as if researched.
    fn learn(c: &mut Campaign, ids: &[ResearchId]) {
        c.lab.known.extend(ids.iter().map(|&research| ResearchOrder { research, queued_by: P1 }));
    }

    fn rich() -> Campaign {
        let mut c = Campaign::new();
        c.ledger.stock = Lines { water: 1e4, nickel_iron: 1e5, pgm_ore: 1e5, carbon: 1e5, nitrogen: 1e5 };
        c.ledger.spares = Spares { laser_crystals: 99, electronics: 99, superconductors: 99 };
        c
    }

    fn standing(report: &DepartureReport, line: Line) -> Standing {
        report.standings.iter().find(|(l, _)| *l == line).unwrap().1
    }

    #[test]
    fn stage_table_follows_the_design() {
        assert!(StageId::ALL.iter().enumerate().all(|(i, &s)| s.info().id == s && s.number() == i as u32 + 1));
        let main = &STAGES[..5];
        let legs: Vec<f64> = [EARTH_LEG_DAYS].into_iter().chain(main[..4].iter().map(|s| s.next_leg_days)).collect();
        assert_eq!(legs, [300.0, 180.0, 180.0, 300.0, 365.0], "core-loop §8's legs");
        assert_eq!((STAGES[4].next_leg_days / 365.0).round(), 3.0, "then 3 years to Saturn");
        assert_eq!(main.iter().map(|s| s.window_days).collect::<Vec<_>>(), [45.0, 60.0, 90.0, 110.0, 120.0]);

        // R₀ along R(x) lands on core-loop §1's water at the close.
        for (stage, close) in main.iter().zip([27.0, 31.0, 40.0, 44.0, 46.0]) {
            let at_close = late_water(stage.water_open, stage.window_days, stage.next_leg_days);
            assert!((at_close / close - 1.0).abs() < 0.03, "{}: {at_close:.1} kt against {close}", stage.name);
        }
        assert!(STAGES[0].water_aboard >= late_water(19.3, 45.0, 180.0), "stage 1's carried water covers its line");

        for stage in main {
            let n = stage.id.number();
            assert_eq!(stage.lines.contains(&Line::Carbon), n >= 3, "carbon from stage 3");
            assert_eq!(stage.lines.contains(&Line::Nitrogen), n >= 4, "nitrogen from stage 4");
            assert_eq!(stage.waits, n >= 2, "waiting arrives with the drones at stage 2");
            assert!(!stage.optional);
        }
        for pair in main.windows(2) {
            assert!(pair[1].sunlight() < pair[0].sunlight(), "it gets darker outward");
            assert!(Line::ALL.iter().all(|&l| pair[1].targets[l] >= pair[0].targets[l]), "targets never fall");
        }
        assert!(STAGES[5].optional && (STAGES[5].sunlight() - 0.011).abs() < 0.001);
    }

    #[test]
    fn rx_prices_lateness_on_the_fitted_curve() {
        // The time-gate note's Lambert figures for 2.7→3.1 AU with the arrival fixed.
        let plan = StagePlan::on_time(StageId::MidBelt);
        for (day, kt) in [(0.0, 19.6), (7.0, 20.4), (14.0, 21.4), (30.0, 23.9), (60.0, 30.7)] {
            let fit = plan.water_needed(day);
            assert!((fit / kt - 1.0).abs() < 0.03, "day {day}: fit {fit:.2} kt, solver {kt} kt");
        }
        let h = 1e-3;
        let slope = (plan.water_needed(30.0 + h) - plan.water_needed(30.0 - h)) / (2.0 * h);
        assert!((plan.target_per_day(Line::Water, 30.0) - slope).abs() < 1e-6);
        assert_eq!(plan.target_per_day(Line::NickelIron, 30.0), 0.0, "fixed targets don't rise");
        assert_eq!(plan.water_needed(-10.0), plan.water_open, "leaving before day 0 costs R₀");
    }

    #[test]
    fn every_line_has_a_floor_and_a_target() {
        let plan = StagePlan::on_time(StageId::Hildas);
        assert_eq!(plan.target(Line::NickelIron, 50.0), 1100.0, "metal and ore targets are the old minimums");
        assert!((plan.floor(Line::NickelIron, 50.0) - FLOOR_SHARE * 1100.0).abs() < 1e-9);
        assert!((plan.floor(Line::Nitrogen, 0.0) - FLOOR_SHARE * 200.0).abs() < 1e-9);
        assert_eq!(plan.target(Line::Water, 20.0), plan.water_needed(20.0), "water's target is R(x)");

        // Water's floor: the long way round's R₀ less what one loan can lend.
        // A full jacket holds 30 kt above its floor, but a single loan is capped.
        assert_eq!(plan.shield_lendable, MAX_LOAN_KT);
        const { assert!(JACKET_KT - JACKET_FLOOR_KT > MAX_LOAN_KT) };
        assert!((plan.floor(Line::Water, 0.0) - (29.4 - 10.0)).abs() < 1e-9, "the Hildas' 29.4 kt less one loan");
        for (stage, floor) in [(StageId::MidBelt, 9.6), (StageId::OuterBelt, 16.4), (StageId::Trojans, 30.5)] {
            let on_time = StagePlan::on_time(stage);
            assert!(
                (on_time.floor(Line::Water, 0.0) - floor).abs() < 1e-9,
                "{stage:?}: {}",
                on_time.floor(Line::Water, 0.0)
            );
        }

        // The long way round from the Hildas misses the Trojans' window after day 104.
        assert!((plan.long_way_until - 104.1).abs() < 0.1, "{}", plan.long_way_until);
        assert!(long_way_late_days(plan.long_way_until, 365.0) <= 120.0 - MIN_WINDOW_LEFT_DAYS + 1e-9);
        let mut thin = plan.clone();
        thin.shield_lendable = 5.0;
        assert!((thin.floor(Line::Water, 100.0) - 24.4).abs() < 1e-9, "R₀ − 5 while the long way round reaches");
        assert!((thin.floor(Line::Water, 108.0) - (thin.water_needed(108.0) - 5.0)).abs() < 1e-9, "then R(x) − 5");
        assert_eq!(StagePlan::on_time(StageId::MidBelt).long_way_until, 60.0, "always reaches the outer belt");

        assert_eq!(plan.standing(Line::PgmOre, 0.0, 300.0), Standing::MetTarget);
        assert_eq!(plan.standing(Line::PgmOre, 0.0, 180.0), Standing::BetweenFloorAndTarget);
        assert_eq!(plan.standing(Line::PgmOre, 0.0, 179.0), Standing::BelowFloor);
        assert_eq!(plan.standing(Line::Water, 0.0, 19.0), Standing::BelowFloor, "water's floor bites at every stop");
        let rings = StagePlan::on_time(StageId::SaturnRings);
        assert_eq!((rings.target(Line::NickelIron, 0.0), rings.floor(Line::PgmOre, 0.0)), (0.0, 0.0), "off the board");
    }

    #[test]
    fn each_swarm_is_2_7_times_wider_at_its_close() {
        for &stage in &StageId::ALL {
            let plan = StagePlan::on_time(stage);
            assert_eq!(plan.spread(0.0), 1.0, "spread is 1 at window day 0");
            assert!((plan.spread(plan.window_days) - CLOSE_SPREAD).abs() < 1e-9, "{stage:?}");
            assert!((plan.density(plan.window_days) - CLOSE_SPREAD.powi(-3)).abs() < 1e-12);
            let half = plan.spread(plan.window_days / 2.0);
            assert!((half - (1.0 + CLOSE_SPREAD) / 2.0).abs() < 1e-9, "linear in days");
        }
        assert!((StageId::MidBelt.info().swarm_age_days() - 35.3).abs() < 0.1, "the briefing's age");
        assert!((StageId::Trojans.info().swarm_age_days() - 70.6).abs() < 0.1);

        // Drive thrust moves the close, not the swarm.
        let mut c = rich();
        learn(&mut c, &[ResearchId::Machining]);
        c.buy(UpgradeId::DriveThrust, P1).unwrap();
        let plan = c.plan().unwrap();
        assert_eq!(plan.window_days, 45.0 * 1.25);
        assert!((plan.spread(plan.window_days) - (1.0 + 1.7 * 1.25)).abs() < 1e-9);
    }

    #[test]
    fn the_voyage_takes_about_six_and_a_half_years_however_long_the_crew_waits() {
        let dates: Vec<f64> = StageId::ALL.iter().map(|s| s.window_opens()).collect();
        assert_eq!(dates, [300.0, 480.0, 660.0, 960.0, 1325.0, 2421.0], "fixed arrival dates");

        for share in [0.1, 0.9] {
            let mut c = Campaign::new();
            for &date in &dates[..5] {
                assert_eq!(c.plan().unwrap().arrival_day(), date, "waiting never moves an arrival");
                play(&mut c, share, 0.0, 0.0);
            }
            let end = c.epilogue().unwrap();
            assert_eq!(end.voyage_days, 2421.0);
            assert!((6.5..6.7).contains(&end.voyage_years), "{} years", end.voyage_years);
            assert_eq!(end.stops.len(), 5);
        }

        let mut c = Campaign::new();
        for _ in 0..4 {
            play(&mut c, 0.75, 0.0, 0.0);
        }
        c.set_final_leg(FinalLeg::ViaRings).unwrap();
        assert!((c.plan().unwrap().water_open - RINGS_ROUTE_WATER).abs() < 1e-9);
        play(&mut c, 0.75, 0.0, 0.0);
        assert_eq!((c.phase(), c.stage()), (Phase::Shop, StageId::SaturnRings));
        assert_eq!(c.plan().unwrap().arrival_day(), 2421.0);
        assert_eq!(c.set_final_leg(FinalLeg::Direct), Err(CampaignError::RouteLocked));
        play(&mut c, 0.75, 0.0, 0.0);
        let rings = c.epilogue().unwrap();
        assert_eq!(rings.stops.last(), Some(&StageId::SaturnRings));
        assert_eq!(rings.voyage_days, 2421.0 + 120.0, "the rings add their climb to Titan");
    }

    #[test]
    fn upgrades_and_research_are_well_formed_and_all_reachable() {
        assert_eq!((UPGRADES.len(), RESEARCH.len()), (17, 6));
        for (i, upgrade) in UPGRADES.iter().enumerate() {
            assert_eq!(upgrade.id as usize, i, "table order matches the enum");
            assert_eq!(UpgradeId::ALL[i], upgrade.id);
            assert!(!upgrade.effects.is_empty() && !upgrade.trade_off.is_empty(), "{}", upgrade.name);
            assert!(!upgrade.requires.contains(&upgrade.id));
            assert!(upgrade.cost.lines.is_valid());
            if upgrade.cost.lines.carbon > 0.0 {
                assert!(upgrade.requires.contains(&UpgradeId::VolatilesStill), "spending carbon needs the still");
            }
        }
        for (i, research) in RESEARCH.iter().enumerate() {
            assert_eq!(research.id as usize, i, "table order matches the enum");
            assert_eq!(ResearchId::ALL[i], research.id);
            assert!(!research.effects.is_empty() && !research.trade_off.is_empty(), "{}", research.name);
            assert!(!research.requires.contains(&research.id) && research.days > 0.0);
        }
        assert_eq!(RESEARCH.iter().map(|r| r.days).sum::<f64>(), 1800.0);

        // With unlimited time, queueing whatever is unlocked reaches every
        // project, and with unlimited stock, buying whatever is unlocked
        // reaches every upgrade: no cycles.
        let mut c = rich();
        while ResearchId::ALL.iter().any(|&id| c.queue_research(id, P1).is_ok()) {}
        assert_eq!(c.lab.advance(1e4).len(), RESEARCH.len());
        while UpgradeId::ALL.iter().any(|&id| c.buy(id, P1).is_ok()) {}
        assert_eq!(c.owned.len(), UPGRADES.len());

        // The spares the upgrades need fit the stock, with a little left for repairs.
        let mut needed = Spares::NONE;
        for upgrade in &UPGRADES {
            for spare in Spare::ALL {
                needed[spare] += upgrade.cost.spares[spare];
            }
        }
        assert_eq!(needed, Spares { laser_crystals: 3, electronics: 5, superconductors: 1 });
        assert!(Spare::ALL.iter().all(|&s| needed[s] <= STARTING_SPARES[s]));
        assert_eq!(STARTING_SPARES.electronics - needed.electronics, 1, "one left for repairs");
    }

    #[test]
    fn the_refinery_brings_melters_and_drones_come_separately() {
        let mut c = rich();
        learn(&mut c, &[ResearchId::Machining]);
        c.buy(UpgradeId::Refinery1, P1).unwrap();
        assert_eq!((c.loadout().refinery_rate, c.loadout().extra_drones), (1.4, 0));
        c.buy(UpgradeId::DroneFlight, P1).unwrap();
        assert_eq!(c.loadout().extra_drones, 4);
    }

    #[test]
    fn the_heat_upgrade_is_a_multiple_of_the_stock_fit() {
        let stock = Loadout::stock();
        assert_eq!((stock.sink_scale, stock.radiator_scale, stock.radiator_panels_down), (1.0, 1.0, 0));
        let mut c = rich();
        learn(&mut c, &[ResearchId::Machining]);
        c.buy(UpgradeId::HeatSink, P1).unwrap();
        let fit = c.loadout();
        assert_eq!((fit.sink_scale, fit.radiator_scale, fit.tug_extra_mass), (3.0, 3.0, 6.0));

        // On maintenance's bent stock fit (8.5 GJ sink, 50 MW radiators), three
        // times the radiators outrun a stock beam's 108 MW of waste heat.
        let waste = |beam_kw: f64| beam_kw * 1e3 * 1.2 * 600.0; // W on the cut-rate bend
        assert!(50e6 * fit.radiator_scale > waste(150.0));
        // A 1 MW head frees a 25 t nickel-iron block in 87 s × 0.15 and nets
        // about 7.4 GJ into the sink, so a tripled sink (90% usable) holds about three.
        let block_time = 87.0 * 0.15;
        let net = (waste(1000.0) - 50e6 * fit.radiator_scale) * block_time;
        let blocks = 0.9 * 8.5e9 * fit.sink_scale / net;
        assert!((2.5..3.5).contains(&blocks), "{blocks:.1} blocks per sink");
    }

    #[test]
    fn buying_needs_prerequisites_research_stock_and_the_shop() {
        let mut c = Campaign::new();
        c.ledger.stock = Lines { nickel_iron: 130.0, pgm_ore: 35.0, ..Lines::ZERO };
        assert_eq!(c.buy(UpgradeId::Cutter400, P1), Err(CampaignError::NeedsResearch(ResearchId::Machining)));
        learn(&mut c, &[ResearchId::Machining]);
        assert_eq!(c.buy(UpgradeId::Cutter1000, P1), Err(CampaignError::Requires(UpgradeId::Cutter400)));
        assert_eq!(c.buy(UpgradeId::Cutter400, P1), Err(CampaignError::Short(Line::NickelIron)));

        c.ledger.stock.nickel_iron += 30.0;
        let p2 = CrewSlot(2);
        assert_eq!(c.buy(UpgradeId::Cutter400, p2), Ok(()));
        assert_eq!(c.buy(UpgradeId::Cutter400, P1), Err(CampaignError::Owned(UpgradeId::Cutter400)));
        assert_eq!(c.ledger.stock, Lines::ZERO);
        assert_eq!(c.ledger.spares.electronics, STARTING_SPARES.electronics - 1);
        assert_eq!(c.loadout().cutter_power_kw, 400.0);
        assert_eq!(c.loadout().tug_extra_mass, 1.5);

        c.begin_stage().unwrap();
        assert_eq!(c.buy(UpgradeId::Optics, P1), Err(CampaignError::WrongPhase), "the shop shuts during a stage");
        play_out(&mut c, 10.0);
        c.ledger.stock.nickel_iron = 90.0;
        c.buy(UpgradeId::CatchNet, p2).unwrap();
        assert_eq!(c.buyer(UpgradeId::CatchNet), Some(p2), "the shop shows who bought it");
    }

    /// Leaves the stage in progress on `day`, exactly on every target.
    fn play_out(c: &mut Campaign, day: f64) {
        let plan = c.plan().unwrap();
        let mut held = plan.carried;
        for &line in plan.lines() {
            held[line] = held[line].max(plan.target(line, day));
        }
        c.depart(Departure { day, held }).unwrap();
    }

    #[test]
    fn spares_run_out() {
        let mut c = Campaign::new();
        c.begin_stage().unwrap();
        for _ in 0..STARTING_SPARES.electronics {
            c.use_spare(Spare::Electronics).unwrap();
        }
        assert_eq!(c.use_spare(Spare::Electronics), Err(CampaignError::NoSpare(Spare::Electronics)));
        play_out(&mut c, 10.0);
        c.ledger.stock = Lines { nickel_iron: 100.0, pgm_ore: 50.0, ..Lines::ZERO };
        assert!(c.can_buy(UpgradeId::Optics).is_ok(), "metal and ore are there");
        assert_eq!(c.buy(UpgradeId::Floodlights, P1), Err(CampaignError::NoSpare(Spare::Electronics)));
        assert_eq!(c.ledger.spares.laser_crystals, STARTING_SPARES.laser_crystals, "only electronics were used");
    }

    #[test]
    fn a_floor_missed_at_the_close_ends_the_expedition() {
        let mut c = Campaign::new();
        let report = leave(&mut c, 45.0, |plan, held| held.pgm_ore = plan.floor(Line::PgmOre, 45.0) - 1.0);
        assert_eq!(standing(&report, Line::PgmOre), Standing::BelowFloor);
        assert_eq!(report.ended, Some(EndReason::FloorMissed(Line::PgmOre)));
        assert_eq!(c.phase(), Phase::Ended(EndReason::FloorMissed(Line::PgmOre)));
        assert_eq!(c.begin_stage(), Err(CampaignError::WrongPhase));
        assert_eq!((c.plan(), c.project()), (None, None));
    }

    #[test]
    fn metal_and_ore_below_target_leave_gaps_that_degrade_a_system() {
        let mut c = Campaign::new();
        let report = leave(&mut c, 30.0, |_, held| {
            held.nickel_iron -= 100.0;
            held.pgm_ore -= 40.0;
        });
        assert!(!report.met_targets && report.ended.is_none());
        assert_eq!(standing(&report, Line::NickelIron), Standing::BetweenFloorAndTarget);
        assert_eq!((report.gaps.nickel_iron, report.gaps.pgm_ore), (100.0, 40.0));
        assert_eq!(c.phase(), Phase::Shop, "metal and ore below target need no choice");
        let loadout = c.loadout();
        assert_eq!(loadout.radiator_panels_down, 1, "a radiator panel left unrepaired");
        assert!((loadout.refinery_rate - 0.7 * GAP_REFINERY_SCALE).abs() < 1e-9, "catalyst runs low");

        // The gap is added to the next stop's target, not its floor.
        let plan = c.plan().unwrap();
        assert_eq!(plan.target(Line::NickelIron, 0.0), 900.0 + 100.0);
        assert_eq!(plan.floor(Line::NickelIron, 0.0), FLOOR_SHARE * 900.0);
        assert_eq!(plan.loadout.radiator_panels_down, 1, "the next stop works degraded too");

        // Making up part of it narrows the gap; making up all of it clears it.
        leave(&mut c, 30.0, |_, held| held.nickel_iron -= 60.0);
        assert_eq!((c.ledger().gaps.nickel_iron, c.ledger().gaps.pgm_ore), (60.0, 0.0));
        assert_eq!(c.loadout().refinery_rate, 0.7, "the refinery's catalyst is restocked");
        assert!(leave(&mut c, 30.0, |_, _| {}).met_targets);
        assert_eq!(c.ledger().gaps, Lines::ZERO);
        assert_eq!(c.loadout(), Loadout::stock());
    }

    #[test]
    fn carbon_and_nitrogen_gaps_slow_fabrication_and_ration_the_air() {
        let mut c = Campaign::new();
        c.ledger.gaps = Lines { carbon: 50.0, nitrogen: 20.0, ..Lines::ZERO };
        let loadout = c.loadout();
        assert!(loadout.rations);
        assert_eq!(loadout.fabrication_cost_scale, GAP_FABRICATION_COST);
        let cost = c.cost(UpgradeId::CatchNet);
        assert!((cost.lines.nickel_iron - 90.0 * GAP_FABRICATION_COST).abs() < 1e-9, "slower fabrication costs more");
        c.ledger.stock = Lines { nickel_iron: 90.0, ..Lines::ZERO };
        assert_eq!(c.buy(UpgradeId::CatchNet, P1), Err(CampaignError::Short(Line::NickelIron)));
    }

    #[test]
    fn hauled_feedstock_meets_carbon_and_nitrogen_without_the_still() {
        let mut c = Campaign::new();
        for _ in 0..4 {
            assert!(play(&mut c, 0.5, 0.1, 1.0).met_targets);
        }
        assert!(!c.owns(UpgradeId::VolatilesStill), "nothing bought");
        assert!(c.ledger().stock.carbon > 0.0 && c.ledger().stock.nitrogen > 0.0, "feedstock banked");
        let shielding = c.can_buy(UpgradeId::CabShielding);
        assert_eq!(
            shielding,
            Err(CampaignError::Requires(UpgradeId::VolatilesStill)),
            "spending carbon needs the still"
        );
        c.owned.insert(UpgradeId::VolatilesStill);
        assert_eq!(c.can_buy(UpgradeId::CabShielding), Err(CampaignError::NeedsResearch(ResearchId::Carbonyl)));
    }

    #[test]
    fn the_long_way_round_runs_at_full_physics() {
        let mut c = Campaign::new();
        leave(&mut c, 40.0, |_, _| {});
        let report = leave(&mut c, 60.0, |plan, held| held.water = plan.water_open); // the day-0 water exactly
        assert_eq!(standing(&report, Line::Water), Standing::BetweenFloorAndTarget);
        assert!(report.ended.is_none());
        assert_eq!(c.phase(), Phase::Choosing);
        let offer = report.long_way_round.unwrap();
        assert!((offer.late_days - 70.0).abs() < 1e-9, "60 days of slip on a 180-day leg: {offer:?}");
        assert_eq!(offer.loan, 0.0);
        assert!(report.water_short > MAX_LOAN_KT, "11.1 kt short: more than one loan can cover");
        assert_eq!(report.shield_loan, None);

        let preview = c.preview_choice(FailureChoice::LongWayRound).unwrap();
        c.choose(FailureChoice::LongWayRound).unwrap();
        assert_eq!(c.ledger().shield_loan, 0.0, "the slower leg needs no more water");
        let next = c.plan().unwrap();
        assert_eq!(next.stage, StageId::OuterBelt);
        assert_eq!(next.arrival_day(), 660.0 + 70.0, "the fixed date plus the days late");
        assert_eq!(next.arrival_offset_days, 70.0);
        assert_eq!(next.window_days - next.arrival_offset_days, 20.0, "every day late comes off the window");
        assert!((next.spread(next.arrival_offset_days) - (1.0 + 1.7 * 70.0 / 90.0)).abs() < 1e-9, "the swarm aged");
        assert!(next.water_needed(70.0) > next.water_open, "and the next leg is already 70 days short");
        assert_eq!(preview, c.project().unwrap(), "the dialog's preview is what happens");
        assert_eq!(c.hurry(10.0), Err(CampaignError::CantHurry), "no buying the lateness back");
    }

    #[test]
    fn the_long_way_round_is_partly_late_and_can_borrow_up_to_r0() {
        let mut c = Campaign::new();
        leave(&mut c, 40.0, |_, _| {});
        // Halfway between R₀ and the day's target: half the lateness.
        let report = leave(&mut c, 60.0, |plan, held| held.water = (plan.water_open + plan.water_needed(60.0)) / 2.0);
        assert!((report.long_way_round.unwrap().late_days - 35.0).abs() < 1e-9);
        c.abort().unwrap();

        let mut c = Campaign::new();
        leave(&mut c, 40.0, |_, _| {});
        let report = leave(&mut c, 30.0, |plan, held| held.water = plan.water_open - 4.0);
        let offer = report.long_way_round.unwrap();
        assert_eq!(offer.loan, 4.0, "the jacket tops the tanks up to R₀");
        assert!((offer.late_days - long_way_late_days(30.0, 180.0)).abs() < 1e-9, "the whole lateness");
        c.choose(FailureChoice::LongWayRound).unwrap();
        assert_eq!(c.ledger().shield_loan, 4.0);
        assert_eq!(c.jacket(), JACKET_KT - 4.0);
        assert_eq!(c.plan().unwrap().target(Line::Water, 40.0), c.plan().unwrap().water_needed(40.0) + 4.0);
    }

    #[test]
    fn the_long_way_round_is_not_offered_when_it_would_miss_the_next_window() {
        let mut c = Campaign::new();
        for _ in 0..3 {
            play(&mut c, 0.5, 0.0, 0.0);
        }
        // Past day 104 at the Hildas the whole long way round would arrive
        // after the Trojans' 120-day window, so the floor is the day's need
        // less one loan. A partly late one still fits when the tanks are only
        // a little short.
        let mut c2 = c.clone();
        let mut short = 0.0;
        let report = leave(&mut c2, 110.0, |plan, held| {
            assert!(110.0 > plan.long_way_until);
            assert!((plan.floor(Line::Water, 110.0) - (plan.water_needed(110.0) - MAX_LOAN_KT)).abs() < 1e-9);
            held.water = plan.water_needed(110.0) - 8.0;
            short = 8.0;
        });
        assert_eq!(standing(&report, Line::Water), Standing::BetweenFloorAndTarget);
        assert!((report.shield_loan.unwrap() - short).abs() < 1e-9);
        let partly = report.long_way_round.unwrap().late_days;
        assert!(partly < 120.0 - MIN_WINDOW_LEFT_DAYS, "{partly} days late still reaches the Trojans");
        c2.choose(FailureChoice::ShieldLoan).unwrap();
        assert!((c2.jacket() - (JACKET_KT - short)).abs() < 1e-9);
        assert!(c2.jacket() >= JACKET_FLOOR_KT, "a loan never takes the jacket below its floor");

        // Just below R₀ at the close is 14 kt short: no long way round, more
        // than a loan can cover, so below the floor, and the expedition ends.
        let report = leave(&mut c, 110.0, |plan, held| held.water = plan.water_open - 0.4);
        assert_eq!(standing(&report, Line::Water), Standing::BelowFloor);
        assert_eq!((report.long_way_round, report.shield_loan), (None, None));
        assert!(report.ended.is_some());
    }

    #[test]
    fn a_shield_loan_is_refilled_at_the_next_stop() {
        let mut c = Campaign::new();
        leave(&mut c, 40.0, |_, _| {});
        let report = leave(&mut c, 50.0, |plan, held| held.water = plan.water_needed(50.0) - 5.0);
        assert!((report.shield_loan.unwrap() - 5.0).abs() < 1e-9);
        c.choose(FailureChoice::ShieldLoan).unwrap();
        assert!((c.jacket() - (JACKET_KT - 5.0)).abs() < 1e-9);
        let plan = c.plan().unwrap();
        assert!((plan.owed.water - 5.0).abs() < 1e-9);
        assert!((plan.target(Line::Water, 0.0) - (plan.water_open + 5.0)).abs() < 1e-9, "refilled as extra target");
        assert_eq!(plan.shield_lendable, MAX_LOAN_KT, "25 kt still above the jacket's floor, but one loan is capped");
        assert_eq!(plan.arrival_offset_days, 0.0, "on time");

        // Water over the leg's need refills the jacket, partly here...
        let report = leave(&mut c, 20.0, |plan, held| held.water = plan.water_needed(20.0) + 2.0);
        assert!((report.repaid - 2.0).abs() < 1e-9 && report.shield_loan.is_none());
        assert_eq!(standing(&report, Line::Water), Standing::BetweenFloorAndTarget);
        assert_eq!(c.phase(), Phase::Shop, "the rest rolls over; no choice needed");
        assert!((c.ledger().shield_loan - 3.0).abs() < 1e-9);
        // ...and fully at the next.
        assert!(leave(&mut c, 20.0, |_, _| {}).met_targets);
        assert!(c.ledger().shield_loan.abs() < 1e-9);
        assert!((c.jacket() - JACKET_KT).abs() < 1e-9, "the jacket is topped back up");
    }

    #[test]
    fn a_lost_tug_is_replaced_for_nickel_iron_while_spares_last() {
        let mut c = Campaign::new();
        c.begin_stage().unwrap();
        let before = c.plan().unwrap();
        for _ in 0..SPARE_TUGS {
            c.replace_tug().unwrap();
        }
        assert_eq!(c.replace_tug(), Err(CampaignError::NoSpareTug));
        let after = c.plan().unwrap();
        let fit_out = 2.0 * TUG_REPLACEMENT_IRON;
        assert_eq!(after.target(Line::NickelIron, 0.0), before.target(Line::NickelIron, 0.0) + fit_out);
        assert_eq!(after.floor(Line::NickelIron, 0.0), before.floor(Line::NickelIron, 0.0), "the target only");
        assert_eq!(c.ledger().spare_tugs, 0);
        assert_eq!(c.ledger().history[0].tugs_lost, SPARE_TUGS);
    }

    #[test]
    fn water_buys_an_earlier_arrival() {
        let mut c = Campaign::new();
        assert_eq!(c.hurry(10.0), Err(CampaignError::CantHurry), "the leg from Earth is flown");
        leave(&mut c, 30.0, |_, _| {});
        c.ledger.stock.water = 15.0;

        let most = c.max_hurry_days();
        assert!((most - 35.3 / 2.0).abs() < 0.1, "halfway back to the mid belt swarm's break-up: {most}");
        let spent = c.hurry(most).unwrap();
        let expected = late_water(19.3, 30.0 + most, 180.0) - late_water(19.3, 30.0, 180.0);
        assert!((spent - expected).abs() < 1e-9 && spent > 0.0, "{spent} kt");
        assert_eq!(c.hurry(0.5), Err(CampaignError::CantHurry), "no earlier than that");
        let plan = c.plan().unwrap();
        assert!((plan.arrival_offset_days + most).abs() < 1e-9);
        assert!((plan.arrival_day() - (480.0 - most)).abs() < 1e-9);
        assert!((plan.window_days - plan.arrival_offset_days - (60.0 + most)).abs() < 1e-9, "a longer window");
        assert!((plan.spread(plan.arrival_offset_days) - MIN_ARRIVAL_SPREAD).abs() < 1e-9, "a denser swarm");
        assert!((plan.carried.water - (15.0 - spent)).abs() < 1e-9);
    }

    #[test]
    fn upgrades_and_research_change_what_the_next_stage_asks() {
        let mut c = rich();
        learn(&mut c, &[ResearchId::Machining, ResearchId::Carbonyl, ResearchId::DriveTuning]);
        for id in [UpgradeId::VolatilesStill, UpgradeId::Refinery1, UpgradeId::ShieldJacket] {
            c.buy(id, P1).unwrap();
        }
        play(&mut c, 0.5, 0.0, 0.0);

        let plan = c.plan().unwrap();
        assert!((plan.water_open - 19.6 * 0.83 * 1.04).abs() < 1e-9);
        assert!((plan.window_days - 60.0 * 0.9).abs() < 1e-9);
        assert!((plan.target(Line::PgmOre, 0.0) - 240.0 * 1.25).abs() < 1e-9);
        assert!((plan.floor(Line::PgmOre, 0.0) - FLOOR_SHARE * 240.0 * 1.25).abs() < 1e-9);
        assert_eq!(plan.shield_lendable, MAX_LOAN_KT, "a thicker jacket makes room for more loans, not a bigger one");
        assert!((c.jacket() - (JACKET_KT + 10.0)).abs() < 1e-9);
        let loadout = plan.loadout;
        assert!((loadout.refinery_rate - (0.7 - 0.1 + 0.7)).abs() < 1e-9);
        assert_eq!((loadout.extra_drones, loadout.fabrication_tier, loadout.volatiles_still), (0, 2, true));
    }

    #[test]
    fn the_projection_shows_an_unrecoverable_run_in_time_to_abort() {
        let mut c = Campaign::new();
        let projection = c.project().unwrap();
        assert_eq!(projection.stops.len(), 5);
        assert_eq!(projection.titan_day, 2421.0);
        let first = &projection.stops[0];
        assert_eq!((first.stage, first.days_left, first.spread), (StageId::InnerBelt, 45.0, 1.0));
        assert_eq!(first.to_haul, Lines { nickel_iron: 700.0, pgm_ore: 160.0, ..Lines::ZERO });
        assert_eq!(first.best_day, 0.0, "stage 1 can't wait, so its best day is arrival");
        assert!(projection.stops.iter().all(|s| s.verdict == Verdict::Comfortable), "{projection:#?}");
        assert_eq!(projection.verdict, Verdict::Comfortable);

        // A big loan to refill makes the next stop tight.
        leave(&mut c, 30.0, |_, _| {});
        c.ledger.stock = Lines::ZERO;
        c.ledger.shield_loan = 20.0;
        let projection = c.project().unwrap();
        assert_eq!(projection.stops[0].verdict, Verdict::Tight, "{:#?}", projection.stops[0]);
        assert!((projection.stops[0].floors.water - 9.6).abs() < 1e-9, "19.6 kt less the 10 kt left to lend");
        assert_eq!(projection.stops[1].verdict, Verdict::Comfortable, "later stops assume the loan refilled");

        // A drained jacket and a late arrival with days to spare but not enough: unrecoverable.
        c.ledger.shield_loan = 30.0;
        c.leg.late_days = 45.0;
        let projection = c.project().unwrap();
        let next = &projection.stops[0];
        assert_eq!(next.days_left, 15.0);
        assert!(next.floors.water > next.carried.water + 0.7 * 15.0, "{next:#?}");
        assert_eq!((next.verdict, projection.verdict), (Verdict::Unrecoverable, Verdict::Unrecoverable));

        c.abort().unwrap();
        assert_eq!(c.phase(), Phase::Ended(EndReason::Aborted));
        assert_eq!(c.abort(), Err(CampaignError::WrongPhase));
    }

    #[test]
    fn refusals_list_everything_that_stops_a_purchase_and_nothing_once_owned() {
        let mut c = Campaign::new();
        let list = UpgradeId::Head3um.info().cost;
        assert_eq!(
            c.refusals(UpgradeId::Head3um, list),
            [
                CampaignError::Requires(UpgradeId::Head2um),
                CampaignError::NeedsResearch(ResearchId::GlassFibre),
                CampaignError::Short(Line::NickelIron),
                CampaignError::Short(Line::PgmOre),
            ],
            "it starts with crystals enough"
        );
        c.ledger.spares = Spares::NONE;
        c.ledger.stock = Lines { nickel_iron: 60.0, pgm_ore: 60.0, ..Lines::ZERO };
        c.owned.insert(UpgradeId::Head2um);
        learn(&mut c, &[ResearchId::GlassFibre]);
        assert_eq!(c.refusals(UpgradeId::Head3um, list), [CampaignError::NoSpare(Spare::LaserCrystal)]);
        c.ledger.spares.laser_crystals = 2;
        assert_eq!(c.refusals(UpgradeId::Head3um, list), []);
        assert_eq!(c.can_buy_at(UpgradeId::Head3um, list), Ok(()));
        c.begin_stage().unwrap();
        assert_eq!(c.refusals(UpgradeId::Head3um, list)[0], CampaignError::WrongPhase);
        assert_eq!(c.refusals(UpgradeId::Head2um, list), [CampaignError::Owned(UpgradeId::Head2um)]);
    }

    #[test]
    fn salvage_is_paid_from_the_stock_and_the_rest_is_owed() {
        let price = Lines { nickel_iron: 30.0, pgm_ore: 20.0, ..Lines::ZERO };
        let mut c = Campaign::new();
        c.ledger.stock = Lines { nickel_iron: 100.0, pgm_ore: 5.0, ..Lines::ZERO };
        assert_eq!(c.salvage_debt(price), Lines { pgm_ore: 15.0, ..Lines::ZERO });
        c.salvage(Spare::LaserCrystal, price).unwrap();
        assert_eq!(c.ledger.spares.laser_crystals, STARTING_SPARES.laser_crystals + 1);
        assert_eq!(c.ledger.stock, Lines { nickel_iron: 70.0, ..Lines::ZERO });
        assert_eq!(c.ledger.gaps, Lines { pgm_ore: 15.0, ..Lines::ZERO });
        assert_eq!(c.plan().unwrap().owed.pgm_ore, 15.0, "the next stop asks for it");
        assert_eq!(c.salvage(Spare::Superconductor, Lines::ZERO), Err(CampaignError::NoSpare(Spare::Superconductor)));

        // A stop's stores may run out; the plan it settles on grows by the price.
        let plan = c.begin_stage().unwrap();
        assert_eq!(c.salvage(Spare::LaserCrystal, price), Err(CampaignError::NoSpare(Spare::LaserCrystal)));
        while c.use_spare(Spare::LaserCrystal).is_ok() {}
        c.salvage(Spare::LaserCrystal, price).unwrap();
        assert_eq!(c.plan().unwrap().owed, plan.owed + price);
        assert_eq!(c.plan().unwrap().floor(Line::NickelIron, 0.0), plan.floor(Line::NickelIron, 0.0));
    }

    #[test]
    fn a_crew_with_none_of_a_spare_can_always_have_one() {
        let mut c = Campaign::new();
        for _ in 0..SALVAGE.laser_crystals {
            assert!(c.salvage_left(Spare::LaserCrystal) > 0);
            c.salvage(Spare::LaserCrystal, Lines::ZERO).unwrap();
        }
        assert_eq!(c.salvage_left(Spare::LaserCrystal), 0, "no hoarding");
        for _ in 0..20 {
            while c.use_spare(Spare::LaserCrystal).is_ok() {}
            assert_eq!(c.salvage_left(Spare::LaserCrystal), 1);
            c.salvage(Spare::LaserCrystal, Lines::ZERO).unwrap();
            assert_eq!(c.salvage_left(Spare::LaserCrystal), 0);
        }
    }

    #[test]
    fn a_restarted_stage_is_the_one_that_began() {
        let mut c = Campaign::starting_at(StageId::MidBelt);
        assert_eq!(c.restart_stage(), Err(CampaignError::WrongPhase), "nothing to restart in the shop");
        c.queue_research(ResearchId::DriveTuning, P1).unwrap();
        c.lab.advance(100.0);
        let plan = c.begin_stage().unwrap();
        let began = c.clone();

        c.move_research(ResearchId::DriveTuning, 0).unwrap();
        c.queue_research(ResearchId::Machining, P1).unwrap();
        c.move_research(ResearchId::Machining, 0).unwrap();
        c.queue_research(ResearchId::PulsedMode, P1).unwrap();
        c.research_days(50.0).unwrap();
        assert!(c.known(ResearchId::Machining));
        while c.use_spare(Spare::LaserCrystal).is_ok() {}
        c.salvage(Spare::LaserCrystal, Lines { nickel_iron: 9.0, ..Lines::ZERO }).unwrap();

        assert_eq!(c.restart_stage().unwrap(), plan);
        assert_eq!(c.plan().unwrap(), plan);
        assert_eq!(c.ledger, began.ledger, "the spares, the salvage and the history as they were");
        let queue: Vec<ResearchId> = c.research_queue().iter().map(|o| o.research).collect();
        assert_eq!(queue, [ResearchId::Machining, ResearchId::DriveTuning, ResearchId::PulsedMode]);
        assert_eq!(c.lab.progress, began.lab.progress, "only the days before the stop");
        assert!(c.lab.known.is_empty());
        // Restarting twice changes nothing more.
        let once = c.clone();
        c.restart_stage().unwrap();
        assert_eq!(c, once);
    }

    #[test]
    fn saves_round_trip_between_stages() {
        let mut c = Campaign::new();
        c.queue_research(ResearchId::Machining, P1).unwrap();
        c.queue_research(ResearchId::Carbonyl, CrewSlot(2)).unwrap();
        play(&mut c, 0.8, 0.5, 0.0);
        c.buy(UpgradeId::VolatilesStill, P1).unwrap();
        c.set_final_leg(FinalLeg::ViaRings).unwrap();
        c.ledger.gaps.pgm_ore = 12.0;

        let json = c.to_json();
        let loaded = Campaign::from_json(&json).unwrap();
        assert_eq!(loaded, c);
        assert_eq!(loaded.plan(), c.plan());
        assert_eq!(loaded.buyer(UpgradeId::VolatilesStill), Some(P1));
        assert!(loaded.known(ResearchId::Machining));
        assert_eq!(loaded.research_head(), c.research_head());
        assert_eq!(loaded.queued_by(ResearchId::Carbonyl), Some(CrewSlot(2)));
        assert_eq!(loaded.loadout(), c.loadout(), "rebuilt from the upgrades, research and gaps");

        let wrong_version = json.replacen(&format!("\"version\":{SAVE_VERSION}"), "\"version\":999", 1);
        assert!(matches!(Campaign::from_json(&wrong_version), Err(CampaignError::BadSave(_))));
        assert!(matches!(Campaign::from_json("{\"phase\":"), Err(CampaignError::BadSave(_))));
    }

    #[test]
    fn a_stage_saved_before_the_cutter_had_diodes_gets_them_on_loading() {
        let mut c = Campaign::new();
        c.begin_stage().unwrap();
        c.owned.insert(UpgradeId::Cutter400);
        c.active.as_mut().unwrap().loadout = Loadout::having(&[UpgradeId::Cutter400]);
        let mut old: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        old["active"]["loadout"].as_object_mut().unwrap().remove("diodes").expect("a save holds the diodes");
        let loaded = Campaign::from_json(&old.to_string()).unwrap();
        assert_eq!(loaded.loadout().diodes, COOL_DIODES);
        assert_eq!(loaded, c);
    }

    /// The research queue the briefings point at: machining for the mid
    /// belt's shop, carbonyl chemistry for the Hildas' sealed hold, the
    /// cutter modes, then the rest.
    const SENSIBLE: [ResearchId; 6] = [
        ResearchId::Machining,
        ResearchId::Carbonyl,
        ResearchId::AdaptiveFocus,
        ResearchId::PulsedMode,
        ResearchId::GlassFibre,
        ResearchId::DriveTuning,
    ];

    #[test]
    fn a_crew_on_the_research_curve_affords_about_two_thirds_of_the_shop() {
        // Roughly the order the briefings point at.
        const WISHLIST: [UpgradeId; 17] = [
            UpgradeId::Refinery1,
            UpgradeId::DroneFlight,
            UpgradeId::VolatilesStill,
            UpgradeId::CatchNet,
            UpgradeId::Optics,
            UpgradeId::TugTankage,
            UpgradeId::Floodlights,
            UpgradeId::SealedHold,
            UpgradeId::HeatSink,
            UpgradeId::Cutter400,
            UpgradeId::Head2um,
            UpgradeId::CabShielding,
            UpgradeId::Refinery2,
            UpgradeId::Head3um,
            UpgradeId::Cutter1000,
            UpgradeId::DriveThrust,
            UpgradeId::ShieldJacket,
        ];
        let mut c = Campaign::new();
        for id in SENSIBLE {
            c.queue_research(id, P1).unwrap();
        }
        // The research note's curve: 40–60% over at stage 1, 30–40% at stage 2, then about 30%.
        for (extra, water) in [(0.5, 0.0), (0.35, 3.0), (0.3, 4.0), (0.3, 5.0)] {
            assert!(play(&mut c, 0.8, extra, water).met_targets);
            while WISHLIST.iter().any(|&id| c.buy(id, P1).is_ok()) {}
        }
        assert_eq!(c.stage(), StageId::Trojans);
        let owned = c.owned.len();
        let share = owned as f64 / UPGRADES.len() as f64;
        println!("{owned} of {} before stage 5, {:?} left: {:?}", UPGRADES.len(), c.ledger().stock, c.owned);
        assert!((0.6..=0.72).contains(&share), "{owned} of {} before stage 5: {:?}", UPGRADES.len(), c.owned);
    }

    #[test]
    fn research_runs_through_legs_and_waits_one_project_at_a_time() {
        let mut c = Campaign::new();
        c.queue_research(ResearchId::Machining, P1).unwrap();
        c.queue_research(ResearchId::Carbonyl, P1).unwrap();
        let head = ResearchProgress { research: ResearchId::Machining, done_days: 0.0, days_left: 90.0 };
        assert_eq!(c.research_head(), Some(head));

        // Stage 1 can't wait. The leg from a burn on day 0 to the mid belt
        // takes 180 days: machining, then 90 into carbonyl chemistry.
        leave(&mut c, 0.0, |_, _| {});
        assert!(c.known(ResearchId::Machining) && !c.known(ResearchId::Carbonyl));
        assert_eq!(c.lab().progress(ResearchId::Carbonyl), 90.0);
        assert_eq!(c.ledger().history[0].researched, [ResearchId::Machining]);
        assert_eq!(c.loadout().fabrication_tier, 1, "in the shop, and installed in the next plan");

        // Waits count double: 20 days at the mid belt earn 40, then the
        // 160-day leg that's left earns 160.
        leave(&mut c, 20.0, |_, _| {});
        assert_eq!(c.ledger().history[1].waited_days, 20.0);
        assert!((c.lab().progress(ResearchId::Carbonyl) - 290.0).abs() < 1e-9);

        // Carbonyl chemistry finishes 5 days into the outer belt: known at
        // once, but the crew installs it on the leg, so this stop's loadout stays.
        c.begin_stage().unwrap();
        assert_eq!(c.research_days(4.0), Ok(vec![]));
        assert_eq!(c.research_days(1.0), Ok(vec![ResearchId::Carbonyl]));
        assert!(c.known(ResearchId::Carbonyl));
        assert_eq!((c.plan().unwrap().loadout.fabrication_tier, c.loadout().fabrication_tier), (1, 1));
        assert_eq!(c.research_head(), None, "nothing queued: the days go unused");
        assert_eq!(c.research_days(-1.0), Err(CampaignError::BadDays));
        play_out(&mut c, 40.0);
        assert_eq!(c.plan().unwrap().loadout.fabrication_tier, 2, "the next plan has it");
        assert_eq!(c.research_days(1.0), Err(CampaignError::WrongPhase), "waits happen at a stop");
    }

    #[test]
    fn the_queue_keeps_prerequisites_ahead_and_records_who_queued() {
        use ResearchId::*;
        let order = |c: &Campaign| c.research_queue().iter().map(|o| o.research).collect::<Vec<_>>();
        let mut c = Campaign::new();
        let p2 = CrewSlot(2);
        assert_eq!(c.queue_research(Carbonyl, P1), Err(CampaignError::NeedsResearch(Machining)));
        c.queue_research(Machining, P1).unwrap();
        c.queue_research(Carbonyl, p2).unwrap();
        c.queue_research(GlassFibre, p2).unwrap();
        c.queue_research(PulsedMode, P1).unwrap();
        assert_eq!(c.queue_research(Machining, P1), Err(CampaignError::Queued(Machining)));
        assert_eq!(c.queued_by(Carbonyl), Some(p2));

        // Nothing moves ahead of what it needs; anything else can.
        assert_eq!(c.move_research(Carbonyl, 0), Err(CampaignError::NeedsResearch(Machining)));
        assert_eq!(c.move_research(Machining, 9), Err(CampaignError::NeedsResearch(Machining)));
        c.move_research(PulsedMode, 0).unwrap();
        assert_eq!(order(&c), [PulsedMode, Machining, Carbonyl, GlassFibre]);

        // Unqueueing takes what needs it too, and keeps the days put in.
        c.begin_stage().unwrap();
        c.research_days(50.0).unwrap(); // 100 research days at a stop
        assert_eq!(c.unqueue_research(Machining), Ok(vec![Machining, Carbonyl, GlassFibre]));
        assert_eq!(c.unqueue_research(PulsedMode), Ok(vec![PulsedMode]));
        assert_eq!(c.unqueue_research(PulsedMode), Err(CampaignError::NotQueued(PulsedMode)));
        assert!(c.research_queue().is_empty());
        assert_eq!(c.lab().progress(PulsedMode), 100.0);
        c.queue_research(PulsedMode, p2).unwrap();
        assert_eq!(c.research_head().unwrap().days_left, 50.0);
        assert_eq!(c.research_days(60.0), Ok(vec![PulsedMode]));
        assert_eq!(c.queue_research(PulsedMode, P1), Err(CampaignError::Known(PulsedMode)));
        assert_eq!(c.queued_by(PulsedMode), Some(p2));
        assert_eq!(c.lab().progress(PulsedMode), 150.0);
    }

    #[test]
    fn hurrying_takes_research_days_back_and_the_long_way_round_adds_some() {
        // Hurrying takes days off the end of the leg: owed, and paid first.
        let mut c = Campaign::new();
        c.queue_research(ResearchId::Machining, P1).unwrap();
        c.queue_research(ResearchId::Carbonyl, P1).unwrap();
        leave(&mut c, 0.0, |_, _| {});
        c.ledger.stock.water = 15.0;
        c.hurry(10.0).unwrap();
        assert_eq!(c.lab().owed_days, 10.0);
        assert_eq!(c.research_head().unwrap().days_left, 300.0 - 90.0 + 10.0);
        c.begin_stage().unwrap();
        c.research_days(15.0).unwrap(); // 30 research days: 10 owed, then 20 into carbonyl chemistry
        assert_eq!((c.lab().owed_days, c.lab().progress(ResearchId::Carbonyl)), (0.0, 110.0));

        // Days that found the queue empty cost nothing to take back.
        let mut c = Campaign::new();
        c.queue_research(ResearchId::Machining, P1).unwrap();
        leave(&mut c, 0.0, |_, _| {});
        c.ledger.stock.water = 15.0;
        c.hurry(10.0).unwrap();
        assert_eq!(c.lab().owed_days, 0.0, "90 of the leg's days were unused");

        // The long way round flies a longer leg: 21 days late at the outer
        // belt finishes carbonyl chemistry before its shop. On time, it wouldn't
        // (90 + 40 for 20 days waited + 160 = 290 of 300).
        let mut c = Campaign::new();
        c.queue_research(ResearchId::Machining, P1).unwrap();
        c.queue_research(ResearchId::Carbonyl, P1).unwrap();
        leave(&mut c, 0.0, |_, _| {});
        let mut on_time = c.clone();
        leave(&mut on_time, 20.0, |_, _| {});
        assert!(!on_time.known(ResearchId::Carbonyl));
        leave(&mut c, 20.0, |plan, held| held.water = plan.water_open);
        c.choose(FailureChoice::LongWayRound).unwrap();
        assert!(c.known(ResearchId::Carbonyl), "290 + 21 days late");
    }

    #[test]
    fn drive_tuning_waits_rather_than_close_a_window_before_a_late_arrival() {
        let mut c = Campaign::new();
        leave(&mut c, 0.0, |_, _| {});
        leave(&mut c, 60.0, |plan, held| held.water = plan.water_open);
        c.choose(FailureChoice::LongWayRound).unwrap();
        learn(&mut c, &[ResearchId::DriveTuning]); // say it finished on the leg

        // 70 days late at the outer belt still leaves 11 of 81 days.
        let plan = c.plan().unwrap();
        assert!((plan.window_days - 90.0 * 0.9).abs() < 1e-9 && (plan.water_open - 26.4 * 0.83).abs() < 1e-9);
        // 85 days late, the shorter window would close first, so the crew
        // installs it on the next leg instead.
        c.leg.late_days = 85.0;
        let plan = c.plan().unwrap();
        assert_eq!((plan.window_days, plan.water_open), (90.0, 26.4));
        leave(&mut c, 89.0, |_, _| {});
        assert!((c.plan().unwrap().window_days - 110.0 * 0.9).abs() < 1e-9, "the Hildas' plan has it");
    }

    #[test]
    fn waiting_buys_research_but_never_all_of_it_before_the_stage_5_shop() {
        // Research known at each shop, stages 1–5, for a crew that leaves
        // stage 1 at once (it can't wait) and waits `share` of each later window.
        let by_shop = |share: f64| {
            let mut c = Campaign::new();
            for id in SENSIBLE {
                c.queue_research(id, P1).unwrap();
            }
            let projection = c.project().unwrap();
            let mut known = Vec::new();
            for stop in 0..5 {
                known.push(c.lab().known.len());
                let day = if stop == 0 { 0.0 } else { share * c.plan().unwrap().window_days };
                leave(&mut c, day, |_, _| {});
            }
            assert_eq!(c.epilogue().unwrap().research, SENSIBLE, "all six by Titan");
            (known, projection, c)
        };

        // Never waiting: the fixed calendar, 1,025 days to the Trojans' shop.
        let (never, projection, _) = by_shop(0.0);
        assert_eq!(never, [0, 1, 1, 3, 4]);
        let projected: Vec<usize> = projection
            .stops
            .iter()
            .scan(0, |known, stop| {
                *known += stop.research.len();
                Some(*known)
            })
            .collect();
        assert_eq!(projected, never, "the projection assumes no more waits");

        // Waiting most of each window, as a crew chasing the water peak does,
        // buys a fifth: each day waited is worth two at a stop.
        let (most, _, _) = by_shop(0.8);
        println!("research known by each shop, never waiting {never:?}, waiting 80% {most:?}");
        assert_eq!(most, [0, 1, 2, 4, 5]);

        // Even waiting to every close leaves drive tuning out.
        let (all, _, c) = by_shop(1.0);
        assert_eq!(all[4], 5);
        assert!(!c.ledger.history[3].researched.contains(&ResearchId::DriveTuning));
    }

    #[test]
    fn the_wait_screen_previews_research_without_changing_it() {
        let mut c = Campaign::new();
        c.queue_research(ResearchId::Machining, P1).unwrap();
        c.queue_research(ResearchId::Carbonyl, P1).unwrap();
        leave(&mut c, 0.0, |_, _| {}); // machining, then 90 days into carbonyl chemistry
        assert!(c.preview_research(10.0).is_empty(), "not between stages");
        c.begin_stage().unwrap();
        let lab = c.lab().clone();
        assert!(c.preview_research(104.0).is_empty(), "208 of the 210 days left");
        assert_eq!(c.preview_research(105.0), [ResearchId::Carbonyl]);
        assert_eq!(c.lab(), &lab);
        assert_eq!(c.research_days(105.0), Ok(vec![ResearchId::Carbonyl]));
    }

    #[test]
    fn the_projection_shows_research_by_each_shop() {
        use ResearchId::*;
        // Drive tuning straight after machining is in for the Trojans, with
        // room for one short project; carbonyl chemistry waits until after.
        let mut c = Campaign::new();
        for id in [Machining, DriveTuning, AdaptiveFocus, Carbonyl] {
            c.queue_research(id, P1).unwrap();
        }
        let projection = c.project().unwrap();
        let research: Vec<&[ResearchId]> = projection.stops.iter().map(|s| s.research.as_slice()).collect();
        assert_eq!(research, [&[][..], &[Machining], &[], &[], &[DriveTuning, AdaptiveFocus]]);
        let (hildas, trojans) = (&projection.stops[3], &projection.stops[4]);
        assert!((trojans.targets.water - 40.5 * 0.83).abs() < 1e-9, "installed in the Trojans' plan");
        assert!((trojans.window_days - 120.0 * 0.9).abs() < 1e-9);
        assert_eq!(hildas.window_days, 110.0, "not before");

        // In a stage, the days already waited count, and waiting doesn't move the forecast.
        leave(&mut c, 0.0, |_, _| {});
        c.begin_stage().unwrap();
        c.research_days(40.0).unwrap();
        let projection = c.project().unwrap();
        assert_eq!(projection.stops[0].research, []);
        assert_eq!(projection.stops[3].research, [DriveTuning, AdaptiveFocus]);
    }

    #[test]
    fn the_epilogue_turns_the_ledger_into_a_starting_kit() {
        let mut c = Campaign::new();
        c.queue_research(ResearchId::Machining, P1).unwrap();
        for _ in 0..4 {
            play(&mut c, 0.75, 0.2, 2.0);
        }
        c.set_final_leg(FinalLeg::SpendShield).unwrap();
        assert!((c.plan().unwrap().water_open - SHIELD_CAPTURE_WATER).abs() < 1e-9);
        // Leave the Trojans 40 t short on nitrogen: the last leg flies on rations.
        let day = 90.0;
        leave(&mut c, day, |plan, held| {
            for line in [Line::NickelIron, Line::PgmOre, Line::Carbon] {
                held[line] += plan.target(line, day) * 0.2;
            }
            held.water += 2.0;
            held.nitrogen = plan.target(Line::Nitrogen, day) - 40.0;
        });
        assert_eq!(c.phase(), Phase::Arrived);

        let end = c.epilogue().unwrap();
        assert_eq!(end.jacket, JACKET_KT - SHIELD_CAPTURE_SPEND, "capture burned jacket water");
        assert_eq!(end.shortages, Lines { nitrogen: 40.0, ..Lines::ZERO });
        assert_eq!(end.kit, c.ledger().stock - end.shortages);
        assert!(end.kit.nitrogen < 0.0, "the colony starts short of nitrogen: {:?}", end.kit);
        assert_eq!((end.rationed_legs, end.stops_below_target), (1, 1));
        assert!((end.pgm_metal_kg - end.kit.pgm_ore * PGM_KG_PER_TONNE).abs() < 1e-9);
        assert_eq!((end.spare_tugs, end.final_leg), (SPARE_TUGS, FinalLeg::SpendShield));
        assert_eq!(end.research, [ResearchId::Machining]);
        assert_eq!(c.set_final_leg(FinalLeg::Direct), Err(CampaignError::WrongPhase));
        assert_eq!(c.project().unwrap().stops, Vec::new());
    }
}
