//! Tug maintenance: the tug's running systems, the faults the crew's choices
//! cause, and the repairs that fix them. `world/upkeep.rs` steps a
//! [`ShipSystems`] for each tug and passes each player what they may see of it.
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
//! engineer aboard gets more and deeper faults than one flown solo. A script
//! can plant chosen faults instead ([`Director`]). Every fault shows symptoms
//! before it costs anything, then degrades the tug (less cutter power, thrust
//! or sensor range, a stuck jet). Nothing kills outright; the worst case is
//! limping home to the Meridian.
//!
//! Alongside, the bay runs a turnaround of about 30–60 s ([`ShipSystems::service`]):
//! the bay restocks consumables and does minor fixes one job at a time, and
//! swaps burnt-out parts for nickel-iron or a finite campaign spare drawn from
//! a [`RepairStock`]. Anything heavier waits for an overhaul during a wait
//! ([`ShipSystems::overhaul`]). Both report what they spent, for the world to
//! settle.
//!
//! The client plays the minigames and sends only what the crew did
//! ([`SystemAction`]), which is judged here against the hidden state. Alerts
//! and [`SystemPage`]s hold only what the tug's sensors would show, never
//! where a fault is. The one exception is a solo crew's [`SystemHint`], which
//! points at a site once a fault has stayed open about a minute.

use std::collections::VecDeque;
use std::f64::consts::PI;
use std::ops::RangeInclusive;

use glam::DVec3;

use super::cutter::CutLimits;
use super::field::Rng;
use crate::protocol::{
    BayJob, BayJobState, BayState, Circuit, CoolantPump, Deposit, HeldJob, HullPage, HullPatch, JetsPage, OpticsPage,
    OpticsWork, OpticsWorkState, PatchState, PowerBus, PowerPage, RepairStock, SwitchStates, Symptom, SystemAction,
    SystemAlert, SystemEvent, SystemHint, SystemPage, SystemRefusal, SystemStatus, TREND_INTERVAL, ThermalPage,
    TugLimits, TugSystem,
};

// Laser heat: the beam's waste heat is the tug's biggest load.

/// Wall-plug efficiency of the stock 1 µm fibre laser (laser-mining-physics §6):
/// what the laser draws from the bus. The laser's waste heat comes from the cutter.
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
pub const DERATE_FROM: f64 = 0.9;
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
/// Seconds one purge keeps the window busy, so two people pressing at once spend one charge (tuning).
const PURGE_TIME: f64 = 1.0;
/// Warming the window: seconds the laser holds a low beam, and how long that
/// takes to bring frost down to 1/e (tuning).
const WARM_TIME: f64 = 8.0;
const WARM_FADE: f64 = 3.0;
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
/// A splash lays its deposit over this share of the clean window: enough for
/// the OPTICS caution (tuning).
const SPLASH_COVER: f64 = 0.5;
/// The splash counts as dealt with once its deposit is below this share, too
/// little of any deposit to light OPTICS at the stock beam: one purge for
/// grit, a slide for film, warming the window for frost (tuning).
const SPLASH_CLEAR: f64 = 0.26;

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
/// A harmless surge on the laser's current dies away over this long, s (tuning).
const SURGE_FADE: f64 = 0.4;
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
/// Hole diameters a strike makes, m: 1.6–3 mm, or 3–8 mm for a deep fault
/// (tuning). The smallest still draws enough make-up air to light HULL.
const HOLE: (f64, f64) = (0.0016, 0.003);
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
/// A failing jet reads this much hotter than the rest by the end of its lead,
/// and cools as fast once it no longer fires.
const JET_FAULT_HEAT: f64 = 60.0; // K
/// Push from a jet stuck on, m/s² (tuning).
const STUCK_JET_ACCEL: f64 = 0.5;
/// Thrust left with the jets dark: the main drive alone, steered by gimbal.
const NO_JETS_THRUST: f64 = 0.5;

// The fault director.

/// No random faults until a tug has been out of the bay this long in a stage,
/// nor until everyone aboard has flown this long: time to learn the tug (tuning).
const OPENING_GRACE: f64 = 240.0; // s
/// The laser's current surges per second that count as typical when weighing
/// faults: what the cutter reports for a full beam on a full heat sink (tuning).
const TYPICAL_SPIKES: f64 = 0.05;
/// Most jets the director will take from a tug, counting those switched off (tuning).
const MAX_LOST_JETS: usize = 2;
/// Fragment strikes per second that count as typical when weighing faults (tuning).
const TYPICAL_DEBRIS: f64 = 0.05;
/// Seconds of typical work from a fresh overhaul to fully worn (tuning).
const WEAR_LIFE: f64 = 3_600.0;
/// Fault weights scale by WEAR_FLOOR + wear: half rate fresh from an overhaul, 1.5× worn out.
const WEAR_FLOOR: f64 = 0.5;
/// A solo crew's computer points at the site once a fault has stayed open this long (tuning).
const HINT_AFTER: f64 = 60.0; // s
/// Symptom-only seconds before each kind of fault costs the tug anything.
const SPIKE_LEAD: f64 = 6.0;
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
/// nothing new lands mid-minigame. The target is a fault per 20 minutes out;
/// simulated crews meet one per 13 (tuning).
const SOLO: Pacing =
    Pacing { mean_gap: 1_000.0, max_major: 1, max_minor: 1, max_open: 1, grace: 90.0, deep_share: 0.15 };
/// A pilot and an engineer: faults come more often, and deeper. The target is a
/// fault per 7 to 8 minutes out; simulated crews meet one per 5 (tuning).
const PAIR: Pacing = Pacing { mean_gap: 330.0, max_major: 1, max_minor: 1, max_open: 2, grace: 45.0, deep_share: 0.5 };

/// Stage 1's teaching faults, one minigame each: dirty optics a few seconds
/// into the first cut, a tripped breaker on a later cut, then a slow leak.
/// Each waits until the one before is dealt with (tuning).
pub const STAGE_1_SCRIPT: &[ScriptStep] = &[
    ScriptStep { fault: Scripted::DirtyOptics(Deposit::Grit), trigger: Trigger::Beam(8.0) },
    ScriptStep { fault: Scripted::TrippedBreaker, trigger: Trigger::Beam(30.0) },
    ScriptStep { fault: Scripted::SlowLeak { zone: 2, panel: 3 }, trigger: Trigger::Out(60.0) },
];

/// How long a drill waits before each fault: seconds out of the bay, or of
/// beam for a current spike, which needs a beam to ride (tuning).
const DRILL_GAP: f64 = 8.0;
const DRILL_BEAM: f64 = 3.0;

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
pub const SINK_CAUTION: f64 = 0.75;
const COOLANT_CAUTION: f64 = 0.85; // share of full
const FLOW_CAUTION: f64 = 0.85;
const FLOW_WARNING: f64 = 0.5;
/// About 1 kg/h: a hole over about 1.5 mm. Smaller ones show only as a trend.
const MAKEUP_FLOW_CAUTION: f64 = 3.0e-4; // kg/s
const ZONE_CAUTION: f64 = 95_000.0; // Pa
const COCKPIT_WARNING: f64 = 85_000.0; // Pa

/// Samples each page's trends keep, [`TREND_INTERVAL`] apart: two minutes.
const TREND_SAMPLES: usize = 60;

/// Who is aboard and at work, which sets the fault director's pacing. An idle
/// player is aboard but no help.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crew {
    /// Nobody: the systems keep running, but no new faults.
    Empty,
    /// Everyone aboard is idle: the tug runs on, but no new faults come.
    Idle,
    /// One person at work, alone aboard or with an idle crewmate.
    Solo,
    /// Two people at work: a pilot, and an engineer in the cutter seat.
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
    /// What the cut lays on the window.
    pub deposit: Option<Deposit>,
    /// Fragments striking the hull per second: the tug's own spatter and
    /// chips, plus anything it flies through.
    pub debris_flux: f64,
    /// Share of this tick the manoeuvring jets were firing, 0 to 1.
    pub jet_duty: f64,
    /// Surges on the laser's current per second: the cutter's `CurrentSpike`
    /// events. Any one of them can be the one that trips its breaker.
    pub current_spikes: f64,
    /// Seconds flown by whoever aboard has flown least.
    pub practice: f64,
}

impl Inputs {
    /// Nobody aboard, laser off, nothing happening.
    #[cfg(test)]
    pub const IDLE: Inputs = Inputs {
        crew: Crew::Empty,
        beam_power: 0.0,
        waste_heat: 0.0,
        fouling: 0.0,
        deposit: None,
        debris_flux: 0.0,
        jet_duty: 0.0,
        current_spikes: 0.0,
        practice: 0.0,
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
    /// Rated power of the cutter head, W.
    pub rated_beam: f64,
    /// Watts of beam for each watt the laser draws from the bus.
    pub laser_efficiency: f64,
}

impl Fit {
    pub const STOCK: Fit = Fit {
        sink_capacity: STOCK_SINK,
        radiator_rejection: STOCK_RADIATORS,
        fouling_scale: 1.0,
        cover_slides: 8,
        self_cleaning: 0.0,
        rated_beam: STOCK_BEAM,
        laser_efficiency: LASER_EFFICIENCY,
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
#[derive(Debug, Clone, PartialEq)]
pub enum Director {
    /// Plays these steps in order, each once the one before is dealt with,
    /// then nothing more for the stage.
    Scripted(Vec<ScriptStep>),
    /// Weighs the crew's hazards, paced by who is aboard.
    Random,
}

impl Director {
    /// A drill from its text: `stage1` for [`STAGE_1_SCRIPT`], or faults
    /// separated by commas, played one after another. A fault is `frost`,
    /// `film`, `grit`, `spike`, `short:<circuit>`, `bus`, `radiator:<panel>`,
    /// `pump`, `leak:<zone>:<panel>`, `jet-off:<jet>` or `jet-stuck:<jet>`,
    /// with numbers from 0 and circuits by their protocol names.
    pub fn drill(text: &str) -> Result<Director, String> {
        if text.trim() == "stage1" {
            return Ok(Director::Scripted(STAGE_1_SCRIPT.to_vec()));
        }
        let steps = text.split(',').map(|name| {
            let fault = Scripted::parse(name.trim()).ok_or_else(|| format!("unknown fault {name:?} in the drill"))?;
            let trigger =
                if fault == Scripted::TrippedBreaker { Trigger::Beam(DRILL_BEAM) } else { Trigger::Out(DRILL_GAP) };
            Ok(ScriptStep { fault, trigger })
        });
        steps.collect::<Result<_, String>>().map(Director::Scripted)
    }
}

/// One planted fault and when it comes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScriptStep {
    pub fault: Scripted,
    pub trigger: Trigger,
}

/// A fault a script can plant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scripted {
    /// A splash of this deposit over half the window: Clean Optics.
    DirtyOptics(Deposit),
    /// A laser current spike that trips its breaker unless the cutter backs
    /// off: Breaker Board. Dealt with once the laser breaker is closed again.
    TrippedBreaker,
    /// Chafed wiring on this circuit: Breaker Board.
    Short(Circuit),
    /// Bus A failing upstream of the breakers: Breaker Board.
    BusFault,
    /// A pitted radiator panel: Heat Budget.
    RadiatorLeak { panel: usize },
    /// Pump A wearing out: Heat Budget.
    PumpWear,
    /// A 2 mm hole: Pressure Hunt. Dealt with once patched.
    SlowLeak { zone: usize, panel: usize },
    /// A cooked jet, sticking on or failing off: the jets' switches.
    Jet { jet: usize, stuck_on: bool },
}

impl Scripted {
    /// See [`Director::drill`].
    fn parse(name: &str) -> Option<Scripted> {
        let mut parts = name.split(':');
        let kind = parts.next()?;
        let mut number = |below: usize| parts.next()?.parse::<usize>().ok().filter(|&n| n < below);
        let fault = match kind {
            "frost" => Scripted::DirtyOptics(Deposit::Frost),
            "film" => Scripted::DirtyOptics(Deposit::Film),
            "grit" => Scripted::DirtyOptics(Deposit::Grit),
            "spike" => Scripted::TrippedBreaker,
            "short" => Scripted::Short(match parts.next()? {
                "laser" => Circuit::Laser,
                "pumps" => Circuit::Pumps,
                "jets" => Circuit::Jets,
                "sensors" => Circuit::Sensors,
                "lifeSupport" => Circuit::LifeSupport,
                _ => return None,
            }),
            "bus" => Scripted::BusFault,
            "radiator" => Scripted::RadiatorLeak { panel: number(PANELS)? },
            "pump" => Scripted::PumpWear,
            "leak" => Scripted::SlowLeak { zone: number(ZONES)?, panel: number(PANELS_PER_ZONE)? },
            "jet-off" => Scripted::Jet { jet: number(JETS)?, stuck_on: false },
            "jet-stuck" => Scripted::Jet { jet: number(JETS)?, stuck_on: true },
            _ => return None,
        };
        parts.next().is_none().then_some(fault)
    }

    /// The fault to plant, with the beam at `beam` watts.
    fn kind(self, beam: f64) -> FaultKind {
        match self {
            Scripted::DirtyOptics(deposit) => FaultKind::Splash { deposit },
            Scripted::TrippedBreaker => FaultKind::Spike { onset: beam },
            Scripted::Short(circuit) => FaultKind::Short { circuit, trips: 0 },
            Scripted::BusFault => FaultKind::BusFault,
            Scripted::RadiatorLeak { panel } => FaultKind::RadiatorLeak { panel },
            Scripted::PumpWear => FaultKind::PumpWear,
            Scripted::SlowLeak { zone, panel } => FaultKind::hole(zone, panel, SLOW_LEAK),
            Scripted::Jet { jet, stuck_on } => FaultKind::Jet { jet, stuck_on },
        }
    }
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

impl RepairStock {
    pub const NONE: RepairStock = RepairStock { nickel_iron: 0.0, laser_crystals: 0, electronics: 0 };

    // This module never touches the campaign's ledger: the world fills a
    // `RepairStock` with what the bay may spend, and debits what a
    // `ServiceReport` says was spent.

    pub fn covers(&self, cost: RepairStock) -> bool {
        self.nickel_iron >= cost.nickel_iron
            && self.laser_crystals >= cost.laser_crystals
            && self.electronics >= cost.electronics
    }

