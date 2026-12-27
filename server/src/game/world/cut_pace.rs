//! How long cutting takes: a tug at rest off a rock cuts block after block
//! until its hold is full, with the auto-cutter or a skilled hand on the beam.
//! `measure_cuts` prints the table in docs/design/core-loop.md §6.
//!
//! The skilled hand holds the middle of the charge window, rests the beam as
//! the laser starts to slow, and fires again once the heat light is out. The
//! auto-cutter rests by the same rule. No faults come, but the cutting dirties
//! the laser's window, and the crew turns a fresh cover slide in as soon as the
//! window's light comes on.

use super::mining::scan_state;
use super::outfit::{BETWEEN_BLOCKS, hold_time, systems_fit};
use super::test_support::*;
use super::{World, WorldConfig};
use crate::game::campaign::{Loadout, UpgradeId};
use crate::game::cutter::{Controls, Job};
use crate::game::maintenance::{DERATE_FROM, Director, SINK_CAUTION};
use crate::protocol::{CutterJob, Resource, SystemAction, SystemStatus, TugSystem};

/// The hold is as good as full with less room than this, t.
const LEAST_ROOM: f64 = 18.0;

/// Who works the beam.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hand {
    Auto,
    Skilled,
}

/// A tug off a rock, with nothing to do but cut.
struct Bench {
    world: World,
    rock: crate::protocol::EntityId,
    hand: Hand,
    /// The skilled hand is resting the beam.
    resting: bool,
    /// The laser's window waits for a fresh cover slide, with the beam off.
    dirty: bool,
}

/// What one trip came to.
struct Trip {
    /// t and s for each block.
    blocks: Vec<(f64, f64)>,
}

impl Trip {
    fn tonnes(&self) -> f64 {
        self.blocks.iter().map(|b| b.0).sum()
    }

    fn seconds(&self) -> f64 {
        self.blocks.iter().map(|b| b.1).sum()
    }
}

impl Bench {
    /// P1's tug off the `seed` belt's nearest rock of `resource`, with
    /// `upgrades` and a cold sink.
    fn new(seed: u64, resource: Resource, upgrades: &[UpgradeId], hand: Hand) -> Self {
        let mut world = World::new(WorldConfig { seed, quota_scale: 1.0 });
        world.set_drill(Director::Scripted(Vec::new()));
        world.fit(&Loadout::having(upgrades));
        join(&mut world, P1);
        let rock = nearest_rock(&world, resource);
        hold_still(&mut world, rock);
        world.rocks.parent_mut(rock).unwrap().remaining = 1_000.0;
        face_rock(&mut world, P1, rock, 40.0);
        world.cutter_job(P1, CutterJob::Auto { on: hand == Hand::Auto });
        Self { world, rock, hand, resting: false, dirty: false }
    }

    /// One tick with the hand on the beam and an eye on the window's light.
    fn tick(&mut self) {
        self.world.touch(P1);
        let tug = ship(&self.world, P1);
        let light = tug.systems.lights()[TugSystem::Optics as usize];
        // The light can stay on behind a fresh slide while the window cools.
        self.dirty = tug.effects.transmission < 0.98 && (self.dirty || light >= SystemStatus::Caution);
        // A slide goes in with the laser off.
        if self.hand == Hand::Auto {
            self.world.cutter_job(P1, CutterJob::Auto { on: !self.dirty });
        }
        if self.dirty {
            let settings = *ship(&self.world, P1).laser.controls();
            self.world.set_cutter(P1, Controls { firing: false, ..settings });
            self.world.interact(P1, SystemAction::IndexSlide);
        } else if self.hand == Hand::Skilled {
            let s = ship(&self.world, P1);
            let heat = s.effects.loop_heat;
            self.resting = heat >= if self.resting { SINK_CAUTION } else { DERATE_FROM };
            let target = s.job_site.map(|site| {
                let rock = self.world.rocks.parent(site.rock).unwrap();
                rock.position + rock.orientation() * site.frame.at
            });
            if let Some(held) = target.and_then(|target| s.laser.auto_controls(&s.beam_conditions(target))) {
                self.world.set_cutter(P1, Controls { firing: !self.resting, ..held });
            }
        }
        self.world.step(DT);
    }

