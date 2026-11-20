//! Tug maintenance: the tug's running systems, the faults the crew's choices
//! cause, and the repairs that fix them. First draft, not yet wired in.
//! Design note: docs/design/systems/maintenance.md.
//!
//! Five systems run as continuous physical state: the laser's output optics,
//! the coolant loop with its heat sink and radiators, the power bus and its
//! breakers, the cabin's pressure zones, and the manoeuvring jets. The crew's
//! choices feed them. Cutting close fouls the optics, long duty fills the heat
//! sink, spatter holes the hull and fine station-keeping cooks the jets.
//!
//! A fault director turns the same causes into hidden faults (a chafed wire, a
//! pitted radiator, a hole) at a pace the crew can read: a tug with an
//! engineer aboard gets more and deeper faults than one flown solo. Stage 1
//! plays a fixed script of teaching faults instead ([`Director`]). Every
//! fault shows symptoms before it costs anything, then degrades the tug (less
//! cutter power, thrust or sensor range, a stuck jet). Nothing kills outright;
//! the worst case is limping home to the Meridian.
//!
//! Alongside, the bay runs a turnaround of about 30–60 s ([`ShipSystems::service`]):
//! it restocks consumables and does minor fixes one job at a time, and swaps
//! burnt-out parts for nickel-iron or a finite campaign spare drawn from
//! [`Stores`]. Anything heavier waits for an overhaul during a wait
//! ([`ShipSystems::overhaul`]). Both report what they spent, for the world to
//! settle against the campaign ledger.
//!
//! The client plays the minigames in the cockpit's focus mode and sends only
//! their outcomes ([`Outcome`]), which are checked against the hidden state.
//! A [`Readout`] holds only what the tug's sensors would show, never where a
//! fault is. The one exception is a solo crew's [`Hint`], which points at a
//! site once a fault has stayed open about a minute.

#![allow(dead_code)] // First draft: not wired into the world yet.

use std::f64::consts::PI;
use std::ops::RangeInclusive;

use glam::DVec3;

use super::field::Rng;
use crate::protocol::Resource;

// Laser heat: the beam's waste heat is the tug's biggest load.

/// Wall-plug efficiency of the stock 1 µm fibre laser (laser-mining-physics §6):
/// what the laser draws from the bus. Its waste heat comes from the cutter.
const LASER_EFFICIENCY: f64 = 0.45;
/// The stock cutter's beam, W. Electrical stress is quoted against it.
const STOCK_BEAM: f64 = 150_000.0;

// Thermal: a pumped coolant loop carries the laser's waste heat into a heat
// sink, radiator panels on the same loop reject what they can, and a
// sublimator vent can boil feedwater off to dump heat in the field.
//
// The laser's heat arrives from the cutter on its cut-rate bend, so each
// block brings its true heat: about 9.6 GJ for a stock nickel-iron block
// (87 s of beam), where a real 2 t water sink holds 0.5 GJ. The sink and
// radiators are therefore sized in the same bent terms (accepted fiction).
// Heat is metal's problem (decided 2026-11-19): with 25 s of planning and
// catching between cuts, the radiators keep up with ice (17 s) and PGM ore
// (22 s) at stock, but a stock tug fills its sink in under two nickel-iron
// blocks (the laser derates from 90% full), then needs two to three minutes
// to cool. A 1 MW head brings the same heat per block in a seventh of the
// time, so it can't finish a nickel-iron block without the heat upgrades
// (core loop §6).

/// The sink's temperature runs from SINK_COLD over this swing, for the gauge.
const SINK_COLD: f64 = 280.0; // K
const SINK_SWING: f64 = 60.0; // K
/// Cabin, avionics and pumps, always on, W.
const BASELINE_HEAT: f64 = 20_000.0;
/// Stock heat sink, J on the cut-rate bend (tuning, see above). Public so the
/// campaign can price its heat upgrade as a multiple of it.
pub const STOCK_SINK: f64 = 8.5e9;
/// Stock radiators with every panel working, W on the cut-rate bend:
/// a bit under half of what a stock beam brings while cutting (tuning).
pub const STOCK_RADIATORS: f64 = 50.0e6;
/// Radiator panels on the loop, each rejecting an equal share.
const PANELS: usize = 3;
/// Above this share of the sink the laser derates itself, to nothing when it's full.
const DERATE_FROM: f64 = 0.9;
const COOLANT_FULL: f64 = 40.0; // kg of ammonia in the loop (tuning)
/// Below this share of its coolant the loop starts losing flow.
const COOLANT_STARVED: f64 = 0.6;
/// What a pitted panel bleeds while valved in: the loop starts starving after about 4 min (tuning).
const RADIATOR_LEAK: f64 = 0.06; // kg/s
/// A wearing pump loses this share of its flow per second, down to PUMP_FLOOR in about 5 min (tuning).
const PUMP_WEAR: f64 = 0.0025; // 1/s
const PUMP_FLOOR: f64 = 0.25;
/// Heat the sublimator vent dumps while open, W on the cut-rate bend. Each
/// kilogram of feedwater still carries off its real 2.84 MJ, so a sortie's
/// feedwater dumps about 0.85 GJ, a tenth of a stock sink, in about 20 s (tuning).
const VENT_POWER: f64 = 40.0e6; // W
const SUBLIMATION_HEAT: f64 = 2.84e6; // J/kg
const FEEDWATER_FULL: f64 = 300.0; // kg for the vent per sortie (tuning)
/// How fast the Meridian draws heat out of a sink alongside: a full stock sink
/// in about a minute (tuning). It runs through the whole turnaround.
const BAY_CHILL: f64 = 120.0e6; // W

// Optics: the laser's output window and what the plume lays on it.

/// A beam at or below this power warms frost off the window.
const WARM_OFF_POWER: f64 = 30_000.0; // W
const WARM_OFF_TIME: f64 = 6.0; // s for frost to fall to 1/e under a low-power beam
/// Share of grit and of frost one purge blows off. Film is bonded and stays.
const PURGE_GRIT: f64 = 0.8;
const PURGE_FROST: f64 = 0.3;
const PURGE_CHARGES: u32 = 12; // per sortie (tuning)
/// Seconds with the laser off to turn the carousel to a fresh cover slide.
const INDEX_TIME: f64 = 3.0;
/// The window settles at WINDOW_COOL plus the power it absorbs over its
/// conductance, so dirty optics overheat before they block the beam.
const WINDOW_COOL: f64 = 290.0; // K
const WINDOW_CONDUCTANCE: f64 = 10.0; // W/K (tuning)
const WINDOW_SETTLE: f64 = 20.0; // s (tuning)
const WINDOW_CAUTION: f64 = 330.0; // K
const WINDOW_WARNING: f64 = 380.0; // K
/// The window cracks: the laser is out until the bay fits a new one.
const WINDOW_CRACK: f64 = 420.0; // K
/// Below this share covered, the window counts as clean.
const CLEAN_WINDOW: f64 = 0.01;
/// A splash (a stage 1 teaching fault) lays its deposit over this share of
/// the clean window: enough for the OPTICS caution (tuning).
const SPLASH_COVER: f64 = 0.5;
/// The splash counts as dealt with once its deposit is below this share:
/// one purge for grit, a slide for film, a few seconds of low beam for frost (tuning).
const SPLASH_CLEAR: f64 = 0.15;

// Power: a compact reactor feeds the bus (decided 2026-11-19). Power isn't a
// budget, but the bus is where power faults live: a main bus breaker feeding
// five circuits, from bus A or the B side.

/// Bus voltage, for the current meters (tuning).
const BUS_VOLTAGE: f64 = 800.0; // V
/// The B side carries less: the laser gets this share of its power on it.
const BUS_B_SHARE: f64 = 0.7;
/// A failing bus A sags by up to this share.
const BUS_SAG: f64 = 0.15;
/// A circuit moved to its spare harness carries this share of its load.
const SPARE_HARNESS_SHARE: f64 = 0.6;
/// A hard short that has tripped the bus this many times burns its circuit out.
const SCORCH_TRIPS: u32 = 4;
/// A spike passes harmlessly if the cutter brings the beam below this share of
/// what it was when the spike began.
const SPIKE_BACK_OFF: f64 = 0.5;
/// How far the laser current overshoots by the end of a spike's lead.
const SPIKE_OVERSHOOT: f64 = 0.4;
/// How fast a failing circuit's current flickers, rad/s.
const FLICKER: f64 = 7.0;
/// What scanners and lidar keep with their circuit dark: the backup set.
const SENSOR_BACKUP: f64 = 0.25;

// Hull: three pressure zones in a row, joined by two hatches, with a make-up
// regulator feeding the cockpit (ship-maintenance, "Depressurisation arithmetic").

const ZONES: usize = 3; // cockpit, cabin, cargo tunnel
const ZONE_VOLUME: [f64; ZONES] = [5.0, 4.0, 3.0]; // m³, 12 m³ in all
const HATCHES: usize = 2; // cockpit–cabin, cabin–tunnel
/// Hull panels per zone an ultrasonic probe can sweep, in a row (tuning).
const PANELS_PER_ZONE: usize = 6;
const CABIN_PRESSURE: f64 = 101_300.0; // Pa
const AIR_TEMPERATURE: f64 = 293.0; // K
const AIR_GAS_CONSTANT: f64 = 287.0; // J/(kg·K)
const DISCHARGE_COEFFICIENT: f64 = 0.7;
/// Choked flow of air at 293 K into vacuum: kg/s per m² of hole per Pa.
const CHOKED_FLOW: f64 = 0.002_36; // s/m
const MAKEUP_FULL: f64 = 6.0; // kg of make-up air (tuning)
const MAKEUP_MAX_FLOW: f64 = 0.01; // kg/s the regulator can feed (tuning)
/// Helmets on below this cockpit pressure, about 3,000 m altitude.
const HELMET_PRESSURE: f64 = 70_000.0; // Pa
/// Share of a hole Kapton leaves open; epoxy seals it once cured.
const KAPTON_SHARE: f64 = 0.2;
const EPOXY_CURE: f64 = 30.0; // s
const KAPTON_STOCK: u32 = 4; // per sortie (tuning)
const EPOXY_STOCK: u32 = 2;
/// Hole diameters a strike makes, m: 1–3 mm, or 3–8 mm for a deep fault (tuning).
const HOLE: (f64, f64) = (0.001, 0.003);
const DEEP_HOLE: (f64, f64) = (0.003, 0.008);
/// The stage 1 slow leak: just big enough for its make-up flow to light HULL,
/// and hours from emptying the make-up tank (tuning).
const SLOW_LEAK: f64 = 0.002; // m
/// The probe reads full scale on a 3 mm hole's own panel.
const PROBE_FULL_AREA: f64 = 7.1e-6; // m²

// Manoeuvring jets, one per local axis direction. Short pulses heat them.

const JETS: usize = 6;
/// Push of each jet, in the tug's frame.
const JET_DIRECTIONS: [DVec3; JETS] = [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z];
const JET_COLD: f64 = 290.0; // K
/// Heating at full duty, and cooling toward JET_COLD (tuning).
const JET_HEATING: f64 = 4.0; // K/s
const JET_COOLING_TIME: f64 = 60.0; // s
/// Above this the director starts weighing jet faults (Starliner's doghouse),
/// at full weight by JET_LIMIT.
const JET_SAFE: f64 = 400.0; // K
const JET_LIMIT: f64 = 500.0; // K
/// A failing jet reads this much hotter than the rest by the end of its lead.
const JET_FAULT_HEAT: f64 = 60.0; // K
/// Push from a jet stuck on, m/s² (tuning).
const STUCK_JET_ACCEL: f64 = 0.5;
/// Thrust left with the jets dark: the main drive alone, steered by gimbal.
const NO_JETS_THRUST: f64 = 0.5;

// The fault director.

/// No random faults in a stage's first minutes out of the bay.
const OPENING_GRACE: f64 = 150.0; // s
/// Fragment strikes per second that count as typical when weighing faults (tuning).
const TYPICAL_DEBRIS: f64 = 0.05;
/// Seconds of typical work from a fresh overhaul to fully worn (tuning).
const WEAR_LIFE: f64 = 3_600.0;
/// Fault weights scale by WEAR_FLOOR + wear: half rate fresh from an overhaul, 1.5× worn out.
const WEAR_FLOOR: f64 = 0.5;
/// A solo crew's computer points at the site once a fault has stayed open this long (tuning).
const HINT_AFTER: f64 = 60.0; // s
/// Symptom-only seconds before each kind of fault costs the tug anything.
const SPIKE_LEAD: f64 = 4.0;
const SHORT_LEAD: f64 = 60.0;
const JET_LEAD: f64 = 45.0;

/// How often faults come and how deep they go, by crew.
struct Pacing {
    /// Mean seconds between faults at typical working hazards.
    mean_gap: f64,
    max_major: usize,
    max_minor: usize,
    /// Most faults open (not yet contained) at once.
    max_open: usize,
    /// Quiet seconds after a fault appears or is dealt with.
    grace: f64,
    /// Share of faults that come as their deeper variant.
    deep_share: f64,
}

/// One person aboard: the maintenance note's pacing. One fault at a time, so
/// nothing new lands mid-minigame; about one per 2–3 hauls (tuning).
const SOLO: Pacing = Pacing { mean_gap: 900.0, max_major: 1, max_minor: 1, max_open: 1, grace: 90.0, deep_share: 0.15 };
/// A pilot and an engineer: faults come more often and deeper (tuning).
const PAIR: Pacing = Pacing { mean_gap: 360.0, max_major: 1, max_minor: 1, max_open: 2, grace: 45.0, deep_share: 0.5 };

/// Stage 1's teaching faults, one minigame each: dirty optics a few seconds
/// into the first cut, a tripped breaker on a later cut, then a slow leak.
/// Each waits until the one before is dealt with (tuning).
pub const STAGE_1_SCRIPT: &[ScriptStep] = &[
    ScriptStep { fault: Scripted::DirtyOptics(Contaminant::Grit), trigger: Trigger::Beam(8.0) },
    ScriptStep { fault: Scripted::TrippedBreaker, trigger: Trigger::Beam(30.0) },
    ScriptStep { fault: Scripted::SlowLeak, trigger: Trigger::Out(60.0) },
];

// The bay's turnaround (tuning). Restocking, then minor fixes, then part
// swaps, one job at a time: a typical sortie turns around in 30–60 s.

/// Seconds for each restocking job: optics, the coolant loop, the hull.
const RESTOCK_TIME: f64 = 10.0;
/// Gas and liquids are topped up once below this share of full.
const RESTOCK_BELOW: f64 = 0.99;
/// Seconds for a minor fix: cleaning the window, re-wrapping a chafed harness.
const MINOR_FIX_TIME: f64 = 6.0;
/// Seconds to swap a burnt-out part.
const PART_SWAP_TIME: f64 = 15.0;
/// Nickel-iron each part takes from the board's line, t of feedstock (tuning).
const HARNESS_IRON: f64 = 2.0;
const PANEL_IRON: f64 = 8.0;
const PUMP_IRON: f64 = 5.0;
const JET_IRON: f64 = 3.0;
const PLATE_IRON: f64 = 1.0;

