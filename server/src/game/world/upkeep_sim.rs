//! How often faults come and what they cost, measured: robot crews fly the
//! same working cycle in the real world over many seeds, with and without the
//! fault director. They repair from the players' messages alone, at a person's
//! pace (`crew_bot.rs`).
//!
//! `SEEDS=60 cargo test --release -p server faults_per_half_hour -- --ignored --nocapture`
//! (24 seeds without `SEEDS`)

use std::collections::BTreeMap;

use glam::DVec3;

use super::test_support::*;
use super::{World, WorldConfig};
use crate::game::crew_bot::{Panels, tend};
use crate::game::field::Rng;
use crate::game::maintenance::{Director, FaultKind};
use crate::protocol::{
    CutterJob, DockPhase, EntityId, PlayerId, Resource, ServerMsg, SwitchStates, SystemAction, SystemAlert, SystemPage,
    SystemStatus, SystemsState, TugSystem,
};

const SHIFT: f64 = 3_600.0;
/// Blocks aboard before the tug goes home.
const HAUL: u32 = 2;
/// Seconds to fly to a rock and line up, to catch and stow a block, and to notice a light.
const FLIGHT: f64 = 30.0;
const CATCH: f64 = 20.0;
const NOTICE: f64 = 4.0;

enum Stage {
    Flying(f64),
    Cutting { rock: EntityId, since: f64 },
    Catching(f64),
    Home(f64),
}

/// One tug's crew at work for a while. In a pair, P1 flies on while P2 repairs.
/// Alone, P1 does one thing at a time, though the auto-cutter keeps cutting.
struct Shift {
    world: World,
    engineer: PlayerId,
    solo: bool,
    rng: Rng,
    stage: Stage,
    aboard: u32,
    blocks: u32,
    clock: f64,
    /// Someone is at a panel.
    repairing: bool,
    state: Option<SystemsState>,
    heard: Option<f64>,
    refused: bool,
    known: Vec<FaultKind>,
    tally: Tally,
}

#[derive(Default, Clone)]
struct Tally {
    faults: BTreeMap<&'static str, u32>,
    /// Faults in each half hour, and seconds out of the bay.
    by_half: [u32; 2],
    out: f64,
    blocks: u32,
    /// Seconds with a fault nobody has contained, and at the panels.
    open: f64,
    repairing: f64,
    /// Repairs begun, whatever for: dirty windows and a hot sink count too.
    repairs: u32,
    /// Seconds with the laser out, and the worst light of the shift.
    laser_out: f64,
    failed_for_good: u32,
}

impl Shift {
    fn new(seed: u64, solo: bool, faults: bool) -> Self {
        let mut world = World::new(WorldConfig { seed, quota_scale: 1.0 });
        if !faults {
            world.set_drill(Director::Scripted(Vec::new()));
        }
        world.add_player(P1);
        if !solo {
            world.add_player(P2);
        }
        world.mission.delivered.iron = 60.0;
        let mut shift = Shift {
            engineer: if solo { P1 } else { P2 },
            world,
            solo,
            rng: Rng::new(seed),
            stage: Stage::Flying(FLIGHT),
            aboard: 0,
            blocks: 0,
            clock: 0.0,
            repairing: false,
            state: None,
            heard: None,
            refused: false,
            known: Vec::new(),
            tally: Tally::default(),
        };
        shift.take_off();
        shift
    }

    /// Out in the open, flying at the computer's limit.
    fn take_off(&mut self) {
        fly_out(&mut self.world, P1);
        let tug = ship_mut(&mut self.world, P1);
        tug.position = DVec3::new(0.0, 6_000.0, 0.0);
        (tug.thrust, tug.aim) = (DVec3::X, DVec3::X);
        self.stage = Stage::Flying(FLIGHT);
    }

    fn step(&mut self) {
        if !(self.solo && self.repairing) {
            self.fly();
        }
        self.world.touch(P1);
        self.world.touch(self.engineer);
        self.world.step(DT);
        self.clock += DT;
        for (to, msg) in self.world.take_private() {
            if to != self.engineer {
                continue;
            }
            match msg {
                ServerMsg::Systems(state) => self.state = Some(state),
                ServerMsg::Probe { signal, .. } => self.heard = Some(signal),
                ServerMsg::SystemRefused { .. } => self.refused = true,
                _ => {}
            }
        }

        let tug = ship(&self.world, P1);
        let faults = tug.systems.faults();
        self.tally.open += if faults.iter().any(|&(_, contained)| !contained) { DT } else { 0.0 };
        self.tally.laser_out += if tug.effects.cutter_power <= 0.0 { DT } else { 0.0 };
        self.tally.out += if self.world.mothership.dock_phase(tug) == DockPhase::Out { DT } else { 0.0 };
        self.tally.repairing += if self.repairing { DT } else { 0.0 };
        let sites: Vec<FaultKind> = faults.into_iter().map(|(kind, _)| kind).collect();
        for kind in &sites {
            if !self.known.iter().any(|known| same_fault(known, kind)) {
                *self.tally.faults.entry(name(kind)).or_default() += 1;
                self.tally.by_half[usize::from(self.clock > SHIFT / 2.0)] += 1;
            }
        }
        self.known = sites;
    }