    fn take(&mut self, cost: RepairStock) {
        self.nickel_iron -= cost.nickel_iron;
        self.laser_crystals -= cost.laser_crystals;
        self.electronics -= cost.electronics;
    }

    pub fn add(&mut self, cost: RepairStock) {
        self.nickel_iron += cost.nickel_iron;
        self.laser_crystals += cost.laser_crystals;
        self.electronics += cost.electronics;
    }
}

impl BayJob {
    /// What the job draws from the stores.
    pub fn cost(self) -> RepairStock {
        let iron = |nickel_iron| RepairStock { nickel_iron, ..RepairStock::NONE };
        match self {
            BayJob::TopUpLoop
            | BayJob::RestockHull
            | BayJob::RestockOptics
            | BayJob::CleanWindow
            | BayJob::Rewire { .. }
            | BayJob::Lineup => RepairStock::NONE,
            BayJob::ReplaceWindow => RepairStock { laser_crystals: 1, ..RepairStock::NONE },
            BayJob::ReplaceCircuit { .. } | BayJob::RepairBus => RepairStock { electronics: 1, ..RepairStock::NONE },
            BayJob::ReplaceHarness { .. } => iron(HARNESS_IRON),
            BayJob::ReplacePanel { .. } => iron(PANEL_IRON),
            BayJob::ReplacePump => iron(PUMP_IRON),
            BayJob::ReplaceJet { .. } => iron(JET_IRON),
            BayJob::PlateHole { .. } => iron(PLATE_IRON),
        }
    }

    /// Too much for a turnaround: only an overhaul does it.
    pub fn heavy(self) -> bool {
        self == BayJob::RepairBus
    }

    /// Seconds the job takes in a turnaround.
    fn duration(self) -> f64 {
        match self {
            BayJob::TopUpLoop | BayJob::RestockHull | BayJob::RestockOptics => RESTOCK_TIME,
            BayJob::CleanWindow | BayJob::Rewire { .. } | BayJob::Lineup => MINOR_FIX_TIME,
            _ => PART_SWAP_TIME,
        }
    }
}

/// What a turnaround tick or an overhaul did, for the world to settle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServiceReport {
    /// Jobs finished, in order.
    pub done: Vec<BayJob>,
    /// What they drew, already taken from the `RepairStock` passed in. Debit the
    /// same from the ledger.
    pub spent: RepairStock,
    /// Repairs that can't be done now: short of parts, or heavy work in a turnaround.
    pub held: Vec<BayJob>,
}

impl TugSystem {
    pub const ALL: [TugSystem; 5] =
        [TugSystem::Optics, TugSystem::Thermal, TugSystem::Power, TugSystem::Hull, TugSystem::Jets];
    pub const COUNT: usize = TugSystem::ALL.len();
}

impl Deposit {
    const ALL: [Deposit; 3] = [Deposit::Frost, Deposit::Film, Deposit::Grit];
    const COUNT: usize = Deposit::ALL.len();

    /// Share of the beam the window absorbs when fully covered (tuning).
    fn absorption(self) -> f64 {
        match self {
            Deposit::Frost => 0.002,
            Deposit::Film => 0.01,
            Deposit::Grit => 0.005,
        }
    }

    /// Share of the beam scattered away when fully covered (tuning).
    fn scatter(self) -> f64 {
        match self {
            Deposit::Frost => 0.5,
            Deposit::Film => 0.3,
            Deposit::Grit => 0.4,
        }
    }