// Annunciator thresholds. Each light comes on after its trend is readable.
const TRANSMISSION_CAUTION: f64 = 0.85;
const SINK_CAUTION: f64 = 0.75;
const COOLANT_CAUTION: f64 = 0.75; // share of full
const FLOW_CAUTION: f64 = 0.85;
const FLOW_WARNING: f64 = 0.5;
/// About 1 kg/h: a hole over about 1.5 mm. Smaller ones show only as a trend.
const MAKEUP_FLOW_CAUTION: f64 = 3.0e-4; // kg/s
const ZONE_CAUTION: f64 = 95_000.0; // Pa
const COCKPIT_WARNING: f64 = 85_000.0; // Pa

/// Who is aboard, which sets the fault director's pacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crew {
    /// Nobody: the systems keep running, but no new faults.
    Empty,
    /// One person working both seats.
    Solo,
    /// A pilot, and an engineer in the cutter seat.
    Pair,
}

/// What the rest of the tick tells the systems about a tug out in the field.
/// Alongside, the world calls [`ShipSystems::service`] instead.
#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    pub crew: Crew,
    /// Beam power the cutter is emitting, W; 0 with the laser off. It sets
    /// the laser's current draw and heats a dirty window.
    pub beam_power: f64,
    /// Waste heat the cutter reports into the coolant loop, W: its `WasteHeat`
    /// events per second. Already on the cut-rate bend, so a stock beam
    /// reports about 110 MW.
    pub waste_heat: f64,
    /// Share of a clean window the cutter reports coating it per second: its
    /// `Fouling` events per second, already on the cut-rate bend.
    pub fouling: f64,
    /// What the beam is cutting, which sets what fouls the window.
    pub material: Option<Resource>,
    /// Fragments striking the hull per second: the tug's own spatter and
    /// chips, plus anything it flies through.
    pub debris_flux: f64,
    /// Share of this tick the manoeuvring jets were firing, 0 to 1.
    pub jet_duty: f64,
}

impl Inputs {
    /// Nobody aboard, laser off, nothing happening.
    pub const IDLE: Inputs = Inputs {
        crew: Crew::Empty,
        beam_power: 0.0,
        waste_heat: 0.0,
        fouling: 0.0,
        material: None,
        debris_flux: 0.0,
        jet_duty: 0.0,
    };
}

/// What upgrades change. The campaign owns what's bought; this is only its
/// effect on the tug's systems. The heat upgrade is a multiple of the stock
/// fit: `Fit::STOCK.scaled(3.0, 3.0)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// What the heat sink holds, J on the cut-rate bend.
    pub sink_capacity: f64,
    /// What the radiators reject with every panel working, W on the cut-rate bend.
    pub radiator_rejection: f64,
    /// Multiplies optics fouling: shutters bring it below 1.
    pub fouling_scale: f64,
    /// Cover slides in the carousel per sortie.
    pub cover_slides: u32,
    /// Self-cleaning optics: share of deposits shed per second.
    pub self_cleaning: f64,
}

impl Fit {
    pub const STOCK: Fit = Fit {
        sink_capacity: STOCK_SINK,
        radiator_rejection: STOCK_RADIATORS,
        fouling_scale: 1.0,
        cover_slides: 8,
        self_cleaning: 0.0,
    };

    /// This fit with its heat sink and radiators multiplied, the rest unchanged.
    pub fn scaled(self, sink: f64, radiators: f64) -> Fit {
        Fit {
            sink_capacity: self.sink_capacity * sink,
            radiator_rejection: self.radiator_rejection * radiators,
            ..self
        }
    }
}

/// Which fault director a stage runs. Stage 1 teaches; random faults start at stage 2.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Director {
    /// Plays these steps in order, each once the one before is dealt with,
    /// then nothing more for the stage.
    Scripted(&'static [ScriptStep]),
    /// Weighs the crew's hazards, paced by who is aboard.
    Random,
}

/// One teaching fault and when it comes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScriptStep {
    pub fault: Scripted,
    pub trigger: Trigger,
}

/// A scripted fault, one per minigame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scripted {
    /// A splash of this deposit over half the window: Clean Optics.
    DirtyOptics(Contaminant),
    /// A laser current spike that trips its breaker unless the cutter backs
    /// off: Breaker Board. Dealt with once the laser breaker is closed again.
    TrippedBreaker,
    /// A 2 mm hole in the cargo tunnel: Pressure Hunt. Dealt with once patched.
    SlowLeak,
}

/// When a scripted fault fires. The clock starts at the stage's start, or when
/// the previous scripted fault is dealt with, and runs only with someone aboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trigger {
    /// After this many seconds of beam: during a cut, so a spike has a beam to ride.
    Beam(f64),
    /// After this many seconds out of the bay.
    Out(f64),
}

/// Where a solo crew's computer says to look. It names a site, never the fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    /// Optics: the output window.
    Window,
    /// Power: this circuit's wiring.
    Circuit(Circuit),
    /// Power: bus A, upstream of the breakers.
    BusA,
    /// Thermal: this radiator panel.
    RadiatorPanel(usize),
    /// Thermal: pump A.
    PumpA,
    /// Hull: this pressure zone. The probe still has to find the panel.
    Zone(usize),
    /// Jets: this jet.
    Jet(usize),
}

impl Hint {
    pub fn system(self) -> System {
        match self {
            Hint::Window => System::Optics,
            Hint::Circuit(_) | Hint::BusA => System::Power,
            Hint::RadiatorPanel(_) | Hint::PumpA => System::Thermal,
            Hint::Zone(_) => System::Hull,
            Hint::Jet(_) => System::Jets,
        }
    }
}

/// What the Meridian may spend on a tug's repairs, or what a repair costs.
/// This module never touches the campaign ledger: the world fills a `Stores`
/// from it, and debits what a [`ServiceReport`] says was spent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stores {
    /// Nickel-iron from the board's line, t of feedstock: the Meridian's shop
    /// machines it into harnesses, panels, pumps, jets and hull plate.
    pub nickel_iron: f64,
    /// The finite spares the belt can't supply. Output windows are crystal.
    pub laser_crystals: u32,
    /// Breakers, switchgear and power conditioning.
    pub electronics: u32,
}

impl Stores {
    pub const NONE: Stores = Stores { nickel_iron: 0.0, laser_crystals: 0, electronics: 0 };

    fn covers(&self, cost: Stores) -> bool {
        self.nickel_iron >= cost.nickel_iron
            && self.laser_crystals >= cost.laser_crystals
            && self.electronics >= cost.electronics
    }

    fn take(&mut self, cost: Stores) {
        self.nickel_iron -= cost.nickel_iron;
        self.laser_crystals -= cost.laser_crystals;
        self.electronics -= cost.electronics;
    }

    fn add(&mut self, cost: Stores) {
        self.nickel_iron += cost.nickel_iron;
        self.laser_crystals += cost.laser_crystals;
        self.electronics += cost.electronics;
    }
}

/// One job for the bay. Restocking and minor fixes are free; part swaps cost
/// [`Stores`]; heavy work waits for an overhaul during a wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    // Restocking.
    /// Coolant and feedwater.
    TopUpLoop,
    /// Kapton, epoxy and make-up air, and every zone back to cabin pressure.
    RestockHull,
    /// Purge gas and a full carousel of cover slides.
    RestockOptics,
    // Minor fixes.
    /// Wipe the window.
    CleanWindow,
    /// Re-wrap a chafed harness that hasn't burnt or been bypassed.
    Rewire(Circuit),
    // Burnt-out parts.
    /// A new output window for a cracked one: a laser crystal.
    ReplaceWindow,
    /// A burnt circuit's breaker and switchgear: electronics.
    ReplaceCircuit(Circuit),
    /// A new spare harness for one spent by a reroute, and the chafed run rewired: nickel-iron.
    ReplaceHarness(Circuit),
    /// A pitted radiator panel: nickel-iron.
    ReplacePanel(usize),
    /// A worn-out pump A: nickel-iron.
    ReplacePump,
    /// A cooked jet: nickel-iron.
    ReplaceJet(usize),
    /// Hull plate over a hole that wasn't sealed with epoxy: nickel-iron.
    PlateHole { zone: usize, panel: usize },
    // Heavy work.
    /// Bus A's upstream fault, deep in the power conditioning: electronics.
    RepairBus,
    // Last of all.
    /// Every switch back to normal, except what a fault still in the tug needs left off.
    Lineup,
}

impl Job {
    /// What the job draws from the stores.
    pub fn cost(self) -> Stores {
        let iron = |nickel_iron| Stores { nickel_iron, ..Stores::NONE };
        match self {
            Job::TopUpLoop
            | Job::RestockHull
            | Job::RestockOptics
            | Job::CleanWindow
            | Job::Rewire(_)
            | Job::Lineup => Stores::NONE,
            Job::ReplaceWindow => Stores { laser_crystals: 1, ..Stores::NONE },
            Job::ReplaceCircuit(_) | Job::RepairBus => Stores { electronics: 1, ..Stores::NONE },
            Job::ReplaceHarness(_) => iron(HARNESS_IRON),
            Job::ReplacePanel(_) => iron(PANEL_IRON),
            Job::ReplacePump => iron(PUMP_IRON),
            Job::ReplaceJet(_) => iron(JET_IRON),
            Job::PlateHole { .. } => iron(PLATE_IRON),
        }
    }

    /// Too much for a turnaround: only an overhaul does it.
    pub fn heavy(self) -> bool {
        self == Job::RepairBus
    }

    /// Seconds the job takes in a turnaround.
    fn duration(self) -> f64 {
        match self {
            Job::TopUpLoop | Job::RestockHull | Job::RestockOptics => RESTOCK_TIME,
            Job::CleanWindow | Job::Rewire(_) | Job::Lineup => MINOR_FIX_TIME,
            _ => PART_SWAP_TIME,
        }
    }
}

/// What a turnaround tick or an overhaul did, for the world to settle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServiceReport {
    /// Jobs finished, in order.
    pub done: Vec<Job>,
    /// What they drew, already taken from the `Stores` passed in. Debit the
    /// same from the ledger.
    pub spent: Stores,
    /// Repairs that can't be done now: short of parts, or heavy work in a turnaround.
    pub held: Vec<Job>,
}

/// The tug's systems, one annunciator light each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Optics,
    Thermal,
    Power,
    Hull,
    Jets,
}

impl System {
    pub const ALL: [System; 5] = [System::Optics, System::Thermal, System::Power, System::Hull, System::Jets];
    pub const COUNT: usize = System::ALL.len();
}

/// One annunciator light, from dark to red and beyond.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Nominal,
    /// Amber: act soon.
    Caution,
    /// Red, with the master alarm: act now.
    Warning,
    /// Degraded or offline until fixed.
    Failed,
}

/// What the plume lays on the output window. Each has its own remedy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contaminant {
    /// From ice. Low power warms it off.
    Frost,
    /// From nickel-iron: bonded and absorbing, the worst. Only a fresh slide clears it.
    Film,
    /// From PGM ore and stone. A purge blows it off.
    Grit,
}

impl Contaminant {
    const ALL: [Contaminant; 3] = [Contaminant::Frost, Contaminant::Film, Contaminant::Grit];
    const COUNT: usize = Contaminant::ALL.len();

    fn from_resource(resource: Resource) -> Self {
        match resource {
            Resource::Ice => Contaminant::Frost,
            Resource::Iron => Contaminant::Film,
            Resource::Platinum => Contaminant::Grit,
        }
    }

    /// Share of the beam the window absorbs when fully covered (tuning).
    fn absorption(self) -> f64 {
        match self {
            Contaminant::Frost => 0.002,
            Contaminant::Film => 0.01,
            Contaminant::Grit => 0.005,
        }
    }

    /// Share of the beam scattered away when fully covered (tuning).
    fn scatter(self) -> f64 {
        match self {
            Contaminant::Frost => 0.5,
            Contaminant::Film => 0.3,
            Contaminant::Grit => 0.4,
        }
    }
}

/// The circuits on the breaker board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Circuit {
    Laser,
    /// The coolant pumps.
    Pumps,
    /// Manoeuvring jet valves and heaters.
    Jets,
    /// Scanners, lidar and cameras.
    Sensors,
    /// Fans, scrubbers and the make-up air regulator.
    LifeSupport,
}