    fn fly(&mut self) {
        match self.stage {
            Stage::Flying(ref mut left) if *left > 0.0 => *left -= DT,
            Stage::Flying(_) => self.start_cutting(),
            Stage::Cutting { rock, since } => {
                let block = self.world.rocks.blocks().map(|(id, _)| id).next();
                if let Some(block) = block {
                    // Despun by now or not, the catch takes its time. Only a block
                    // under tow can be stowed, and one left loose would pass for
                    // the next cut's.
                    let tug = tug_of(&self.world, P1);
                    self.world.rocks.block_mut(block).expect("it was just there").towed_by = Some(tug);
                    self.world.rocks.take(block).expect("a block under tow can be stowed");
                    self.stage = Stage::Catching(CATCH);
                } else if self.clock - since > 260.0 {
                    let _ = rock;
                    self.go_home();
                } else if self.state.as_ref().is_some_and(|s| s.limits.cutter_power <= 0.0)
                    && !self.repairing
                    && self.clock - since > 60.0
                {
                    self.go_home();
                }
            }
            Stage::Catching(ref mut left) if *left > 0.0 => *left -= DT,
            Stage::Catching(_) => {
                self.world.cutter_job(self.engineer, CutterJob::Stop);
                self.aboard += 1;
                if self.aboard >= HAUL {
                    self.go_home();
                } else {
                    self.take_off();
                }
            }
            Stage::Home(ref mut since) => {
                *since += DT;
                let bay = self.state.as_ref().and_then(|s| s.bay.as_ref());
                let ready = bay.is_some_and(|b| b.job.is_none() && b.queue.is_empty());
                if (*since > 15.0 && ready) || *since > 150.0 {
                    self.blocks += self.aboard;
                    self.aboard = 0;
                    self.take_off();
                }
            }
        }
    }

    fn go_home(&mut self) {
        self.world.cutter_job(self.engineer, CutterJob::Stop);
        park_at_dock(&mut self.world, P1);
        self.stage = Stage::Home(0.0);
    }

    /// Lines up on a rock, in the mix the quotas ask for.
    fn start_cutting(&mut self) {
        let roll = self.rng.unit();
        let (resource, standoff): (_, f64) = if roll < 0.51 {
            (Resource::Ice, 50.0)
        } else if roll < 0.89 {
            (Resource::Iron, 32.0)
        } else {
            (Resource::Platinum, 40.0)
        };
        // The range dark sensors leave is shorter than that.
        let reach = self.state.as_ref().map_or(1.0, |s| s.limits.sensor_range) * 95.0;
        let mut rocks: Vec<(EntityId, f64)> = self
            .world
            .rocks
            .parents()
            .filter(|(_, r)| r.resource == Some(resource))
            .map(|(id, r)| (id, r.remaining))
            .collect();
        // One of the richest dozen left.
        rocks.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (rock, _) = rocks[self.rng.below(rocks.len().min(12))];
        hold_still(&mut self.world, rock);
        face_rock(&mut self.world, P1, rock, standoff.min(reach));
        ship_mut(&mut self.world, P1).thrust = DVec3::ZERO;
        self.world.cutter_job(self.engineer, CutterJob::Auto { on: true });
        self.world.cutter_job(self.engineer, CutterJob::Scan { rock });
        let block = self.rng.below(3) as u32;
        self.world.cutter_job(self.engineer, CutterJob::Kerf { rock, block });
        self.stage = Stage::Cutting { rock, since: self.clock };
    }

    fn work(mut self) -> Tally {
        while self.clock < SHIFT {
            let asks = |s: &SystemsState| {
                s.bay.is_none() && s.alerts.iter().any(|a: &SystemAlert| a.status >= SystemStatus::Caution)
            };
            if !self.state.as_ref().is_some_and(asks) {
                self.wait(1.0);
                continue;
            }
            // Whoever sees the light finishes what they were doing first.
            self.wait(NOTICE);
            self.repairing = true;
            let worked = tend(&mut self);
            self.repairing = false;
            if worked {
                self.tally.repairs += 1;
                self.world.open_system(self.engineer, None);
            }
            self.wait(1.0);
        }
        self.tally.blocks = self.blocks + self.aboard;
        let burnt = ship(&self.world, P1).systems.alerts().iter().any(|a| a.status == SystemStatus::Failed);
        self.tally.failed_for_good = u32::from(burnt);
        self.tally
    }
}

impl Panels for Shift {
    fn alerts(&self) -> Vec<SystemAlert> {
        self.state.as_ref().map(|s| s.alerts.clone()).unwrap_or_default()
    }

    fn switches(&self) -> SwitchStates {
        self.state.as_ref().expect("told by now").switches
    }

    fn page(&mut self, system: TugSystem) -> SystemPage {
        self.world.open_system(self.engineer, Some(system));
        self.state = None;
        while self.state.as_ref().is_none_or(|s| s.page.is_none()) {
            self.step();
        }
        self.state.as_ref().and_then(|s| s.page.clone()).expect("just checked")
    }

