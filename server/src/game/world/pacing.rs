//! How long a stop takes: a scripted pilot works the real belt through the
//! same calls a player's client makes, faster than real time. The interim
//! stage numbers (mid_belt.rs) are set from the rates `measure_rates` prints,
//! and `a_crew_can_fill_the_board` holds them to it.
//!
//! The pilot is alone in its tug, so the auto-cutter cuts and crazes (about
//! 60% of a skilled hand's pace). It flies on the flight computer, boosts only
//! on long legs, and pauses to look before each cut, as a player would. It
//! hauls metal and ore home, and cracks ice faces for the drones. The crew is
//! done once every tug is home and some wait would leave the whole board full.
//!
//! The tugs break down as they do in play. A pilot whose tug asks for a hand
//! lets go of the stick and repairs it from the player's messages alone
//! (`crew_bot.rs`), while the auto-cutter works on, and lets the bay finish
//! its jobs before flying again.

use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_4;

use glam::{DQuat, DVec3};

use super::docking::Dock;
use super::mining::{CATCH_POINT, CUTTING_HEAD};
use super::test_support::*;
use super::{Controls, World, WorldConfig};
use crate::game::campaign::{Lines, StageId, StagePlan, UpgradeId};
use crate::game::crew_bot::{Panels, tend};
use crate::game::cutter::Job;
use crate::game::harvesters::{FaceCracked, FaceFrame, ProjectedDay};
use crate::game::maintenance::Director;
use crate::game::meridian::LAYOUT;
use crate::game::mid_belt;
use crate::game::rocks::ParentRock;
use crate::protocol::{
    CrazeCheck, CutterJob, DockPhase, EntityId, Line, MissionPhase, PlayerId, Resource, Seat, ServerMsg, SwitchStates,
    SystemAction, SystemAlert, SystemPage, SystemStatus, SystemsState, TugSystem, Vec3,
};

