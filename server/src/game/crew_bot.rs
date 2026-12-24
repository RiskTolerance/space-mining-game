//! A crew member for tests, who repairs a tug from what a player is shown and
//! nothing else: the alerts, the panel they open and what their probe hears.
//! The bot works at a person's pace, so what a repair costs in time can be
//! measured. `maintenance.rs` sets the bot on a bare tug, and `world/upkeep.rs`
//! on a tug in the world through the players' messages.

use crate::protocol::{
    Circuit, CoolantPump, HullPage, HullPatch, JetsPage, OpticsPage, PowerBus, SwitchStates, Symptom, SystemAction,
    SystemAlert, SystemPage, SystemStatus, ThermalPage, TugSystem,
};

/// Seconds to press a switch, to take in a panel just opened, and to watch a
/// gauge long enough to see it move.
const PRESS: f64 = 0.8;
const READ: f64 = 3.0;
const WATCH: f64 = 4.0;

/// What a player can see and do at a tug's panels.
pub trait Panels {
    fn alerts(&self) -> Vec<SystemAlert>;
    fn switches(&self) -> SwitchStates;
    /// Opens a panel, or reads the one that's open.
    fn page(&mut self, system: TugSystem) -> SystemPage;
    /// Does one thing at the open panel. Returns whether the tug could.
    fn act(&mut self, action: SystemAction) -> bool;
    fn probe(&mut self, zone: u32, panel: u32) -> f64;
    /// Stops the beam, or lets the auto-cutter have it back.
    fn hold_fire(&mut self, hold: bool);
    /// Lets time pass, with whatever else is going on in the tug.
    fn wait(&mut self, seconds: f64);
}

/// Works on the worst thing the alerts ask for. Returns whether there was anything.
pub fn tend(tug: &mut impl Panels) -> bool {
    let Some(symptom) = tug.alerts().into_iter().find_map(|alert| needs_work(tug, alert)) else { return false };
    match symptom {
        Symptom::MainOpen => trace_short(tug),
        Symptom::BreakerOpen => {
            read(tug, TugSystem::Power);
            close_breakers(tug);
        }
        Symptom::WindowHot | Symptom::BeamDim => clean_window(tug),
        Symptom::CoolantLow | Symptom::FlowLow => trace_coolant(tug),
        Symptom::SinkHot | Symptom::SinkFull => vent(tug),
        Symptom::MakeupFlowing | Symptom::PressureLow => hunt_leak(tug),
        Symptom::JetStuck => {
            let JetsPage { temps, .. } = jets(tug);
            let hottest = (0..temps.len()).max_by(|&a, &b| temps[a].total_cmp(&temps[b])).unwrap();
            press(tug, SystemAction::SetJet { jet: hottest as u32, enabled: false });
        }
        _ => unreachable!("needs_work lets nothing else through"),
    }
    true
}

/// The alert's symptom, if someone aboard can do something about it now.
fn needs_work(tug: &impl Panels, alert: SystemAlert) -> Option<Symptom> {
    let switches = tug.switches();
    let fixable = match alert.symptom {
        Symptom::MainOpen | Symptom::JetStuck => true,
        Symptom::BreakerOpen => alert.status == SystemStatus::Caution,
        Symptom::WindowHot | Symptom::BeamDim => true,
        Symptom::CoolantLow => alert.status == SystemStatus::Caution,
        Symptom::FlowLow => switches.pump == CoolantPump::A,
        Symptom::SinkHot => alert.status >= SystemStatus::Warning && !switches.vent,
        Symptom::SinkFull => !switches.vent,
        Symptom::MakeupFlowing | Symptom::PressureLow => alert.status >= SystemStatus::Caution,
        _ => false,
    };
    fixable.then_some(alert.symptom)
}

fn press(tug: &mut impl Panels, action: SystemAction) -> bool {
    let done = tug.act(action);
    tug.wait(PRESS);
    done
}

fn read(tug: &mut impl Panels, system: TugSystem) -> SystemPage {
    tug.page(system);
    tug.wait(READ);
    tug.page(system)
}

fn optics(tug: &mut impl Panels) -> OpticsPage {
    match read(tug, TugSystem::Optics) {
        SystemPage::Optics(page) => page,
        other => panic!("asked for optics, got {other:?}"),
    }
}

fn jets(tug: &mut impl Panels) -> JetsPage {
    match read(tug, TugSystem::Jets) {
        SystemPage::Jets(page) => page,
        other => panic!("asked for jets, got {other:?}"),
    }
}

fn thermal(tug: &mut impl Panels) -> ThermalPage {
    match tug.page(TugSystem::Thermal) {
        SystemPage::Thermal(page) => page,
        other => panic!("asked for thermal, got {other:?}"),
    }
}

fn hull(tug: &mut impl Panels) -> HullPage {
    match tug.page(TugSystem::Hull) {
        SystemPage::Hull(page) => page,
        other => panic!("asked for hull, got {other:?}"),
    }
}

