//! How long a stop takes: a scripted pilot mines the real belt through the
//! same calls a player's client makes, faster than real time. The interim
//! stage numbers (mid_belt.rs) are set from the rates `measure_rates` prints,
//! and `a_crew_can_fill_the_board_by_hand` holds them to it.
//!
//! The pilot is alone in its tug, so the auto-cutter cuts (about 60% of a
//! skilled hand's pace). It flies on the flight computer, boosts only on long
//! legs, and pauses to look before each cut, as a player would.

use std::collections::BTreeSet;

use glam::DVec3;

use super::docking::Dock;
use super::mining::{CATCH_POINT, CUTTING_HEAD};
use super::test_support::*;
use super::{Controls, World, WorldConfig};
use crate::game::cutter::Job;
use crate::game::meridian::LAYOUT;
use crate::protocol::{CutterJob, DockPhase, EntityId, Line, PlayerId, Resource, Seat, Vec3};

/// s a player takes to read a scan and pick a block.
const LOOK_TIME: f64 = 8.0;
/// s a player takes to line up on a freed block.
const LINE_UP_TIME: f64 = 5.0;
/// The pilot boosts on legs longer than this, m.
const BOOST_LEG: f64 = 300.0;
/// A hold with less room than this, t, goes home.
const LEAST_ROOM: f64 = 18.0;
/// The pilot leaves rocks that turn faster than this alone, rad/s.
const MOST_SPIN: f64 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Doing {
    Choosing,
    Travelling { rock: EntityId },
    Looking { rock: EntityId },
    Cutting { rock: EntityId },
    Catching { block: EntityId },
    GoingHome,
}

/// One scripted pilot, alone in a tug.
pub struct Miner {
    player: PlayerId,
    pub wants: Resource,
    doing: Doing,
    /// s spent on the current step.
    spent: f64,
    /// The side of the rock the pilot works from.
    side: DVec3,
    given_up: BTreeSet<EntityId>,
    pub trips: u32,
    pub blocks: u32,
    /// s spent travelling, looking, cutting and catching, and going home.
    pub times: [f64; 4],
}

impl Miner {
    pub fn new(player: PlayerId, wants: Resource) -> Self {
        Self {
            player,
            wants,
            doing: Doing::Choosing,
            spent: 0.0,
            side: DVec3::NEG_X,
            given_up: BTreeSet::new(),
            trips: 0,
            blocks: 0,
            times: [0.0; 4],
        }
    }

    fn start(&mut self, doing: Doing) {
        (self.doing, self.spent) = (doing, 0.0);
    }

    /// Flies towards `target` (moving at `frame`), looking along `look` if given.
    fn fly(&self, world: &mut World, target: DVec3, frame: DVec3, look: Option<DVec3>) -> f64 {
        let s = ship(world, self.player);
        let left = s.position.distance(target);
        let to = Self::way(world, s.position, target) - s.position;
        let distance = to.length();
        let boost = distance > BOOST_LEG;
        // Around any rock in the way.
        let mut heading = to.normalize_or_zero();
        if distance > 60.0 {
            for (_, rock) in world.rocks.parents() {
                let offset = rock.position - s.position;
                let along = offset.dot(heading);
                let miss = offset - heading * along;
                let clear = rock.outer_radius() + 35.0;
                if along > -clear && along < distance.min(400.0) - 10.0 && miss.length() < clear {
                    let away = (-miss).try_normalize().unwrap_or(DVec3::Y);
                    heading = (heading + away * (1.3 * (1.0 - miss.length() / clear) + 0.3)).normalize_or_zero();
                }
            }
        }
        let accel = 1350.0 / s.mass();
        let factor = if boost { 3.0 } else { 1.0 };
        let limit = accel * factor * 5.0 / 3.0;
        let braking = if boost { 0.7 } else { 0.5 };
        let speed = (2.0 * accel * braking * distance).sqrt().min(limit).min(distance);
        let wanted = (heading * speed + frame) / limit;
        let aim = match look {
            Some(look) => look,
            None if distance > 30.0 => heading,
            None => DVec3::ZERO,
        };
        let controls = Controls { thrust: Vec3(wanted.to_array()), aim: Vec3(aim.to_array()), boost };
        world.set_input(self.player, controls);
        left
    }

    /// The delivery zone's lower edge, clear of the bay's walls.
    fn home(world: &World) -> DVec3 {
        world.mothership.dock_centre() - DVec3::Y * (LAYOUT.dock_range - 8.0)
    }