/// s a player takes to read a scan and pick a block.
const LOOK_TIME: f64 = 8.0;
/// s a player takes to line up on a freed block.
const LINE_UP_TIME: f64 = 5.0;
/// The pilot boosts on legs longer than this, m.
const BOOST_LEG: f64 = 300.0;
/// A hold with less room than this, t, goes home.
const LEAST_ROOM: f64 = 18.0;
/// A tug with less propellant than this, t, goes home for more.
const LOW_PROPELLANT: f64 = 8.0;
/// s a player waits for a hot sink on one trip before taking the tug to the
/// bay: a loop on its last pump cools slowly, and one without coolant never does.
const COOLING_TIME: f64 = 600.0;
/// s a player takes to notice a light, and to wait for the bay at most.
const NOTICE_TIME: f64 = 4.0;
const BAY_TIME: f64 = 150.0;
/// The pilot leaves rocks that turn faster than this alone, rad/s.
const MOST_SPIN: f64 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Doing {
    Choosing,
    Travelling { rock: EntityId },
    Looking { rock: EntityId },
    Cutting { rock: EntityId },
    Crazing { rock: EntityId },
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
    /// s alongside the Meridian so far.
    in_bay: f64,
    /// s the auto-cutter has held off for the heat sink on this trip.
    cooling: f64,
    /// Sides of the rock tried and found cracked already.
    tries: u32,
    pub trips: u32,
    pub blocks: u32,
    pub faces: u32,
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
            in_bay: 0.0,
            cooling: 0.0,
            tries: 0,
            trips: 0,
            blocks: 0,
            faces: 0,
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
        let (thrust, aim) = (Vec3(wanted.to_array()), Vec3(aim.to_array()));
        let controls = Controls { thrust, aim, turn: false, roll: 0.0, boost };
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
            Doing::Looking { .. } | Doing::Cutting { .. } | Doing::Crazing { .. } => 1,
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
        self.mind_heat(world);
        match self.doing {
            Doing::Choosing => {
                if ship(world, self.player).effects.cutter_power <= 0.0 {
                    // Nothing aboard brings the laser back: the bay has to.
                    return self.start(Doing::GoingHome);
                }
                if ship(world, self.player).propellant < LOW_PROPELLANT {
                    return self.start(Doing::GoingHome);
                }
                let here = ship(world, self.player).position;
                let room = 60.0 - ship(world, self.player).cargo.total();
                let ice = self.wants == Resource::Ice;
                if room < LEAST_ROOM && !ice {
                    self.start(Doing::GoingHome);
                    return;
                }
                let taken = &self.given_up;
                // The drones have to fly to the ice; only the pilot to the rest.
                let from = if ice { world.mothership.position } else { here };
                let best = world
                    .rocks
                    .parents()
                    .filter(|(id, r)| {
                        r.resource == Some(self.wants)
                            && if ice { r.faces_left() > 0 } else { r.remaining > 8.0 }
                            && r.spin_rate < MOST_SPIN
                            && !taken.contains(id)
                    })
                    .min_by(|(_, a), (_, b)| a.position.distance(from).total_cmp(&b.position.distance(from)));
                let Some((rock, at)) = best else { return self.start(Doing::GoingHome) };
                let side = here - at.position;
                self.side = DVec3::new(side.x, side.y * 0.3, side.z).normalize_or(DVec3::NEG_X);
                if ice {
                    self.side = self.whole_side(world, rock);
                }
                self.tries = 0;
                self.start(Doing::Travelling { rock });
            }
            Doing::Travelling { rock } => {
                let r = world.rocks.parent(rock).unwrap();
                let s = ship(world, self.player);
                // Sensors on their backup don't see as far.
                let reach = 90.0 * s.effects.sensor_range;
                // A weak beam has to come closer to clear metal.
                let clears = 38.0 * (s.laser.head.power / 0.15 * s.effects.cutter_power).sqrt();
                let standoff = f64::min(if self.wants == Resource::Iron { clears.min(32.0) } else { 50.0 }, reach);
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
                if self.wants == Resource::Ice {
                    return self.craze(world, rock);
                }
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
                    Job::Kerf(_) if self.spent < 400.0 => self.keep_station(world, rock),
                    _ => {
                        world.cutter_job(self.player, CutterJob::Stop);
                        self.given_up.insert(rock);
                        self.start(Doing::Choosing);
                    }
                }
            }
            Doing::Crazing { rock } => match ship(world, self.player).laser.job() {
                Job::Crazing(_) if self.spent < 400.0 => self.keep_station(world, rock),
                job => {
                    self.faces += u32::from(*job == Job::Idle);
                    world.cutter_job(self.player, CutterJob::Stop);
                    self.start(Doing::Choosing);
                }
            },
            Doing::Catching { block } => self.catch(world, block),
            Doing::GoingHome => {
                self.fly(world, Self::home(world), DVec3::ZERO, None);
                let s = ship(world, self.player);
                let alongside = dock_phase(world, self.player) != DockPhase::Out;
                self.in_bay = if alongside { self.in_bay + DT } else { 0.0 };
                let bay = s.systems.bay(world.stock());
                let served = bay.is_some_and(|b| b.job.is_none() && b.queue.is_empty()) || self.in_bay > BAY_TIME;
                if alongside && served && s.cargo.total() == 0.0 && s.propellant > 12.0 {
                    self.trips += 1;
                    self.cooling = 0.0;
                    self.start(Doing::Choosing);
                }
            }
        }
    }

    /// Doesn't count the auto-cutter's wait for the heat sink as getting nowhere,
    /// until the wait is hopeless.
    fn mind_heat(&mut self, world: &World) {
        if !ship(world, self.player).laser.cooling() {
            return;
        }
        self.spent -= DT;
        self.cooling += DT;
        if self.cooling > COOLING_TIME {
            self.start(Doing::GoingHome);
        }
    }

    /// Hands the face just scanned to the auto-crazer, or flies round the rock
    /// to another side if the ice here is loose already.
    fn craze(&mut self, world: &mut World, rock: EntityId) {
        let check = world.craze_check(tug_of(world, self.player), ship(world, self.player));
        world.cutter_job(self.player, CutterJob::Craze { rock });
        if matches!(ship(world, self.player).laser.job(), Job::Crazing(_)) {
            self.start(Doing::Crazing { rock });
        } else if check == Some(CrazeCheck::AlreadyCracked) && self.tries < 6 {
            self.tries += 1;
            self.side = self.whole_side(world, rock);
            self.start(Doing::Travelling { rock });
        } else {
            self.given_up.insert(rock);
            self.start(Doing::Choosing);
        }
    }

    /// The side of `rock` nearest the pilot whose ice is still whole, as the
    /// pilot can see from anywhere: loose ice looks different.
    fn whole_side(&self, world: &World, rock: EntityId) -> DVec3 {
        let r = world.rocks.parent(rock).unwrap();
        let tug = tug_of(world, self.player);
        let sides = (0..8).flat_map(|n| {
            let round = DQuat::from_rotation_y(FRAC_PI_4 * f64::from(n)) * self.side;
            [round, (round + DVec3::Y).normalize_or(DVec3::Y), (round - DVec3::Y).normalize_or(DVec3::NEG_Y)]
        });
        let whole = sides.filter(|&side| {
            let at = r.orientation().inverse() * (side * r.surface_along(side));
            world.craze_check_at(tug, rock, at) == Some(CrazeCheck::Ready)
        });
        whole.max_by(|a, b| a.dot(self.side).total_cmp(&b.dot(self.side))).unwrap_or(self.side)
    }

    /// Keeps over the face under the beam as the rock turns, at the standoff.
    fn keep_station(&mut self, world: &mut World, rock: EntityId) {
        let s = ship(world, self.player);
        let r = world.rocks.parent(rock).unwrap();
        let face = r.orientation() * s.job_site.unwrap().frame.at;
        let out = face.normalize_or(self.side);
        self.side = out;
        let (near, far) = s.laser.readout().band;
        let target = r.position + face + out * ((near + far) / 2.0) - s.orientation * CUTTING_HEAD;
        self.fly(world, target, DVec3::ZERO, None);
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

/// What a crew sets out to fill the board to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Goal {
    Floors,
    Targets,
    /// A third more than the targets, for a crew that stays on to shop: the
    /// metal, the ore, and two ice faces over those that meet the target.
    ThirdMore,
}