    /// Share of the beam that a window covered in it keeps from the face.
    pub fn loss(self) -> f64 {
        self.scatter() + self.absorption()
    }
}

impl Circuit {
    pub const ALL: [Circuit; 5] =
        [Circuit::Laser, Circuit::Pumps, Circuit::Jets, Circuit::Sensors, Circuit::LifeSupport];
    const COUNT: usize = Circuit::ALL.len();
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reply {
    Done,
    /// A probe reading, 0 (silence) to 1 (full scale).
    Signal(f64),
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
    /// How full the heat sink is, 0 to 1. A hot loop makes the laser's current surge.
    pub loop_heat: f64,
    /// The cockpit is below helmet pressure: the crew is on suit air.
    pub helmet: bool,
}

/// A tug's running systems. One per tug, owned by the world and stepped in its tick.
#[derive(Clone)]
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
    bay: Option<Turnaround>,
    lights: [SystemStatus; TugSystem::COUNT],
    notices: Vec<SystemEvent>,
    trends: Trends,
}

/// The bay's work on this tug.
#[derive(Debug, Clone, Default, PartialEq)]
struct Turnaround {
    /// The job under way, and seconds left on it.
    job: Option<(BayJob, f64)>,
    /// What the bay will do after the job under way, in order.
    queue: Vec<BayJob>,
    /// What the bay can't do now: short of parts, or heavy work that waits for an overhaul.
    held: Vec<BayJob>,
}

/// The last two minutes of every gauge that has a graph.
#[derive(Clone, Default)]
struct Trends {
    /// Seconds since the last sample.
    clock: f64,
    samples: VecDeque<Sample>,
}

#[derive(Clone, Copy)]
struct Sample {
    transmission: f64,
    window_temp: f64,
    sink: f64,
    coolant: f64,
    flow: f64,
    voltage: f64,
    pressures: [f64; ZONES],
    makeup_flow: f64,
    jets: [f64; JETS],
}

impl Trends {
    /// One gauge's graph, oldest sample first.
    fn of(&self, gauge: impl Fn(&Sample) -> f64) -> Vec<f64> {
        self.samples.iter().map(gauge).collect()
    }
}

/// Where the scripted director is in its script.
#[derive(Clone)]
struct Script {
    steps: Vec<ScriptStep>,
    /// The next step to fire.
    next: usize,
    /// The step that fired and hasn't been dealt with.
    open: Option<Scripted>,
    /// Seconds on the next step's trigger clock.
    clock: f64,
}

#[derive(Clone)]
struct Optics {
    /// Share of the window each deposit covers, by [`Deposit`]. They sum to at most 1.
    coverage: [f64; Deposit::COUNT],
    window_temp: f64,
    slides: u32,
    purge_charges: u32,
    /// The job under way at the window, and seconds left on it.
    work: Option<(OpticsWork, f64)>,
    cracked: bool,
}

#[derive(Clone)]
struct Thermal {
    /// Heat stored in the sink above SINK_COLD, J.
    heat: f64,
    coolant: f64,
    pump: CoolantPump,
    /// Flow each pump can give, share of nominal, by [`CoolantPump`].
    pump_health: [f64; 2],
    panels_open: [bool; PANELS],
    vent_open: bool,
    feedwater: f64,
    /// The coolant level fell last step.
    losing_coolant: bool,
    /// What went into the loop last step, and what the vent took out, W.
    load: f64,
    venting: f64,
}

#[derive(Clone)]
struct Power {
    main: bool,
    breakers: [bool; Circuit::COUNT],
    /// The breaker opened by itself, and nobody has touched it since.
    tripped: [bool; Circuit::COUNT],
    /// A harmless surge on the laser's current, fading from 1 to 0.
    surge: f64,
    bus: PowerBus,
    rerouted: [bool; Circuit::COUNT],
    burnt: [bool; Circuit::COUNT],
}

#[derive(Clone)]
struct Hull {
    /// Air in each zone, kg.
    air: [f64; ZONES],
    hatches_open: [bool; HATCHES],
    makeup: f64,
    /// What the regulator fed last step, kg/s.
    makeup_flow: f64,
    kapton: u32,
    epoxy: u32,
    /// Where the crew has put patches, whether or not there was a hole.
    patches: Vec<Patched>,
}

/// A patch on a hull panel, as anyone aboard can see it.
#[derive(Clone, Copy)]
struct Patched {
    zone: usize,
    panel: usize,
    patch: HullPatch,
    /// Seconds until epoxy has cured.
    curing: Option<f64>,
}

#[derive(Clone)]
struct Jets {
    /// The jets heat together, K.
    temp: f64,
    /// How much hotter each jet runs than the rest: a failing one heats up
    /// through its lead and stays hot while it's stuck on. A jet that no
    /// longer fires, whether it failed off or was switched off, cools again,
    /// so it never hides the next one to fail.
    excess: [f64; JETS],
    /// Share of last step the jets were firing.
    duty: f64,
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
    /// A splash of plume over the window all at once. Laid when injected;
    /// gone once that deposit is mostly cleared.
    Splash { deposit: Deposit },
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
    #[cfg(test)]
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
    fn hint(self) -> SystemHint {
        match self {
            FaultKind::Spike { .. } => SystemHint::Circuit { circuit: Circuit::Laser },
            FaultKind::Splash { .. } => SystemHint::Window,
            FaultKind::Short { circuit, .. } => SystemHint::Circuit { circuit },
            FaultKind::BusFault => SystemHint::BusA,
            FaultKind::RadiatorLeak { panel } => SystemHint::RadiatorPanel { panel: panel as u32 },
            FaultKind::PumpWear => SystemHint::PumpA,
            FaultKind::HullLeak { zone, .. } => SystemHint::Zone { zone: zone as u32 },
            FaultKind::Jet { jet, .. } => SystemHint::Jet { jet: jet as u32 },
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
    Splash,
    Short,
    RadiatorLeak,
    PumpWear,
    HullLeak,
    Jet,
}

impl Cause {
    const ALL: [Cause; 7] =
        [Cause::Spike, Cause::Splash, Cause::Short, Cause::RadiatorLeak, Cause::PumpWear, Cause::HullLeak, Cause::Jet];
    const COUNT: usize = Cause::ALL.len();
}

impl Optics {
    fn new(fit: &Fit) -> Self {
        Self {
            coverage: [0.0; Deposit::COUNT],
            window_temp: WINDOW_COOL,
            slides: fit.cover_slides,
            purge_charges: PURGE_CHARGES,
            work: None,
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
            pump: CoolantPump::A,
            pump_health: [1.0; 2],
            panels_open: [true; PANELS],
            vent_open: false,
            feedwater: FEEDWATER_FULL,
            losing_coolant: false,
            load: 0.0,
            venting: 0.0,
        }
    }
}

impl Power {
    fn new() -> Self {
        Self {
            main: true,
            breakers: [true; Circuit::COUNT],
            tripped: [false; Circuit::COUNT],
            surge: 0.0,
            bus: PowerBus::A,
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
            patches: Vec::new(),
        }
    }

    fn pressure(&self, zone: usize) -> f64 {
        self.air[zone] * AIR_GAS_CONSTANT * AIR_TEMPERATURE / ZONE_VOLUME[zone]
    }
}

impl Jets {
    fn new() -> Self {
        Self { temp: JET_COLD, excess: [0.0; JETS], duty: 0.0, enabled: [true; JETS] }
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
            lights: [SystemStatus::Nominal; TugSystem::COUNT],
            notices: Vec::new(),
            trends: Trends::default(),
        };
        systems.set_director(director);
        systems
    }

    /// New upgrades, between stages. Restocked items follow at the next turnaround.
    pub fn set_fit(&mut self, fit: Fit) {
        self.fit = fit;
    }

    /// At each stage's start: the stage's director, a script from its top, and
    /// a fresh opening grace.
    fn set_director(&mut self, director: Director) {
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
        self.step_power(inputs, dt);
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
        self.settle(dt);
    }

    /// One tick for a tug with nobody aboard: jobs under way finish and
    /// everything cools, but nothing leaks, wears or ages, so a crew that left
    /// finds the tug no worse than before.
    pub fn rest(&mut self, dt: f64) {
        self.bay = None;
        self.crew = Crew::Empty;
        self.beam = 0.0;
        self.faults.retain(|f| !matches!(f.kind, FaultKind::Spike { .. }));
        self.cure_patches(dt);
        self.thermal.heat = (self.thermal.heat - self.rejection() * dt).max(0.0);
        self.cool(dt);
        self.settle(dt);
    }

    /// One tick of the bay's turnaround, alongside. The Meridian's umbilical
    /// carries air, power and cooling, so the systems' physics pauses and
    /// nothing new goes wrong; the sink is chilled throughout. The bay works
    /// one job at a time: restocking, then minor fixes, then part swaps that
    /// `stores` can pay for. Parts are taken when fitted. Heavy work waits for
    /// [`ShipSystems::overhaul`].
    pub fn service(&mut self, dt: f64, stores: &mut RepairStock) -> ServiceReport {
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
            // RepairStock can change between ticks: fit it only if it's still paid for.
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
        self.settle(dt);
        report
    }

    /// Everything the parts allow, during a wait: every turnaround job and
    /// the heavy work, all at once (days pass). The sink, jets and window are
    /// cold, epoxy has cured, and wear goes back to fresh.
    pub fn overhaul(&mut self, stores: &mut RepairStock) -> ServiceReport {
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
        self.drop_old_patches();
        self.trends = Trends::default();
        self.settle(0.0);
        report
    }

    /// Alongside with nothing left the bay can do now: the job board is clear,
    /// or holds only work waiting on parts or an overhaul.
    #[cfg(test)]
    pub fn turned_around(&self) -> bool {
        self.bay.as_ref().is_some_and(|bay| bay.job.is_none() && bay.queue.is_empty())
    }

    /// Starts a fault. A splash is laid on the window at once.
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
    pub fn hint(&self) -> Option<SystemHint> {
        if self.crew != Crew::Solo || self.bay.is_some() {
            return None;
        }
        self.faults
            .iter()
            .filter(|f| f.age >= HINT_AFTER && !self.contained(f))
            .max_by(|a, b| a.age.total_cmp(&b.age))
            .map(|f| f.kind.hint())
    }

    /// The hidden faults, and whether the crew has each one contained.
    #[cfg(test)]
    pub fn faults(&self) -> Vec<(FaultKind, bool)> {
        self.faults.iter().map(|f| (f.kind, self.contained(f))).collect()
    }

    /// The scripted fault waiting to be dealt with.
    #[cfg(test)]
    pub fn scripted(&self) -> Option<Scripted> {
        self.script.as_ref().and_then(|script| script.open)
    }

    /// Does what someone aboard asked, or says why the tug can't. Every index
    /// comes from a client, so each is checked.
    pub fn apply(&mut self, action: SystemAction) -> Result<Reply, SystemRefusal> {
        match action {
            SystemAction::Purge => {
                let o = &mut self.optics;
                if o.work.is_some() {
                    return Err(SystemRefusal::Busy);
                }
                if o.purge_charges == 0 {
                    return Err(SystemRefusal::NoneLeft);
                }
                o.purge_charges -= 1;
                o.work = Some((OpticsWork::Purging, PURGE_TIME));
                o.coverage[Deposit::Grit as usize] *= 1.0 - PURGE_GRIT;
                o.coverage[Deposit::Frost as usize] *= 1.0 - PURGE_FROST;
            }
            SystemAction::WarmWindow => {
                if self.optics.work.is_some() {
                    return Err(SystemRefusal::Busy);
                }
                if !self.laser_live() {
                    return Err(SystemRefusal::NoPower);
                }
                self.optics.work = Some((OpticsWork::Warming, WARM_TIME));
            }
            SystemAction::IndexSlide => {
                if self.optics.work.is_some() {
                    return Err(SystemRefusal::Busy);
                }
                if self.beam > 0.0 {
                    return Err(SystemRefusal::LaserOn);
                }
                let o = &mut self.optics;
                if o.slides == 0 {
                    return Err(SystemRefusal::NoneLeft);
                }
                o.slides -= 1;
                o.work = Some((OpticsWork::Indexing, INDEX_TIME));
            }
            SystemAction::SetPanel { panel, open } => *part(&mut self.thermal.panels_open, panel)? = open,
            SystemAction::SetPump { pump } => self.thermal.pump = pump,
            SystemAction::SetVent { open } => {
                if open && self.thermal.feedwater <= 0.0 {
                    return Err(SystemRefusal::NoneLeft);
                }
                self.thermal.vent_open = open;
            }
            SystemAction::SetMain { closed } => self.power.main = closed,
            SystemAction::SetBreaker { circuit, closed } => {
                let c = circuit as usize;
                if closed && self.power.burnt[c] {
                    return Err(SystemRefusal::Burnt);
                }
                self.power.breakers[c] = closed;
                self.power.tripped[c] = false;
            }
            SystemAction::SetBus { bus } => self.power.bus = bus,
            SystemAction::Reroute { circuit } => {
                let c = circuit as usize;
                let shorted = self
                    .faults
                    .iter()
                    .any(|f| matches!(f.kind, FaultKind::Short { circuit, .. } if circuit as usize == c));
                // The bay would fit a new harness, on the Meridian's nickel-iron, each time.
                if self.bay.is_some() && !shorted {
                    return Err(SystemRefusal::Busy);
                }
                let p = &mut self.power;
                if p.breakers[c] {
                    return Err(SystemRefusal::Live);
                }
                if p.burnt[c] {
                    return Err(SystemRefusal::Burnt);
                }
                if p.rerouted[c] {
                    return Err(SystemRefusal::NoneLeft);
                }
                p.rerouted[c] = true;
            }
            SystemAction::SetHatch { hatch, open } => *part(&mut self.hull.hatches_open, hatch)? = open,
            SystemAction::Probe { zone, panel } => {
                let (zone, panel) = hull_panel(zone, panel)?;
                return Ok(Reply::Signal(self.probe(zone, panel)));
            }
            SystemAction::Patch { zone, panel, patch } => {
                let (zone, panel) = hull_panel(zone, panel)?;
                let h = &mut self.hull;
                let there = h.patches.iter().position(|p| (p.zone, p.panel) == (zone, panel));
                // Epoxy goes over tape; nothing goes over epoxy.
                if there.is_some_and(|i| h.patches[i].patch == HullPatch::Epoxy || patch == HullPatch::Kapton) {
                    return Err(SystemRefusal::AlreadyPatched);
                }
                let stock = match patch {
                    HullPatch::Kapton => &mut h.kapton,
                    HullPatch::Epoxy => &mut h.epoxy,
                };
                if *stock == 0 {
                    return Err(SystemRefusal::NoneLeft);
                }
                *stock -= 1;
                if let Some(i) = there {
                    h.patches.remove(i);
                }
                let curing = (patch == HullPatch::Epoxy).then_some(EPOXY_CURE);
                h.patches.push(Patched { zone, panel, patch, curing });
                // A patch on the wrong panel is simply wasted; the trend will say so.
                for fault in &mut self.faults {
                    if let FaultKind::HullLeak { zone: z, panel: p, kapton, cure, .. } = &mut fault.kind
                        && (*z, *p) == (zone, panel)
                    {
                        match patch {
                            HullPatch::Kapton => *kapton = true,
                            HullPatch::Epoxy => *cure = curing,
                        }
                    }
                }
            }
            SystemAction::SetJet { jet, enabled } => *part(&mut self.jets.enabled, jet)? = enabled,
        }
        Ok(Reply::Done)
    }

    /// Fills the heat sink to `share` of what it holds, for tests.
    #[cfg(test)]
    pub fn fill_sink(&mut self, share: f64) {
        self.thermal.heat = share * self.sink_capacity();
    }

    /// What these systems do to a cut from now on, for its forecast. A laser
    /// that is off, warming its window or slowed by a full sink is taken to
    /// come back to its power.
    pub fn cut_limits(&self) -> CutLimits {
        let t = &self.thermal;
        CutLimits {
            power_cap: self.bus_share().min(self.harness(Circuit::Laser)).min(self.loop_flow()),
            heat: self.sink_share(),
            sink: self.sink_capacity() * 1e-6,
            drain: (self.rejection() - BASELINE_HEAT) * 1e-6,
            vent: VENT_POWER * 1e-6,
            vent_left: if t.vent_open { t.feedwater * SUBLIMATION_HEAT / VENT_POWER } else { 0.0 },
            transmission: self.transmission(),
            clean: (1.0 - self.optics.covered()).max(0.0),
            fouling_scale: self.fit.fouling_scale,
        }
    }

    /// Share of its power the laser gets from the bus the tug runs on.
    fn bus_share(&self) -> f64 {
        if self.power.bus == PowerBus::B { BUS_B_SHARE } else { 1.0 }
    }

    pub fn effects(&self) -> Effects {
        let cutter_power = if self.laser_live() {
            let bus = self.bus_share();
            let warming = matches!(self.optics.work, Some((OpticsWork::Warming, _)));
            let warm = if warming { WARM_OFF_POWER / self.fit.rated_beam } else { 1.0 };
            [bus, self.harness(Circuit::Laser), self.loop_flow(), self.heat_derate(), warm]
                .into_iter()
                .fold(1.0, f64::min)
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
            loop_heat: self.sink_share(),
            helmet: self.hull.pressure(0) < HELMET_PRESSURE,
        }
    }

    /// The five annunciator lights, in [`TugSystem`]'s order: each system's worst alert.
    pub fn lights(&self) -> [SystemStatus; TugSystem::COUNT] {
        self.lights
    }

    /// Where every switch and valve stands.
    pub fn switches(&self) -> SwitchStates {
        let (t, p) = (&self.thermal, &self.power);
        SwitchStates {
            main: p.main,
            breakers: p.breakers,
            bus: p.bus,
            pump: t.pump,
            panels: t.panels_open,
            vent: t.vent_open,
            hatches: self.hull.hatches_open,
            jets: self.jets.enabled,
        }
    }

    /// What the tug can do as its systems stand.
    pub fn limits(&self) -> TugLimits {
        let e = self.effects();
        TugLimits {
            cutter_power: round(e.cutter_power, 1e-2),
            thrust: round(e.thrust, 1e-2),
            sensor_range: round(e.sensor_range, 1e-2),
            helmets: e.helmet,
        }
    }

    /// One system's gauges. Readings are rounded as the panel shows them.
    pub fn page(&self, system: TugSystem) -> SystemPage {
        let (o, t, p, h) = (&self.optics, &self.thermal, &self.power, &self.hull);
        let trends = &self.trends;
        match system {
            TugSystem::Optics => SystemPage::Optics(OpticsPage {
                transmission: round(self.transmission(), 1e-3),
                window_temp: round(o.window_temp, 0.1),
                window_limits: [WINDOW_CAUTION, WINDOW_WARNING, WINDOW_CRACK],
                deposits: o.coverage.map(|share| round(share, 1e-3)),
                slides: o.slides,
                purge_charges: o.purge_charges,
                work: o.work.map(|(kind, left)| OpticsWorkState {
                    kind,
                    left: round(left.max(0.0), 0.1),
                    of: match kind {
                        OpticsWork::Purging => PURGE_TIME,
                        OpticsWork::Warming => WARM_TIME,
                        OpticsWork::Indexing => INDEX_TIME,
                    },
                }),
                transmission_trend: trends.of(|s| s.transmission),
                window_temp_trend: trends.of(|s| s.window_temp),
            }),
            TugSystem::Thermal => SystemPage::Thermal(ThermalPage {
                sink: round(self.sink_share(), 1e-3),
                derate_from: DERATE_FROM,
                sink_temp: round(SINK_COLD + SINK_SWING * self.sink_share(), 0.1),
                filling: round(self.sink_shares(t.load) * 60.0, 1e-3),
                cooling: round(self.sink_shares(self.rejection()) * 60.0, 1e-3),
                venting: round(self.sink_shares(t.venting) * 60.0, 1e-3),
                rest_in: self.sink_reaches(DERATE_FROM).filter(|_| self.sink_share() < DERATE_FROM),
                ready_in: self.sink_reaches(SINK_CAUTION).filter(|_| self.sink_share() > SINK_CAUTION),
                coolant: round(t.coolant, 0.01),
                coolant_full: COOLANT_FULL,
                coolant_starved: COOLANT_STARVED * COOLANT_FULL,
                flow: round(self.loop_flow(), 1e-3),
                feedwater: round(t.feedwater, 0.1),
                feedwater_full: FEEDWATER_FULL,
                sink_trend: trends.of(|s| s.sink),
                coolant_trend: trends.of(|s| s.coolant),
                flow_trend: trends.of(|s| s.flow),
            }),
            TugSystem::Power => {
                let (currents, voltage) = self.currents();
                SystemPage::Power(PowerPage {
                    bus_voltage: round(voltage, 1.0),
                    bus_nominal: BUS_VOLTAGE,
                    currents: currents.map(|amps| round(amps, 0.1)),
                    rerouted: p.rerouted,
                    burnt: p.burnt,
                    voltage_trend: trends.of(|s| s.voltage),
                })
            }
            TugSystem::Hull => SystemPage::Hull(HullPage {
                pressures: std::array::from_fn(|z| kilopascals(h.pressure(z))),
                helmet_pressure: HELMET_PRESSURE * 1e-3,
                makeup: round(h.makeup, 1e-3),
                makeup_full: MAKEUP_FULL,
                makeup_flow: grams(h.makeup_flow),
                kapton: h.kapton,
                epoxy: h.epoxy,
                panels_per_zone: PANELS_PER_ZONE as u32,
                patches: h
                    .patches
                    .iter()
                    .map(|p| PatchState {
                        zone: p.zone as u32,
                        panel: p.panel as u32,
                        patch: p.patch,
                        curing: p.curing.map(|left| round(left, 0.1)),
                    })
                    .collect(),
                pressure_trends: std::array::from_fn(|z| trends.of(|s| s.pressures[z])),
                makeup_flow_trend: trends.of(|s| s.makeup_flow),
            }),
            TugSystem::Jets => SystemPage::Jets(JetsPage {
                temps: std::array::from_fn(|j| round(self.jet_temp(j), 0.1)),
                safe_temp: JET_SAFE,
                duty: round(self.jets.duty, 1e-2),
                temp_trends: std::array::from_fn(|j| trends.of(|s| s.jets[j])),
            }),
        }
    }

    /// The bay's job board, while alongside, with what the Meridian has in `stock`.
    pub fn bay(&self, stock: RepairStock) -> Option<BayState> {
        let bay = self.bay.as_ref()?;
        Some(BayState {
            job: bay.job.map(|(job, left)| BayJobState { job, left: round(left, 0.1), of: job.duration() }),
            queue: bay.queue.clone(),
            held: bay.held.iter().map(|&job| HeldJob { job, needs: job.cost(), heavy: job.heavy() }).collect(),
            stock: RepairStock { nickel_iron: round(stock.nickel_iron, 0.1), ..stock },
        })
    }

    /// Annunciator changes and trips since the last call.
    pub fn take_notices(&mut self) -> Vec<SystemEvent> {
        std::mem::take(&mut self.notices)
    }

    /// Everything the bay could do for this tug, in the order it does it:
    /// restocking, minor fixes, part swaps, then heavy work. One job per problem.
    fn repairs(&self) -> Vec<BayJob> {
        let (o, t, p, h) = (&self.optics, &self.thermal, &self.power, &self.hull);
        let low = |level: f64, full: f64| level < RESTOCK_BELOW * full;
        let mut jobs = Vec::new();

        if low(t.coolant, COOLANT_FULL) || low(t.feedwater, FEEDWATER_FULL) {
            jobs.push(BayJob::TopUpLoop);
        }
        let thin = (0..ZONES).any(|z| low(h.pressure(z), CABIN_PRESSURE));
        if h.kapton < KAPTON_STOCK || h.epoxy < EPOXY_STOCK || low(h.makeup, MAKEUP_FULL) || thin {
            jobs.push(BayJob::RestockHull);
        }
        if o.purge_charges < PURGE_CHARGES || o.slides < self.fit.cover_slides {
            jobs.push(BayJob::RestockOptics);
        }

        if !o.cracked && o.covered() > CLEAN_WINDOW {
            jobs.push(BayJob::CleanWindow);
        }
        let shorted =
            |c: Circuit| self.faults.iter().any(|f| matches!(f.kind, FaultKind::Short { circuit, .. } if circuit == c));
        for c in Circuit::ALL {
            if shorted(c) && !p.burnt[c as usize] && !p.rerouted[c as usize] {
                jobs.push(BayJob::Rewire { circuit: c });
            }
        }

        for c in Circuit::ALL {
            if p.burnt[c as usize] {
                jobs.push(BayJob::ReplaceCircuit { circuit: c });
            } else if p.rerouted[c as usize] {
                jobs.push(BayJob::ReplaceHarness { circuit: c });
            }
        }
        for fault in &self.faults {
            match fault.kind {
                FaultKind::RadiatorLeak { panel } => jobs.push(BayJob::ReplacePanel { panel: panel as u32 }),
                // Epoxy still curing finishes by itself.
                FaultKind::HullLeak { zone, panel, cure: None, .. } => {
                    let plate = BayJob::PlateHole { zone: zone as u32, panel: panel as u32 };
                    if !jobs.contains(&plate) {
                        jobs.push(plate);
                    }
                }
                FaultKind::Jet { jet, .. } => jobs.push(BayJob::ReplaceJet { jet: jet as u32 }),
                _ => {}
            }
        }
        if t.pump_health[CoolantPump::A as usize] < 1.0 || self.faults.iter().any(|f| f.kind == FaultKind::PumpWear) {
            jobs.push(BayJob::ReplacePump);
        }
        if o.cracked {
            jobs.push(BayJob::ReplaceWindow);
        }

        if self.faults.iter().any(|f| f.kind == FaultKind::BusFault) {
            jobs.push(BayJob::RepairBus);
        }

        if self.switches() != self.normal_switches() {
            jobs.push(BayJob::Lineup);
        }
        jobs
    }

    /// Where the bay leaves the switches: normal, except that a pitted panel
    /// stays shut, a worn pump or bus A stays off, a live short stays
    /// isolated, a cooked jet stays deselected, and hatches stay as the crew
    /// set them while any hole is open.
    fn normal_switches(&self) -> SwitchStates {
        let has = |test: &dyn Fn(&FaultKind) -> bool| self.faults.iter().any(|f| test(&f.kind));
        let p = &self.power;
        let live_short = |c: Circuit| {
            has(&|k| matches!(k, FaultKind::Short { circuit, .. } if *circuit == c))
                && !p.burnt[c as usize]
                && !p.rerouted[c as usize]
        };
        let pump_worn = self.thermal.pump_health[CoolantPump::A as usize] < 1.0 || has(&|k| *k == FaultKind::PumpWear);
        let holed = has(&|k| matches!(k, FaultKind::HullLeak { .. }));
        SwitchStates {
            main: true,
            breakers: Circuit::ALL.map(|c| !live_short(c)),
            bus: if has(&|k| *k == FaultKind::BusFault) { PowerBus::B } else { PowerBus::A },
            pump: if pump_worn { CoolantPump::B } else { CoolantPump::A },
            panels: std::array::from_fn(|panel| !has(&|k| *k == FaultKind::RadiatorLeak { panel })),
            vent: false,
            hatches: if holed { self.hull.hatches_open } else { [true; HATCHES] },
            jets: std::array::from_fn(|jet| !has(&|k| matches!(k, FaultKind::Jet { jet: j, .. } if *j == jet))),
        }
    }

    fn set_switches(&mut self, s: SwitchStates) {
        let (t, p) = (&mut self.thermal, &mut self.power);
        (p.main, p.breakers, p.bus) = (s.main, s.breakers, s.bus);
        p.tripped = [false; Circuit::COUNT];
        (t.pump, t.panels_open, t.vent_open) = (s.pump, s.panels, s.vent);
        self.hull.hatches_open = s.hatches;
        self.jets.enabled = s.jets;
    }

    /// Splits the outstanding repairs into what this turnaround will do, in
    /// order, and what it holds: heavy work, or parts `stores` can't cover
    /// once the jobs ahead (starting with `under_way`) have taken theirs.
    fn plan(&self, stores: &RepairStock, under_way: Option<BayJob>) -> (Vec<BayJob>, Vec<BayJob>) {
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
    fn complete(&mut self, job: BayJob) {
        let (o, t, p, h) = (&mut self.optics, &mut self.thermal, &mut self.power, &mut self.hull);
        match job {
            BayJob::TopUpLoop => {
                t.coolant = COOLANT_FULL;
                t.feedwater = FEEDWATER_FULL;
            }
            BayJob::RestockHull => {
                h.kapton = h.kapton.max(KAPTON_STOCK);
                h.epoxy = h.epoxy.max(EPOXY_STOCK);
                h.makeup = MAKEUP_FULL;
                h.air = Hull::new().air;
                self.drop_old_patches();
            }
            BayJob::RestockOptics => {
                o.purge_charges = o.purge_charges.max(PURGE_CHARGES);
                o.slides = o.slides.max(self.fit.cover_slides);
            }
            BayJob::CleanWindow | BayJob::ReplaceWindow => {
                o.coverage = [0.0; Deposit::COUNT];
                o.window_temp = WINDOW_COOL;
                o.cracked = false;
                self.faults.retain(|f| !matches!(f.kind, FaultKind::Splash { .. }));
            }
            BayJob::Rewire { circuit } | BayJob::ReplaceCircuit { circuit } | BayJob::ReplaceHarness { circuit } => {
                let c = circuit as usize;
                p.burnt[c] = false;
                p.rerouted[c] = false;
                p.breakers[c] = true;
                p.tripped[c] = false;
                p.main = true;
                self.faults.retain(|f| !matches!(f.kind, FaultKind::Short { circuit: s, .. } if s == circuit));
            }
            BayJob::ReplacePanel { panel } => {
                let panel = panel as usize;
                t.panels_open[panel] = true;
                self.faults.retain(|f| f.kind != FaultKind::RadiatorLeak { panel });
            }
            BayJob::ReplacePump => {
                t.pump_health[CoolantPump::A as usize] = 1.0;
                t.pump = CoolantPump::A;
                self.faults.retain(|f| f.kind != FaultKind::PumpWear);
            }
            BayJob::ReplaceJet { jet } => {
                let jet = jet as usize;
                self.jets.enabled[jet] = true;
                self.faults.retain(|f| !matches!(f.kind, FaultKind::Jet { jet: j, .. } if j == jet));
            }
            BayJob::PlateHole { zone, panel } => {
                let (zone, panel) = (zone as usize, panel as usize);
                self.faults.retain(
                    |f| !matches!(f.kind, FaultKind::HullLeak { zone: z, panel: n, .. } if (z, n) == (zone, panel)),
                );
                self.drop_old_patches();
            }
            BayJob::RepairBus => {
                p.bus = PowerBus::A;
                self.faults.retain(|f| f.kind != FaultKind::BusFault);
            }
            BayJob::Lineup => self.set_switches(self.normal_switches()),
        }
    }

    /// Takes off the patches that no longer cover a hole, once the bay has been over the hull.
    fn drop_old_patches(&mut self) {
        let faults = &self.faults;
        let holed = |p: &Patched| {
            faults.iter().any(
                |f| matches!(f.kind, FaultKind::HullLeak { zone, panel, .. } if (zone, panel) == (p.zone, p.panel)),
            )
        };
        self.hull.patches.retain(holed);
    }

    /// Epoxy keeps curing; a cured patch seals its hole.
    fn cure_patches(&mut self, dt: f64) {
        for patch in &mut self.hull.patches {
            patch.curing = patch.curing.map(|left| left - dt).filter(|&left| left > 0.0);
        }
        for fault in &mut self.faults {
            if let FaultKind::HullLeak { cure: Some(left), .. } = &mut fault.kind {
                *left -= dt;
            }
        }
        self.faults.retain(|f| !matches!(f.kind, FaultKind::HullLeak { cure: Some(left), .. } if left <= 0.0));
    }

    /// Alongside: the bay chills the sink, and the umbilical holds the cabin's pressure.
    fn soak(&mut self, dt: f64) {
        self.thermal.heat = (self.thermal.heat - BAY_CHILL * dt).max(0.0);
        self.cool(dt);
    }

    /// With the laser off and the jets still, the jets and window cool and a
    /// job at the window finishes.
    fn cool(&mut self, dt: f64) {
        let j = &mut self.jets;
        j.temp += (JET_COLD - j.temp) * (1.0 - (-dt / JET_COOLING_TIME).exp());
        j.duty = 0.0;
        for excess in &mut j.excess {
            *excess = (*excess - JET_FAULT_HEAT / JET_LEAD * dt).max(0.0);
        }
        self.work_window(dt);
        let o = &mut self.optics;
        o.window_temp += (WINDOW_COOL - o.window_temp) * (1.0 - (-dt / WINDOW_SETTLE).exp());
        self.hull.makeup_flow = 0.0;
        self.power.surge = 0.0;
        let t = &mut self.thermal;
        (t.losing_coolant, t.load, t.venting) = (false, 0.0, 0.0);
    }

    /// The job under way at the window. Warming stops if the laser loses its power.
    fn work_window(&mut self, dt: f64) {
        let live = self.laser_live();
        let o = &mut self.optics;
        let Some((kind, left)) = o.work else { return };
        if kind == OpticsWork::Warming {
            if !live {
                o.work = None;
                return;
            }
            o.coverage[Deposit::Frost as usize] *= (-dt.min(left) / WARM_FADE).exp();
        }
        o.work = (left > dt).then_some((kind, left - dt));
        if o.work.is_none() && kind == OpticsWork::Indexing {
            o.coverage = [0.0; Deposit::COUNT];
        }
    }

    /// Spikes, shorts and bus faults trip breakers; a short tripped too often burns its circuit.
    fn step_power(&mut self, inputs: &Inputs, dt: f64) {
        let p = &mut self.power;
        p.surge = if non_negative(inputs.current_spikes) > 0.0 { 1.0 } else { p.surge * (-dt / SURGE_FADE).exp() };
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
                FaultKind::BusFault if p.main && p.bus == PowerBus::A && any_load => trip_main = true,
                _ => {}
            }
        }
        self.faults.retain(|f| !(matches!(f.kind, FaultKind::Spike { .. }) && f.developed()));
        if let Some(circuit) = burn {
            self.power.burnt[circuit as usize] = true;
        }
        if trip_main {
            self.power.main = false;
            self.notices.push(SystemEvent::Tripped { circuit: None });
        }
        if trip_laser && self.power.breakers[Circuit::Laser as usize] {
            self.power.breakers[Circuit::Laser as usize] = false;
            self.power.tripped[Circuit::Laser as usize] = true;
            self.notices.push(SystemEvent::Tripped { circuit: Some(Circuit::Laser) });
        }
    }