    /// Scans, starts on the heaviest block that fits in `room` t, and holds the
    /// middle of its band. Returns its tonnes.
    fn start(&mut self, room: f64) -> f64 {
        let rock = self.rock;
        self.world.cutter_job(P1, CutterJob::Scan { rock });
        let blocks = &ship(&self.world, P1).scan.as_ref().expect("in reach").scan.blocks;
        let fits = blocks.iter().enumerate().filter(|(_, b)| b.tonnes <= room);
        let (block, plan) = fits.max_by(|(_, a), (_, b)| a.tonnes.total_cmp(&b.tonnes)).unwrap_or((0, &blocks[0]));
        let (tonnes, (near, far)) = (plan.tonnes, plan.band);
        self.world.cutter_job(P1, CutterJob::Kerf { rock, block: block as u32 });
        face_rock(&mut self.world, P1, rock, (near + far) / 2.0);
        assert!(matches!(ship(&self.world, P1).laser.job(), Job::Kerf(_)));
        tonnes
    }

    /// Cuts the block under way free and takes it away. Returns the time the
    /// cut's readout showed after each tick, s.
    fn cut(&mut self) -> Vec<Option<f64>> {
        let mut shown = Vec::new();
        while matches!(ship(&self.world, P1).laser.job(), Job::Kerf(_)) {
            self.tick();
            shown.push(ship(&self.world, P1).cutter_state().time_left);
            assert!(shown.len() as f64 * DT < 3_600.0, "the cut got nowhere in an hour");
        }
        let (tug, block) = (tug_of(&self.world, P1), self.world.rocks.blocks().next().expect("a freed block").0);
        self.world.rocks.block_mut(block).unwrap().towed_by = Some(tug);
        self.world.rocks.take(block);
        self.world.cutter_job(P1, CutterJob::Stop);
        shown
    }

    /// Cuts blocks until the hold is full.
    fn trip(&mut self) -> Trip {
        let mut trip = Trip { blocks: Vec::new() };
        loop {
            let room = 60.0 - trip.tonnes();
            let tonnes = self.start(if room > 45.0 { 31.0 } else { room });
            trip.blocks.push((tonnes, self.cut().len() as f64 * DT));
            if 60.0 - trip.tonnes() < LEAST_ROOM {
                return trip;
            }
            for _ in 0..(BETWEEN_BLOCKS / DT) as u32 {
                self.tick();
            }
        }
    }
}

const FITS: [(&str, &[UpgradeId]); 5] = [
    ("stock", &[]),
    ("400 kW", &[UpgradeId::Cutter400]),
    ("heat sink", &[UpgradeId::HeatSink]),
    ("400 kW + heat sink", &[UpgradeId::Cutter400, UpgradeId::HeatSink]),
    ("1 MW + heat sink", &[UpgradeId::Cutter400, UpgradeId::Cutter1000, UpgradeId::HeatSink]),
];

/// The same trip in `belts` belts at once.
fn trips(belts: u64, resource: Resource, upgrades: &[UpgradeId], hand: Hand) -> Vec<Trip> {
    std::thread::scope(|scope| {
        let runs: Vec<_> =
            (1..=belts).map(|seed| scope.spawn(move || Bench::new(seed, resource, upgrades, hand).trip())).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    })
}

#[test]
fn a_400_kw_cutter_shortens_a_metal_trip_by_a_quarter_and_far_more_with_the_heat_sink() {
    use UpgradeId::{Cutter400, HeatSink};
    for hand in [Hand::Auto, Hand::Skilled] {
        let cutting = |upgrades: &[UpgradeId]| -> f64 {
            trips(3, Resource::Iron, upgrades, hand).iter().map(Trip::seconds).sum::<f64>() / 3.0
        };
        let (stock, laser, sink) = (cutting(&[]), cutting(&[Cutter400]), cutting(&[HeatSink]));
        let both = cutting(&[Cutter400, HeatSink]);
        assert!(laser < 0.75 * stock, "{hand:?}: {stock:.0} s of cutting at stock, {laser:.0} s at 400 kW");
        assert!(sink < 0.75 * stock, "{hand:?}: the heat sink alone is worth its price: {sink:.0} s");
        assert!(both < 0.5 * laser, "{hand:?}: {laser:.0} s at 400 kW, {both:.0} s with the heat sink too");
    }
}

/// A forecast is honest within this share of the real time.
const HONEST: f64 = 0.15;

#[test]
fn the_shop_cards_time_a_hold_of_metal_as_a_skilled_hand_cuts_it() {
    for (name, upgrades) in FITS {
        let trips = trips(8, Resource::Iron, upgrades, Hand::Skilled);
        let tonnes: f64 = trips.iter().map(Trip::tonnes).sum();
        let real = trips.iter().map(Trip::seconds).sum::<f64>() / tonnes * 60.0;
        let bench = Bench::new(1, Resource::Iron, upgrades, Hand::Skilled);
        let card = hold_time(&ship(&bench.world, P1).laser, systems_fit(&Loadout::having(upgrades)));
        assert!((card / real - 1.0).abs() < HONEST, "{name}: {card:.0} s on the card, {real:.0} s real");
    }
}