impl Circuit {
    pub const ALL: [Circuit; 5] =
        [Circuit::Laser, Circuit::Pumps, Circuit::Jets, Circuit::Sensors, Circuit::LifeSupport];
    const COUNT: usize = Circuit::ALL.len();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pump {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bus {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Patch {
    /// Instant; leaves a fifth of the hole open.
    Kapton,
    /// Seals the hole once cured.
    Epoxy,
}

/// What a finished minigame step did, reported by the client. Drags, holds and
/// sweeps stay on the client; the server checks each outcome against the
/// hidden state. Out-of-range indices are refused, never trusted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    // Clean Optics. Frost needs no outcome: the cutter runs the beam at low power.
    /// A puff of gas across the window.
    Purge,
    /// Turn the carousel to a fresh cover slide. Needs the laser off.
    IndexSlide,
    // Heat Budget.
    SetPanel {
        panel: usize,
        open: bool,
    },
    SetPump(Pump),
    /// Open or close the sublimator vent.
    SetVent(bool),
    // Breaker Board.
    SetMain(bool),
    SetBreaker {
        circuit: Circuit,
        closed: bool,
    },
    SetBus(Bus),
    /// Move a circuit onto its spare harness, bypassing its wiring. Needs its breaker open.
    Reroute(Circuit),
    // Pressure Hunt.
    SetHatch {
        hatch: usize,
        open: bool,
    },
    /// One ultrasonic reading on one hull panel; answered with a [`Reply::Signal`].
    Probe {
        zone: usize,
        panel: usize,
    },
    Patch {
        zone: usize,
        panel: usize,
        patch: Patch,
    },
    // Manoeuvring jets, until Stuck Jet gets its own minigame.
    SetJet {
        jet: usize,
        enabled: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reply {
    Done,
    /// A probe reading, 0 (silence) to 1 (full scale).
    Signal(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// No such panel, hatch, zone or jet.
    NoSuchPart,
    /// The laser has to be off first.
    LaserOn,
    /// A slide change is already under way.
    Busy,
    /// Out of slides, purge gas or patches, or the spare harness is used.
    NoneLeft,
    /// Open the circuit's breaker first.
    Live,
    /// Burnt out: only a new part at the bay fixes it.
    Burnt,
}

/// Something the crew should hear about this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Notice {
    /// A light on the annunciator changed.
    Status { system: System, status: Status },
    /// A breaker opened by itself; `None` is the main bus breaker.
    Tripped(Option<Circuit>),
}

/// What the rest of the world reads from the systems each tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effects {
    /// Most of its rated power the cutter may run, 0 to 1: the tightest of
    /// bus, wiring, coolant flow and sink limits. Zero with the laser out.
    pub cutter_power: f64,
    /// Share of the beam that gets through the window to the rock.
    pub transmission: f64,
    /// Multiplies the tug's thrust.
    pub thrust: f64,
    /// A jet stuck on: its push in the tug's frame, m/s².
    pub stuck_jet: Option<DVec3>,
    /// Multiplies scanner and lidar range.
    pub sensor_range: f64,
    /// Heat the sink can still take before the laser derates, J.
    pub heat_headroom: f64,
    /// The cockpit is below helmet pressure: the crew is on suit air.
    pub helmet: bool,
}

/// What the tug's sensors show: the annunciator and each system's page. Never
/// where a fault is, except on the bay's job list once the tug is alongside.
#[derive(Debug, Clone, PartialEq)]
pub struct Readout {
    pub status: [Status; System::COUNT],
    pub optics: OpticsReadout,
    pub thermal: ThermalReadout,
    pub power: PowerReadout,
    pub hull: HullReadout,
    pub jets: JetsReadout,
    /// The turnaround, while alongside.
    pub bay: Option<BayReadout>,
}

/// The bay's job board for this tug.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BayReadout {
    /// The job under way, and seconds left on it.
    pub job: Option<(Job, f64)>,
    /// What the bay will do after it, in order.
    pub queue: Vec<Job>,
    /// What it can't do now: short of parts, or heavy work that waits for an overhaul.
    pub held: Vec<Job>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpticsReadout {
    pub transmission: f64,
    pub window_temp: f64, // K
    /// What the window camera sees most of; `None` when it's clean.
    pub deposit: Option<Contaminant>,
    pub slides: u32,
    pub purge_charges: u32,
    /// Seconds left on a slide change.
    pub indexing: Option<f64>,
    pub cracked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThermalReadout {
    pub sink_temp: f64, // K
    /// What the radiators are rejecting, W.
    pub rejection: f64,
    pub coolant: f64, // kg
    pub pump: Pump,
    /// Loop flow, share of nominal.
    pub flow: f64,
    pub panels_open: [bool; PANELS],
    pub vent_open: bool,
    pub feedwater: f64, // kg
}

#[derive(Debug, Clone, PartialEq)]
pub struct PowerReadout {
    pub bus: Bus,
    pub bus_voltage: f64, // V
    pub main_closed: bool,
    pub breakers_closed: [bool; Circuit::COUNT],
    pub currents: [f64; Circuit::COUNT], // A
    pub rerouted: [bool; Circuit::COUNT],
    pub burnt: [bool; Circuit::COUNT],
}

#[derive(Debug, Clone, PartialEq)]
pub struct HullReadout {
    pub zone_pressure: [f64; ZONES], // Pa
    pub hatches_open: [bool; HATCHES],
    pub makeup_air: f64,  // kg
    pub makeup_flow: f64, // kg/s
    pub kapton: u32,
    pub epoxy: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JetsReadout {
    pub temps: [f64; JETS], // K
    pub enabled: [bool; JETS],
}

/// A tug's running systems. One per tug, owned by the world and stepped in its tick.
pub struct ShipSystems {
    fit: Fit,
    rng: Rng,
    optics: Optics,
    thermal: Thermal,
    power: Power,
    hull: Hull,
    jets: Jets,
    /// Hidden causes. Readouts show only their symptoms.
    faults: Vec<Fault>,
    /// Use since the last overhaul, 0 to 1. Worn tugs fault more.
    wear: f64,
    /// Beam that actually ran last step, W: the cutter's, unless the laser was out.
    beam: f64,
    /// Who was aboard last step, for the solo crew's hints.
    crew: Crew,
    /// Seconds crewed and out of the bay this stage, for the opening grace.
    time_out: f64,
    /// Seconds since a fault last appeared or was dealt with.
    quiet_for: f64,
    /// Faults not yet contained, as of last step.
    open_faults: usize,
    /// The stage 1 script, or `None` for the random director.
    script: Option<Script>,
    /// The turnaround, while alongside.
    bay: Option<BayReadout>,
    status: [Status; System::COUNT],
    notices: Vec<Notice>,
}

/// Where the scripted director is in its script.
struct Script {
    steps: &'static [ScriptStep],
    /// The next step to fire.
    next: usize,
    /// The step that fired and hasn't been dealt with.
    open: Option<Scripted>,
    /// Seconds on the next step's trigger clock.
    clock: f64,
}

/// Every switch the crew can throw, for the bay's lineup.
#[derive(Clone, Copy, PartialEq)]
struct Switches {
    main: bool,
    breakers: [bool; Circuit::COUNT],
    bus: Bus,
    pump: Pump,
    panels_open: [bool; PANELS],
    vent_open: bool,
    hatches_open: [bool; HATCHES],
    jets: [bool; JETS],
}

struct Optics {
    /// Share of the window each deposit covers, by [`Contaminant`]. They sum to at most 1.
    coverage: [f64; Contaminant::COUNT],
    window_temp: f64,
    slides: u32,
    purge_charges: u32,
    /// Seconds left on a slide change.
    indexing: Option<f64>,
    cracked: bool,
}

struct Thermal {
    /// Heat stored in the sink above SINK_COLD, J.
    heat: f64,
    coolant: f64,
    pump: Pump,
    /// Flow each pump can give, share of nominal, by [`Pump`].
    pump_health: [f64; 2],
    panels_open: [bool; PANELS],
    vent_open: bool,
    feedwater: f64,
}

struct Power {
    main: bool,
    breakers: [bool; Circuit::COUNT],
    bus: Bus,
    rerouted: [bool; Circuit::COUNT],
    burnt: [bool; Circuit::COUNT],
}

struct Hull {
    /// Air in each zone, kg.
    air: [f64; ZONES],
    hatches_open: [bool; HATCHES],
    makeup: f64,
    /// What the regulator fed last step, kg/s.
    makeup_flow: f64,
    kapton: u32,
    epoxy: u32,
}

struct Jets {
    /// The jets heat together; a failing one reads hotter on top.
    temp: f64,
    enabled: [bool; JETS],
}

#[derive(Debug, Clone, PartialEq)]
struct Fault {
    kind: FaultKind,
    /// Seconds since it began.
    age: f64,
}

/// A hidden cause, with where it is. The crew finds the site by isolation.
/// Public for [`ShipSystems::inject`]; never sent to clients.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaultKind {
    /// The laser's current spikes: a few seconds of overshoot, then the laser
    /// breaker trips unless the cutter backs the beam off from `onset` watts.
    Spike { onset: f64 },
    /// A splash of plume over the window all at once (stage 1's dirty
    /// optics). Laid when injected; gone once that deposit is mostly cleared.
    Splash { deposit: Contaminant },
    /// Chafed wiring: the circuit's current flickers, then it shorts hard and
    /// trips the main bus whenever it's energised.
    Short { circuit: Circuit, trips: u32 },
    /// The deep variant of a short, upstream of the breakers (Hubble, 2021):
    /// bus A sags, then trips under any load. Only the B side cures it.
    BusFault,
    /// A pitted radiator panel, bleeding coolant while valved in.
    RadiatorLeak { panel: usize },
    /// Pump A wearing out.
    PumpWear,
    /// A hole in the hull. `cure` counts down an epoxy patch.
    HullLeak { zone: usize, panel: usize, area: f64, kapton: bool, cure: Option<f64> },
    /// A jet cooked by fine station-keeping (Starliner): it runs hot, then
    /// fails off, or for a deep fault sticks on.
    Jet { jet: usize, stuck_on: bool },
}

impl FaultKind {
    /// A fresh short on `circuit`.
    pub fn short(circuit: Circuit) -> Self {
        FaultKind::Short { circuit, trips: 0 }
    }

    /// A fresh, unpatched hole of `diameter` metres in one hull panel.
    pub fn hole(zone: usize, panel: usize, diameter: f64) -> Self {
        FaultKind::HullLeak { zone, panel, area: PI / 4.0 * diameter * diameter, kapton: false, cure: None }
    }

    /// Symptom-only seconds before the fault costs the tug anything. Leaks
    /// have none: their slow physics is the trend. A splash is all effect.
    fn lead(self) -> f64 {
        match self {
            FaultKind::Spike { .. } => SPIKE_LEAD,
            FaultKind::Short { .. } | FaultKind::BusFault => SHORT_LEAD,
            FaultKind::Jet { .. } => JET_LEAD,
            FaultKind::Splash { .. }
            | FaultKind::RadiatorLeak { .. }
            | FaultKind::PumpWear
            | FaultKind::HullLeak { .. } => 0.0,
        }
    }

    /// Where a solo crew's computer points for this fault.
    fn hint(self) -> Hint {
        match self {
            FaultKind::Spike { .. } => Hint::Circuit(Circuit::Laser),
            FaultKind::Splash { .. } => Hint::Window,
            FaultKind::Short { circuit, .. } => Hint::Circuit(circuit),
            FaultKind::BusFault => Hint::BusA,
            FaultKind::RadiatorLeak { panel } => Hint::RadiatorPanel(panel),
            FaultKind::PumpWear => Hint::PumpA,
            FaultKind::HullLeak { zone, .. } => Hint::Zone(zone),
            FaultKind::Jet { jet, .. } => Hint::Jet(jet),
        }
    }

    fn is_major(self) -> bool {
        matches!(
            self,
            FaultKind::Short { .. }
                | FaultKind::BusFault
                | FaultKind::HullLeak { .. }
                | FaultKind::Jet { stuck_on: true, .. }
        )
    }
}

impl Fault {
    /// Past its symptoms and into its effects.
    fn developed(&self) -> bool {
        self.age >= self.kind.lead()
    }
}

/// What the director weighs; each makes one kind of fault (or its deep variant).
#[derive(Debug, Clone, Copy)]
enum Cause {
    Spike,
    Short,
    RadiatorLeak,
    PumpWear,
    HullLeak,
    Jet,
}

impl Cause {
    const ALL: [Cause; 6] =
        [Cause::Spike, Cause::Short, Cause::RadiatorLeak, Cause::PumpWear, Cause::HullLeak, Cause::Jet];
    const COUNT: usize = Cause::ALL.len();
}

impl Optics {
    fn new(fit: &Fit) -> Self {
        Self {
            coverage: [0.0; Contaminant::COUNT],
            window_temp: WINDOW_COOL,
            slides: fit.cover_slides,
            purge_charges: PURGE_CHARGES,
            indexing: None,
            cracked: false,
        }
    }

    fn covered(&self) -> f64 {
        self.coverage.iter().sum()
    }
}

impl Thermal {
    fn new() -> Self {
        Self {
            heat: 0.0,
            coolant: COOLANT_FULL,
            pump: Pump::A,
            pump_health: [1.0; 2],
            panels_open: [true; PANELS],
            vent_open: false,
            feedwater: FEEDWATER_FULL,
        }
    }
}

impl Power {
    fn new() -> Self {
        Self {
            main: true,
            breakers: [true; Circuit::COUNT],
            bus: Bus::A,
            rerouted: [false; Circuit::COUNT],
            burnt: [false; Circuit::COUNT],
        }
    }
}

impl Hull {
    fn new() -> Self {
        Self {
            air: ZONE_VOLUME.map(|v| CABIN_PRESSURE * v / (AIR_GAS_CONSTANT * AIR_TEMPERATURE)),
            hatches_open: [true; HATCHES],
            makeup: MAKEUP_FULL,
            makeup_flow: 0.0,
            kapton: KAPTON_STOCK,
            epoxy: EPOXY_STOCK,
        }
    }

    fn pressure(&self, zone: usize) -> f64 {
        self.air[zone] * AIR_GAS_CONSTANT * AIR_TEMPERATURE / ZONE_VOLUME[zone]
    }
}

impl Jets {
    fn new() -> Self {
        Self { temp: JET_COLD, enabled: [true; JETS] }
    }
}

impl ShipSystems {
    /// A freshly overhauled tug. Keep one per tug for the whole campaign, so
    /// unrepaired damage carries over; give each its own seed (the campaign
    /// seed plus its number) so their faults differ but replay.
    pub fn new(seed: u64, fit: Fit, director: Director) -> Self {
        let mut systems = Self {
            fit,
            rng: Rng::new(seed),
            optics: Optics::new(&fit),
            thermal: Thermal::new(),
            power: Power::new(),
            hull: Hull::new(),
            jets: Jets::new(),
            faults: Vec::new(),
            wear: 0.0,
            beam: 0.0,
            crew: Crew::Empty,
            time_out: 0.0,
            quiet_for: 0.0,
            open_faults: 0,
            script: None,
            bay: None,
            status: [Status::Nominal; System::COUNT],
            notices: Vec::new(),
        };
        systems.set_director(director);
        systems
    }

    /// New upgrades, between stages. Restocked items follow at the next turnaround.
    pub fn set_fit(&mut self, fit: Fit) {
        self.fit = fit;
    }

    /// At each stage's start: the stage's director, from the top of its
    /// script, and a fresh opening grace.
    pub fn set_director(&mut self, director: Director) {
        self.script = match director {
            Director::Scripted(steps) => Some(Script { steps, next: 0, open: None, clock: 0.0 }),
            Director::Random => None,
        };
        self.time_out = 0.0;
        self.quiet_for = 0.0;
    }

    /// One tick out in the field. Alongside, call [`ShipSystems::service`] instead.
    pub fn step(&mut self, inputs: &Inputs, dt: f64) {
        // Leaving the bay abandons any job under way.
        self.bay = None;
        self.crew = inputs.crew;
        for fault in &mut self.faults {
            fault.age += dt;
        }
        let live = self.laser_live();
        self.beam = if live { non_negative(inputs.beam_power) } else { 0.0 };
        let waste_heat = if live { non_negative(inputs.waste_heat) } else { 0.0 };
        self.step_power();
        self.step_optics(inputs, dt);
        self.step_thermal(waste_heat, dt);
        self.step_hull(dt);
        self.step_jets(inputs, dt);
        self.wear_in(inputs, dt);
        self.track_open_faults(dt);
        if inputs.crew != Crew::Empty {
            self.time_out += dt;
        }
        self.direct(inputs, dt);
        self.update_status();
    }

    /// One tick of the bay's turnaround, alongside. The Meridian's umbilical
    /// carries air, power and cooling, so the systems' physics pauses and
    /// nothing new goes wrong; the sink is chilled throughout. The bay works
    /// one job at a time: restocking, then minor fixes, then part swaps that
    /// `stores` can pay for. Parts are taken when fitted. Heavy work waits for
    /// [`ShipSystems::overhaul`].
    pub fn service(&mut self, dt: f64, stores: &mut Stores) -> ServiceReport {
        let mut report = ServiceReport::default();
        self.beam = 0.0;
        self.faults.retain(|f| !matches!(f.kind, FaultKind::Spike { .. }));
        self.cure_patches(dt);
        self.soak(dt);
        let mut bay = self.bay.take().unwrap_or_default();
        let mut time = dt;
        loop {
            let (job, left) = match bay.job {
                Some(under_way) => under_way,
                None => match self.plan(stores, None).0.first() {
                    Some(&job) => (job, job.duration()),
                    None => break,
                },
            };
            if left > time {
                bay.job = Some((job, left - time));
                break;
            }
            time -= left;
            bay.job = None;
            // Stores can change between ticks: fit it only if it's still paid for.
            if stores.covers(job.cost()) {
                stores.take(job.cost());
                report.spent.add(job.cost());
                self.complete(job);
                report.done.push(job);
            }
        }
        (bay.queue, bay.held) = self.plan(stores, bay.job.map(|(job, _)| job));
        report.held.clone_from(&bay.held);
        self.bay = Some(bay);
        self.update_status();
        report
    }

    /// Everything the parts allow, during a wait: every turnaround job and
    /// the heavy work, all at once (days pass). The sink, jets and window are
    /// cold, epoxy has cured, and wear goes back to fresh.
    pub fn overhaul(&mut self, stores: &mut Stores) -> ServiceReport {
        let mut report = ServiceReport::default();
        self.beam = 0.0;
        self.bay = None;
        // Days pass: everything cools and the epoxy cures.
        self.soak(f64::INFINITY);
        self.faults.retain(|f| !matches!(f.kind, FaultKind::Spike { .. } | FaultKind::HullLeak { cure: Some(_), .. }));
        for job in self.repairs() {
            if stores.covers(job.cost()) {
                stores.take(job.cost());
                report.spent.add(job.cost());
                self.complete(job);
                report.done.push(job);
            } else {
                report.held.push(job);
            }
        }
        self.wear = 0.0;
        self.update_status();
        report
    }

    /// Alongside with nothing left the bay can do now: the job board is clear,
    /// or holds only work waiting on parts or an overhaul.
    pub fn turned_around(&self) -> bool {
        self.bay.as_ref().is_some_and(|bay| bay.job.is_none() && bay.queue.is_empty())
    }

    /// Faults in a test, and stage 1's teaching faults. A splash is laid on
    /// the window at once.
    pub fn inject(&mut self, kind: FaultKind) {
        if let FaultKind::Splash { deposit } = kind {
            let o = &mut self.optics;
            o.coverage[deposit as usize] += SPLASH_COVER * (1.0 - o.covered()).max(0.0);
        }
        self.faults.push(Fault { kind, age: 0.0 });
        self.quiet_for = 0.0;
    }

    /// For a solo crew only, and only out in the field: where to look, once a
    /// fault has stayed open about a minute. It names a site, so it goes only
    /// to this tug's own crew, never to a player patched in from the other tug.
    pub fn hint(&self) -> Option<Hint> {
        if self.crew != Crew::Solo || self.bay.is_some() {
            return None;
        }
        self.faults
            .iter()
            .filter(|f| f.age >= HINT_AFTER && !self.contained(f))
            .max_by(|a, b| a.age.total_cmp(&b.age))
            .map(|f| f.kind.hint())
    }

    /// The scripted fault waiting to be dealt with, for stage 1's tutorial prompts.
    pub fn scripted(&self) -> Option<Scripted> {
        self.script.as_ref().and_then(|script| script.open)
    }

    /// Applies one minigame outcome from someone aboard.
    pub fn apply(&mut self, outcome: Outcome) -> Result<Reply, Refusal> {
        match outcome {
            Outcome::Purge => {
                let o = &mut self.optics;
                if o.purge_charges == 0 {
                    return Err(Refusal::NoneLeft);
                }
                o.purge_charges -= 1;
                o.coverage[Contaminant::Grit as usize] *= 1.0 - PURGE_GRIT;
                o.coverage[Contaminant::Frost as usize] *= 1.0 - PURGE_FROST;
            }
            Outcome::IndexSlide => {
                if self.beam > 0.0 {
                    return Err(Refusal::LaserOn);
                }
                let o = &mut self.optics;
                if o.indexing.is_some() {
                    return Err(Refusal::Busy);
                }
                if o.slides == 0 {
                    return Err(Refusal::NoneLeft);
                }
                o.slides -= 1;
                o.indexing = Some(INDEX_TIME);
            }
            Outcome::SetPanel { panel, open } => *part(&mut self.thermal.panels_open, panel)? = open,
            Outcome::SetPump(pump) => self.thermal.pump = pump,
            Outcome::SetVent(open) => self.thermal.vent_open = open,
            Outcome::SetMain(closed) => self.power.main = closed,
            Outcome::SetBreaker { circuit, closed } => self.power.breakers[circuit as usize] = closed,
            Outcome::SetBus(bus) => self.power.bus = bus,
            Outcome::Reroute(circuit) => {
                let c = circuit as usize;
                let p = &mut self.power;
                if p.breakers[c] {
                    return Err(Refusal::Live);
                }
                if p.burnt[c] {
                    return Err(Refusal::Burnt);
                }
                if p.rerouted[c] {
                    return Err(Refusal::NoneLeft);
                }
                p.rerouted[c] = true;
            }
            Outcome::SetHatch { hatch, open } => *part(&mut self.hull.hatches_open, hatch)? = open,
            Outcome::Probe { zone, panel } => {
                if zone >= ZONES || panel >= PANELS_PER_ZONE {
                    return Err(Refusal::NoSuchPart);
                }
                return Ok(Reply::Signal(self.probe(zone, panel)));
            }
            Outcome::Patch { zone, panel, patch } => {
                if zone >= ZONES || panel >= PANELS_PER_ZONE {
                    return Err(Refusal::NoSuchPart);
                }
                let stock = match patch {
                    Patch::Kapton => &mut self.hull.kapton,
                    Patch::Epoxy => &mut self.hull.epoxy,
                };
                if *stock == 0 {
                    return Err(Refusal::NoneLeft);
                }
                *stock -= 1;
                // A patch on the wrong panel is simply wasted; the trend will say so.
                for fault in &mut self.faults {
                    if let FaultKind::HullLeak { zone: z, panel: p, kapton, cure, .. } = &mut fault.kind
                        && (*z, *p) == (zone, panel)
                    {
                        match patch {
                            Patch::Kapton => *kapton = true,
                            Patch::Epoxy => {
                                cure.get_or_insert(EPOXY_CURE);
                            }
                        }
                    }
                }
            }
            Outcome::SetJet { jet, enabled } => *part(&mut self.jets.enabled, jet)? = enabled,
        }
        Ok(Reply::Done)
    }

    pub fn effects(&self) -> Effects {
        let cutter_power = if self.laser_live() {
            let bus = if self.power.bus == Bus::B { BUS_B_SHARE } else { 1.0 };
            [bus, self.harness(Circuit::Laser), self.loop_flow(), self.heat_derate()].into_iter().fold(1.0, f64::min)
        } else {
            0.0
        };
        let jets_live = self.energised(Circuit::Jets);
        let thrust = if jets_live {
            let working = (0..JETS).filter(|&j| !self.jet_lost(j)).count() as f64 / JETS as f64;
            NO_JETS_THRUST + (1.0 - NO_JETS_THRUST) * working * self.harness(Circuit::Jets)
        } else {
            NO_JETS_THRUST
        };
        let stuck_jet = if jets_live { self.stuck_jet().map(|j| JET_DIRECTIONS[j] * STUCK_JET_ACCEL) } else { None };
        let sensor_range =
            if self.energised(Circuit::Sensors) { self.harness(Circuit::Sensors) } else { SENSOR_BACKUP };
        Effects {
            cutter_power,
            transmission: self.transmission(),
            thrust,
            stuck_jet,
            sensor_range,
            heat_headroom: (DERATE_FROM * self.sink_capacity() - self.thermal.heat).max(0.0),
            helmet: self.hull.pressure(0) < HELMET_PRESSURE,
        }
    }

    pub fn readout(&self) -> Readout {
        let (o, t, p, h) = (&self.optics, &self.thermal, &self.power, &self.hull);
        let deposit = Contaminant::ALL
            .into_iter()
            .max_by(|a, b| o.coverage[*a as usize].total_cmp(&o.coverage[*b as usize]))
            .filter(|_| o.covered() > CLEAN_WINDOW);
        let (currents, bus_voltage) = self.currents();
        Readout {
            status: self.status,
            optics: OpticsReadout {
                transmission: self.transmission(),
                window_temp: o.window_temp,
                deposit,
                slides: o.slides,
                purge_charges: o.purge_charges,
                indexing: o.indexing,
                cracked: o.cracked,
            },
            thermal: ThermalReadout {
                sink_temp: SINK_COLD + SINK_SWING * self.sink_share(),
                rejection: self.rejection(),
                coolant: t.coolant,
                pump: t.pump,
                flow: self.loop_flow(),
                panels_open: t.panels_open,
                vent_open: t.vent_open,
                feedwater: t.feedwater,
            },
            power: PowerReadout {
                bus: p.bus,
                bus_voltage,
                main_closed: p.main,
                breakers_closed: p.breakers,
                currents,
                rerouted: p.rerouted,
                burnt: p.burnt,
            },
            hull: HullReadout {
                zone_pressure: std::array::from_fn(|z| h.pressure(z)),
                hatches_open: h.hatches_open,
                makeup_air: h.makeup,
                makeup_flow: h.makeup_flow,
                kapton: h.kapton,
                epoxy: h.epoxy,
            },
            jets: JetsReadout { temps: std::array::from_fn(|j| self.jet_temp(j)), enabled: self.jets.enabled },
            bay: self.bay.clone(),
        }
    }

    /// Annunciator changes and trips since the last call.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    /// Everything the bay could do for this tug, in the order it does it:
    /// restocking, minor fixes, part swaps, then heavy work. One job per problem.
    fn repairs(&self) -> Vec<Job> {
        let (o, t, p, h) = (&self.optics, &self.thermal, &self.power, &self.hull);
        let low = |level: f64, full: f64| level < RESTOCK_BELOW * full;
        let mut jobs = Vec::new();

        if low(t.coolant, COOLANT_FULL) || low(t.feedwater, FEEDWATER_FULL) {
            jobs.push(Job::TopUpLoop);
        }
        let thin = (0..ZONES).any(|z| low(h.pressure(z), CABIN_PRESSURE));
        if h.kapton < KAPTON_STOCK || h.epoxy < EPOXY_STOCK || low(h.makeup, MAKEUP_FULL) || thin {
            jobs.push(Job::RestockHull);
        }
        if o.purge_charges < PURGE_CHARGES || o.slides < self.fit.cover_slides {
            jobs.push(Job::RestockOptics);
        }

        if !o.cracked && o.covered() > CLEAN_WINDOW {
            jobs.push(Job::CleanWindow);
        }
        let shorted =
            |c: Circuit| self.faults.iter().any(|f| matches!(f.kind, FaultKind::Short { circuit, .. } if circuit == c));
        for c in Circuit::ALL {
            if shorted(c) && !p.burnt[c as usize] && !p.rerouted[c as usize] {
                jobs.push(Job::Rewire(c));
            }
        }

        for c in Circuit::ALL {
            if p.burnt[c as usize] {
                jobs.push(Job::ReplaceCircuit(c));
            } else if p.rerouted[c as usize] {
                jobs.push(Job::ReplaceHarness(c));
            }
        }
        for fault in &self.faults {
            match fault.kind {
                FaultKind::RadiatorLeak { panel } => jobs.push(Job::ReplacePanel(panel)),
                // Epoxy still curing finishes by itself.
                FaultKind::HullLeak { zone, panel, cure: None, .. } => {
                    let plate = Job::PlateHole { zone, panel };
                    if !jobs.contains(&plate) {
                        jobs.push(plate);
                    }
                }
                FaultKind::Jet { jet, .. } => jobs.push(Job::ReplaceJet(jet)),
                _ => {}
            }
        }
        if t.pump_health[Pump::A as usize] < 1.0 || self.faults.iter().any(|f| f.kind == FaultKind::PumpWear) {
            jobs.push(Job::ReplacePump);
        }
        if o.cracked {
            jobs.push(Job::ReplaceWindow);
        }

        if self.faults.iter().any(|f| f.kind == FaultKind::BusFault) {
            jobs.push(Job::RepairBus);
        }

        if self.switches() != self.normal_switches() {
            jobs.push(Job::Lineup);
        }
        jobs
    }

    fn switches(&self) -> Switches {
        let (t, p) = (&self.thermal, &self.power);
        Switches {
            main: p.main,
            breakers: p.breakers,
            bus: p.bus,
            pump: t.pump,
            panels_open: t.panels_open,
            vent_open: t.vent_open,
            hatches_open: self.hull.hatches_open,
            jets: self.jets.enabled,
        }
    }

    /// Where the bay leaves the switches: normal, except that a pitted panel
    /// stays shut, a worn pump or bus A stays off, a live short stays
    /// isolated, a cooked jet stays deselected, and hatches stay as the crew
    /// set them while any hole is open.
    fn normal_switches(&self) -> Switches {
        let has = |test: &dyn Fn(&FaultKind) -> bool| self.faults.iter().any(|f| test(&f.kind));
        let p = &self.power;
        let live_short = |c: Circuit| {
            has(&|k| matches!(k, FaultKind::Short { circuit, .. } if *circuit == c))
                && !p.burnt[c as usize]
                && !p.rerouted[c as usize]
        };
        let pump_worn = self.thermal.pump_health[Pump::A as usize] < 1.0 || has(&|k| *k == FaultKind::PumpWear);
        let holed = has(&|k| matches!(k, FaultKind::HullLeak { .. }));
        Switches {
            main: true,
            breakers: Circuit::ALL.map(|c| !live_short(c)),
            bus: if has(&|k| *k == FaultKind::BusFault) { Bus::B } else { Bus::A },
            pump: if pump_worn { Pump::B } else { Pump::A },
            panels_open: std::array::from_fn(|panel| !has(&|k| *k == FaultKind::RadiatorLeak { panel })),
            vent_open: false,
            hatches_open: if holed { self.hull.hatches_open } else { [true; HATCHES] },
            jets: std::array::from_fn(|jet| !has(&|k| matches!(k, FaultKind::Jet { jet: j, .. } if *j == jet))),
        }
    }

    fn set_switches(&mut self, s: Switches) {
        let (t, p) = (&mut self.thermal, &mut self.power);
        (p.main, p.breakers, p.bus) = (s.main, s.breakers, s.bus);
        (t.pump, t.panels_open, t.vent_open) = (s.pump, s.panels_open, s.vent_open);
        self.hull.hatches_open = s.hatches_open;
        self.jets.enabled = s.jets;
    }

    /// Splits the outstanding repairs into what this turnaround will do, in
    /// order, and what it holds: heavy work, or parts `stores` can't cover
    /// once the jobs ahead (starting with `under_way`) have taken theirs.
    fn plan(&self, stores: &Stores, under_way: Option<Job>) -> (Vec<Job>, Vec<Job>) {
        let mut budget = *stores;
        let (mut queue, mut held) = (Vec::new(), Vec::new());
        if let Some(job) = under_way
            && budget.covers(job.cost())
        {
            budget.take(job.cost());
        }
        for job in self.repairs().into_iter().filter(|&job| Some(job) != under_way) {
            if !job.heavy() && budget.covers(job.cost()) {
                budget.take(job.cost());
                queue.push(job);
            } else {
                held.push(job);
            }
        }
        (queue, held)
    }

    /// Does one job: the problem is gone, and the switches it involved are
    /// back to their normal positions.
    fn complete(&mut self, job: Job) {
        let (o, t, p, h) = (&mut self.optics, &mut self.thermal, &mut self.power, &mut self.hull);
        match job {
            Job::TopUpLoop => {
                t.coolant = COOLANT_FULL;
                t.feedwater = FEEDWATER_FULL;
            }
            Job::RestockHull => {
                h.kapton = h.kapton.max(KAPTON_STOCK);
                h.epoxy = h.epoxy.max(EPOXY_STOCK);
                h.makeup = MAKEUP_FULL;
                h.air = Hull::new().air;
            }
            Job::RestockOptics => {
                o.purge_charges = o.purge_charges.max(PURGE_CHARGES);
                o.slides = o.slides.max(self.fit.cover_slides);
            }
            Job::CleanWindow | Job::ReplaceWindow => {
                o.coverage = [0.0; Contaminant::COUNT];
                o.window_temp = WINDOW_COOL;
                o.cracked = false;
                self.faults.retain(|f| !matches!(f.kind, FaultKind::Splash { .. }));
            }
            Job::Rewire(circuit) | Job::ReplaceCircuit(circuit) | Job::ReplaceHarness(circuit) => {
                let c = circuit as usize;
                p.burnt[c] = false;
                p.rerouted[c] = false;
                p.breakers[c] = true;
                p.main = true;
                self.faults.retain(|f| !matches!(f.kind, FaultKind::Short { circuit: s, .. } if s == circuit));
            }
            Job::ReplacePanel(panel) => {
                t.panels_open[panel] = true;
                self.faults.retain(|f| f.kind != FaultKind::RadiatorLeak { panel });
            }
            Job::ReplacePump => {
                t.pump_health[Pump::A as usize] = 1.0;
                t.pump = Pump::A;
                self.faults.retain(|f| f.kind != FaultKind::PumpWear);
            }
            Job::ReplaceJet(jet) => {
                self.jets.enabled[jet] = true;
                self.faults.retain(|f| !matches!(f.kind, FaultKind::Jet { jet: j, .. } if j == jet));
            }
            Job::PlateHole { zone, panel } => {
                self.faults.retain(
                    |f| !matches!(f.kind, FaultKind::HullLeak { zone: z, panel: n, .. } if (z, n) == (zone, panel)),
                );
            }
            Job::RepairBus => {
                p.bus = Bus::A;
                self.faults.retain(|f| f.kind != FaultKind::BusFault);
            }
            Job::Lineup => self.set_switches(self.normal_switches()),
        }
    }

    /// Epoxy keeps curing; a cured patch seals its hole.
    fn cure_patches(&mut self, dt: f64) {
        for fault in &mut self.faults {
            if let FaultKind::HullLeak { cure: Some(left), .. } = &mut fault.kind {
                *left -= dt;
            }
        }
        self.faults.retain(|f| !matches!(f.kind, FaultKind::HullLeak { cure: Some(left), .. } if left <= 0.0));
    }

    /// Alongside: the bay chills the sink, the jets and window cool, the
    /// umbilical holds the cabin's pressure, and a slide change under way finishes.
    fn soak(&mut self, dt: f64) {
        self.thermal.heat = (self.thermal.heat - BAY_CHILL * dt).max(0.0);
        let j = &mut self.jets;
        j.temp += (JET_COLD - j.temp) * (1.0 - (-dt / JET_COOLING_TIME).exp());
        let o = &mut self.optics;
        o.window_temp += (WINDOW_COOL - o.window_temp) * (1.0 - (-dt / WINDOW_SETTLE).exp());
        if o.indexing.take().is_some() {
            o.coverage = [0.0; Contaminant::COUNT];
        }
        self.hull.makeup_flow = 0.0;
    }

    /// Spikes, shorts and bus faults trip breakers; a short tripped too often burns its circuit.
    fn step_power(&mut self) {
        let p = &self.power;
        let any_load = p.breakers.iter().any(|&closed| closed);
        let shorting = |c: Circuit| p.main && p.breakers[c as usize] && !p.burnt[c as usize] && !p.rerouted[c as usize];
        let (mut trip_main, mut trip_laser, mut burn) = (false, false, None);
        for fault in &mut self.faults {
            if !fault.developed() {
                continue;
            }
            match &mut fault.kind {
                FaultKind::Spike { onset } => trip_laser |= self.beam > *onset * SPIKE_BACK_OFF,
                FaultKind::Short { circuit, trips } if shorting(*circuit) => {
                    trip_main = true;
                    *trips += 1;
                    if *trips >= SCORCH_TRIPS {
                        burn = Some(*circuit);
                    }
                }
                FaultKind::BusFault if p.main && p.bus == Bus::A && any_load => trip_main = true,
                _ => {}
            }
        }
        self.faults.retain(|f| !(matches!(f.kind, FaultKind::Spike { .. }) && f.developed()));
        if let Some(circuit) = burn {
            self.power.burnt[circuit as usize] = true;
        }
        if trip_main {
            self.power.main = false;
            self.notices.push(Notice::Tripped(None));
        }
        if trip_laser && self.power.breakers[Circuit::Laser as usize] {
            self.power.breakers[Circuit::Laser as usize] = false;
            self.notices.push(Notice::Tripped(Some(Circuit::Laser)));
        }
    }

    /// Fouling from the plume (∝ beam power / standoff²), frost warmed off by
    /// a low beam, slide changes, and the window's temperature.
    fn step_optics(&mut self, inputs: &Inputs, dt: f64) {
        let o = &mut self.optics;
        if let Some(left) = &mut o.indexing {
            *left -= dt;
            if *left <= 0.0 {
                o.indexing = None;
                o.coverage = [0.0; Contaminant::COUNT];
            }
        }
        if self.beam > 0.0 {
            if let Some(deposit) = inputs.material.map(Contaminant::from_resource) {
                // How much the cutter says landed; shutters keep some of it off.
                let rate = non_negative(inputs.fouling) * self.fit.fouling_scale;
                let clean = (1.0 - o.covered()).max(0.0);
                o.coverage[deposit as usize] += rate * clean * dt;
            }
            if self.beam <= WARM_OFF_POWER {
                o.coverage[Contaminant::Frost as usize] *= (-dt / WARM_OFF_TIME).exp();
            }
        }
        let shed = (-self.fit.self_cleaning * dt).exp();
        let mut absorbed = 0.0;
        for (coverage, deposit) in o.coverage.iter_mut().zip(Contaminant::ALL) {
            *coverage *= shed;
            absorbed += self.beam * *coverage * deposit.absorption();
        }
        let target = WINDOW_COOL + absorbed / WINDOW_CONDUCTANCE;
        o.window_temp += (target - o.window_temp) * (1.0 - (-dt / WINDOW_SETTLE).exp());
        o.cracked |= o.window_temp >= WINDOW_CRACK;
        let coverage = o.coverage;
        self.faults
            .retain(|f| !matches!(f.kind, FaultKind::Splash { deposit } if coverage[deposit as usize] < SPLASH_CLEAR));
    }

    /// The sink takes the laser's waste heat and the baseline load, less what
    /// the radiators and the vent reject. Leaks bleed coolant; a worn pump loses flow.
    fn step_thermal(&mut self, waste_heat: f64, dt: f64) {
        let capacity = self.sink_capacity();
        let flow = self.loop_flow();
        let rejection = self.rejection();
        let t = &mut self.thermal;
        let vent = if t.vent_open && t.feedwater > 0.0 && t.heat > 0.0 { VENT_POWER } else { 0.0 };
        t.feedwater = (t.feedwater - vent / SUBLIMATION_HEAT * dt).max(0.0);
        let net = waste_heat + BASELINE_HEAT - rejection - vent;
        t.heat = (t.heat + net * dt).clamp(0.0, capacity);
        for fault in &self.faults {
            match fault.kind {
                FaultKind::RadiatorLeak { panel } if t.panels_open[panel] => {
                    t.coolant = (t.coolant - RADIATOR_LEAK * dt).max(0.0);
                }
                FaultKind::PumpWear if t.pump == Pump::A && flow > 0.0 => {
                    t.pump_health[0] = (t.pump_health[0] - PUMP_WEAR * dt).max(PUMP_FLOOR);
                }
                _ => {}
            }
        }
    }

    /// Air leaks out of each group of zones joined by open hatches; the
    /// regulator tops up the cockpit's group while life support has power.
    fn step_hull(&mut self, dt: f64) {
        let mut hole = [0.0; ZONES];
        for fault in &self.faults {
            if let FaultKind::HullLeak { zone, area, kapton, .. } = fault.kind {
                hole[zone] += area * if kapton { KAPTON_SHARE } else { 1.0 };
            }
        }
        self.cure_patches(dt);

        let regulator = self.energised(Circuit::LifeSupport);
        let h = &mut self.hull;
        h.makeup_flow = 0.0;
        for group in zone_groups(h.hatches_open) {
            let volume: f64 = group.clone().map(|z| ZONE_VOLUME[z]).sum();
            let area: f64 = group.clone().map(|z| hole[z]).sum();
            let mut air: f64 = group.clone().map(|z| h.air[z]).sum();
            let pressure = air * AIR_GAS_CONSTANT * AIR_TEMPERATURE / volume;
            air -= (DISCHARGE_COEFFICIENT * area * pressure * CHOKED_FLOW * dt).min(air);
            if regulator && group.contains(&0) {
                let wanted = CABIN_PRESSURE * volume / (AIR_GAS_CONSTANT * AIR_TEMPERATURE) - air;
                let fed = wanted.max(0.0).min(MAKEUP_MAX_FLOW * dt).min(h.makeup);
                air += fed;
                h.makeup -= fed;
                h.makeup_flow = fed / dt;
            }
            for z in group {
                h.air[z] = air * ZONE_VOLUME[z] / volume;
            }
        }
    }

    fn step_jets(&mut self, inputs: &Inputs, dt: f64) {
        let duty = if self.energised(Circuit::Jets) { share(inputs.jet_duty) } else { 0.0 };
        let j = &mut self.jets;
        j.temp += (duty * JET_HEATING - (j.temp - JET_COLD) / JET_COOLING_TIME) * dt;
    }

    /// Beam time, debris and jet work all wear the tug until its next overhaul.
    fn wear_in(&mut self, inputs: &Inputs, dt: f64) {
        let work = 0.4 * (self.beam / STOCK_BEAM).min(2.0)
            + 0.4 * (non_negative(inputs.debris_flux) / TYPICAL_DEBRIS).min(5.0)
            + 0.2 * share(inputs.jet_duty);
        self.wear = (self.wear + work * dt / WEAR_LIFE).min(1.0);
    }

    /// Restarts the grace period whenever a fault is contained or cleared.
    fn track_open_faults(&mut self, dt: f64) {
        let open = self.faults.iter().filter(|f| !self.contained(f)).count();
        if open < self.open_faults {
            self.quiet_for = 0.0;
        } else {
            self.quiet_for += dt;
        }
        self.open_faults = open;
    }

    /// The fault director: maybe starts one new fault. The script, in stage 1;
    /// otherwise weighted by what the crew is doing, within the crew's pacing.
    fn direct(&mut self, inputs: &Inputs, dt: f64) {
        let pacing = match inputs.crew {
            Crew::Empty => return,
            Crew::Solo => &SOLO,
            Crew::Pair => &PAIR,
        };
        if self.script.is_some() {
            self.run_script(dt);
            return;
        }
        if self.time_out < OPENING_GRACE || self.quiet_for < pacing.grace {
            return;
        }
        let open: Vec<FaultKind> = self.faults.iter().filter(|f| !self.contained(f)).map(|f| f.kind).collect();
        let majors = open.iter().filter(|k| k.is_major()).count();
        if open.len() >= pacing.max_open {
            return;
        }
        let major_ok = majors < pacing.max_major;
        let minor_ok = open.len() - majors < pacing.max_minor;

        let mut weights = self.hazards(inputs);
        for (weight, cause) in weights.iter_mut().zip(Cause::ALL) {
            let allowed = match cause {
                Cause::Short | Cause::HullLeak => major_ok,
                Cause::Spike | Cause::RadiatorLeak | Cause::PumpWear => minor_ok,
                Cause::Jet => major_ok || minor_ok,
            };
            if !allowed {
                *weight = 0.0;
            }
        }
        let total: f64 = weights.iter().sum();
        if total <= 0.0 || self.rng.unit() >= total * dt / pacing.mean_gap {
            return;
        }
        let mut pick = self.rng.unit() * total;
        let index = weights.iter().position(|&w| {
            pick -= w;
            pick < 0.0
        });
        // Rounding can run past the end; fall back to the last cause with any weight.
        let Some(index) = index.or_else(|| weights.iter().rposition(|&w| w > 0.0)) else { return };
        let cause = Cause::ALL[index];
        let deep = self.rng.unit() < pacing.deep_share;
        if let Some(kind) = self.make_fault(cause, deep, major_ok, minor_ok) {
            self.inject(kind);
        }
    }

    /// The scripted director: once the last scripted fault is dealt with, the
    /// next step's clock runs, and the step fires when it's up.
    fn run_script(&mut self, dt: f64) {
        let Some(mut script) = self.script.take() else { return };
        if script.open.is_some_and(|open| self.dealt_with(open)) {
            script.open = None;
            script.clock = 0.0;
        }
        if script.open.is_none()
            && let Some(step) = script.steps.get(script.next)
        {
            let (counts, after) = match step.trigger {
                Trigger::Beam(seconds) => (self.beam > 0.0, seconds),
                Trigger::Out(seconds) => (true, seconds),
            };
            if counts {
                script.clock += dt;
            }
            if script.clock >= after {
                let kind = match step.fault {
                    Scripted::DirtyOptics(deposit) => FaultKind::Splash { deposit },
                    Scripted::TrippedBreaker => FaultKind::Spike { onset: self.beam },
                    Scripted::SlowLeak => FaultKind::hole(2, 3, SLOW_LEAK),
                };
                self.inject(kind);
                script.open = Some(step.fault);
                script.next += 1;
                script.clock = 0.0;
            }
        }
        self.script = Some(script);
    }

    /// Whether the crew has dealt with a scripted fault.
    fn dealt_with(&self, fault: Scripted) -> bool {
        let any = |test: &dyn Fn(&Fault) -> bool| self.faults.iter().any(test);
        match fault {
            Scripted::DirtyOptics(_) => !any(&|f| matches!(f.kind, FaultKind::Splash { .. })),
            Scripted::TrippedBreaker => {
                !any(&|f| matches!(f.kind, FaultKind::Spike { .. })) && self.energised(Circuit::Laser)
            }
            Scripted::SlowLeak => !any(&|f| matches!(f.kind, FaultKind::HullLeak { .. }) && !self.contained(f)),
        }
    }

    /// How much each cause weighs right now. They add up to about 1 for steady
    /// cutting at the stock beam in typical debris (tuning).
    fn hazards(&self, inputs: &Inputs) -> [f64; Cause::COUNT] {
        let beam = (self.beam / STOCK_BEAM).min(2.0);
        let debris = (non_negative(inputs.debris_flux) / TYPICAL_DEBRIS).min(20.0);
        let sink = self.sink_share();
        // Pushing power on a hot loop or dirty optics.
        let stress = beam * (sink + (1.0 - self.loop_flow()) + self.optics.covered());
        let jets = ((self.jets.temp - JET_SAFE) / (JET_LIMIT - JET_SAFE)).clamp(0.0, 1.0);
        let worn = WEAR_FLOOR + self.wear;
        [
            0.4 * stress,              // Spike
            0.1 * beam + 0.1 * debris, // Short: spikes stress wiring, strikes chafe it
            0.15 * debris,             // RadiatorLeak
            0.3 * beam * sink,         // PumpWear: long duty runs the loop hot
            0.25 * debris,             // HullLeak
            0.5 * jets,                // Jet
        ]
        .map(|w| w * worn)
    }

    /// Picks the site of a new fault, or `None` if this cause has nowhere left to strike.
    fn make_fault(&mut self, cause: Cause, deep: bool, major_ok: bool, minor_ok: bool) -> Option<FaultKind> {
        let has = |test: &dyn Fn(&FaultKind) -> bool| self.faults.iter().any(|f| test(&f.kind));
        match cause {
            Cause::Spike => {
                let spiking = has(&|k| matches!(k, FaultKind::Spike { .. }));
                (!spiking && self.beam > 0.0).then_some(FaultKind::Spike { onset: self.beam })
            }
            Cause::Short => {
                if deep && self.power.bus == Bus::A && !has(&|k| matches!(k, FaultKind::BusFault)) {
                    return Some(FaultKind::BusFault);
                }
                let p = &self.power;
                let sites: Vec<Circuit> = Circuit::ALL
                    .into_iter()
                    .filter(|&c| !p.rerouted[c as usize] && !p.burnt[c as usize])
                    .filter(|&c| !has(&|k| matches!(k, FaultKind::Short { circuit, .. } if *circuit == c)))
                    .collect();
                self.pick(&sites).map(|circuit| FaultKind::Short { circuit, trips: 0 })
            }
            Cause::RadiatorLeak => {
                let sites: Vec<usize> = (0..PANELS)
                    .filter(|&p| self.thermal.panels_open[p])
                    .filter(|&p| !has(&|k| *k == FaultKind::RadiatorLeak { panel: p }))
                    .collect();
                self.pick(&sites).map(|panel| FaultKind::RadiatorLeak { panel })
            }
            Cause::PumpWear => {
                let wearing = has(&|k| *k == FaultKind::PumpWear);
                (!wearing && self.thermal.pump == Pump::A).then_some(FaultKind::PumpWear)
            }
            Cause::HullLeak => {
                let (smallest, largest) = if deep { DEEP_HOLE } else { HOLE };
                let diameter = self.rng.range(smallest, largest);
                Some(FaultKind::HullLeak {
                    zone: self.rng.below(ZONES),
                    panel: self.rng.below(PANELS_PER_ZONE),
                    area: PI / 4.0 * diameter * diameter,
                    kapton: false,
                    cure: None,
                })
            }
            Cause::Jet => {
                let stuck_on = (deep && major_ok) || !minor_ok;
                let sites: Vec<usize> = (0..JETS)
                    .filter(|&j| self.jets.enabled[j])
                    .filter(|&j| !has(&|k| matches!(k, FaultKind::Jet { jet, .. } if *jet == j)))
                    .collect();
                self.pick(&sites).map(|jet| FaultKind::Jet { jet, stuck_on })
            }
        }
    }

    fn pick<T: Copy>(&mut self, sites: &[T]) -> Option<T> {
        (!sites.is_empty()).then(|| sites[self.rng.below(sites.len())])
    }

    /// Whether the crew has a workaround on this fault: it no longer counts
    /// against the director's caps, though its penalty stays until the bay.
    fn contained(&self, fault: &Fault) -> bool {
        let p = &self.power;
        match fault.kind {
            FaultKind::Spike { .. } => false,
            FaultKind::Splash { deposit } => self.optics.coverage[deposit as usize] < SPLASH_CLEAR,
            FaultKind::Short { circuit, .. } => {
                let c = circuit as usize;
                !p.breakers[c] || p.rerouted[c] || p.burnt[c]
            }
            FaultKind::BusFault => p.bus == Bus::B,
            FaultKind::RadiatorLeak { panel } => !self.thermal.panels_open[panel],
            FaultKind::PumpWear => self.thermal.pump == Pump::B,
            FaultKind::HullLeak { kapton, cure, .. } => kapton || cure.is_some(),
            // A jet that failed off needs nothing more in the field.
            FaultKind::Jet { jet, stuck_on } => !self.jets.enabled[jet] || (!stuck_on && fault.developed()),
        }
    }

    fn update_status(&mut self) {
        let status = self.compute_status();
        for system in System::ALL {
            let (old, new) = (self.status[system as usize], status[system as usize]);
            if old != new {
                self.notices.push(Notice::Status { system, status: new });
            }
        }
        self.status = status;
    }

    fn compute_status(&self) -> [Status; System::COUNT] {
        use Status::{Caution, Failed, Nominal, Warning};
        let (o, t, p, h) = (&self.optics, &self.thermal, &self.power, &self.hull);

        let optics = if o.cracked {
            Failed
        } else if o.window_temp >= WINDOW_WARNING {
            Warning
        } else if o.window_temp >= WINDOW_CAUTION || self.transmission() < TRANSMISSION_CAUTION {
            Caution
        } else {
            Nominal
        };

        let (sink, flow) = (self.sink_share(), self.loop_flow());
        let thermal = if sink >= 1.0 || flow <= 0.0 {
            Failed
        } else if sink >= DERATE_FROM || flow < FLOW_WARNING {
            Warning
        } else if sink >= SINK_CAUTION || flow < FLOW_CAUTION || t.coolant < COOLANT_CAUTION * COOLANT_FULL {
            Caution
        } else {
            Nominal
        };

        let power = if p.burnt.contains(&true) {
            Failed
        } else if !p.main {
            Warning
        } else if p.breakers.contains(&false) || p.bus == Bus::B || p.rerouted.contains(&true) {
            Caution
        } else {
            Nominal
        };

        let cockpit = h.pressure(0);
        let hull = if cockpit < HELMET_PRESSURE {
            Failed
        } else if cockpit < COCKPIT_WARNING {
            Warning
        } else if h.makeup_flow > MAKEUP_FLOW_CAUTION || (0..ZONES).any(|z| h.pressure(z) < ZONE_CAUTION) {
            Caution
        } else {
            Nominal
        };

        let jets = if self.energised(Circuit::Jets) && self.stuck_jet().is_some() {
            Warning
        } else if (0..JETS).any(|j| self.jet_lost(j) || self.jet_temp(j) > JET_SAFE) {
            Caution
        } else {
            Nominal
        };

        [optics, thermal, power, hull, jets]
    }

    fn laser_live(&self) -> bool {
        self.energised(Circuit::Laser) && self.optics.indexing.is_none() && !self.optics.cracked
    }

    fn energised(&self, circuit: Circuit) -> bool {
        let c = circuit as usize;
        self.power.main && self.power.breakers[c] && !self.power.burnt[c]
    }

    /// Share of its load a circuit can carry: less on the spare harness.
    fn harness(&self, circuit: Circuit) -> f64 {
        if self.power.rerouted[circuit as usize] { SPARE_HARNESS_SHARE } else { 1.0 }
    }

    /// Each circuit's current with the symptoms of any electrical fault on
    /// top, and the bus voltage.
    fn currents(&self) -> ([f64; Circuit::COUNT], f64) {
        let mut currents = Circuit::ALL.map(|c| {
            if !self.energised(c) {
                return 0.0;
            }
            let load = match c {
                Circuit::Laser => self.beam / LASER_EFFICIENCY,
                Circuit::Pumps => 3_000.0,
                Circuit::Jets => 1_500.0,
                Circuit::Sensors => 4_000.0,
                Circuit::LifeSupport => 5_000.0,
            };
            load * self.harness(c) / BUS_VOLTAGE
        });
        let mut sag = 1.0;
        for fault in &self.faults {
            let flicker = (fault.age * FLICKER).sin().abs();
            match fault.kind {
                FaultKind::Spike { .. } => {
                    currents[Circuit::Laser as usize] *= 1.0 + SPIKE_OVERSHOOT * fault.age / SPIKE_LEAD;
                }
                FaultKind::Short { circuit, .. } if !fault.developed() => {
                    currents[circuit as usize] *= 1.0 + flicker;
                }
                FaultKind::BusFault if self.power.bus == Bus::A => sag *= 1.0 - BUS_SAG * (0.5 + 0.5 * flicker),
                _ => {}
            }
        }
        let voltage = if self.power.main { BUS_VOLTAGE * sag } else { 0.0 };
        (currents.map(|a| a * sag), voltage)
    }

    /// Share of nominal flow in the coolant loop: the running pump, starved by
    /// lost coolant, slowed on the spare harness, nothing without power.
    fn loop_flow(&self) -> f64 {
        if !self.energised(Circuit::Pumps) {
            return 0.0;
        }
        let t = &self.thermal;
        let coolant = (t.coolant / (COOLANT_STARVED * COOLANT_FULL)).min(1.0);
        t.pump_health[t.pump as usize] * coolant * self.harness(Circuit::Pumps)
    }

    fn rejection(&self) -> f64 {
        let open = self.thermal.panels_open.iter().filter(|&&open| open).count() as f64;
        self.fit.radiator_rejection * open / PANELS as f64 * self.loop_flow()
    }

    fn sink_capacity(&self) -> f64 {
        self.fit.sink_capacity
    }

    fn sink_share(&self) -> f64 {
        self.thermal.heat / self.sink_capacity()
    }

    /// The laser's own protection: full power below DERATE_FROM, none with the sink full.
    fn heat_derate(&self) -> f64 {
        ((1.0 - self.sink_share()) / (1.0 - DERATE_FROM)).clamp(0.0, 1.0)
    }

    fn transmission(&self) -> f64 {
        let lost: f64 = Contaminant::ALL
            .into_iter()
            .map(|d| self.optics.coverage[d as usize] * (d.scatter() + d.absorption()))
            .sum();
        (1.0 - lost).max(0.0)
    }

    /// The ultrasonic reading on one panel: louder the bigger and nearer a
    /// hole in that zone, and silent once the zone has no air left to hiss.
    fn probe(&self, zone: usize, panel: usize) -> f64 {
        let hiss: f64 = self
            .faults
            .iter()
            .filter_map(|f| match f.kind {
                FaultKind::HullLeak { zone: z, panel: p, area, kapton, .. } if z == zone => {
                    let open = area * if kapton { KAPTON_SHARE } else { 1.0 };
                    let distance = p.abs_diff(panel) as f64;
                    Some((open / PROBE_FULL_AREA).min(1.0) / (1.0 + distance * distance))
                }
                _ => None,
            })
            .sum();
        hiss.min(1.0) * self.hull.pressure(zone) / CABIN_PRESSURE
    }

    /// What the RCS page shows for one jet: a failing jet reads hotter through its lead.
    fn jet_temp(&self, jet: usize) -> f64 {
        let failing = self.faults.iter().find_map(|f| match f.kind {
            FaultKind::Jet { jet: j, .. } if j == jet => Some((f.age / JET_LEAD).min(1.0)),
            _ => None,
        });
        self.jets.temp + JET_FAULT_HEAT * failing.unwrap_or(0.0)
    }

    /// Deselected, or failed off.
    fn jet_lost(&self, jet: usize) -> bool {
        !self.jets.enabled[jet]
            || self.faults.iter().any(|f| f.developed() && f.kind == FaultKind::Jet { jet, stuck_on: false })
    }

    /// A jet stuck on and still selected.
    fn stuck_jet(&self) -> Option<usize> {
        self.faults.iter().find_map(|f| match f.kind {
            FaultKind::Jet { jet, stuck_on: true } if f.developed() && self.jets.enabled[jet] => Some(jet),
            _ => None,
        })
    }
}

/// Zones joined by open hatches. The zones sit in a row, so each group is a run.
fn zone_groups(hatches_open: [bool; HATCHES]) -> Vec<RangeInclusive<usize>> {
    let mut groups = Vec::with_capacity(ZONES);
    let mut start = 0;
    for (hatch, open) in hatches_open.into_iter().enumerate() {
        if !open {
            groups.push(start..=hatch);
            start = hatch + 1;
        }
    }
    groups.push(start..=ZONES - 1);
    groups
}

/// The element at `index`, or a refusal for an index the client made up.
fn part<T>(parts: &mut [T], index: usize) -> Result<&mut T, Refusal> {
    parts.get_mut(index).ok_or(Refusal::NoSuchPart)
}

/// Clamps to 0..1, treating NaN and infinities as 0.
fn share(value: f64) -> f64 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

/// At least 0, treating NaN and infinities as 0.
fn non_negative(value: f64) -> f64 {
    if value.is_finite() { value.max(0.0) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;

    fn systems() -> ShipSystems {
        ShipSystems::new(7, Fit::STOCK, Director::Random)
    }

    /// The cutter's 600× cut-rate bend, which its reports are already on.
    const CUT_RATE_BEND: f64 = 600.0;

    /// The laser running with nobody aboard, so the director stays out of it.
    /// Heat and fouling are what the cutter would report for this beam:
    /// 1.2 W of waste heat per W of beam, and fouling per GJ of beam that goes
    /// as 1/standoff² and the deposit's stickiness (film sticks four times as
    /// hard as frost), both on the cut-rate bend.
    fn cutting(beam_power: f64, standoff: f64, material: Resource) -> Inputs {
        let gigajoules_per_second = beam_power * CUT_RATE_BEND / 1e9;
        let stickiness = match material {
            Resource::Ice => 0.5,
            Resource::Iron => 2.0,
            Resource::Platinum => 1.0,
        };
        let fouling = 0.029 * gigajoules_per_second * (20.0 / standoff).powi(2) * stickiness;
        Inputs {
            beam_power,
            waste_heat: beam_power * (1.0 / LASER_EFFICIENCY - 1.0) * CUT_RATE_BEND,
            fouling,
            material: Some(material),
            ..Inputs::IDLE
        }
    }

    /// Steady work at the stock beam, in typical debris, by a crew pacing its
    /// cuts so the radiators keep up with the heat.
    fn working(crew: Crew) -> Inputs {
        Inputs {
            crew,
            debris_flux: TYPICAL_DEBRIS,
            jet_duty: 0.5,
            waste_heat: 0.8 * STOCK_RADIATORS,
            ..cutting(STOCK_BEAM, 60.0, Resource::Ice)
        }
    }

    fn run(s: &mut ShipSystems, inputs: &Inputs, seconds: f64) {
        for _ in 0..(seconds / DT).round() as usize {
            s.step(inputs, DT);
        }
    }

    /// Alongside for `seconds`, adding up what the turnaround did.
    fn serve(s: &mut ShipSystems, stores: &mut Stores, seconds: f64) -> ServiceReport {
        let mut total = ServiceReport::default();
        for _ in 0..(seconds / DT).round() as usize {
            let report = s.service(DT, stores);
            total.done.extend(report.done);
            total.spent.add(report.spent);
            total.held = report.held;
        }
        total
    }

    /// Plenty of everything the bay could want.
    const STOCKED: Stores = Stores { nickel_iron: 100.0, laser_crystals: 3, electronics: 5 };

    fn status(s: &ShipSystems, system: System) -> Status {
        s.readout().status[system as usize]
    }

    #[test]
    fn heat_is_metals_problem_and_a_megawatt_head_needs_heat_upgrades() {
        // Blocks cut before the laser starts derating: `cut` s of beam per block,
        // then 25 s planning and catching. Stock 25 t cut times follow the
        // physics (cutter): ice about 17 s, PGM ore 22 s, nickel-iron 87 s.
        let blocks_before_derate = |beam_power: f64, cut: f64| {
            let mut s = systems();
            let (beam, pause) = (cutting(beam_power, 40.0, Resource::Platinum), Inputs::IDLE);
            let mut blocks = 0.0;
            while blocks < 50.0 {
                let mut t = 0.0;
                while t < cut && s.effects().cutter_power >= 1.0 {
                    s.step(&beam, DT);
                    t += DT;
                }
                blocks += t / cut;
                if t < cut {
                    break; // derating: time to cool
                }
                run(&mut s, &pause, 25.0);
            }
            (blocks, s)
        };
        let megawatt = |cut: f64| blocks_before_derate(1.0e6, cut * STOCK_BEAM / 1.0e6).0;

        // At stock, the radiators keep up with ice and ore: the hold fills first.
        for cut in [17.4, 22.0] {
            let (stock, _) = blocks_before_derate(STOCK_BEAM, cut);
            assert!(stock >= 50.0, "a {cut} s block filled the stock sink after {stock:.1}");
        }
        // Nickel-iron fills it in under a hold (about 2.4 blocks).
        let (iron, mut s) = blocks_before_derate(STOCK_BEAM, 86.8);
        assert!((1.4..=2.2).contains(&iron), "a stock tug cut {iron:.1} nickel-iron blocks before it had to cool");

        // A 1 MW head brings the same heat per block in a seventh of the time.
        assert!(megawatt(86.8) < 1.0, "a 1 MW head needs heat upgrades to finish a nickel-iron block");
        assert!((5.0..=9.0).contains(&megawatt(22.0)), "1 MW on PGM ore: {:.1} blocks", megawatt(22.0));

        // With the laser off, the radiators cool the sink in two to three minutes.
        let mut t = 0.0;
        while s.sink_share() > 0.05 {
            s.step(&Inputs::IDLE, DT);
            t += DT;
        }
        assert!((90.0..180.0).contains(&t), "cooling took {t:.0} s");
    }

    #[test]
    fn fouling_goes_as_one_over_standoff_squared() {
        let covered_at = |standoff: f64| {
            let mut s = systems();
            run(&mut s, &cutting(STOCK_BEAM, standoff, Resource::Iron), 5.0);
            s.optics.covered()
        };
        let (near, mid, far) = (covered_at(20.0), covered_at(40.0), covered_at(80.0));
        assert!((near / mid - 4.0).abs() < 0.1, "20 m vs 40 m: {}", near / mid);
        assert!((mid / far - 4.0).abs() < 0.1, "40 m vs 80 m: {}", mid / far);
    }

    #[test]
    fn each_deposit_has_its_remedy() {
        // Grit from PGM ore: a purge blows most of it off.
        let mut s = systems();
        run(&mut s, &cutting(STOCK_BEAM, 25.0, Resource::Platinum), 60.0);
        assert_eq!(s.readout().optics.deposit, Some(Contaminant::Grit));
        let grit = s.optics.covered();
        assert_eq!(s.apply(Outcome::Purge), Ok(Reply::Done));
        assert!(s.optics.covered() < grit * 0.25);

        // Film from nickel-iron shrugs a purge off.
        let mut s = systems();
        run(&mut s, &cutting(STOCK_BEAM, 25.0, Resource::Iron), 60.0);
        let film = s.optics.covered();
        s.apply(Outcome::Purge).unwrap();
        assert_eq!(s.optics.covered(), film);

        // Frost from ice warms off under a low-power beam.
        let mut s = systems();
        run(&mut s, &cutting(STOCK_BEAM, 25.0, Resource::Ice), 60.0);
        let frost = s.optics.covered();
        run(&mut s, &cutting(20_000.0, 25.0, Resource::Ice), 20.0);
        assert!(s.optics.covered() < frost * 0.1);
    }

    #[test]
    fn a_slide_change_needs_the_laser_off_and_clears_any_deposit() {
        let mut s = systems();
        run(&mut s, &cutting(STOCK_BEAM, 25.0, Resource::Iron), 60.0);
        assert_eq!(s.apply(Outcome::IndexSlide), Err(Refusal::LaserOn));

        run(&mut s, &Inputs::IDLE, 0.1);
        assert_eq!(s.apply(Outcome::IndexSlide), Ok(Reply::Done));
        assert_eq!(s.apply(Outcome::IndexSlide), Err(Refusal::Busy));
        assert_eq!(s.effects().cutter_power, 0.0, "the laser is out while the carousel turns");

        run(&mut s, &Inputs::IDLE, INDEX_TIME + 0.1);
        assert_eq!(s.optics.covered(), 0.0);
        assert_eq!(s.readout().optics.slides, Fit::STOCK.cover_slides - 1);
        assert_eq!(s.effects().cutter_power, 1.0);
    }

    #[test]
    fn ignored_film_heats_the_window_through_caution_and_warning_until_it_cracks() {
        let mut s = systems();
        let inputs = cutting(STOCK_BEAM, 15.0, Resource::Iron);
        let mut lights = vec![Status::Nominal];
        for _ in 0..(600.0 / DT) as usize {
            s.step(&inputs, DT);
            let light = status(&s, System::Optics);
            if lights.last() != Some(&light) {
                lights.push(light);
            }
        }
        assert_eq!(lights, [Status::Nominal, Status::Caution, Status::Warning, Status::Failed]);
        assert!(s.readout().optics.cracked);
        assert_eq!(s.effects().cutter_power, 0.0, "out until the Meridian replaces the window");
    }

    #[test]
    fn a_short_flickers_first_then_trips_the_bus_until_isolated_and_rerouted() {
        let mut s = systems();
        let inputs = cutting(STOCK_BEAM, 40.0, Resource::Iron);
        run(&mut s, &inputs, 1.0);
        let steady = s.readout().power.currents[Circuit::Pumps as usize];
        s.inject(FaultKind::Short { circuit: Circuit::Pumps, trips: 0 });

        // Symptoms: the pump current flickers, but nothing trips and nothing is lost.
        let mut peak: f64 = 0.0;
        for _ in 0..(SHORT_LEAD * 0.5 / DT) as usize {
            s.step(&inputs, DT);
            peak = peak.max(s.readout().power.currents[Circuit::Pumps as usize]);
        }
        assert!(peak > steady * 1.3, "the pump current should flicker");
        assert!(s.readout().power.main_closed);
        assert_eq!(s.effects().cutter_power, 1.0);

        // Effects: the short goes hard and drops the whole bus.
        run(&mut s, &inputs, SHORT_LEAD);
        assert!(!s.readout().power.main_closed);
        assert_eq!(s.effects().cutter_power, 0.0);
        assert!(s.take_notices().contains(&Notice::Tripped(None)));
        s.apply(Outcome::SetMain(true)).unwrap();
        s.step(&inputs, DT);
        assert!(!s.readout().power.main_closed, "re-closing with every load on trips it again");

        // Isolation: shed every load, close the main, bring loads back one at a time.
        for circuit in Circuit::ALL {
            s.apply(Outcome::SetBreaker { circuit, closed: false }).unwrap();
        }
        s.apply(Outcome::SetMain(true)).unwrap();
        for circuit in [Circuit::Laser, Circuit::Sensors, Circuit::Jets, Circuit::LifeSupport] {
            s.apply(Outcome::SetBreaker { circuit, closed: true }).unwrap();
            s.step(&inputs, DT);
            assert!(s.readout().power.main_closed, "{circuit:?} is clean");
        }

        // The pumps are the culprit. The spare harness bypasses the short, at reduced flow.
        assert_eq!(s.apply(Outcome::Reroute(Circuit::Pumps)), Ok(Reply::Done));
        s.apply(Outcome::SetBreaker { circuit: Circuit::Pumps, closed: true }).unwrap();
        run(&mut s, &inputs, 1.0);
        assert!(s.readout().power.main_closed);
        assert!((s.effects().cutter_power - SPARE_HARNESS_SHARE).abs() < 1e-9, "a slower loop caps the laser");
    }

    #[test]
    fn an_upstream_bus_fault_is_cured_only_by_the_b_side() {
        let mut s = systems();
        let inputs = cutting(STOCK_BEAM, 40.0, Resource::Iron);
        s.inject(FaultKind::BusFault);
        run(&mut s, &inputs, SHORT_LEAD * 0.5);
        let sag = s.readout().power.bus_voltage;
        assert!(s.readout().power.main_closed && sag < BUS_VOLTAGE, "the bus sags before it fails");

        run(&mut s, &inputs, SHORT_LEAD);
        assert!(!s.readout().power.main_closed);
        // No single load is guilty: any one of them trips it.
        for circuit in Circuit::ALL {
            s.apply(Outcome::SetBreaker { circuit, closed: false }).unwrap();
        }
        s.apply(Outcome::SetMain(true)).unwrap();
        s.apply(Outcome::SetBreaker { circuit: Circuit::Sensors, closed: true }).unwrap();
        s.step(&inputs, DT);
        assert!(!s.readout().power.main_closed);

        s.apply(Outcome::SetBus(Bus::B)).unwrap();
        for circuit in Circuit::ALL {
            s.apply(Outcome::SetBreaker { circuit, closed: true }).unwrap();
        }
        s.apply(Outcome::SetMain(true)).unwrap();
        run(&mut s, &inputs, 5.0);
        assert!(s.readout().power.main_closed);
        assert_eq!(s.effects().cutter_power, BUS_B_SHARE);
    }

    #[test]
    fn heat_budget_faults_show_in_the_loop_before_they_cost_cutter_power() {
        // A pitted panel: coolant falls first, the laser derates only once the loop starves.
        let mut s = systems();
        // No laser heat: this is about the loop's plumbing, not its load.
        let inputs = Inputs { waste_heat: 0.0, ..cutting(STOCK_BEAM, 60.0, Resource::Ice) };
        s.inject(FaultKind::RadiatorLeak { panel: 1 });
        run(&mut s, &inputs, 60.0);
        assert!(s.readout().thermal.coolant < COOLANT_FULL - 3.0);
        assert_eq!(s.effects().cutter_power, 1.0);
        run(&mut s, &inputs, 240.0);
        assert!(s.effects().cutter_power < 1.0);

        // Closing valves one at a time finds the leaking panel by the coolant trend.
        let coolant_lost_with_panel_shut = |s: &mut ShipSystems, panel: usize| {
            s.apply(Outcome::SetPanel { panel, open: false }).unwrap();
            let before = s.readout().thermal.coolant;
            run(s, &inputs, 5.0);
            s.apply(Outcome::SetPanel { panel, open: true }).unwrap();
            before - s.readout().thermal.coolant
        };
        assert!(coolant_lost_with_panel_shut(&mut s, 0) > 0.1);
        assert_eq!(coolant_lost_with_panel_shut(&mut s, 1), 0.0);
        s.apply(Outcome::SetPanel { panel: 1, open: false }).unwrap();
        let isolated = s.effects().cutter_power;
        run(&mut s, &inputs, 10.0);
        assert_eq!(s.effects().cutter_power, isolated, "isolated, it gets no worse");

        // A worn pump: flow sags over minutes; pump B restores it.
        let mut s = systems();
        s.inject(FaultKind::PumpWear);
        run(&mut s, &inputs, 120.0);
        let flow = s.readout().thermal.flow;
        assert!(flow < 0.8 && s.effects().cutter_power == flow);
        s.apply(Outcome::SetPump(Pump::B)).unwrap();
        assert_eq!(s.effects().cutter_power, 1.0);
    }

    #[test]
    fn a_one_centimetre_hole_takes_the_cabin_to_70_kpa_in_about_seven_minutes() {
        let mut s = systems();
        s.hull.makeup = 0.0;
        s.inject(FaultKind::hole(0, 0, 0.01));
        let mut t = 0.0;
        while s.hull.pressure(0) > HELMET_PRESSURE {
            s.step(&Inputs::IDLE, DT);
            t += DT;
        }
        assert!((t - 407.0).abs() < 10.0, "took {t:.0} s");
        assert!(s.effects().helmet);
        assert_eq!(status(&s, System::Hull), Status::Failed);
    }

    #[test]
    fn hatches_find_the_zone_the_probe_finds_the_panel_and_patches_seal_it() {
        let mut s = systems();
        s.inject(FaultKind::hole(2, 4, 0.003));
        run(&mut s, &Inputs::IDLE, 10.0);
        assert_eq!(status(&s, System::Hull), Status::Caution, "make-up flow shows the leak");
        assert!((s.hull.pressure(0) - CABIN_PRESSURE).abs() < 10.0, "while the regulator holds pressure");

        // Shut both hatches: the regulator only feeds the cockpit, so its flow
        // stopping says the leak is aft, and the tunnel is the zone dropping.
        s.apply(Outcome::SetHatch { hatch: 0, open: false }).unwrap();
        s.apply(Outcome::SetHatch { hatch: 1, open: false }).unwrap();
        run(&mut s, &Inputs::IDLE, 30.0);
        let hull = s.readout().hull;
        assert!(hull.makeup_flow < 1e-6);
        assert!(hull.zone_pressure[2] < hull.zone_pressure[1] - 100.0);

        // Sweep the tunnel: the signal peaks on the leaking panel.
        let signal = |s: &mut ShipSystems, zone: usize, panel: usize| match s.apply(Outcome::Probe { zone, panel }) {
            Ok(Reply::Signal(signal)) => signal,
            other => panic!("probe answered {other:?}"),
        };
        let sweep: Vec<f64> = (0..PANELS_PER_ZONE).map(|panel| signal(&mut s, 2, panel)).collect();
        let loudest = (0..PANELS_PER_ZONE).max_by(|&a, &b| sweep[a].total_cmp(&sweep[b])).unwrap();
        assert_eq!(loudest, 4, "sweep {sweep:?}");
        assert_eq!(signal(&mut s, 1, 4), 0.0, "the cabin is quiet");
        assert_eq!(s.apply(Outcome::Probe { zone: 3, panel: 0 }), Err(Refusal::NoSuchPart));

        // Kapton cuts the leak to a fifth; epoxy seals it once cured.
        let drop_over = |s: &mut ShipSystems, seconds: f64| {
            let before = s.hull.pressure(2);
            run(s, &Inputs::IDLE, seconds);
            before - s.hull.pressure(2)
        };
        let bare = drop_over(&mut s, 5.0);
        s.apply(Outcome::Patch { zone: 2, panel: 4, patch: Patch::Kapton }).unwrap();
        let taped = drop_over(&mut s, 5.0);
        assert!((taped / bare - KAPTON_SHARE).abs() < 0.02, "Kapton left {:.2} of the leak", taped / bare);
        s.apply(Outcome::Patch { zone: 2, panel: 4, patch: Patch::Epoxy }).unwrap();
        run(&mut s, &Inputs::IDLE, EPOXY_CURE + 1.0);
        assert!(s.faults.is_empty());
        assert_eq!(drop_over(&mut s, 5.0), 0.0);
    }

    #[test]
    fn a_cooked_jet_runs_hot_before_it_sticks_and_deselecting_it_stops_the_push() {
        let mut s = systems();
        let inputs = Inputs { jet_duty: 0.3, ..Inputs::IDLE };
        s.inject(FaultKind::Jet { jet: 2, stuck_on: true });
        run(&mut s, &inputs, JET_LEAD * 0.5);
        let temps = s.readout().jets.temps;
        assert!(temps[2] > temps[0] + 20.0, "the failing jet reads hot: {temps:?}");
        assert_eq!(s.effects().stuck_jet, None);
        assert_eq!(s.effects().thrust, 1.0);

        run(&mut s, &inputs, JET_LEAD);
        assert_eq!(s.effects().stuck_jet, Some(DVec3::Y * STUCK_JET_ACCEL));
        assert_eq!(status(&s, System::Jets), Status::Warning);

        s.apply(Outcome::SetJet { jet: 2, enabled: false }).unwrap();
        assert_eq!(s.effects().stuck_jet, None);
        assert!(s.effects().thrust < 1.0, "one jet down");
    }

    #[test]
    fn an_engineer_draws_more_faults_than_a_solo_pilot_who_gets_one_at_a_time() {
        // A crew that fixes everything at once, so only the director's pacing limits faults.
        let faults_in_40_min = |crew: Crew| -> usize {
            (0..12)
                .map(|seed| {
                    let mut s = ShipSystems::new(seed, Fit::STOCK, Director::Random);
                    let mut count = 0;
                    for _ in 0..24_000 {
                        s.step(&working(crew), 0.1);
                        count += s.faults.len();
                        s.faults.clear();
                    }
                    count
                })
                .sum()
        };
        let (solo, pair) = (faults_in_40_min(Crew::Solo), faults_in_40_min(Crew::Pair));
        assert!(solo > 0, "solo still gets faults");
        assert!(pair as f64 > solo as f64 * 1.8, "pair {pair}, solo {solo}");

        // Left alone, a solo tug never has two faults open at once.
        let mut s = ShipSystems::new(1, Fit::STOCK, Director::Random);
        let heavy = Inputs { debris_flux: TYPICAL_DEBRIS * 10.0, ..working(Crew::Solo) };
        for _ in 0..24_000 {
            s.step(&heavy, 0.1);
            assert!(s.faults.iter().filter(|f| !s.contained(f)).count() <= 1);
        }
        assert!(!s.faults.is_empty());
    }

    #[test]
    fn the_same_seed_and_inputs_give_the_same_faults() {
        let play = |seed: u64| {
            let mut s = ShipSystems::new(seed, Fit::STOCK, Director::Random);
            let inputs = Inputs { debris_flux: TYPICAL_DEBRIS * 4.0, ..working(Crew::Pair) };
            for _ in 0..12_000 {
                s.step(&inputs, 0.1);
            }
            (s.faults.clone(), s.readout())
        };
        let first = play(3);
        assert!(!first.0.is_empty());
        assert_eq!(first, play(3));
        assert_ne!(first.0, play(4).0);
    }

    #[test]
    fn no_faults_in_the_opening_minutes_or_at_the_bay_and_an_overhaul_puts_everything_right() {
        let mut s = systems();
        let heavy = Inputs { debris_flux: TYPICAL_DEBRIS * 20.0, ..working(Crew::Pair) };
        run(&mut s, &heavy, OPENING_GRACE - 1.0);
        assert!(s.faults.is_empty(), "a quiet start");
        run(&mut s, &heavy, 600.0);
        assert!(!s.faults.is_empty());
        s.optics.cracked = true;

        // Nothing new goes wrong alongside, however long the tug sits there.
        let mut stores = Stores::NONE;
        for _ in 0..(600.0 / DT) as usize {
            let before = s.faults.len();
            s.service(DT, &mut stores);
            assert!(s.faults.len() <= before);
        }

        // A wait's overhaul does everything the parts allow.
        let mut stores = STOCKED;
        let report = s.overhaul(&mut stores);
        assert!(report.held.is_empty() && s.faults.is_empty(), "held {:?}, left {:?}", report.held, s.faults);
        assert_eq!(stores.laser_crystals, STOCKED.laser_crystals - 1, "the cracked window took a crystal");
        assert_eq!(report.spent.electronics, STOCKED.electronics - stores.electronics);
        assert_eq!(s.readout().status, [Status::Nominal; System::COUNT]);
        let e = s.effects();
        assert_eq!((e.cutter_power, e.transmission, e.thrust, e.helmet), (1.0, 1.0, 1.0, false));
        assert_eq!(s.readout().optics.slides, Fit::STOCK.cover_slides);
        assert_eq!((s.sink_share(), s.wear), (0.0, 0.0));
    }

    #[test]
    fn a_typical_turnaround_restocks_and_fixes_one_job_at_a_time_in_30_to_60_s() {
        // A sortie on PGM ore: two purges, a slide change, more cutting, the
        // vent opened for a while, and a hole taped over.
        let mut s = systems();
        let ore = cutting(STOCK_BEAM, 25.0, Resource::Platinum);
        run(&mut s, &ore, 60.0);
        s.apply(Outcome::Purge).unwrap();
        s.apply(Outcome::Purge).unwrap();
        run(&mut s, &Inputs::IDLE, 0.1);
        s.apply(Outcome::IndexSlide).unwrap();
        run(&mut s, &Inputs::IDLE, INDEX_TIME + 0.1);
        run(&mut s, &ore, 30.0);
        s.apply(Outcome::SetVent(true)).unwrap();
        run(&mut s, &ore, 5.0);
        s.apply(Outcome::SetVent(false)).unwrap();
        s.inject(FaultKind::hole(1, 2, 0.002));
        run(&mut s, &Inputs::IDLE, 20.0);
        s.apply(Outcome::Patch { zone: 1, panel: 2, patch: Patch::Kapton }).unwrap();
        let hot = s.sink_share();
        assert!(hot > 0.0);

        let mut stores = Stores { nickel_iron: 10.0, ..Stores::NONE };
        let mut report = serve(&mut s, &mut stores, 12.0);
        assert_eq!(report.done, [Job::TopUpLoop], "the loop first");
        assert_eq!(s.readout().thermal.feedwater, FEEDWATER_FULL);
        assert!(s.readout().optics.purge_charges < PURGE_CHARGES, "the optics are still to come");
        assert!(s.sink_share() < hot, "the bay chills the sink throughout");
        let bay = s.readout().bay.unwrap();
        assert_eq!(bay.job.map(|(job, _)| job), Some(Job::RestockHull));
        assert_eq!(bay.queue, [Job::RestockOptics, Job::CleanWindow, Job::PlateHole { zone: 1, panel: 2 }]);

        let mut t = 12.0;
        while !s.turned_around() {
            let tick = s.service(DT, &mut stores);
            report.done.extend(tick.done);
            report.spent.add(tick.spent);
            t += DT;
        }
        assert!((30.0..=60.0).contains(&t), "turned around in {t:.0} s");
        assert_eq!(report.spent, Stores { nickel_iron: PLATE_IRON, ..Stores::NONE }, "plate over the taped hole");
        assert_eq!(stores.nickel_iron, 10.0 - PLATE_IRON);
        assert!(s.faults.is_empty());
        let o = s.readout().optics;
        assert_eq!((o.slides, o.purge_charges, o.transmission), (Fit::STOCK.cover_slides, PURGE_CHARGES, 1.0));
        assert_eq!(s.readout().hull.kapton, KAPTON_STOCK);

        // Leaving abandons nothing that's done, and the board goes.
        s.step(&Inputs::IDLE, DT);
        assert_eq!(s.readout().bay, None);
        assert!(!s.turned_around());
    }

    #[test]
    fn burnt_out_parts_spend_nickel_iron_or_a_spare_and_wait_without_them() {
        let mut s = systems();
        s.optics.cracked = true;
        s.inject(FaultKind::Short { circuit: Circuit::Sensors, trips: SCORCH_TRIPS - 1 });
        s.inject(FaultKind::RadiatorLeak { panel: 2 });
        run(&mut s, &Inputs::IDLE, SHORT_LEAD + 1.0);
        assert!(s.power.burnt[Circuit::Sensors as usize] && !s.power.main);

        // With nothing to spend, the bay restocks, valves out the pitted panel
        // and closes the main breaker, and holds the rest.
        let mut stores = Stores::NONE;
        let report = serve(&mut s, &mut stores, 120.0);
        assert!(s.turned_around());
        assert_eq!(report.done, [Job::TopUpLoop, Job::Lineup]);
        assert_eq!(report.spent, Stores::NONE);
        assert_eq!(report.held, [Job::ReplaceCircuit(Circuit::Sensors), Job::ReplacePanel(2), Job::ReplaceWindow]);
        assert!(s.readout().power.main_closed && !s.readout().thermal.panels_open[2]);
        assert_eq!(s.effects().cutter_power, 0.0, "no crystal, no window");
        assert_eq!(s.effects().sensor_range, SENSOR_BACKUP);

        // Short of nickel-iron, the panel waits while the spares are fitted.
        let mut stores = Stores { nickel_iron: PANEL_IRON - 1.0, laser_crystals: 1, electronics: 1 };
        let report = serve(&mut s, &mut stores, 60.0);
        assert_eq!(report.done, [Job::ReplaceCircuit(Circuit::Sensors), Job::ReplaceWindow]);
        assert_eq!(report.held, [Job::ReplacePanel(2)]);
        assert_eq!(stores, Stores { nickel_iron: PANEL_IRON - 1.0, ..Stores::NONE });
        assert_eq!((s.effects().cutter_power, s.effects().sensor_range), (1.0, 1.0));

        stores.nickel_iron = 10.0;
        let report = serve(&mut s, &mut stores, 30.0);
        assert_eq!(report.done, [Job::ReplacePanel(2)]);
        assert_eq!(report.spent, Stores { nickel_iron: PANEL_IRON, ..Stores::NONE });
        assert!(report.held.is_empty() && s.faults.is_empty());
        assert!(s.readout().thermal.panels_open[2]);
    }

    #[test]
    fn heavy_repairs_and_wear_wait_for_an_overhaul() {
        let mut s = systems();
        s.inject(FaultKind::BusFault);
        s.apply(Outcome::SetBus(Bus::B)).unwrap();
        s.wear = 0.8;
        run(&mut s, &Inputs::IDLE, SHORT_LEAD + 5.0);
        assert_eq!(s.effects().cutter_power, BUS_B_SHARE);

        // A turnaround with everything in stock still can't touch bus A.
        let mut stores = STOCKED;
        let report = serve(&mut s, &mut stores, 120.0);
        assert!(s.turned_around());
        assert_eq!(report.held, [Job::RepairBus]);
        assert_eq!(s.effects().cutter_power, BUS_B_SHARE, "still on the B side");
        assert_eq!(s.wear, 0.8);

        // An overhaul resets wear whatever the parts, but bus A needs electronics.
        let report = s.overhaul(&mut Stores::default());
        assert_eq!(report.held, [Job::RepairBus]);
        assert_eq!(s.wear, 0.0);
        let report = s.overhaul(&mut stores);
        assert_eq!(report.done, [Job::RepairBus]);
        assert_eq!(report.spent, Stores { electronics: 1, ..Stores::NONE });
        assert_eq!(s.readout().power.bus, Bus::A);
        assert_eq!(s.effects().cutter_power, 1.0);
    }

    #[test]
    fn a_solo_crew_gets_a_hint_after_a_minute_and_a_pair_never_does() {
        let solo = Inputs { crew: Crew::Solo, ..Inputs::IDLE };
        let mut s = systems();
        s.inject(FaultKind::RadiatorLeak { panel: 2 });
        run(&mut s, &solo, HINT_AFTER - 1.0);
        assert_eq!(s.hint(), None, "not yet");
        run(&mut s, &solo, 2.0);
        assert_eq!(s.hint(), Some(Hint::RadiatorPanel(2)));
        assert_eq!(Hint::RadiatorPanel(2).system(), System::Thermal);
        // The player still does the fix, and the hint goes.
        s.apply(Outcome::SetPanel { panel: 2, open: false }).unwrap();
        assert_eq!(s.hint(), None);

        // For a hole, the zone: the probe still has to find the panel.
        let mut s = systems();
        s.inject(FaultKind::hole(1, 4, 0.002));
        run(&mut s, &solo, HINT_AFTER + 1.0);
        assert_eq!(s.hint(), Some(Hint::Zone(1)));
        s.service(DT, &mut Stores::default());
        assert_eq!(s.hint(), None, "the bay has it");

        let mut s = systems();
        s.inject(FaultKind::RadiatorLeak { panel: 2 });
        run(&mut s, &Inputs { crew: Crew::Pair, ..Inputs::IDLE }, 300.0);
        assert_eq!(s.hint(), None);
    }

    #[test]
    fn the_stage_1_script_runs_in_order_each_fault_waiting_for_the_last() {
        let mut s = ShipSystems::new(7, Fit::STOCK, Director::Scripted(STAGE_1_SCRIPT));
        let coast = Inputs { crew: Crew::Solo, ..Inputs::IDLE };
        // No heat or fouling from the cut, so neither gets in the way of a long test.
        let cut =
            Inputs { crew: Crew::Solo, waste_heat: 0.0, fouling: 0.0, ..cutting(STOCK_BEAM, 60.0, Resource::Ice) };
        let kinds = |s: &ShipSystems| s.faults.iter().map(|f| f.kind).collect::<Vec<_>>();

        // Nothing before the first cut, however long they fly.
        run(&mut s, &coast, 600.0);
        assert!(s.faults.is_empty());

        // Dirty optics, a few seconds into it.
        run(&mut s, &cut, 7.0);
        assert!(s.faults.is_empty());
        run(&mut s, &cut, 2.0);
        assert_eq!(kinds(&s), [FaultKind::Splash { deposit: Contaminant::Grit }]);
        assert_eq!(s.scripted(), Some(Scripted::DirtyOptics(Contaminant::Grit)));
        assert_eq!(status(&s, System::Optics), Status::Caution);

        // The next waits until it's dealt with, however long they cut.
        run(&mut s, &cut, 120.0);
        assert_eq!(s.faults.len(), 1);
        s.apply(Outcome::Purge).unwrap();
        s.step(&cut, DT);
        assert!(s.faults.is_empty());
        assert_eq!(s.scripted(), None);

        // A tripped breaker on 30 s more beam.
        run(&mut s, &cut, 29.0);
        assert!(s.faults.is_empty());
        run(&mut s, &cut, 1.0 + SPIKE_LEAD + 0.5);
        assert!(!s.readout().power.breakers_closed[Circuit::Laser as usize]);
        assert!(s.take_notices().contains(&Notice::Tripped(Some(Circuit::Laser))));
        assert_eq!(s.scripted(), Some(Scripted::TrippedBreaker));

        // Nothing more until the breaker is closed again.
        run(&mut s, &coast, 300.0);
        assert!(s.faults.is_empty());
        s.apply(Outcome::SetBreaker { circuit: Circuit::Laser, closed: true }).unwrap();

        // Then a slow leak, a minute later.
        run(&mut s, &coast, 59.0);
        assert!(s.faults.is_empty());
        run(&mut s, &coast, 2.0);
        assert!(matches!(kinds(&s).as_slice(), [FaultKind::HullLeak { zone: 2, panel: 3, .. }]));
        assert_eq!(s.scripted(), Some(Scripted::SlowLeak));
        assert_eq!(status(&s, System::Hull), Status::Caution);

        // Patched, the script is done, and stage 1 has no random faults.
        s.apply(Outcome::Patch { zone: 2, panel: 3, patch: Patch::Kapton }).unwrap();
        let heavy = Inputs { debris_flux: TYPICAL_DEBRIS * 20.0, ..working(Crew::Solo) };
        run(&mut s, &heavy, 1800.0);
        assert_eq!(s.faults.len(), 1, "only the taped hole");
        assert_eq!(s.scripted(), None);
    }

    #[test]
    fn heat_upgrades_are_multiples_of_the_stock_fit() {
        let fit = Fit::STOCK.scaled(3.0, 2.0);
        assert_eq!((fit.sink_capacity, fit.radiator_rejection), (3.0 * STOCK_SINK, 2.0 * STOCK_RADIATORS));
        assert_eq!(Fit { sink_capacity: STOCK_SINK, radiator_rejection: STOCK_RADIATORS, ..fit }, Fit::STOCK);
    }
}