impl Goal {
    /// Ice faces the crew cracks once it has all the water it needs.
    fn spare_faces(self) -> usize {
        if self == Goal::ThirdMore { 2 } else { 0 }
    }

    fn needs(self, world: &World, line: Line, day: f64) -> f64 {
        let plan = world.mission.window.plan();
        match self {
            Goal::Floors => plan.floor(line, day),
            Goal::Targets => plan.target(line, day),
            Goal::ThirdMore if line == Line::Water => plan.target(line, day),
            Goal::ThirdMore => plan.target(line, day) * 4.0 / 3.0,
        }
    }
}

/// The wait that leaves the water line furthest over what `goal` needs, and
/// by how much, kt. Under nothing: no wait is long enough.
fn best_wait(world: &World, goal: Goal) -> (f64, f64) {
    let day = world.mission.window.day();
    let over = |d: &ProjectedDay| d.water - goal.needs(world, Line::Water, day + d.day);
    let by_day = world.project_harvest().by_day;
    by_day.iter().map(|d| (d.day, over(d))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}

/// What a line still lacks, in minutes of one pilot's work. Water comes from
/// faces: each is about 3.9 kt and two and a half minutes. `faces_to_spare`
/// is how many more the crew wants than the water takes.
fn minutes_short(world: &World, resource: Resource, goal: Goal, faces_to_spare: usize) -> f64 {
    let (line, per_minute) = match resource {
        Resource::Ice => {
            let short = (-best_wait(world, goal).1).max(0.0) / 3.9;
            return (short + faces_to_spare as f64) * 2.5;
        }
        Resource::Iron => (Line::NickelIron, 5.2),
        Resource::Platinum => (Line::PgmOre, 11.0),
    };
    // What waits in the holds counts too, as a player would count it.
    let coming: f64 = world.ships.values().map(|s| s.haul[resource]).sum();
    (goal.needs(world, line, 0.0) - world.held()[line] - coming).max(0.0) / per_minute
}

/// What a player has been told of their tug's systems.
#[derive(Default)]
struct News {
    state: Option<SystemsState>,
    heard: Option<f64>,
    refused: bool,
}

/// Pilots at work in one belt, each alone in a tug. One repairs at a time: a
/// second tug that asks for a hand waits until the first repair is done.
struct Crew {
    world: World,
    miners: Vec<Miner>,
    news: Vec<News>,
    /// What the crew fills the board to; `None` leaves each pilot on one resource.
    goal: Option<Goal>,
    /// Ice faces cracked when they first held all the water the goal needs.
    enough_faces: Option<usize>,
    /// The pilot at a panel, who isn't flying.
    at_panel: Option<usize>,
    repairs: u32,
    /// s at the panels.
    repairing: f64,
    clock: f64,
}

impl Crew {
    fn new(world: World, miners: Vec<Miner>, goal: Option<Goal>) -> Self {
        let news = miners.iter().map(|_| News::default()).collect();
        Self { world, miners, news, goal, enough_faces: None, at_panel: None, repairs: 0, repairing: 0.0, clock: 0.0 }
    }

    /// One tick: whoever isn't at a panel flies on.
    fn tick(&mut self) {
        for i in 0..self.miners.len() {
            let player = self.miners[i].player;
            self.world.touch(player);
            if self.at_panel == Some(i) {
                self.world.set_input(player, aimed(DVec3::ZERO, DVec3::ZERO));
                continue;
            }
            if self.miners[i].doing == Doing::Choosing {
                self.choose(i);
            }
            self.miners[i].play(&mut self.world);
        }
        self.world.step(DT);
        self.clock += DT;
        self.repairing += if self.at_panel.is_some() { DT } else { 0.0 };
        for (to, msg) in self.world.take_private() {
            let Some(i) = self.miners.iter().position(|m| m.player == to) else { continue };
            match msg {
                ServerMsg::Systems(state) => self.news[i].state = Some(state),
                ServerMsg::Probe { signal, .. } => self.news[i].heard = Some(signal),
                ServerMsg::SystemRefused { .. } => self.news[i].refused = true,
                _ => {}
            }
        }
    }

    /// Ice faces the crew still wants over those that met its goal's water.
    fn faces_to_spare(&mut self, goal: Goal) -> usize {
        let cracked = self.world.harvest.sites().len();
        if self.enough_faces.is_none() && best_wait(&self.world, goal).1 >= 0.0 {
            self.enough_faces = Some(cracked);
        }
        (self.enough_faces.unwrap_or(cracked) + goal.spare_faces()).saturating_sub(cracked)
    }

    /// Sends pilot `i` after what the board lacks most.
    fn choose(&mut self, i: usize) {
        let Some(goal) = self.goal else { return };
        let to_spare = self.faces_to_spare(goal);
        // Two pilots start from opposite ends of the list.
        let mut short: Vec<_> = Resource::ALL.map(|r| (minutes_short(&self.world, r, goal, to_spare), r)).into();
        short.sort_by(|a, b| b.0.total_cmp(&a.0));
        short.retain(|(minutes, _)| *minutes > 0.0);
        match short.get(i).or(short.first()) {
            Some(&(_, wants)) => self.miners[i].wants = wants,
            None => self.miners[i].start(Doing::GoingHome),
        }
    }

    /// Flies on, and sees to every tug that asks for a hand.
    fn work(&mut self) {
        self.tick();
        for i in 0..self.miners.len() {
            let asks = |s: &SystemsState| s.bay.is_none() && s.alerts.iter().any(|a| a.status >= SystemStatus::Caution);
            if !self.news[i].state.as_ref().is_some_and(asks) {
                continue;
            }
            for _ in 0..(NOTICE_TIME / DT) as u32 {
                self.tick();
            }
            self.at_panel = Some(i);
            self.repairs += u32::from(tend(&mut AtPanels { crew: self, pilot: i }));
            self.at_panel = None;
            let player = self.miners[i].player;
            self.world.open_system(player, None);
        }
    }
}

/// One pilot at the panels of their own tug.
struct AtPanels<'a> {
    crew: &'a mut Crew,
    pilot: usize,
}