    /// Where to steer next on the way from `from` to `to`: under the
    /// Meridian's hull and out past its side, rather than through it.
    fn way(world: &World, from: DVec3, to: DVec3) -> DVec3 {
        let home = Self::home(world);
        let below = home - DVec3::Y * 70.0;
        let beside = below + DVec3::X * 330.0;
        let near = |p: DVec3| p.distance(world.mothership.position) < 330.0;
        match (near(from), near(to)) {
            (true, true) if from.distance(home) > 90.0 => below,
            (true, false) if from.y > below.y + 15.0 && from.x < beside.x - 40.0 => {
                DVec3::new(from.x, below.y - 5.0, from.z)
            }
            (true, false) => beside + DVec3::X * 60.0,
            (false, true) if from.distance(beside) > 60.0 => beside,
            (false, true) => below,
            _ => to,
        }
    }

    /// Plays one tick, before the world steps.
    pub fn play(&mut self, world: &mut World) {
        self.spent += DT;
        let kind = match self.doing {
            Doing::Travelling { .. } => 0,
            Doing::Looking { .. } | Doing::Cutting { .. } => 1,
            Doing::Catching { .. } => 2,
            Doing::Choosing | Doing::GoingHome => 3,
        };
        self.times[kind] += DT;
        if matches!(ship(world, self.player).dock, Dock::Docked) {
            world.launch(self.player);
            return;
        }
        if dock_phase(world, self.player) == DockPhase::Berthing
            || matches!(ship(world, self.player).dock, Dock::Leaving)
        {
            return;
        }
        match self.doing {
            Doing::Choosing => {
                let here = ship(world, self.player).position;
                let room = 60.0 - ship(world, self.player).cargo.total();
                if room < LEAST_ROOM {
                    self.start(Doing::GoingHome);
                    return;
                }
                let taken = &self.given_up;
                let best = world
                    .rocks
                    .parents()
                    .filter(|(id, r)| {
                        r.resource == Some(self.wants)
                            && r.remaining > 20.0
                            && r.spin_rate < MOST_SPIN
                            && !taken.contains(id)
                    })
                    .min_by(|(_, a), (_, b)| a.position.distance(here).total_cmp(&b.position.distance(here)));
                // Nothing left of what the pilot wants: ice always helps.
                let Some((rock, at)) = best else {
                    self.wants = Resource::Ice;
                    return self.start(Doing::GoingHome);
                };
                let side = here - at.position;
                self.side = DVec3::new(side.x, side.y * 0.3, side.z).normalize_or(DVec3::NEG_X);
                self.start(Doing::Travelling { rock });
            }
            Doing::Travelling { rock } => {
                let r = world.rocks.parent(rock).unwrap();
                let standoff = if self.wants == Resource::Iron { 32.0 } else { 50.0 };
                let s = ship(world, self.player);
                let head = r.position + self.side * (r.surface_along(self.side) + standoff);
                let target = head - s.orientation * CUTTING_HEAD;
                let look = (r.position - s.position).normalize_or_zero();
                let left = s.position.distance(target);
                if left < 6.0 && (s.orientation * DVec3::NEG_Z).dot(look) < 0.9 {
                    // The nose turns only while the pilot thrusts along the line of sight.
                    world.set_input(self.player, aimed(look * 0.06, look));
                    return;
                }
                let distance = self.fly(world, target, DVec3::ZERO, (left < 60.0).then_some(DVec3::ZERO));
                if distance < 1.5 {
                    self.start(Doing::Looking { rock });
                } else if self.spent > 180.0 {
                    self.given_up.insert(rock);
                    self.start(Doing::Choosing);
                }
            }
            Doing::Looking { rock } => {
                world.set_input(self.player, aimed(DVec3::ZERO, DVec3::ZERO));
                if self.spent < LOOK_TIME {
                    return;
                }
                world.cutter_job(self.player, CutterJob::Scan { rock });
                let s = ship(world, self.player);
                // Two blocks to a hold: a first block that leaves room for another.
                let room = 60.0 - s.cargo.total();
                let most = if room > 45.0 { 31.0 } else { room };
                let pick = s.scan.as_ref().filter(|scan| scan.rock == rock).and_then(|scan| {
                    let blocks = scan.scan.blocks.iter().enumerate().filter(|(_, b)| b.tonnes <= most);
                    blocks
                        .min_by(|(_, a), (_, b)| {
                            let cost = |b: &crate::game::cutter::BlockPlan| (b.estimate / 0.6 + 40.0) / b.tonnes;
                            cost(a).total_cmp(&cost(b))
                        })
                        .map(|(i, _)| i as u32)
                });
                match pick {
                    Some(block) => {
                        world.cutter_job(self.player, CutterJob::Kerf { rock, block });
                        self.start(Doing::Cutting { rock });
                    }
                    None if room < 40.0 => self.start(Doing::GoingHome),
                    None => {
                        self.given_up.insert(rock);
                        self.start(Doing::Choosing);
                    }
                }
            }
            Doing::Cutting { rock } => {
                let s = ship(world, self.player);
                match s.laser.job() {
                    Job::Despin(despin) => {
                        let block = despin.block();
                        self.start(Doing::Catching { block });
                    }
                    Job::Kerf(_) if self.spent < 400.0 => {
                        // Keep over the face as the rock turns, at the standoff.
                        let r = world.rocks.parent(rock).unwrap();
                        let anchor = s.job_site.unwrap().anchor;
                        let face = r.orientation() * anchor;
                        let out = face.normalize_or(self.side);
                        self.side = out;
                        let standoff = s.laser.readout().band;
                        let stand = (standoff.0 + standoff.1) / 2.0;
                        let target = r.position + face + out * stand - s.orientation * CUTTING_HEAD;
                        self.fly(world, target, DVec3::ZERO, None);
                    }
                    _ => {
                        world.cutter_job(self.player, CutterJob::Stop);
                        self.given_up.insert(rock);
                        self.start(Doing::Choosing);
                    }
                }
            }
            Doing::Catching { block } => self.catch(world, block),
            Doing::GoingHome => {
                self.fly(world, Self::home(world), DVec3::ZERO, None);
                let s = ship(world, self.player);
                let alongside = dock_phase(world, self.player) != DockPhase::Out;
                if alongside && s.cargo.total() == 0.0 && s.propellant > 12.0 {
                    self.trips += 1;
                    self.start(Doing::Choosing);
                }
            }
        }
    }