    fn act(&mut self, action: SystemAction) -> bool {
        self.refused = false;
        self.world.interact(self.engineer, action);
        self.wait(0.2);
        !self.refused
    }

    fn probe(&mut self, zone: u32, panel: u32) -> f64 {
        self.heard = None;
        while self.heard.is_none() {
            self.world.interact(self.engineer, SystemAction::Probe { zone, panel });
            self.wait(0.2);
        }
        self.heard.expect("just checked")
    }

    fn hold_fire(&mut self, hold: bool) {
        self.world.cutter_job(self.engineer, CutterJob::Auto { on: !hold });
    }

    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds / DT).round() as usize {
            self.step();
        }
    }
}

/// The same fault a tick later, though a short counts its trips and a patch cures.
fn same_fault(a: &FaultKind, b: &FaultKind) -> bool {
    match (a, b) {
        (FaultKind::Short { circuit: a, .. }, FaultKind::Short { circuit: b, .. }) => a == b,
        (FaultKind::HullLeak { zone: a, panel: m, .. }, FaultKind::HullLeak { zone: b, panel: n, .. }) => {
            (a, m) == (b, n)
        }
        _ => a == b,
    }
}

/// Every kind of fault, as [`name`] gives them.
const KINDS: [&str; 9] = [
    "current spike",
    "splash",
    "short",
    "bus fault",
    "radiator leak",
    "pump wear",
    "hull leak",
    "jet failed off",
    "jet stuck on",
];

fn name(kind: &FaultKind) -> &'static str {
    match kind {
        FaultKind::Spike { .. } => "current spike",
        FaultKind::Splash { .. } => "splash",
        FaultKind::Short { .. } => "short",
        FaultKind::BusFault => "bus fault",
        FaultKind::RadiatorLeak { .. } => "radiator leak",
        FaultKind::PumpWear => "pump wear",
        FaultKind::HullLeak { .. } => "hull leak",
        FaultKind::Jet { stuck_on: false, .. } => "jet failed off",
        FaultKind::Jet { stuck_on: true, .. } => "jet stuck on",
    }
}

/// Works the shifts of seeds 0 to `seeds`, six at a time.
fn shifts(seeds: u64, solo: bool, faults: bool) -> Vec<Tally> {
    let next = std::sync::atomic::AtomicU64::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= seeds {
                        return;
                    }
                    let tally = Shift::new(seed, solo, faults).work();
                    done.lock().unwrap().push((seed, tally));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(seed, _)| *seed);
    done.into_iter().map(|(_, tally)| tally).collect()
}

/// How often each kind came over `tallies`. A kind that never came counts 0.
fn mix(tallies: &[Tally]) -> BTreeMap<&'static str, u32> {
    let mut mix: BTreeMap<&'static str, u32> = KINDS.map(|kind| (kind, 0)).into();
    for (kind, n) in tallies.iter().flat_map(|t| &t.faults) {
        *mix.entry(kind).or_default() += n;
    }
    mix
}

/// A pair's shifts bring the rarest kind about once every two hours, so a
/// dozen miss one only when a kind has all but gone.
#[test]
fn every_kind_of_fault_comes_over_a_dozen_shifts() {
    let mix = mix(&shifts(12, false, true));
    assert!(mix.values().all(|&n| n > 0), "a kind of fault never came: {mix:?}");
}

#[test]
#[ignore = "a measurement, about a minute in release"]
fn faults_per_half_hour() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(24);
    for solo in [true, false] {
        let (with, without) = (shifts(seeds, solo, true), shifts(seeds, solo, false));
        let mean = |tallies: &[Tally], what: &dyn Fn(&Tally) -> f64| {
            tallies.iter().map(what).sum::<f64>() / tallies.len() as f64
        };
        let faults = |t: &Tally| f64::from(t.faults.values().sum::<u32>());
        let mut each: Vec<u32> = with.iter().map(|t| t.faults.values().sum()).collect();
        each.sort_unstable();
        let halves = [0, 1].map(|half| mean(&with, &|t| f64::from(t.by_half[half])));
        println!("\n{}, {seeds} shifts of an hour", if solo { "Solo" } else { "Pair" });
        println!("  faults in the first half hour {:.2}, in the second {:.2}", halves[0], halves[1]);
        println!("  minutes out per fault {:.1}", mean(&with, &|t| t.out) / 60.0 / mean(&with, &faults));
        println!("  each shift         {each:?}");
        println!("  mix                {:?}", mix(&with));
        for (label, tallies) in [("with faults", &with), ("no director", &without)] {
            println!(
                "  {label}: {:.1} blocks, {:.1} repairs, {:.0} s at panels ({:.0}%), {:.0} s with a fault open, {:.0} s laser out, {} ended failed",
                mean(tallies, &|t| f64::from(t.blocks)),
                mean(tallies, &|t| f64::from(t.repairs)),
                mean(tallies, &|t| t.repairing),
                mean(tallies, &|t| t.repairing) / SHIFT * 100.0,
                mean(tallies, &|t| t.open),
                mean(tallies, &|t| t.laser_out),
                tallies.iter().map(|t| t.failed_for_good).sum::<u32>(),
            );
        }
    }
}