impl AtPanels<'_> {
    fn player(&self) -> PlayerId {
        self.crew.miners[self.pilot].player
    }

    fn news(&mut self) -> &mut News {
        &mut self.crew.news[self.pilot]
    }
}

impl Panels for AtPanels<'_> {
    fn alerts(&self) -> Vec<SystemAlert> {
        self.crew.news[self.pilot].state.as_ref().map(|s| s.alerts.clone()).unwrap_or_default()
    }

    fn switches(&self) -> SwitchStates {
        self.crew.news[self.pilot].state.as_ref().expect("told by now").switches
    }

    fn page(&mut self, system: TugSystem) -> SystemPage {
        let player = self.player();
        self.crew.world.open_system(player, Some(system));
        self.news().state = None;
        loop {
            self.crew.tick();
            if let Some(page) = self.news().state.as_ref().and_then(|s| s.page.clone()) {
                return page;
            }
        }
    }

    fn act(&mut self, action: SystemAction) -> bool {
        let player = self.player();
        self.news().refused = false;
        self.crew.world.interact(player, action);
        self.wait(0.2);
        !self.news().refused
    }

    fn probe(&mut self, zone: u32, panel: u32) -> f64 {
        let player = self.player();
        self.news().heard = None;
        loop {
            self.crew.world.interact(player, SystemAction::Probe { zone, panel });
            self.wait(0.2);
            if let Some(signal) = self.news().heard {
                return signal;
            }
        }
    }

    fn hold_fire(&mut self, hold: bool) {
        let player = self.player();
        self.crew.world.cutter_job(player, CutterJob::Auto { on: !hold });
    }

    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds / DT).round() as u32 {
            self.crew.tick();
        }
    }
}