    /// Slides the open deck over a freed block, coming from the far side of
    /// the rock it came off.
    fn catch(&mut self, world: &mut World, id: EntityId) {
        let Some(block) = world.rocks.block(id) else {
            self.blocks += 1;
            return self.start(Doing::Choosing);
        };
        let (at, velocity, radius) = (block.position, block.velocity, block.radius());
        let parent = world.rocks.parent(block.parent).unwrap();
        let out = (at - parent.position).normalize_or(self.side);
        if self.spent < LINE_UP_TIME {
            world.set_input(self.player, aimed(DVec3::ZERO, DVec3::ZERO));
            return;
        }
        if self.spent > 240.0 {
            world.cutter_job(self.player, CutterJob::Stop);
            return self.start(Doing::Choosing);
        }
        let s = ship(world, self.player);
        // Starboard to the block: the deck is open on that side and above.
        let starboard = s.orientation * DVec3::X;
        let level = DVec3::new(-out.x, 0.0, -out.z).normalize_or(DVec3::X);
        if starboard.dot(level) < 0.97 {
            let nose = DVec3::Y.cross(level).normalize();
            world.set_input(self.player, aimed(nose * 0.06, nose));
            return;
        }
        let gap = if self.spent < LINE_UP_TIME + 6.0 { 9.0 } else { 0.8 };
        let deck = s.orientation * (CATCH_POINT + DVec3::X * (radius + gap));
        let to = at - deck - s.position;
        let limit = 1350.0 / s.mass() * 5.0 / 3.0;
        let speed = (to.length() * 0.6).min(if to.length() > 6.0 { 6.0 } else { 0.4 });
        let wanted = (velocity + to.normalize_or_zero() * speed) / limit;
        world.set_input(self.player, aimed(wanted, DVec3::ZERO));
    }
}

/// What a line still lacks to `share` of its target, in minutes of one pilot's work.
fn minutes_short(world: &World, resource: Resource, share: f64) -> f64 {
    let (line, per_minute) = match resource {
        Resource::Ice => (Line::Water, 11.0 / 1000.0),
        Resource::Iron => (Line::NickelIron, 5.2),
        Resource::Platinum => (Line::PgmOre, 11.0),
    };
    let window = &world.mission.window;
    // Ice waiting in the holds counts too, as a player would count it.
    let coming: f64 = world.ships.values().map(|s| s.haul[resource]).sum();
    let coming = if line == Line::Water { coming / 1000.0 } else { coming };
    let target = window.plan().target(line, window.day());
    (share * target - world.held()[line] - coming).max(0.0) / per_minute
}