/// Sheds every load, then brings them back one at a time. A load that trips
/// the main is a short, and goes on its spare harness. When the first two both
/// trip the main, bus A is the likelier culprit: on to the B side, and again.
fn trace_short(tug: &mut impl Panels) {
    let SystemPage::Power(page) = read(tug, TugSystem::Power) else { panic!("asked for power") };
    let circuits: Vec<Circuit> = Circuit::ALL.into_iter().filter(|&c| !page.burnt[c as usize]).collect();
    for &circuit in &circuits {
        if tug.switches().breakers[circuit as usize] {
            press(tug, SystemAction::SetBreaker { circuit, closed: false });
        }
    }
    let mut shorts = trip_test(tug, &circuits);
    if shorts.is_none() {
        press(tug, SystemAction::SetBus { bus: PowerBus::B });
        shorts = trip_test(tug, &circuits);
    }
    for circuit in shorts.expect("bus B is sound") {
        press(tug, SystemAction::Reroute { circuit });
    }
    close_breakers(tug);
}

/// Closes each breaker in turn and leaves open the ones that trip the main, or
/// gives up on bus A when nothing holds on it.
fn trip_test(tug: &mut impl Panels, circuits: &[Circuit]) -> Option<Vec<Circuit>> {
    let mut shorts = Vec::new();
    for (tried, &circuit) in circuits.iter().enumerate() {
        if !tug.switches().main {
            press(tug, SystemAction::SetMain { closed: true });
        }
        press(tug, SystemAction::SetBreaker { circuit, closed: true });
        if !tug.switches().main {
            press(tug, SystemAction::SetBreaker { circuit, closed: false });
            shorts.push(circuit);
        }
        if tried == 1 && shorts.len() == 2 && tug.switches().bus == PowerBus::A {
            return None;
        }
    }
    Some(shorts)
}

fn close_breakers(tug: &mut impl Panels) {
    for circuit in Circuit::ALL {
        if !tug.switches().breakers[circuit as usize] {
            press(tug, SystemAction::SetBreaker { circuit, closed: true });
        }
    }
    if !tug.switches().main {
        press(tug, SystemAction::SetMain { closed: true });
    }
}

/// Gives whatever covers most of the window its own remedy.
fn clean_window(tug: &mut impl Panels) {
    let page = optics(tug);
    let [frost, film, grit] = page.deposits;
    let remedy = if film >= frost && film >= grit {
        SystemAction::IndexSlide
    } else if frost > grit {
        SystemAction::WarmWindow
    } else {
        SystemAction::Purge
    };
    let fresh_slide = remedy == SystemAction::IndexSlide;
    if fresh_slide {
        tug.hold_fire(true);
        tug.wait(PRESS);
    }
    press(tug, remedy);
    if let SystemPage::Optics(OpticsPage { work: Some(work), .. }) = tug.page(TugSystem::Optics) {
        tug.wait(work.left);
    }
    if fresh_slide {
        tug.hold_fire(false);
    }
    // A hot window takes a while to cool once it's clean.
    tug.wait(READ);
}

/// How much coolant goes while watching for a few seconds, kg.
fn coolant_lost(tug: &mut impl Panels) -> f64 {
    let before = thermal(tug).coolant;
    tug.wait(WATCH);
    before - thermal(tug).coolant
}

/// Valves the panels out one at a time, and leaves out each one that slows the
/// coolant's fall. If the coolant isn't falling, the pump is what's slow.
fn trace_coolant(tug: &mut impl Panels) {
    read(tug, TugSystem::Thermal);
    let mut losing = coolant_lost(tug);
    if losing < 0.05 {
        if tug.switches().pump == CoolantPump::A {
            press(tug, SystemAction::SetPump { pump: CoolantPump::B });
        }
        return;
    }
    for panel in 0..3 {
        if !tug.switches().panels[panel as usize] {
            continue;
        }
        press(tug, SystemAction::SetPanel { panel, open: false });
        let now = coolant_lost(tug);
        if now > losing * 0.75 {
            press(tug, SystemAction::SetPanel { panel, open: true });
        } else if now < 0.05 {
            return;
        } else {
            losing = now;
        }
    }
}

fn vent(tug: &mut impl Panels) {
    read(tug, TugSystem::Thermal);
    if !press(tug, SystemAction::SetVent { open: true }) {
        tug.wait(10.0);
    }
}

/// Shuts the hatches to find the zone that's losing air, probes along that
/// zone for the panel, patches the loudest and opens up again.
fn hunt_leak(tug: &mut impl Panels) {
    read(tug, TugSystem::Hull);
    let hatches = tug.switches().hatches;
    for hatch in 0..2 {
        if hatches[hatch as usize] {
            press(tug, SystemAction::SetHatch { hatch, open: false });
        }
    }
    let before = hull(tug).pressures;
    tug.wait(2.0 * WATCH);
    let now = hull(tug);
    let lost = |zone: usize| before[zone] - now.pressures[zone];
    let zone = if now.makeup_flow > 0.05 {
        0
    } else if lost(1) > lost(2) {
        1
    } else {
        2
    };
    let mut loudest = (0, 0.0);
    for panel in 0..now.panels_per_zone {
        let signal = tug.probe(zone, panel);
        if signal > loudest.1 {
            loudest = (panel, signal);
        }
        tug.wait(PRESS + 0.2);
    }
    if loudest.1 > 0.0 {
        let patch = if now.epoxy > 0 { HullPatch::Epoxy } else { HullPatch::Kapton };
        press(tug, SystemAction::Patch { zone, panel: loudest.0, patch });
    }
    for hatch in 0..2 {
        press(tug, SystemAction::SetHatch { hatch, open: true });
    }
    // The regulator fills the zones back up before the flow says how the patch held.
    tug.wait(READ);
}