struct Stop {
    /// Minutes of play until the crew could vote for the wait that fills the board.
    minutes: f64,
    /// Ice faces cracked by then.
    faces: f64,
    /// The best wait, days, and the water it leaves over what the goal needs, kt.
    wait: f64,
    over: f64,
    /// Nickel-iron and platinum ore over what the goal needs, t, once the
    /// wait's overhaul is paid for.
    spare: [f64; 2],
    /// Repairs made, and minutes at the panels.
    repairs: f64,
    repairing: f64,
    /// What came in and when: minutes, faces cracked so far, and the tonnes
    /// of nickel-iron and ore aboard the Meridian.
    log: Vec<(f64, usize, [f64; 2])>,
}

/// `pilots` players, each alone in a tug, on arrival in the belt `seed` makes.
/// Without `faults` nothing breaks down, though the cutting still dirties the
/// lasers' windows.
fn crew(seed: u64, pilots: u32, goal: Goal, faults: bool) -> Crew {
    let mut world = World::new(WorldConfig { seed, quota_scale: 1.0 });
    if !faults {
        world.set_drill(Director::Scripted(Vec::new()));
    }
    world.add_player(P1);
    let mut miners = vec![Miner::new(P1, Resource::Iron)];
    if pilots == 2 {
        world.add_player(P2);
        let other = other_tug(&world, P1);
        assert!(world.take_seat(P2, other, Seat::Pilot));
        miners.push(Miner::new(P2, Resource::Ice));
    }
    Crew::new(world, miners, Some(goal))
}

/// Plays a stop until `crew` has done what `goal` takes, or `None` after two hours.
fn play_stop(crew: &mut Crew, goal: Goal) -> Option<Stop> {
    let mut log: Vec<(f64, usize, [f64; 2])> = Vec::new();
    while crew.clock < 120.0 * 60.0 {
        crew.work();
        let world = &crew.world;
        let aboard = [Line::NickelIron, Line::PgmOre].map(|l| world.held()[l]);
        let faces = world.harvest.sites().len();
        // A tug alongside unloads over many ticks: one entry a minute is enough.
        let news = |&(at, had, tonnes): &(f64, usize, [f64; 2])| {
            faces > had || (aboard[0] + aboard[1] > tonnes[0] + tonnes[1] + 1.0 && crew.clock / 60.0 > at + 1.0)
        };
        if log.last().map_or(faces > 0 || aboard[0] + aboard[1] > 0.0, news) {
            log.push((crew.clock / 60.0, faces, aboard));
        }
        let home = world.ships.values().all(|s| world.mothership.dock_phase(s) != DockPhase::Out);
        // A wait overhauls the tugs, and the nickel-iron for that is off the board.
        let bill = |l| if l == Line::NickelIron { world.overhaul_bill().nickel_iron } else { 0.0 };
        let spare = [Line::NickelIron, Line::PgmOre].map(|l| world.held()[l] - bill(l) - goal.needs(world, l, 0.0));
        if home && spare.iter().all(|&t| t >= 0.0) {
            let (wait, over) = best_wait(world, goal);
            if over >= 0.0 && crew.faces_to_spare(goal) == 0 {
                let world = &crew.world;
                return Some(Stop {
                    minutes: crew.clock / 60.0,
                    faces: world.harvest.sites().len() as f64,
                    wait,
                    over,
                    spare,
                    repairs: f64::from(crew.repairs),
                    repairing: crew.repairing / 60.0,
                    log,
                });
            }
        }
    }
    None
}