/// Minutes until `pilots` players, each alone in a tug, fill every line to
/// `share` of its target by hand, or `None` after two hours.
fn minutes_to_fill(seed: u64, pilots: u32, share: f64) -> Option<f64> {
    let mut world = World::new(WorldConfig { seed, quota_scale: 1.0 });
    world.add_player(P1);
    let mut miners = vec![Miner::new(P1, Resource::Iron)];
    if pilots == 2 {
        world.add_player(P2);
        let other = other_tug(&world, P1);
        assert!(world.take_seat(P2, other, Seat::Pilot));
        miners.push(Miner::new(P2, Resource::Ice));
    }
    for tick in 0..(120.0 * 60.0 / DT) as u32 {
        for (i, miner) in miners.iter_mut().enumerate() {
            if miner.doing == Doing::Choosing {
                // Two pilots start from opposite ends of the list.
                let mut short: Vec<_> = Resource::ALL.map(|r| (minutes_short(&world, r, share), r)).into();
                short.sort_by(|a, b| b.0.total_cmp(&a.0));
                short.retain(|(minutes, _)| *minutes > 0.0);
                match short.get(i).or(short.first()) {
                    Some(&(_, wants)) => miner.wants = wants,
                    None => miner.start(Doing::GoingHome),
                }
            }
            miner.play(&mut world);
        }
        world.step(DT);
        let full = |r: &Resource| {
            let line = match r {
                Resource::Ice => Line::Water,
                Resource::Iron => Line::NickelIron,
                Resource::Platinum => Line::PgmOre,
            };
            let window = &world.mission.window;
            world.held()[line] >= share * window.plan().target(line, window.day())
        };
        if Resource::ALL.iter().all(full) {
            return Some(f64::from(tick) * DT / 60.0);
        }
    }
    None
}

/// The floors are 0.6 of the targets. The bounds are wide: a belt can be kind
/// or mean, and the pilot is slower than a person who knows the field.
#[test]
#[ignore = "plays hours of mining; run it in release"]
fn a_crew_can_fill_the_board_by_hand() {
    for (pilots, share, bounds) in
        [(1, 0.6, 20.0..45.0), (1, 1.0, 40.0..80.0), (2, 0.6, 10.0..30.0), (2, 1.0, 20.0..45.0)]
    {
        let times: Vec<_> = (1..=5).map(|seed| minutes_to_fill(seed, pilots, share)).collect();
        println!("{pilots} pilot(s) to {share} of the targets: {times:.0?} min");
        for minutes in times {
            assert!(minutes.is_some_and(|m| bounds.contains(&m)), "{minutes:?} min, not in {bounds:?}");
        }
    }
}

#[test]
#[ignore = "prints the mining rates and checks nothing"]
fn measure_rates() {
    for seed in 1..=5 {
        let world = World::new(WorldConfig { seed, quota_scale: 1.0 });
        for resource in Resource::ALL {
            let rocks: Vec<_> = world.rocks.parents().filter(|(_, r)| r.resource == Some(resource)).collect();
            let all: f64 = rocks.iter().map(|(_, r)| r.remaining).sum();
            let slow: f64 = rocks.iter().filter(|(_, r)| r.spin_rate < MOST_SPIN).map(|(_, r)| r.remaining).sum();
            println!("seed {seed} {resource:?}: {} rocks, {all:.0} t, {slow:.0} t on slow ones", rocks.len());
        }
    }
    for resource in Resource::ALL {
        for seed in 1..=3 {
            let mut world = World::new(WorldConfig { seed, quota_scale: 100.0 });
            world.add_player(P1);
            let mut miners = [Miner::new(P1, resource)];
            for _ in 0..(20.0 * 60.0 / DT) as u32 {
                miners[0].play(&mut world);
                world.step(DT);
            }
            let m = &miners[0];
            println!("  s flying out, cutting, catching and going home: {:.0?}", m.times);
            println!(
                "{resource:?} seed {seed}: {:.0} t in 20 min ({:.1} t/min), {} trips, {} blocks, gave up {}, propellant {:.0} t",
                world.mission.delivered[resource],
                world.mission.delivered[resource] / 20.0,
                m.trips,
                m.blocks,
                m.given_up.len(),
                world.mission.propellant_issued,
            );
        }
    }
}