    /// Fouling from the plume (∝ beam power / standoff²), frost warmed off by
    /// a low beam, slide changes, and the window's temperature.
    fn step_optics(&mut self, inputs: &Inputs, dt: f64) {
        self.work_window(dt);
        let o = &mut self.optics;
        if self.beam > 0.0 {
            if let Some(deposit) = inputs.deposit {
                // How much the cutter says landed; shutters keep some of it off.
                let rate = non_negative(inputs.fouling) * self.fit.fouling_scale;
                let clean = (1.0 - o.covered()).max(0.0);
                o.coverage[deposit as usize] += rate * clean * dt;
            }
            if self.beam <= WARM_OFF_POWER {
                o.coverage[Deposit::Frost as usize] *= (-dt / WARM_OFF_TIME).exp();
            }
        }
        let shed = (-self.fit.self_cleaning * dt).exp();
        let mut absorbed = 0.0;
        for (coverage, deposit) in o.coverage.iter_mut().zip(Deposit::ALL) {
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
        (t.load, t.venting, t.losing_coolant) = (waste_heat + BASELINE_HEAT, vent, false);
        for fault in &self.faults {
            match fault.kind {
                FaultKind::RadiatorLeak { panel } if t.panels_open[panel] => {
                    t.losing_coolant = t.coolant > 0.0;
                    t.coolant = (t.coolant - RADIATOR_LEAK * dt).max(0.0);
                }
                FaultKind::PumpWear if t.pump == CoolantPump::A && flow > 0.0 => {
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
        j.duty = duty;
        j.temp += (duty * JET_HEATING - (j.temp - JET_COLD) / JET_COOLING_TIME) * dt;
        for jet in 0..JETS {
            let failing = self.faults.iter().any(|f| matches!(f.kind, FaultKind::Jet { jet: j, .. } if j == jet));
            let rate = if failing && !self.jet_lost(jet) { 1.0 } else { -1.0 };
            let excess = &mut self.jets.excess[jet];
            *excess = (*excess + rate * JET_FAULT_HEAT / JET_LEAD * dt).clamp(0.0, JET_FAULT_HEAT);
        }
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
            Crew::Empty | Crew::Idle => return,
            Crew::Solo => &SOLO,
            Crew::Pair => &PAIR,
        };
        if self.script.is_some() {
            self.run_script(dt);
            return;
        }
        if self.time_out.min(inputs.practice) < OPENING_GRACE || self.quiet_for < pacing.grace {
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
                Cause::Spike | Cause::Splash | Cause::RadiatorLeak | Cause::PumpWear => minor_ok,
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
        let deposit = inputs.deposit;
        let deep = self.rng.unit() < pacing.deep_share;
        if let Some(kind) = self.make_fault(cause, deposit, deep, major_ok, minor_ok) {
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
            && let Some(&step) = script.steps.get(script.next)
        {
            let (counts, after) = match step.trigger {
                Trigger::Beam(seconds) => (self.beam > 0.0, seconds),
                Trigger::Out(seconds) => (true, seconds),
            };
            if counts {
                script.clock += dt;
            }
            if script.clock >= after {
                let kind = step.fault.kind(self.beam);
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
            _ => !any(&|f| !self.contained(f)),
        }
    }

    /// How much each cause weighs right now. Over a working cycle at stock
    /// (flying out, cutting, catching, hauling home) the weights add up to
    /// about 1.7 on average, so faults come faster than a crew's `mean_gap`
    /// alone suggests (tuning, measured with the crews of `upkeep_sim.rs`).
    fn hazards(&self, inputs: &Inputs) -> [f64; Cause::COUNT] {
        let beam = (self.beam / STOCK_BEAM).min(2.0);
        let debris = (non_negative(inputs.debris_flux) / TYPICAL_DEBRIS).min(20.0);
        let sink = self.sink_share();
        // The cutter's surges come from pushing power on a hot loop or dirty optics.
        let stress = non_negative(inputs.current_spikes) / TYPICAL_SPIKES;
        let jets = ((self.jets.temp - JET_SAFE) / (JET_LIMIT - JET_SAFE)).clamp(0.0, 1.0);
        let worn = WEAR_FLOOR + self.wear;
        [
            3.0 * stress,               // Spike
            0.7 * beam,                 // Splash
            0.3 * beam + 0.3 * debris,  // Short: spikes stress wiring, strikes chafe it
            0.35 * debris,              // RadiatorLeak
            beam * (0.25 + 0.8 * sink), // PumpWear: long duty runs the loop hot
            0.35 * debris,              // HullLeak
            5.0 * jets,                 // Jet
        ]
        .map(|w| w * worn)
    }

    /// Picks the site of a new fault, or `None` if this cause has nowhere fair
    /// to strike: a crew must be able to work round or fix any fault with what
    /// is aboard, whatever else is already broken.
    fn make_fault(
        &mut self,
        cause: Cause,
        deposit: Option<Deposit>,
        deep: bool,
        major_ok: bool,
        minor_ok: bool,
    ) -> Option<FaultKind> {
        let has = |test: &dyn Fn(&FaultKind) -> bool| self.faults.iter().any(|f| test(&f.kind));
        match cause {
            Cause::Spike => {
                let spiking = has(&|k| matches!(k, FaultKind::Spike { .. }));
                (!spiking && self.beam > 0.0).then_some(FaultKind::Spike { onset: self.beam })
            }
            // Of whatever the beam is cutting, on a window with room for it, with its remedy aboard.
            Cause::Splash => deposit
                .filter(|_| self.optics.covered() < SPLASH_CLEAR && !has(&|k| matches!(k, FaultKind::Splash { .. })))
                .filter(|deposit| match deposit {
                    Deposit::Frost => true, // the beam that threw it can warm it off
                    Deposit::Film => self.optics.slides > 0,
                    Deposit::Grit => self.optics.purge_charges > 0,
                })
                .map(|deposit| FaultKind::Splash { deposit }),
            Cause::Short => {
                if deep && self.power.bus == PowerBus::A && !has(&|k| matches!(k, FaultKind::BusFault)) {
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
                // Valving the pitted panel out has to leave another to carry the
                // heat, and a stopped loop would hide the fault's trend.
                if sites.len() < 2 || !self.energised(Circuit::Pumps) {
                    return None;
                }
                self.pick(&sites).map(|panel| FaultKind::RadiatorLeak { panel })
            }
            Cause::PumpWear => {
                let wearing = has(&|k| *k == FaultKind::PumpWear);
                (!wearing && self.thermal.pump == CoolantPump::A).then_some(FaultKind::PumpWear)
            }
            Cause::HullLeak => {
                let h = &self.hull;
                let holes = self.faults.iter().filter(|f| matches!(f.kind, FaultKind::HullLeak { .. }));
                let open = holes.filter(|f| !self.contained(f)).count();
                // A patch has to be aboard for the new hole, and the regulator running to show its flow.
                if (h.kapton + h.epoxy) as usize <= open || !self.energised(Circuit::LifeSupport) {
                    return None;
                }
                let sites: Vec<(usize, usize)> = (0..ZONES)
                    .flat_map(|zone| (0..PANELS_PER_ZONE).map(move |panel| (zone, panel)))
                    .filter(|&(z, p)| !h.patches.iter().any(|mark| (mark.zone, mark.panel) == (z, p)))
                    .filter(|&site| {
                        !has(&|k| matches!(k, FaultKind::HullLeak { zone, panel, .. } if (*zone, *panel) == site))
                    })
                    .collect();
                let (smallest, largest) = if deep { DEEP_HOLE } else { HOLE };
                let diameter = self.rng.range(smallest, largest);
                self.pick(&sites).map(|(zone, panel)| FaultKind::hole(zone, panel, diameter))
            }
            Cause::Jet => {
                let lost = (0..JETS).filter(|&j| self.jet_lost(j)).count();
                if lost >= MAX_LOST_JETS || !self.energised(Circuit::Jets) {
                    return None;
                }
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
            FaultKind::BusFault => p.bus == PowerBus::B,
            FaultKind::RadiatorLeak { panel } => !self.thermal.panels_open[panel],
            FaultKind::PumpWear => self.thermal.pump == CoolantPump::B,
            FaultKind::HullLeak { kapton, cure, .. } => kapton || cure.is_some(),
            // A jet that failed off needs nothing more in the field.
            FaultKind::Jet { jet, stuck_on } => !self.jets.enabled[jet] || (!stuck_on && fault.developed()),
        }
    }

    /// The end of every tick: the graphs, and any light that changed.
    fn settle(&mut self, dt: f64) {
        self.trends.clock += dt;
        if self.trends.clock >= TREND_INTERVAL || self.trends.samples.is_empty() {
            self.trends.clock = 0.0;
            if self.trends.samples.len() == TREND_SAMPLES {
                self.trends.samples.pop_front();
            }
            self.trends.samples.push_back(Sample {
                transmission: round(self.transmission(), 1e-3),
                window_temp: round(self.optics.window_temp, 0.1),
                sink: round(self.sink_share(), 1e-3),
                coolant: round(self.thermal.coolant, 0.01),
                flow: round(self.loop_flow(), 1e-3),
                voltage: round(self.currents().1, 1.0),
                pressures: std::array::from_fn(|z| kilopascals(self.hull.pressure(z))),
                makeup_flow: grams(self.hull.makeup_flow),
                jets: std::array::from_fn(|j| round(self.jet_temp(j), 0.1)),
            });
        }
        let mut lights = [SystemStatus::Nominal; TugSystem::COUNT];
        for alert in self.alerts() {
            let light = &mut lights[alert.system as usize];
            *light = (*light).max(alert.status);
        }
        for system in TugSystem::ALL {
            let status = lights[system as usize];
            if self.lights[system as usize] != status {
                self.notices.push(SystemEvent::Light { system, status });
            }
        }
        self.lights = lights;
    }

    /// Everything the tug's sensors have to say, worst first. Alerts report
    /// readings and switch positions, never a cause or a site.
    pub fn alerts(&self) -> Vec<SystemAlert> {
        use SystemStatus::{Advisory, Caution, Failed, Warning};
        let (o, t, p, h) = (&self.optics, &self.thermal, &self.power, &self.hull);
        let mut alerts = Vec::new();
        let mut say = |system, status, symptom| alerts.push(SystemAlert { system, status, symptom });

        let system = TugSystem::Optics;
        if o.cracked {
            say(system, Failed, Symptom::WindowCracked);
        } else if o.window_temp >= WINDOW_WARNING {
            say(system, Warning, Symptom::WindowHot);
        } else if o.window_temp >= WINDOW_CAUTION {
            say(system, Caution, Symptom::WindowHot);
        } else if self.transmission() < TRANSMISSION_CAUTION {
            say(system, Caution, Symptom::BeamDim);
        }
        if o.work.is_some() {
            say(system, Advisory, Symptom::WindowWork);
        }

        let system = TugSystem::Thermal;
        let sink = self.sink_share();
        if sink >= 1.0 {
            say(system, Failed, Symptom::SinkFull);
        } else if sink >= DERATE_FROM {
            say(system, Warning, Symptom::SinkHot);
        } else if sink >= SINK_CAUTION {
            say(system, Caution, Symptom::SinkHot);
        }
        // On the spare harness the pumps run slower by design, so flow is judged against that.
        let flow = self.loop_flow() / self.harness(Circuit::Pumps);
        if !self.energised(Circuit::Pumps) {
            say(system, Warning, Symptom::NoFlow);
        } else if flow < FLOW_WARNING {
            say(system, Warning, Symptom::FlowLow);
        } else if flow < FLOW_CAUTION {
            say(system, Caution, Symptom::FlowLow);
        }
        if t.coolant < COOLANT_CAUTION * COOLANT_FULL {
            say(system, if t.losing_coolant { Caution } else { Advisory }, Symptom::CoolantLow);
        }
        if t.panels_open.contains(&false) {
            say(system, Advisory, Symptom::PanelShut);
        }
        if t.pump == CoolantPump::B {
            say(system, Advisory, Symptom::OnPumpB);
        }

        let system = TugSystem::Power;
        if !p.main {
            say(system, Failed, Symptom::MainOpen);
        }
        if p.burnt.contains(&true) {
            say(system, Failed, Symptom::CircuitBurnt);
        }
        if self.beam > 0.0 && self.faults.iter().any(|f| matches!(f.kind, FaultKind::Spike { .. })) {
            say(system, Warning, Symptom::CurrentHigh);
        }
        if p.tripped.contains(&true) {
            say(system, Caution, Symptom::BreakerOpen);
        } else if Circuit::ALL.iter().any(|&c| !p.breakers[c as usize] && !p.burnt[c as usize]) {
            say(system, Advisory, Symptom::BreakerOpen);
        }
        if p.bus == PowerBus::B {
            say(system, Advisory, Symptom::OnBusB);
        }
        if p.rerouted.contains(&true) {
            say(system, Advisory, Symptom::OnSpareHarness);
        }

        let system = TugSystem::Hull;
        let cockpit = h.pressure(0);
        let joined = zone_groups(h.hatches_open).remove(0);
        let low = |z: usize| h.pressure(z) < ZONE_CAUTION;
        if cockpit < HELMET_PRESSURE {
            say(system, Failed, Symptom::HelmetsOn);
        } else if cockpit < COCKPIT_WARNING {
            say(system, Warning, Symptom::PressureLow);
        } else if joined.clone().any(low) {
            say(system, Caution, Symptom::PressureLow);
        } else if (0..ZONES).any(low) {
            say(system, Advisory, Symptom::PressureLow);
        }
        if h.makeup_flow > MAKEUP_FLOW_CAUTION {
            say(system, Caution, Symptom::MakeupFlowing);
        }
        if h.hatches_open.contains(&false) {
            say(system, Advisory, Symptom::HatchShut);
        }

        let system = TugSystem::Jets;
        if self.energised(Circuit::Jets) && self.stuck_jet().is_some() {
            say(system, Warning, Symptom::JetStuck);
        }
        if (0..JETS).any(|j| !self.jet_lost(j) && self.jet_temp(j) > JET_SAFE) {
            say(system, Caution, Symptom::JetHot);
        }
        if (0..JETS).any(|j| self.jet_lost(j)) {
            say(system, Advisory, Symptom::JetOut);
        }

        alerts.sort_by_key(|alert| std::cmp::Reverse(alert.status));
        alerts
    }

    fn laser_live(&self) -> bool {
        let indexing = matches!(self.optics.work, Some((OpticsWork::Indexing, _)));
        self.energised(Circuit::Laser) && !indexing && !self.optics.cracked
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
                Circuit::Laser => self.beam / self.fit.laser_efficiency,
                Circuit::Pumps => 3_000.0,
                Circuit::Jets => 1_500.0,
                Circuit::Sensors => 4_000.0,
                Circuit::LifeSupport => 5_000.0,
            };
            load * self.harness(c) / BUS_VOLTAGE
        });
        currents[Circuit::Laser as usize] *= 1.0 + SPIKE_OVERSHOOT * self.power.surge;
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
                FaultKind::BusFault if self.power.bus == PowerBus::A => sag *= 1.0 - BUS_SAG * (0.5 + 0.5 * flicker),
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
        self.sink_shares(self.thermal.heat)
    }

    /// `heat`, J, as a share of what the sink holds.
    fn sink_shares(&self, heat: f64) -> f64 {
        heat / self.sink_capacity()
    }

    /// Whole seconds until the sink is `share` full at the present rate, if it
    /// is heading there.
    fn sink_reaches(&self, share: f64) -> Option<f64> {
        let t = &self.thermal;
        let rate = self.sink_shares(t.load - self.rejection() - t.venting);
        let seconds = (share - self.sink_share()) / rate;
        (seconds.is_finite() && seconds > 0.0).then(|| seconds.ceil())
    }

    /// The laser's own protection: full power below DERATE_FROM, none with the sink full.
    fn heat_derate(&self) -> f64 {
        ((1.0 - self.sink_share()) / (1.0 - DERATE_FROM)).clamp(0.0, 1.0)
    }

    fn transmission(&self) -> f64 {
        let lost: f64 = Deposit::ALL.into_iter().map(|d| self.optics.coverage[d as usize] * d.loss()).sum();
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

    /// What the jets' page shows for one jet, K.
    fn jet_temp(&self, jet: usize) -> f64 {
        self.jets.temp + self.jets.excess[jet]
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
fn part<T>(parts: &mut [T], index: u32) -> Result<&mut T, SystemRefusal> {
    parts.get_mut(index as usize).ok_or(SystemRefusal::NoSuchPart)
}

/// A hull panel by its zone and number, or a refusal for one the client made up.
fn hull_panel(zone: u32, panel: u32) -> Result<(usize, usize), SystemRefusal> {
    let (zone, panel) = (zone as usize, panel as usize);
    if zone < ZONES && panel < PANELS_PER_ZONE { Ok((zone, panel)) } else { Err(SystemRefusal::NoSuchPart) }
}

/// A reading to the nearest `step`, which keeps messages short.
fn round(value: f64, step: f64) -> f64 {
    let per_unit = (1.0 / step).round();
    (value * per_unit).round() / per_unit
}

/// A pressure for its gauge, kPa.
fn kilopascals(pascals: f64) -> f64 {
    round(pascals * 1e-3, 0.01)
}

/// The make-up air's flow for its gauge, g/s.
fn grams(kilograms: f64) -> f64 {
    round(kilograms * 1e3, 0.01)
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
    use crate::game::crew_bot::{Panels, tend};
    use crate::protocol::Resource;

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
        let (stickiness, deposit) = match material {
            Resource::Ice => (0.5, Deposit::Frost),
            Resource::Iron => (2.0, Deposit::Film),
            Resource::Platinum => (1.0, Deposit::Grit),
        };
        let fouling = 0.029 * gigajoules_per_second * (20.0 / standoff).powi(2) * stickiness;
        Inputs {
            beam_power,
            waste_heat: beam_power * (1.0 / LASER_EFFICIENCY - 1.0) * CUT_RATE_BEND,
            fouling,
            deposit: Some(deposit),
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
            current_spikes: 0.3 * TYPICAL_SPIKES,
            practice: f64::INFINITY,
            ..cutting(STOCK_BEAM, 60.0, Resource::Ice)
        }
    }

    fn run(s: &mut ShipSystems, inputs: &Inputs, seconds: f64) {
        for _ in 0..(seconds / DT).round() as usize {
            s.step(inputs, DT);
        }
    }

    /// Alongside for `seconds`, adding up what the turnaround did.
    fn serve(s: &mut ShipSystems, stores: &mut RepairStock, seconds: f64) -> ServiceReport {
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
    const STOCKED: RepairStock = RepairStock { nickel_iron: 100.0, laser_crystals: 3, electronics: 5 };

    fn status(s: &ShipSystems, system: TugSystem) -> SystemStatus {
        s.lights()[system as usize]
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
    fn the_thermal_page_says_how_fast_the_sink_fills_and_when_the_beam_must_rest() {
        let page = |s: &ShipSystems| match s.page(TugSystem::Thermal) {
            SystemPage::Thermal(page) => page,
            other => panic!("not the thermal page: {other:?}"),
        };
        let mut s = systems();
        let beam = cutting(STOCK_BEAM, 40.0, Resource::Iron);
        run(&mut s, &beam, 10.0);
        let (before, first) = (s.sink_share(), page(&s));
        let rest_in = first.rest_in.expect("a stock beam outruns the radiators");
        assert_eq!(first.ready_in, None);

        // The sink fills by as much in the next half minute as the page says.
        run(&mut s, &beam, 30.0);
        let filled = (s.sink_share() - before) * 2.0;
        let said = first.filling - first.cooling - first.venting;
        assert!((filled - said).abs() < 0.01, "{said} of the sink a minute said, {filled} filled");
        assert!((0.7..0.85).contains(&first.filling), "about three quarters of a sink a minute: {}", first.filling);

        // The beam has to rest when the page said it would.
        let mut t = 30.0;
        while s.effects().cutter_power >= 1.0 {
            s.step(&beam, DT);
            t += DT;
        }
        assert!((t - rest_in).abs() < 2.0, "{rest_in} s said, {t:.0} s until the laser slowed");
        assert_eq!(page(&s).rest_in, None);

        // With the beam off the page counts down to when the sink is cool enough.
        run(&mut s, &Inputs::IDLE, 1.0);
        let ready_in = page(&s).ready_in.expect("a hot sink cools");
        run(&mut s, &Inputs::IDLE, ready_in);
        assert!((s.sink_share() - SINK_CAUTION).abs() < 0.01, "{ready_in} s left the sink at {}", s.sink_share());
        run(&mut s, &Inputs::IDLE, 1.0);
        assert_eq!((page(&s).rest_in, page(&s).ready_in), (None, None));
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
        assert!(s.optics.coverage[Deposit::Grit as usize] > CLEAN_WINDOW);
        let grit = s.optics.covered();
        assert_eq!(s.apply(SystemAction::Purge), Ok(Reply::Done));
        assert!(s.optics.covered() < grit * 0.25);

        // Film from nickel-iron shrugs a purge off.
        let mut s = systems();
        run(&mut s, &cutting(STOCK_BEAM, 25.0, Resource::Iron), 60.0);
        let film = s.optics.covered();
        s.apply(SystemAction::Purge).unwrap();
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
        assert_eq!(s.apply(SystemAction::IndexSlide), Err(SystemRefusal::LaserOn));

        run(&mut s, &Inputs::IDLE, 0.1);
        assert_eq!(s.apply(SystemAction::IndexSlide), Ok(Reply::Done));
        assert_eq!(s.apply(SystemAction::IndexSlide), Err(SystemRefusal::Busy));
        assert_eq!(s.effects().cutter_power, 0.0, "the laser is out while the carousel turns");

        run(&mut s, &Inputs::IDLE, INDEX_TIME + 0.1);
        assert_eq!(s.optics.covered(), 0.0);
        assert_eq!(s.optics.slides, Fit::STOCK.cover_slides - 1);
        assert_eq!(s.effects().cutter_power, 1.0);
    }

    #[test]
    fn ignored_film_heats_the_window_through_caution_and_warning_until_it_cracks() {
        let mut s = systems();
        let inputs = cutting(STOCK_BEAM, 15.0, Resource::Iron);
        let mut lights = vec![SystemStatus::Nominal];
        for _ in 0..(600.0 / DT) as usize {
            s.step(&inputs, DT);
            let light = status(&s, TugSystem::Optics);
            if lights.last() != Some(&light) {
                lights.push(light);
            }
        }
        assert_eq!(lights, [SystemStatus::Nominal, SystemStatus::Caution, SystemStatus::Warning, SystemStatus::Failed]);
        assert!(s.optics.cracked);
        assert_eq!(s.effects().cutter_power, 0.0, "out until the Meridian replaces the window");
    }

    #[test]
    fn a_short_flickers_first_then_trips_the_bus_until_isolated_and_rerouted() {
        let mut s = systems();
        let inputs = cutting(STOCK_BEAM, 40.0, Resource::Iron);
        run(&mut s, &inputs, 1.0);
        let steady = s.currents().0[Circuit::Pumps as usize];
        s.inject(FaultKind::Short { circuit: Circuit::Pumps, trips: 0 });

        // Symptoms: the pump current flickers, but nothing trips and nothing is lost.
        let mut peak: f64 = 0.0;
        for _ in 0..(SHORT_LEAD * 0.5 / DT) as usize {
            s.step(&inputs, DT);
            peak = peak.max(s.currents().0[Circuit::Pumps as usize]);
        }
        assert!(peak > steady * 1.3, "the pump current should flicker");
        assert!(s.power.main);
        assert_eq!(s.effects().cutter_power, 1.0);

        // Effects: the short goes hard and drops the whole bus.
        run(&mut s, &inputs, SHORT_LEAD);
        assert!(!s.power.main);
        assert_eq!(s.effects().cutter_power, 0.0);
        assert!(s.take_notices().contains(&SystemEvent::Tripped { circuit: None }));
        s.apply(SystemAction::SetMain { closed: true }).unwrap();
        s.step(&inputs, DT);
        assert!(!s.power.main, "re-closing with every load on trips it again");

        // Isolation: shed every load, close the main, bring loads back one at a time.
        for circuit in Circuit::ALL {
            s.apply(SystemAction::SetBreaker { circuit, closed: false }).unwrap();
        }
        s.apply(SystemAction::SetMain { closed: true }).unwrap();
        for circuit in [Circuit::Laser, Circuit::Sensors, Circuit::Jets, Circuit::LifeSupport] {
            s.apply(SystemAction::SetBreaker { circuit, closed: true }).unwrap();
            s.step(&inputs, DT);
            assert!(s.power.main, "{circuit:?} is clean");
        }

        // The pumps are the culprit. The spare harness bypasses the short, at reduced flow.
        assert_eq!(s.apply(SystemAction::Reroute { circuit: Circuit::Pumps }), Ok(Reply::Done));
        s.apply(SystemAction::SetBreaker { circuit: Circuit::Pumps, closed: true }).unwrap();
        run(&mut s, &inputs, 1.0);
        assert!(s.power.main);
        assert!((s.effects().cutter_power - SPARE_HARNESS_SHARE).abs() < 1e-9, "a slower loop caps the laser");
    }

    #[test]
    fn an_upstream_bus_fault_is_cured_only_by_the_b_side() {
        let mut s = systems();
        let inputs = cutting(STOCK_BEAM, 40.0, Resource::Iron);
        s.inject(FaultKind::BusFault);
        run(&mut s, &inputs, SHORT_LEAD * 0.5);
        let sag = s.currents().1;
        assert!(s.power.main && sag < BUS_VOLTAGE, "the bus sags before it fails");

        run(&mut s, &inputs, SHORT_LEAD);
        assert!(!s.power.main);
        // No single load is guilty: any one of them trips it.
        for circuit in Circuit::ALL {
            s.apply(SystemAction::SetBreaker { circuit, closed: false }).unwrap();
        }
        s.apply(SystemAction::SetMain { closed: true }).unwrap();
        s.apply(SystemAction::SetBreaker { circuit: Circuit::Sensors, closed: true }).unwrap();
        s.step(&inputs, DT);
        assert!(!s.power.main);

        s.apply(SystemAction::SetBus { bus: PowerBus::B }).unwrap();
        for circuit in Circuit::ALL {
            s.apply(SystemAction::SetBreaker { circuit, closed: true }).unwrap();
        }
        s.apply(SystemAction::SetMain { closed: true }).unwrap();
        run(&mut s, &inputs, 5.0);
        assert!(s.power.main);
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
        assert!(s.thermal.coolant < COOLANT_FULL - 3.0);
        assert_eq!(s.effects().cutter_power, 1.0);
        run(&mut s, &inputs, 240.0);
        assert!(s.effects().cutter_power < 1.0);

        // Closing valves one at a time finds the leaking panel by the coolant trend.
        let coolant_lost_with_panel_shut = |s: &mut ShipSystems, panel: u32| {
            s.apply(SystemAction::SetPanel { panel, open: false }).unwrap();
            let before = s.thermal.coolant;
            run(s, &inputs, 5.0);
            s.apply(SystemAction::SetPanel { panel, open: true }).unwrap();
            before - s.thermal.coolant
        };
        assert!(coolant_lost_with_panel_shut(&mut s, 0) > 0.1);
        assert_eq!(coolant_lost_with_panel_shut(&mut s, 1), 0.0);
        s.apply(SystemAction::SetPanel { panel: 1, open: false }).unwrap();
        let isolated = s.effects().cutter_power;
        run(&mut s, &inputs, 10.0);
        assert_eq!(s.effects().cutter_power, isolated, "isolated, it gets no worse");

        // A worn pump: flow sags over minutes; pump B restores it.
        let mut s = systems();
        s.inject(FaultKind::PumpWear);
        run(&mut s, &inputs, 120.0);
        let flow = s.loop_flow();
        assert!(flow < 0.8 && s.effects().cutter_power == flow);
        s.apply(SystemAction::SetPump { pump: CoolantPump::B }).unwrap();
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
        assert_eq!(status(&s, TugSystem::Hull), SystemStatus::Failed);
    }

    #[test]
    fn hatches_find_the_zone_the_probe_finds_the_panel_and_patches_seal_it() {
        let mut s = systems();
        s.inject(FaultKind::hole(2, 4, 0.003));
        run(&mut s, &Inputs::IDLE, 10.0);
        assert_eq!(status(&s, TugSystem::Hull), SystemStatus::Caution, "make-up flow shows the leak");
        assert!((s.hull.pressure(0) - CABIN_PRESSURE).abs() < 10.0, "while the regulator holds pressure");

        // Shut both hatches: the regulator only feeds the cockpit, so its flow
        // stopping says the leak is aft, and the tunnel is the zone dropping.
        s.apply(SystemAction::SetHatch { hatch: 0, open: false }).unwrap();
        s.apply(SystemAction::SetHatch { hatch: 1, open: false }).unwrap();
        run(&mut s, &Inputs::IDLE, 30.0);
        assert!(s.hull.makeup_flow < 1e-6);
        assert!(s.hull.pressure(2) < s.hull.pressure(1) - 100.0);

        // Sweep the tunnel: the signal peaks on the leaking panel.
        let signal = |s: &mut ShipSystems, zone: u32, panel: u32| match s.apply(SystemAction::Probe { zone, panel }) {
            Ok(Reply::Signal(signal)) => signal,
            other => panic!("probe answered {other:?}"),
        };
        let sweep: Vec<f64> = (0..PANELS_PER_ZONE).map(|panel| signal(&mut s, 2, panel as u32)).collect();
        let loudest = (0..PANELS_PER_ZONE).max_by(|&a, &b| sweep[a].total_cmp(&sweep[b])).unwrap();
        assert_eq!(loudest, 4, "sweep {sweep:?}");
        assert_eq!(signal(&mut s, 1, 4), 0.0, "the cabin is quiet");
        assert_eq!(s.apply(SystemAction::Probe { zone: 3, panel: 0 }), Err(SystemRefusal::NoSuchPart));

        // Kapton cuts the leak to a fifth; epoxy seals it once cured.
        let drop_over = |s: &mut ShipSystems, seconds: f64| {
            let before = s.hull.pressure(2);
            run(s, &Inputs::IDLE, seconds);
            before - s.hull.pressure(2)
        };
        let bare = drop_over(&mut s, 5.0);
        s.apply(SystemAction::Patch { zone: 2, panel: 4, patch: HullPatch::Kapton }).unwrap();
        let taped = drop_over(&mut s, 5.0);
        assert!((taped / bare - KAPTON_SHARE).abs() < 0.02, "Kapton left {:.2} of the leak", taped / bare);
        s.apply(SystemAction::Patch { zone: 2, panel: 4, patch: HullPatch::Epoxy }).unwrap();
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
        let temps: [f64; JETS] = std::array::from_fn(|j| s.jet_temp(j));
        assert!(temps[2] > temps[0] + 20.0, "the failing jet reads hot: {temps:?}");
        assert_eq!(s.effects().stuck_jet, None);
        assert_eq!(s.effects().thrust, 1.0);

        run(&mut s, &inputs, JET_LEAD);
        assert_eq!(s.effects().stuck_jet, Some(DVec3::Y * STUCK_JET_ACCEL));
        assert_eq!(status(&s, TugSystem::Jets), SystemStatus::Warning);

        s.apply(SystemAction::SetJet { jet: 2, enabled: false }).unwrap();
        assert_eq!(s.effects().stuck_jet, None);
        assert!(s.effects().thrust < 1.0, "one jet down");
    }

    #[test]
    fn a_jet_that_no_longer_fires_cools_so_the_hottest_jet_is_always_the_stuck_one() {
        let mut s = systems();
        let inputs = Inputs { jet_duty: 0.3, ..Inputs::IDLE };
        let hottest = |s: &ShipSystems| (0..JETS).max_by(|&a, &b| s.jet_temp(a).total_cmp(&s.jet_temp(b))).unwrap();
        s.inject(FaultKind::Jet { jet: 2, stuck_on: false });
        run(&mut s, &inputs, JET_LEAD * 0.9);
        assert_eq!(hottest(&s), 2, "the lead shows which jet is failing");
        run(&mut s, &inputs, 5.0);
        s.inject(FaultKind::Jet { jet: 4, stuck_on: true });
        run(&mut s, &inputs, JET_LEAD + 1.0);
        assert!(s.effects().stuck_jet.is_some());
        assert_eq!(hottest(&s), 4);
        s.apply(SystemAction::SetJet { jet: 4, enabled: false }).unwrap();
        run(&mut s, &inputs, JET_LEAD + 1.0);
        assert!((s.jet_temp(4) - s.jet_temp(0)).abs() < 1.0, "a jet switched off cools like the rest");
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
            (s.faults.clone(), TugSystem::ALL.map(|system| s.page(system)))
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
        let mut stores = RepairStock::NONE;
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
        assert_eq!(s.lights(), [SystemStatus::Nominal; TugSystem::COUNT]);
        let e = s.effects();
        assert_eq!((e.cutter_power, e.transmission, e.thrust, e.helmet), (1.0, 1.0, 1.0, false));
        assert_eq!(s.optics.slides, Fit::STOCK.cover_slides);
        assert_eq!((s.sink_share(), s.wear), (0.0, 0.0));
    }

    #[test]
    fn a_typical_turnaround_restocks_and_fixes_one_job_at_a_time_in_30_to_60_s() {
        // A sortie on PGM ore: two purges, a slide change, more cutting, the
        // vent opened for a while, and a hole taped over.
        let mut s = systems();
        let ore = cutting(STOCK_BEAM, 25.0, Resource::Platinum);
        run(&mut s, &ore, 60.0);
        s.apply(SystemAction::Purge).unwrap();
        run(&mut s, &Inputs::IDLE, PURGE_TIME + 0.1);
        s.apply(SystemAction::Purge).unwrap();
        run(&mut s, &Inputs::IDLE, PURGE_TIME + 0.1);
        s.apply(SystemAction::IndexSlide).unwrap();
        run(&mut s, &Inputs::IDLE, INDEX_TIME + 0.1);
        run(&mut s, &ore, 30.0);
        s.apply(SystemAction::SetVent { open: true }).unwrap();
        run(&mut s, &ore, 5.0);
        s.apply(SystemAction::SetVent { open: false }).unwrap();
        s.inject(FaultKind::hole(1, 2, 0.002));
        run(&mut s, &Inputs::IDLE, 20.0);
        s.apply(SystemAction::Patch { zone: 1, panel: 2, patch: HullPatch::Kapton }).unwrap();
        let hot = s.sink_share();
        assert!(hot > 0.0);

        let mut stores = RepairStock { nickel_iron: 10.0, ..RepairStock::NONE };
        let mut report = serve(&mut s, &mut stores, 12.0);
        assert_eq!(report.done, [BayJob::TopUpLoop], "the loop first");
        assert_eq!(s.thermal.feedwater, FEEDWATER_FULL);
        assert!(s.optics.purge_charges < PURGE_CHARGES, "the optics are still to come");
        assert!(s.sink_share() < hot, "the bay chills the sink throughout");
        let bay = s.bay.clone().unwrap();
        assert_eq!(bay.job.map(|(job, _)| job), Some(BayJob::RestockHull));
        assert_eq!(bay.queue, [BayJob::RestockOptics, BayJob::CleanWindow, BayJob::PlateHole { zone: 1, panel: 2 }]);

        let mut t = 12.0;
        while !s.turned_around() {
            let tick = s.service(DT, &mut stores);
            report.done.extend(tick.done);
            report.spent.add(tick.spent);
            t += DT;
        }
        assert!((30.0..=60.0).contains(&t), "turned around in {t:.0} s");
        assert_eq!(
            report.spent,
            RepairStock { nickel_iron: PLATE_IRON, ..RepairStock::NONE },
            "plate over the taped hole"
        );
        assert_eq!(stores.nickel_iron, 10.0 - PLATE_IRON);
        assert!(s.faults.is_empty());
        assert_eq!((s.optics.slides, s.optics.purge_charges), (Fit::STOCK.cover_slides, PURGE_CHARGES));
        assert_eq!(s.transmission(), 1.0);
        assert_eq!(s.hull.kapton, KAPTON_STOCK);

        // Leaving abandons nothing that's done, and the board goes.
        s.step(&Inputs::IDLE, DT);
        assert_eq!(s.bay, None);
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
        let mut stores = RepairStock::NONE;
        let report = serve(&mut s, &mut stores, 120.0);
        assert!(s.turned_around());
        assert_eq!(report.done, [BayJob::TopUpLoop, BayJob::Lineup]);
        assert_eq!(report.spent, RepairStock::NONE);
        assert_eq!(
            report.held,
            [
                BayJob::ReplaceCircuit { circuit: Circuit::Sensors },
                BayJob::ReplacePanel { panel: 2 },
                BayJob::ReplaceWindow
            ]
        );
        assert!(s.power.main && !s.thermal.panels_open[2]);
        assert_eq!(s.effects().cutter_power, 0.0, "no crystal, no window");
        assert_eq!(s.effects().sensor_range, SENSOR_BACKUP);

        // Short of nickel-iron, the panel waits while the spares are fitted.
        let mut stores = RepairStock { nickel_iron: PANEL_IRON - 1.0, laser_crystals: 1, electronics: 1 };
        let report = serve(&mut s, &mut stores, 60.0);
        assert_eq!(report.done, [BayJob::ReplaceCircuit { circuit: Circuit::Sensors }, BayJob::ReplaceWindow]);
        assert_eq!(report.held, [BayJob::ReplacePanel { panel: 2 }]);
        assert_eq!(stores, RepairStock { nickel_iron: PANEL_IRON - 1.0, ..RepairStock::NONE });
        assert_eq!((s.effects().cutter_power, s.effects().sensor_range), (1.0, 1.0));

        stores.nickel_iron = 10.0;
        let report = serve(&mut s, &mut stores, 30.0);
        assert_eq!(report.done, [BayJob::ReplacePanel { panel: 2 }]);
        assert_eq!(report.spent, RepairStock { nickel_iron: PANEL_IRON, ..RepairStock::NONE });
        assert!(report.held.is_empty() && s.faults.is_empty());
        assert!(s.thermal.panels_open[2]);
    }

    #[test]
    fn heavy_repairs_and_wear_wait_for_an_overhaul() {
        let mut s = systems();
        s.inject(FaultKind::BusFault);
        s.apply(SystemAction::SetBus { bus: PowerBus::B }).unwrap();
        s.wear = 0.8;
        run(&mut s, &Inputs::IDLE, SHORT_LEAD + 5.0);
        assert_eq!(s.effects().cutter_power, BUS_B_SHARE);

        // A turnaround with everything in stock still can't touch bus A.
        let mut stores = STOCKED;
        let report = serve(&mut s, &mut stores, 120.0);
        assert!(s.turned_around());
        assert_eq!(report.held, [BayJob::RepairBus]);
        assert_eq!(s.effects().cutter_power, BUS_B_SHARE, "still on the B side");
        assert_eq!(s.wear, 0.8);

        // An overhaul resets wear whatever the parts, but bus A needs electronics.
        let report = s.overhaul(&mut RepairStock::default());
        assert_eq!(report.held, [BayJob::RepairBus]);
        assert_eq!(s.wear, 0.0);
        let report = s.overhaul(&mut stores);
        assert_eq!(report.done, [BayJob::RepairBus]);
        assert_eq!(report.spent, RepairStock { electronics: 1, ..RepairStock::NONE });
        assert_eq!(s.power.bus, PowerBus::A);
        assert_eq!(s.effects().cutter_power, 1.0);
    }

    #[test]
    fn an_overhaul_leaves_the_tape_on_a_hole_it_cannot_plate() {
        let tape = SystemAction::Patch { zone: 1, panel: 2, patch: HullPatch::Kapton };
        let mut s = systems();
        s.inject(FaultKind::hole(1, 2, 0.003));
        s.apply(tape).unwrap();
        s.apply(SystemAction::Patch { zone: 0, panel: 4, patch: HullPatch::Kapton }).unwrap();
        let report = s.overhaul(&mut RepairStock { nickel_iron: PLATE_IRON / 2.0, ..RepairStock::NONE });
        assert_eq!(report.held, [BayJob::PlateHole { zone: 1, panel: 2 }]);
        let SystemPage::Hull(page) = s.page(TugSystem::Hull) else { unreachable!() };
        let taped: Vec<(u32, u32)> = page.patches.iter().map(|p| (p.zone, p.panel)).collect();
        assert_eq!(taped, [(1, 2)], "the tape on a sound panel comes off");
        assert_eq!(s.apply(tape), Err(SystemRefusal::AlreadyPatched), "a second strip would be wasted");

        s.overhaul(&mut RepairStock { nickel_iron: PLATE_IRON, ..RepairStock::NONE });
        assert!(s.hull.patches.is_empty() && s.faults.is_empty());
    }

    #[test]
    fn the_bay_refuses_to_reroute_a_healthy_circuit() {
        let mut s = systems();
        s.inject(FaultKind::short(Circuit::Jets));
        let mut stores = STOCKED;
        s.service(DT, &mut stores);
        for circuit in [Circuit::Sensors, Circuit::Jets] {
            s.apply(SystemAction::SetBreaker { circuit, closed: false }).unwrap();
        }
        assert_eq!(s.apply(SystemAction::Reroute { circuit: Circuit::Sensors }), Err(SystemRefusal::Busy));
        assert!(s.apply(SystemAction::Reroute { circuit: Circuit::Jets }).is_ok(), "rerouting mends a short");
        serve(&mut s, &mut stores, 120.0);
        assert!(s.faults.is_empty());
        assert_eq!(stores, STOCKED, "the bay was rewiring the short already, which takes no parts");

        // Out in the field a crew may guess wrong.
        run(&mut s, &Inputs::IDLE, DT);
        s.apply(SystemAction::SetBreaker { circuit: Circuit::Sensors, closed: false }).unwrap();
        assert!(s.apply(SystemAction::Reroute { circuit: Circuit::Sensors }).is_ok());
    }

    #[test]
    fn a_solo_crew_gets_a_hint_after_a_minute_and_a_pair_never_does() {
        let solo = Inputs { crew: Crew::Solo, ..Inputs::IDLE };
        let mut s = systems();
        s.inject(FaultKind::RadiatorLeak { panel: 2 });
        run(&mut s, &solo, HINT_AFTER - 1.0);
        assert_eq!(s.hint(), None, "not yet");
        run(&mut s, &solo, 2.0);
        assert_eq!(s.hint(), Some(SystemHint::RadiatorPanel { panel: 2 }));
        // The player still does the fix, and the hint goes.
        s.apply(SystemAction::SetPanel { panel: 2, open: false }).unwrap();
        assert_eq!(s.hint(), None);

        // For a hole, the zone: the probe still has to find the panel.
        let mut s = systems();
        s.inject(FaultKind::hole(1, 4, 0.002));
        run(&mut s, &solo, HINT_AFTER + 1.0);
        assert_eq!(s.hint(), Some(SystemHint::Zone { zone: 1 }));
        s.service(DT, &mut RepairStock::default());
        assert_eq!(s.hint(), None, "the bay has it");

        let mut s = systems();
        s.inject(FaultKind::RadiatorLeak { panel: 2 });
        run(&mut s, &Inputs { crew: Crew::Pair, ..Inputs::IDLE }, 300.0);
        assert_eq!(s.hint(), None);
    }

    #[test]
    fn the_stage_1_script_runs_in_order_each_fault_waiting_for_the_last() {
        let mut s = ShipSystems::new(7, Fit::STOCK, Director::Scripted(STAGE_1_SCRIPT.to_vec()));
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
        assert_eq!(kinds(&s), [FaultKind::Splash { deposit: Deposit::Grit }]);
        assert_eq!(s.scripted(), Some(Scripted::DirtyOptics(Deposit::Grit)));
        assert_eq!(status(&s, TugSystem::Optics), SystemStatus::Caution);

        // The next waits until it's dealt with, however long they cut.
        run(&mut s, &cut, 120.0);
        assert_eq!(s.faults.len(), 1);
        s.apply(SystemAction::Purge).unwrap();
        s.step(&cut, DT);
        assert!(s.faults.is_empty());
        assert_eq!(s.scripted(), None);

        // A tripped breaker on 30 s more beam.
        run(&mut s, &cut, 29.0);
        assert!(s.faults.is_empty());
        run(&mut s, &cut, 1.0 + SPIKE_LEAD + 0.5);
        assert!(!s.power.breakers[Circuit::Laser as usize]);
        assert!(s.take_notices().contains(&SystemEvent::Tripped { circuit: Some(Circuit::Laser) }));
        assert_eq!(s.scripted(), Some(Scripted::TrippedBreaker));

        // Nothing more until the breaker is closed again.
        run(&mut s, &coast, 300.0);
        assert!(s.faults.is_empty());
        s.apply(SystemAction::SetBreaker { circuit: Circuit::Laser, closed: true }).unwrap();

        // Then a slow leak, a minute later.
        run(&mut s, &coast, 59.0);
        assert!(s.faults.is_empty());
        run(&mut s, &coast, 2.0);
        assert!(matches!(kinds(&s).as_slice(), [FaultKind::HullLeak { zone: 2, panel: 3, .. }]));
        assert_eq!(s.scripted(), Some(Scripted::SlowLeak { zone: 2, panel: 3 }));
        assert_eq!(status(&s, TugSystem::Hull), SystemStatus::Caution);

        // Patched, the script is done, and stage 1 has no random faults.
        s.apply(SystemAction::Patch { zone: 2, panel: 3, patch: HullPatch::Kapton }).unwrap();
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

    /// Every kind of fault, with sites that differ from one another.
    fn every_fault() -> Vec<FaultKind> {
        let mut faults: Vec<FaultKind> = Circuit::ALL.into_iter().map(FaultKind::short).collect();
        faults.extend(Deposit::ALL.map(|deposit| FaultKind::Splash { deposit }));
        faults.extend([
            FaultKind::Spike { onset: STOCK_BEAM },
            FaultKind::BusFault,
            FaultKind::RadiatorLeak { panel: 0 },
            FaultKind::RadiatorLeak { panel: 2 },
            FaultKind::PumpWear,
            FaultKind::hole(0, 5, DEEP_HOLE.0),
            FaultKind::hole(1, 0, DEEP_HOLE.1),
            FaultKind::hole(2, 3, HOLE.0),
            FaultKind::Jet { jet: 1, stuck_on: false },
            FaultKind::Jet { jet: 4, stuck_on: true },
        ]);
        faults
    }

    /// A tug that cuts steadily, on its own or with someone at its panels.
    struct Bench {
        systems: ShipSystems,
        hold: bool,
        elapsed: f64,
    }

    impl Bench {
        fn new(faults: &[FaultKind]) -> Self {
            let mut systems = systems();
            for &fault in faults {
                systems.inject(fault);
            }
            Bench { systems, hold: false, elapsed: 0.0 }
        }
    }

    impl Panels for Bench {
        fn alerts(&self) -> Vec<SystemAlert> {
            self.systems.alerts()
        }

        fn switches(&self) -> SwitchStates {
            self.systems.switches()
        }

        fn page(&mut self, system: TugSystem) -> SystemPage {
            self.systems.page(system)
        }

        fn act(&mut self, action: SystemAction) -> bool {
            self.systems.apply(action).is_ok()
        }

        fn probe(&mut self, zone: u32, panel: u32) -> f64 {
            match self.systems.apply(SystemAction::Probe { zone, panel }) {
                Ok(Reply::Signal(signal)) => signal,
                other => panic!("probe answered {other:?}"),
            }
        }

        fn hold_fire(&mut self, hold: bool) {
            self.hold = hold;
        }

        fn wait(&mut self, seconds: f64) {
            for _ in 0..(seconds / DT).round() as usize {
                let beam = STOCK_BEAM * self.systems.effects().cutter_power;
                let cut = Inputs { waste_heat: 0.0, ..cutting(beam, 60.0, Resource::Ice) };
                let inputs = if self.hold || beam <= 0.0 { Inputs::IDLE } else { cut };
                self.systems.step(&Inputs { crew: Crew::Solo, ..inputs }, DT);
                self.elapsed += DT;
            }
        }
    }

    /// Lets the bot loose until nothing needs work for a while. Returns the
    /// seconds from the faults' start to the last repair.
    fn repair(bench: &mut Bench) -> f64 {
        let mut last = 0.0;
        while bench.elapsed < 1_200.0 && bench.elapsed - last < 200.0 {
            if tend(bench) {
                last = bench.elapsed;
            } else {
                bench.wait(1.0);
            }
        }
        last
    }

    #[test]
    fn no_fault_or_pair_of_faults_is_beyond_a_lone_crew_with_what_is_aboard() {
        let faults = every_fault();
        let mut together: Vec<Vec<FaultKind>> = faults.iter().map(|&fault| vec![fault]).collect();
        for (i, &a) in faults.iter().enumerate() {
            together.extend(faults[i + 1..].iter().map(|&b| vec![a, b]));
        }
        for faults in together {
            let mut bench = Bench::new(&faults);
            let took = repair(&mut bench);
            let s = &bench.systems;
            assert!(s.faults().iter().all(|&(_, contained)| contained), "{faults:?} left {:?}", s.faults());
            let (e, switches) = (s.effects(), s.switches());
            assert!(e.cutter_power >= 0.5, "{faults:?} left the cutter at {:.2}", e.cutter_power);
            assert!(e.thrust >= 0.75 && e.stuck_jet.is_none(), "{faults:?} left {e:?}");
            assert!(switches.main && !e.helmet && !s.power.burnt.contains(&true), "{faults:?} left {switches:?}");
            assert!(took < 600.0, "{faults:?} took {took:.0} s");
        }
    }

    #[test]
    fn the_director_only_plants_faults_a_crew_can_answer_with_what_is_left() {
        let make = |s: &mut ShipSystems, cause: Cause| {
            (0..200).filter_map(|_| s.make_fault(cause, None, false, true, true)).collect::<Vec<_>>()
        };

        // A hole needs a patch aboard for it, on a panel nobody has patched.
        let mut s = systems();
        s.apply(SystemAction::Patch { zone: 1, panel: 1, patch: HullPatch::Epoxy }).unwrap();
        let holes = make(&mut s, Cause::HullLeak);
        assert!(!holes.is_empty());
        assert!(!holes.iter().any(|k| matches!(k, FaultKind::HullLeak { zone: 1, panel: 1, .. })));
        (s.hull.kapton, s.hull.epoxy) = (1, 0);
        s.inject(FaultKind::hole(0, 0, 0.002));
        assert!(make(&mut s, Cause::HullLeak).is_empty(), "the last patch is spoken for");
        s.apply(SystemAction::Patch { zone: 0, panel: 0, patch: HullPatch::Kapton }).unwrap();
        assert!(make(&mut s, Cause::HullLeak).is_empty(), "no patches left");
        s.hull.kapton = 1;
        s.apply(SystemAction::SetBreaker { circuit: Circuit::LifeSupport, closed: false }).unwrap();
        assert!(make(&mut s, Cause::HullLeak).is_empty(), "no regulator to show the flow");

        // A splash needs its remedy aboard: a slide for film, purge gas for grit. Warming takes no supplies.
        let splash = |s: &mut ShipSystems, deposit: Deposit| {
            s.make_fault(Cause::Splash, Some(deposit), false, true, true).is_some()
        };
        let mut s = systems();
        assert!(Deposit::ALL.into_iter().all(|deposit| splash(&mut s, deposit)));
        s.optics.slides = 0;
        assert!(!splash(&mut s, Deposit::Film) && splash(&mut s, Deposit::Grit) && splash(&mut s, Deposit::Frost));
        (s.optics.slides, s.optics.purge_charges) = (1, 0);
        assert!(splash(&mut s, Deposit::Film) && !splash(&mut s, Deposit::Grit) && splash(&mut s, Deposit::Frost));

        // A radiator panel can go only while another is left to carry the heat.
        let mut s = systems();
        s.apply(SystemAction::SetPanel { panel: 0, open: false }).unwrap();
        assert!(!make(&mut s, Cause::RadiatorLeak).is_empty());
        s.apply(SystemAction::SetPanel { panel: 1, open: false }).unwrap();
        assert!(make(&mut s, Cause::RadiatorLeak).is_empty());

        // A tug keeps most of its jets.
        let mut s = systems();
        s.apply(SystemAction::SetJet { jet: 0, enabled: false }).unwrap();
        assert!(!make(&mut s, Cause::Jet).is_empty());
        s.apply(SystemAction::SetJet { jet: 1, enabled: false }).unwrap();
        assert!(make(&mut s, Cause::Jet).is_empty());

        // A spare harness is spent once, so its circuit doesn't short again. Pump B never wears.
        let mut s = systems();
        s.apply(SystemAction::SetBreaker { circuit: Circuit::Pumps, closed: false }).unwrap();
        s.apply(SystemAction::Reroute { circuit: Circuit::Pumps }).unwrap();
        let shorts = make(&mut s, Cause::Short);
        assert!(!shorts.is_empty() && !shorts.contains(&FaultKind::short(Circuit::Pumps)));
        s.apply(SystemAction::SetPump { pump: CoolantPump::B }).unwrap();
        assert!(make(&mut s, Cause::PumpWear).is_empty());
    }

    #[test]
    fn a_newcomer_aboard_holds_the_director_off_until_they_have_learnt_the_tug() {
        let mut s = systems();
        let heavy = Inputs { debris_flux: TYPICAL_DEBRIS * 20.0, ..working(Crew::Pair) };
        run(&mut s, &Inputs { practice: OPENING_GRACE - 1.0, ..heavy }, 1_200.0);
        assert!(s.faults.is_empty());
        run(&mut s, &heavy, 600.0);
        assert!(!s.faults.is_empty());
    }

    #[test]
    fn no_fault_comes_while_everyone_aboard_is_idle() {
        let mut s = systems();
        let heavy = Inputs { debris_flux: TYPICAL_DEBRIS * 20.0, ..working(Crew::Pair) };
        run(&mut s, &Inputs { crew: Crew::Idle, ..heavy }, 1_800.0);
        assert!(s.faults.is_empty() && s.hint().is_none());
        assert!(s.wear > 0.0, "the tug runs on");
        run(&mut s, &heavy, 600.0);
        assert!(!s.faults.is_empty());
    }

    #[test]
    fn a_tug_left_empty_gets_no_worse_and_finishes_what_its_crew_began() {
        let mut s = systems();
        run(&mut s, &cutting(STOCK_BEAM, 40.0, Resource::Iron), 30.0);
        for fault in
            [FaultKind::hole(1, 2, 0.006), FaultKind::RadiatorLeak { panel: 1 }, FaultKind::short(Circuit::Jets)]
        {
            s.inject(fault);
        }
        s.apply(SystemAction::Patch { zone: 0, panel: 0, patch: HullPatch::Epoxy }).unwrap();
        run(&mut s, &Inputs::IDLE, 0.1);
        s.apply(SystemAction::IndexSlide).unwrap();
        let (air, coolant, heat) = (s.hull.air, s.thermal.coolant, s.thermal.heat);
        for _ in 0..(600.0 / DT) as usize {
            s.rest(DT);
        }
        assert_eq!((s.hull.air, s.thermal.coolant), (air, coolant));
        assert!(s.power.main, "a chafed wire waits for someone to notice");
        assert!(s.faults.iter().all(|f| f.age < 1.0));
        assert!(s.thermal.heat < heat && s.optics.work.is_none() && s.optics.covered() == 0.0);
        assert_eq!(s.hull.patches[0].curing, None, "the epoxy cured");
    }

    #[test]
    fn the_window_does_one_job_at_a_time_and_a_low_beam_clears_frost() {
        let mut s = systems();
        s.inject(FaultKind::Splash { deposit: Deposit::Frost });
        assert_eq!(s.apply(SystemAction::WarmWindow), Ok(Reply::Done));
        assert_eq!(s.apply(SystemAction::Purge), Err(SystemRefusal::Busy));
        assert_eq!(s.apply(SystemAction::IndexSlide), Err(SystemRefusal::Busy));
        assert_eq!(s.effects().cutter_power, WARM_OFF_POWER / STOCK_BEAM, "the cut slows while the window warms");
        run(&mut s, &Inputs::IDLE, WARM_TIME + 0.1);
        assert_eq!(s.effects().cutter_power, 1.0);
        assert!(s.faults.is_empty() && s.transmission() > 0.95);

        // Warming takes the laser's power, and stops without it.
        s.apply(SystemAction::WarmWindow).unwrap();
        s.apply(SystemAction::SetBreaker { circuit: Circuit::Laser, closed: false }).unwrap();
        run(&mut s, &Inputs::IDLE, 0.1);
        assert!(s.optics.work.is_none());
        assert_eq!(s.apply(SystemAction::WarmWindow), Err(SystemRefusal::NoPower));

        // Two people pressing Purge at once spend one charge.
        assert_eq!(s.apply(SystemAction::Purge), Ok(Reply::Done));
        assert_eq!(s.apply(SystemAction::Purge), Err(SystemRefusal::Busy));
        assert_eq!(s.optics.purge_charges, PURGE_CHARGES - 1);
    }

    #[test]
    fn a_patch_shows_on_its_panel_whether_or_not_there_was_a_hole() {
        let mut s = systems();
        s.inject(FaultKind::hole(2, 4, 0.004));
        let patch = |panel, patch| SystemAction::Patch { zone: 2, panel, patch };
        // One on the hole, one beside it: nothing on the page tells them apart.
        s.apply(patch(4, HullPatch::Epoxy)).unwrap();
        s.apply(patch(1, HullPatch::Epoxy)).unwrap();
        let SystemPage::Hull(page) = s.page(TugSystem::Hull) else { panic!() };
        let [a, b] = page.patches[..] else { panic!("{:?}", page.patches) };
        assert_eq!(PatchState { panel: 1, ..a }, b);
        assert_eq!(s.apply(patch(4, HullPatch::Kapton)), Err(SystemRefusal::AlreadyPatched));
        assert_eq!(s.apply(patch(1, HullPatch::Kapton)), Err(SystemRefusal::AlreadyPatched));
        // Tape can be sealed over, but not taped again.
        s.apply(patch(0, HullPatch::Kapton)).unwrap();
        assert_eq!(s.apply(patch(0, HullPatch::Kapton)), Err(SystemRefusal::AlreadyPatched));
        assert_eq!(s.apply(patch(0, HullPatch::Epoxy)), Err(SystemRefusal::NoneLeft));

        // The bay restocks, and takes the old patches off with the holes sealed.
        run(&mut s, &Inputs::IDLE, EPOXY_CURE + 1.0);
        serve(&mut s, &mut RepairStock::default(), 40.0);
        assert!(s.hull.patches.is_empty() && s.faults.is_empty());
    }

    #[test]
    fn a_known_workaround_reads_as_an_advisory_and_a_trip_as_a_caution() {
        let mut s = systems();
        let laser = |closed| SystemAction::SetBreaker { circuit: Circuit::Laser, closed };
        s.apply(laser(false)).unwrap();
        s.apply(SystemAction::SetPanel { panel: 0, open: false }).unwrap();
        s.apply(SystemAction::SetPump { pump: CoolantPump::B }).unwrap();
        run(&mut s, &Inputs::IDLE, 1.0);
        assert!(s.alerts().iter().all(|a| a.status == SystemStatus::Advisory), "{:?}", s.alerts());

        s.apply(laser(true)).unwrap();
        s.inject(FaultKind::Spike { onset: STOCK_BEAM });
        let cut = Inputs { waste_heat: 0.0, ..cutting(STOCK_BEAM, 60.0, Resource::Ice) };
        run(&mut s, &cut, 1.0);
        assert_eq!(s.alerts()[0].symptom, Symptom::CurrentHigh, "time to ease the beam off");
        run(&mut s, &cut, SPIKE_LEAD);
        let tripped =
            SystemAlert { system: TugSystem::Power, status: SystemStatus::Caution, symptom: Symptom::BreakerOpen };
        assert!(s.alerts().contains(&tripped));

        // Easing off in time saves the breaker.
        s.apply(laser(true)).unwrap();
        s.inject(FaultKind::Spike { onset: STOCK_BEAM });
        run(&mut s, &cut, 2.0);
        run(&mut s, &Inputs::IDLE, SPIKE_LEAD);
        assert!(s.power.breakers[Circuit::Laser as usize] && s.faults.is_empty());
    }

    #[test]
    fn a_drill_reads_its_faults_and_refuses_what_it_does_not_know() {
        let Ok(Director::Scripted(steps)) = Director::drill("grit, spike,short:lifeSupport,leak:2:5,jet-stuck:0")
        else {
            panic!("a good drill");
        };
        let faults: Vec<Scripted> = steps.iter().map(|step| step.fault).collect();
        assert_eq!(
            faults,
            [
                Scripted::DirtyOptics(Deposit::Grit),
                Scripted::TrippedBreaker,
                Scripted::Short(Circuit::LifeSupport),
                Scripted::SlowLeak { zone: 2, panel: 5 },
                Scripted::Jet { jet: 0, stuck_on: true },
            ]
        );
        assert_eq!(Director::drill("stage1"), Ok(Director::Scripted(STAGE_1_SCRIPT.to_vec())));
        for bad in ["", "gremlins", "leak:3:0", "leak:1", "radiator:3", "jet-off:6", "bus:1", "short:kettle"] {
            assert!(Director::drill(bad).is_err(), "{bad:?}");
        }
    }
}