/// Plays the same stop in eight belts at once.
fn play_belts(pilots: u32, goal: Goal, faults: bool) -> Vec<Stop> {
    std::thread::scope(|scope| {
        let runs: Vec<_> =
            (1..=8).map(|seed| scope.spawn(move || play_stop(&mut crew(seed, pilots, goal, faults), goal))).collect();
        runs.into_iter().map(|run| run.join().unwrap().expect("done within two hours")).collect()
    })
}

fn mean(of: &[f64]) -> f64 {
    of.iter().sum::<f64>() / of.len() as f64
}

/// The owner's range: 40 to 55 minutes for one player to every target, 25 to
/// 35 for two, and the floors at about half to two thirds of that. A belt can
/// be kind or mean, so the average over the belts has to be in the range, and
/// each belt only near it.
#[test]
#[ignore = "plays hours of mining; run it in release"]
fn a_crew_can_fill_the_board() {
    let mut targets = 0.0;
    for (pilots, goal, average, single) in [
        (1, Goal::Targets, 40.0..55.0, 32.0..65.0),
        (1, Goal::Floors, 20.0..37.0, 15.0..40.0),
        (2, Goal::Targets, 25.0..35.0, 18.0..40.0),
        (2, Goal::Floors, 12.0..24.0, 9.0..25.0),
    ] {
        let stops = play_belts(pilots, goal, true);
        let of = |f: fn(&Stop) -> f64| stops.iter().map(f).collect::<Vec<_>>();
        let (minutes, waits) = (of(|s| s.minutes), of(|s| s.wait));
        let mean = mean(&minutes);
        println!("{pilots} pilot(s), {goal:?}: {mean:.0} min on average, {minutes:.0?}");
        println!("  {:.0?} repairs, {:.1?} min at the panels", of(|s| s.repairs), of(|s| s.repairing));
        println!("  {:.0?} faces, best wait {waits:.0?} days, {:.1?} kt over", of(|s| s.faces), of(|s| s.over));
        println!("  {:.0?} t nickel-iron over, {:.0?} t ore over", of(|s| s.spare[0]), of(|s| s.spare[1]));
        if matches!(goal, Goal::Targets) {
            for (at, faces, [iron, ore]) in &stops[0].log {
                println!("    minute {at:2.0}: {faces} faces, {iron:.0} t nickel-iron, {ore:.0} t ore");
            }
        }
        assert!(average.contains(&mean), "{mean:.0} min on average, not in {average:?}");
        assert!(minutes.iter().all(|m| single.contains(m)), "{minutes:.0?} min, not in {single:?}");
        assert!(waits.iter().all(|w| (20.0..55.0).contains(w)), "neither no wait nor the longest: {waits:.0?}");
        match goal {
            Goal::Targets => targets = mean,
            Goal::Floors | Goal::ThirdMore => {
                assert!((0.45..0.7).contains(&(mean / targets)), "{:.2} of the way", mean / targets)
            }
        }
    }
}