#[test]
fn the_times_shown_hold_for_stock_and_400_kw_cold_and_hot_by_hand_and_auto() {
    for (name, upgrades) in &FITS[..2] {
        for hand in [Hand::Auto, Hand::Skilled] {
            for heat in [0.0, 0.7, 0.95] {
                for seed in 1..=3 {
                    let case = format!("{name}, {hand:?}, sink {heat}, belt {seed}");
                    let mut bench = Bench::new(seed, Resource::Iron, upgrades, hand);
                    ship_mut(&mut bench.world, P1).systems.fill_sink(heat);
                    bench.start(31.0);
                    let site = ship(&bench.world, P1).job_site.unwrap();
                    let scan = scan_state(ship(&bench.world, P1).scan.as_ref().unwrap());
                    let promised = scan.blocks[site.block.unwrap() as usize].time.expect("the beam can cut it");
                    let shown = bench.cut();
                    let real = shown.len() as f64 * DT;
                    assert!((promised / real - 1.0).abs() < HONEST, "{case}: {promised} s promised, {real:.0} s real");
                    for (tick, left) in shown.iter().enumerate().take(shown.len() - 1) {
                        let (past, left) = (tick as f64 * DT, left.expect("a time all through the cut"));
                        let error = (past + left) / real - 1.0;
                        assert!(error.abs() < HONEST, "{case}: at {past:.0} s of {real:.0} s, {left} s left");
                    }
                }
            }
        }
    }
}

#[test]
fn the_time_left_only_counts_down() {
    for (name, upgrades) in &FITS[..2] {
        for hand in [Hand::Auto, Hand::Skilled] {
            let mut bench = Bench::new(4, Resource::Iron, upgrades, hand);
            bench.start(31.0);
            let mut shown = bench.cut();
            assert_eq!(shown.pop(), Some(None), "no time is left once the block is free");
            let shown: Vec<f64> = shown.into_iter().map(|left| left.expect("a time all through the cut")).collect();
            let rises: Vec<_> = shown.windows(2).enumerate().filter(|(_, w)| w[1] > w[0]).collect();
            assert!(rises.is_empty(), "{name}, {hand:?}: {rises:?}");
        }
    }
}

#[test]
fn the_scan_times_follow_the_sink_and_the_auto_cutters_switch() {
    let mut bench = Bench::new(1, Resource::Iron, &[], Hand::Skilled);
    let rock = bench.rock;
    let time = |bench: &Bench| scan_state(ship(&bench.world, P1).scan.as_ref().unwrap()).blocks[0].time.unwrap();
    bench.world.cutter_job(P1, CutterJob::Scan { rock });
    bench.world.take_scans();
    steps(&mut bench.world, 1.0);
    assert!(bench.world.take_scans().is_empty(), "nothing changed, so no scan goes out again");
    let by_hand = time(&bench);

    bench.world.cutter_job(P1, CutterJob::Auto { on: true });
    bench.world.step(DT);
    assert_eq!(bench.world.take_scans().len(), 1, "the new times go out");
    let auto = time(&bench);
    assert!(auto > 1.5 * by_hand, "the auto-cutter takes longer: {auto} s against {by_hand} s");

    ship_mut(&mut bench.world, P1).systems.fill_sink(0.9);
    bench.world.step(DT);
    let hot = time(&bench);
    assert!(hot > auto + 20.0, "a hot sink makes the beam wait first: {hot} s against {auto} s");
    steps(&mut bench.world, 170.0);
    assert_eq!(time(&bench), auto, "the time comes back down as the sink cools");
}

/// Prints minutes a block and tonnes a minute under the beam.
#[test]
#[ignore = "prints how long cuts take and checks nothing"]
fn measure_cuts() {
    println!("| Material | Hand | Fit | First block from cold, min for 25 t | Whole trip, min of cutting | t/min |");
    for resource in [Resource::Iron, Resource::Platinum, Resource::Ice] {
        for hand in [Hand::Auto, Hand::Skilled] {
            for (name, upgrades) in FITS {
                let trips = trips(8, resource, upgrades, hand);
                let first: f64 = trips.iter().map(|t| t.blocks[0].1 / t.blocks[0].0 * 25.0).sum::<f64>() / 8.0;
                let (tonnes, seconds) = trips.iter().fold((0.0, 0.0), |a, t| (a.0 + t.tonnes(), a.1 + t.seconds()));
                println!(
                    "| {resource:?} | {hand:?} | {name} | {:.2} | {:.1} for {:.0} t | {:.1} |",
                    first / 60.0,
                    seconds / 8.0 / 60.0,
                    tonnes / 8.0,
                    tonnes / (seconds / 60.0),
                );
            }
        }
    }
}