/// Prints what breaking down adds to a stop: the same belts with the fault
/// director on and off.
#[test]
#[ignore = "prints what faults cost and checks nothing"]
fn measure_faults() {
    for (pilots, goal) in [(1, Goal::Targets), (2, Goal::Targets)] {
        for faults in [true, false] {
            let stops = play_belts(pilots, goal, faults);
            let of = |f: fn(&Stop) -> f64| mean(&stops.iter().map(f).collect::<Vec<_>>());
            println!(
                "{pilots} pilot(s), {goal:?}, faults {faults}: {:.1} min, {:.1} repairs, {:.1} min at the panels",
                of(|s| s.minutes),
                of(|s| s.repairs),
                of(|s| s.repairing),
            );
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
            if resource == Resource::Ice {
                let slow = || rocks.iter().filter(|(_, r)| r.spin_rate < MOST_SPIN);
                let mut near: Vec<_> = slow().map(|(_, r)| (r.position.length(), r.faces_total())).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                println!("  the nearest slow ones, m and faces: {:.0?}", &near[..near.len().min(8)]);
            }
        }
    }
    for resource in Resource::ALL {
        for seed in 1..=5 {
            let mut world = World::new(WorldConfig { seed, quota_scale: 100.0 });
            world.add_player(P1);
            let mut crew = Crew::new(world, vec![Miner::new(P1, resource)], None);
            while crew.clock < 20.0 * 60.0 {
                crew.work();
            }
            let (world, m) = (&crew.world, &crew.miners[0]);
            if resource == Resource::Ice {
                let faces: Vec<_> = world.harvest.sites().iter().map(|s| world.harvest.distance(s)).collect();
                println!("Ice seed {seed}: {} faces in 20 min, {faces:.0?} m out, {:.0?} s", m.faces, m.times);
                continue;
            }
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

/// Prints what cracking the faces nearest the Meridian is worth: the best wait
/// and the water it leaves over the target, for each belt.
#[test]
#[ignore = "prints what waits are worth and checks nothing"]
fn measure_waits() {
    for seed in 1..=8 {
        let world = World::new(WorldConfig { seed, quota_scale: 1.0 });
        let plan = world.mission.window.plan().clone();
        let slow = |(_, r): &(EntityId, &ParentRock)| r.resource == Some(Resource::Ice) && r.spin_rate < MOST_SPIN;
        let mut rocks: Vec<_> = world.rocks.parents().filter(slow).collect();
        rocks.sort_by(|(_, a), (_, b)| a.position.length().total_cmp(&b.position.length()));
        let faces: Vec<_> =
            rocks.iter().flat_map(|(id, r)| vec![(*id, r.position); r.faces_total() as usize]).collect();
        let mut row = format!("seed {seed}:");
        for count in 4..=11 {
            let mut harvest = world.harvest.clone();
            for &(rock, position) in &faces[..count] {
                let frame = FaceFrame { at: DVec3::Z, right: DVec3::X, up: DVec3::Y };
                harvest.crack_face(FaceCracked {
                    rock,
                    position,
                    frame,
                    loose: 55.0 / 64.0,
                    cells: [255; 8],
                    burst: 0,
                });
            }
            let projection = harvest.project(60.0, |day| plan.spread(day));
            let over = |d: &ProjectedDay| d.water - plan.target(Line::Water, d.day);
            let met = projection.by_day.iter().find(|d| over(d) >= 0.0).map(|d| d.day);
            let best = projection.by_day.iter().max_by(|a, b| over(a).total_cmp(&over(b))).unwrap();
            let last = over(projection.by_day.last().unwrap());
            let met = met.map_or("never".into(), |d| format!("d{d:.0}"));
            row += &format!("  {count}: {met}/d{:.0} {:+.1}/{last:+.1}", best.day, over(best));
        }
        println!("{row}");
    }
}

/// What a crew banked at one stop and bought in the shop after it.
struct Shopping {
    minutes: f64,
    /// Over the targets once the burn is settled and the bay is done: water in
    /// kt, the rest in t.
    bank: Lines,
    bought: Vec<UpgradeId>,
}

/// Plays `stops` stops with a shop after each. The crew researches in the
/// lab's order, waits as long as is best, leaves, and buys the cheapest
/// upgrade it can until it can buy none. A crew that gets stuck for two hours
/// gives the voyage up, and the stops it finished come back.
fn play_voyage(seed: u64, pilots: u32, goal: Goal, stops: u32) -> Vec<Shopping> {
    let mut crew = crew(seed, pilots, goal, true);
    let players: Vec<PlayerId> = crew.miners.iter().map(|m| m.player).collect();
    crew.world.step(DT);
    for id in mid_belt::RESEARCH {
        crew.world.queue_research(P1, id).unwrap();
    }
    (0..stops)
        .map_while(|_| {
            crew.clock = 0.0;
            crew.enough_faces = None;
            let stop = play_stop(&mut crew, goal)?;
            let world = &mut crew.world;
            // The pilots end alongside, a few metres short of their berths.
            world.ships.values_mut().for_each(|s| s.dock = Dock::Docked);
            steps(world, 5.0);
            let days = world.propose_wait(P1, stop.wait.round()).expect("a wait to vote on");
            players.iter().for_each(|&p| _ = world.vote_wait(p, true, days));
            assert!(step_until(world, 60.0, |w| w.mission.window.day() >= stop.wait.round() - 1e-6));
            steps(world, 1.0);
            // A wait to the close ends in the burn by itself.
            if world.mission.on_station() {
                players.iter().for_each(|&p| assert!(world.vote_leave(p, true), "{:?}", world.held()));
            }
            assert!(step_until(world, 120.0, |w| w.mission.phase == MissionPhase::Shop));
            let bank = world.campaign.ledger().stock;
            let mut bought = Vec::new();
            let share = |id: UpgradeId| {
                let (price, plan) = (mid_belt::price(id, 1.0).lines, StagePlan::on_time(StageId::MidBelt));
                plan.lines().iter().map(|&l| price[l] / bank[l].max(1.0)).sum::<f64>()
            };
            let mut list = mid_belt::UPGRADES;
            list.sort_by(|&a, &b| share(a).total_cmp(&share(b)));
            while let Some(&id) = list.iter().find(|&&id| world.buy_upgrade(P1, id).is_ok()) {
                bought.push(id);
            }
            players.iter().for_each(|&p| _ = world.vote_start(p, true));
            assert!(step_until(world, 60.0, |w| w.mission.on_station()));
            let wants = [Resource::Iron, Resource::Ice];
            crew.miners = players.iter().zip(wants).map(|(&p, wants)| Miner::new(p, wants)).collect();
            crew.news = players.iter().map(|_| News::default()).collect();
            Some(Shopping { minutes: stop.minutes, bank, bought })
        })
        .collect()
}

/// Holds the prices to what crews can pay over their first three stops: about
/// one upgrade a stop for a crew that leaves on its targets, and about two,
/// never over three, for one that brings a third more.
#[test]
#[ignore = "plays hours of mining; run it in release"]
fn a_crew_affords_about_an_upgrade_a_stop() {
    const STOPS: u32 = 3;
    const BELTS: u64 = 32;
    for (pilots, goal, average) in [
        (1, Goal::Targets, 0.9..1.6),
        (2, Goal::Targets, 0.9..1.6),
        (1, Goal::ThirdMore, 1.6..3.0),
        (2, Goal::ThirdMore, 1.6..3.0),
    ] {
        let voyages: Vec<Vec<Shopping>> = std::thread::scope(|scope| {
            // Each stop takes the next seed, so the voyages start ten apart.
            let runs: Vec<_> =
                (1..=BELTS).map(|seed| scope.spawn(move || play_voyage(seed * 10, pilots, goal, STOPS))).collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        let finished: Vec<_> = voyages.iter().filter(|v| v.len() == STOPS as usize).collect();
        let bought: Vec<f64> = finished.iter().flat_map(|v| v.iter().map(|s| s.bought.len() as f64)).collect();
        println!(
            "{pilots} pilot(s), {goal:?}: {:.2} upgrades a stop, {} of {BELTS} voyages",
            mean(&bought),
            finished.len()
        );
        for stop in 0..STOPS as usize {
            let of = |f: fn(&Shopping) -> f64| mean(&finished.iter().map(|v| f(&v[stop])).collect::<Vec<_>>());
            println!(
                "  stop {}: {:.0} min, banked {:.1} kt water, {:.1} t nickel-iron, {:.1} t ore; bought {:.1}",
                stop + 1,
                of(|s| s.minutes),
                of(|s| s.bank.water),
                of(|s| s.bank.nickel_iron),
                of(|s| s.bank.pgm_ore),
                of(|s| s.bought.len() as f64),
            );
        }
        for id in mid_belt::UPGRADES {
            let owners = finished.iter().filter(|v| v.iter().any(|s| s.bought.contains(&id))).count();
            println!("    {id:?}: {:.0}% of crews", 100.0 * owners as f64 / finished.len() as f64);
        }
        assert!(finished.len() as u64 + 3 >= BELTS, "{} crews got stuck", BELTS - finished.len() as u64);
        assert!(average.contains(&mean(&bought)), "{:.2} upgrades a stop, not in {average:?}", mean(&bought));
    }
}
