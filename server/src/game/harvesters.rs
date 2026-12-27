//! The Meridian's water line: harvester drones and the refinery.
//!
//! Tugs crack ice faces open with the cutter's Crazing mode. Each cracked
//! face becomes a harvest site holding a few kilotonnes of broken ice, more
//! for a cleaner crack. A fleet of drones scoops the ice into bags and ferries
//! them to the refinery intake at the Meridian's waist, where the refinery
//! melts and filters it into the tanks. Clean ice the tugs haul goes into the
//! same tanks, and the tugs' propellant comes out of them. Water here is
//! always in kilotonnes (kt).
//!
//! The refinery's throughput is the real limit. The drones keep the refinery
//! fed while there are cracked faces close enough. Faces are finite, so the
//! backlog runs dry, and then the line stops while the departure target (the
//! burn window's) keeps rising. That is where the surplus peaks.
//!
//! Two kinds of time. During play, `step` runs in real seconds: the drones
//! visibly fly at 0.25 m/s, and the refinery makes about 8 kg/s, honest but
//! negligible next to a departure. Days pass only when the docked crew
//! waits: `advance` runs the whole wait in one go, and `project` runs a
//! clone through the same pieces for the wait screen, so a wait brings in
//! exactly what the screen promised. The swarm drifts apart only during
//! waits, so trips grow with its spread, and afterwards the world moves the
//! sites with their rocks (`relay`).
//!
//! Stage 1 has no water line: its water was carried from cislunar space.
//!
//! world/harvest.rs connects the water line to the cutter, the rocks and the
//! departure board. Design note: docs/design/systems/harvesters.md.

use glam::DVec3;

use super::campaign::{Loadout, StageId, StagePlan};
use crate::protocol::EntityId;

// Refinery. Its rate is the campaign's (`Loadout::refinery_rate`): 0.7 kt of
// water a day stock, about 8 kg/s, from about 5 MW of melters at about
// 0.56 MJ/kg to warm ice from 150 K and melt it. Each refinery upgrade adds
// about as much again for a further 5 MW. A refinery upgrade adds no drones:
// drones are their own upgrade.
/// Broken ice the intake bunker holds ahead of the melters, kt: about five
/// hours of base throughput, so the refinery runs on briefly after the drones stop.
const BUNKER_CAPACITY: f64 = 0.15;

// Harvest sites.
/// Ice the drones can take from a face cracked to exactly [`MIN_LOOSE`], kt
/// (tuning). Crazing shatters a layer about 6.5 m deep across a patch about
/// 35 m wide: about 8,000 m³ of porous ice at about 0.6 t/m³, or 4.8 kt. The
/// drones take only what's loose.
pub const SITE_WATER: f64 = 3.5;
/// The loose share at which the cutter calls a face cracked. Less doesn't
/// count; a cleaner crack yields more, up to a third more at 100%.
pub const MIN_LOOSE: f64 = 0.75;
/// Share of a face's ice lost to each volatile pocket that burst while
/// crazing (tuning): the steam scatters it.
pub const BURST_LOSS: f64 = 0.05;
/// A site with less unclaimed ice than this share of a bag is worked out.
const DEPLETED: f64 = 1e-6;

// Drones. All tuning values.
/// The stock fleet. Drone flight is its own upgrade, separate from the refinery's.
pub const DRONE_COUNT: u32 = 8;
/// Broken ice per bag, kt (15 t): about 30 m³ of loose ice at 0.5 t/m³, a
/// quarter of a tug's hold.
const DRONE_CAPACITY: f64 = 0.015;
/// Average transit speed, m/s: proximity-operations pace, at which a bump
/// with a rock harms neither the drone nor its loose bag.
pub const DRONE_SPEED: f64 = 0.25;
/// Scooping and bagging one load of ice the cutter has already broken.
const LOAD_TIME: f64 = 30.0 * 60.0; // s
/// Handing a bag to the intake and turning round.
const UNLOAD_TIME: f64 = 15.0 * 60.0; // s
/// Flying from the intake back to a cell on the hull, with no ice to fetch.
const STOW_TIME: f64 = 5.0 * 60.0; // s
/// Saddles at the intake: drones that can hand over a bag at once.
pub const SADDLES: usize = 2;

// Time.
const SECONDS_PER_DAY: f64 = 86_400.0;
const HOURS_PER_DAY: f64 = 24.0;
/// A wait runs in pieces this long, so it plays out like many small steps.
const PIECE: f64 = 3_600.0; // s
/// The longest stretch `step`, `advance` or `project` runs at once, days. A
/// guard against bad input: the burn window keeps waits inside the window.
const MAX_WAIT: f64 = 365.0;

/// Where a cracked face is on its rock, in the rock's own (unturned) frame:
/// the face's centre on the surface, and the directions its grid of cells
/// runs across it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceFrame {
    pub at: DVec3,
    /// Along the grid's rows, a unit vector.
    pub right: DVec3,
    /// Up the grid's columns, a unit vector.
    pub up: DVec3,
}

/// A tug's cutter cracked an ice face open (Crazing mode). The world hands
/// one to [`Harvest::crack_face`] once the rock has given up the face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceCracked {
    pub rock: EntityId,
    /// Where the face is, world space.
    pub position: DVec3,
    pub frame: FaceFrame,
    /// Share of the face loose when the cutter called it done: at least
    /// [`MIN_LOOSE`] to count, up to 1.
    pub loose: f64,
    /// The cells that came loose: one bit a cell, one byte a row, top row first.
    pub cells: [u8; 8],
    /// Volatile pockets that burst while crazing.
    pub burst: u32,
}

/// Ice the drones can take from a face cracked to `loose` with `burst`
/// pockets burst, kt: [`SITE_WATER`] at the minimum loose share, rising in
/// proportion to a third more at 100%, less [`BURST_LOSS`] for each pocket.
/// `None` below the minimum, or for a share that isn't a number.
pub fn face_water(loose: f64, burst: u32) -> Option<f64> {
    if loose.is_nan() || loose < MIN_LOOSE {
        return None;
    }
    Some(SITE_WATER * loose.min(1.0) / MIN_LOOSE * (1.0 - BURST_LOSS).powf(f64::from(burst)))
}

/// What a stage's water line starts with. The campaign's upgrades change
/// the refinery rate (melters) and the drone count (drone flight), each on
/// its own.
#[derive(Debug, Clone, PartialEq)]
pub struct HarvestConfig {
    /// False at stage 1, whose water was carried from cislunar space.
    pub water_line: bool,
    /// kt of water a day.
    pub refinery_rate: f64,
    pub drones: u32,
    /// kt per bag.
    pub drone_capacity: f64,
    /// kt of broken ice the intake bunker holds.
    pub bunker: f64,
    /// Multiplies what a cracked face holds.
    pub site_scale: f64,
    /// Water in the tanks on arrival, kt.
    pub starting_water: f64,
}

impl HarvestConfig {
    /// The water line at the stop `plan` describes, with the upgrades in the
    /// plan's loadout. `scale` is the server's `QUOTA_SCALE`: it multiplies
    /// every amount and leaves every time alone, so a quick game keeps the
    /// same days.
    pub fn for_plan(plan: &StagePlan, scale: f64) -> Self {
        Self {
            water_line: plan.stage != StageId::ALL[0],
            starting_water: plan.carried.water,
            ..Self::fitted(&plan.loadout, scale)
        }
    }

    /// The water line `loadout` makes, with empty tanks.
    pub fn fitted(loadout: &Loadout, scale: f64) -> Self {
        Self {
            water_line: true,
            refinery_rate: loadout.refinery_rate * scale,
            drones: DRONE_COUNT + loadout.extra_drones,
            drone_capacity: DRONE_CAPACITY * scale,
            bunker: BUNKER_CAPACITY * scale,
            site_scale: scale,
            starting_water: 0.0,
        }
    }

    /// How far out a face can be before the drones fall behind the refinery, m.
    pub fn keeps_up_to(&self) -> f64 {
        let trip = f64::from(self.drones) * self.drone_capacity / self.refinery_rate * SECONDS_PER_DAY;
        ((trip - LOAD_TIME - UNLOAD_TIME) / 2.0 * DRONE_SPEED).max(0.0)
    }
}

/// A cracked face's index in [`Harvest::sites`], in the order they were cracked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SiteId(pub u32);

/// A face cracked this stage. It stays on the list once worked out.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub id: SiteId,
    pub rock: EntityId,
    /// World space, as laid at [`Harvest::laid_spread`].
    pub position: DVec3,
    pub frame: FaceFrame,
    pub loose: f64,
    pub cells: [u8; 8],
    /// Ice the face gave when cracked, kt.
    pub water: f64,
    /// Not yet claimed by a drone, kt. Zero once worked out.
    pub remaining: f64,
    /// Handed to the refinery so far, kt. The rest of what was claimed is in bags.
    pub delivered: f64,
}

impl Site {
    pub fn worked_out(&self) -> bool {
        self.remaining <= 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DronePhase {
    /// In its cell on the hull, with nothing to fetch.
    Idle,
    /// Flying to its face, from its cell or from the saddle it left.
    Outbound,
    Loading,
    Inbound,
    /// Back with a full bag, waiting for a free saddle and room in the bunker.
    Holding,
    Unloading,
    /// Flying from the intake to its cell: there is no more ice to fetch.
    Stowing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Drone {
    pub phase: DronePhase,
    /// The site of the current trip. It may be worked out already.
    pub site: Option<SiteId>,
    /// Ice claimed at the site, or in the bag, kt.
    pub load: f64,
    /// The saddle the drone is on, or set out from on this trip. `None`: it
    /// set out from its cell.
    pub saddle: Option<u8>,
    /// How long the current phase takes in all, s. Zero for an untimed one.
    pub takes: f64,
    /// Seconds left in a timed phase.
    pub left: f64,
    /// One-way flight time of the current trip, s.
    leg: f64,
}

impl Drone {
    const IDLE: Drone =
        Drone { phase: DronePhase::Idle, site: None, load: 0.0, saddle: None, takes: 0.0, left: 0.0, leg: 0.0 };

    fn start(&mut self, phase: DronePhase, takes: f64) {
        (self.phase, self.takes, self.left) = (phase, takes, takes);
    }
}

/// What holds the line back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// No water line at this stage, or the drones are recalled.
    Off,
    /// The refinery runs flat out; the drones could bring more.
    Refinery,
    /// The nearest face is too far for the drones to keep the refinery fed.
    Drones,
    /// No cracked face left: the refinery works through what's in hand, then stops.
    Faces,
}

/// The water line at a glance.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterBoard {
    /// kt of water a day while the nearest open face lasts, at today's
    /// spread: the refinery's rate, or the drones' if they can't keep up.
    pub supply: f64,
    pub limit: Limit,
    /// Cracked faces with ice left to claim.
    pub faces: usize,
    /// Ice still to refine, kt: on the faces, in bags and in the bunker.
    pub backlog: f64,
    /// Days of drone work until the backlog is refined, at today's spread.
    pub backlog_days: f64,
}

/// A wait run forward on a copy of the line, for the wait screen.
#[derive(Debug, Clone, PartialEq)]
pub struct HarvestProjection {
    /// The line at each whole day from now (day 0 is now), and at the end of
    /// the wait if that falls between days. Never empty.
    pub by_day: Vec<ProjectedDay>,
    /// How each site fares, in site order.
    pub faces: Vec<FaceYield>,
    /// Days from now when the last cracked face is worked out, to the hour:
    /// `Some(0.0)` with none open now, `None` if they outlast the wait or
    /// there's no water line. The tanks fill for one more trip after it.
    pub dry: Option<f64>,
}

impl HarvestProjection {
    /// The line after a wait of `days`, one of the days in [`Self::by_day`].
    pub fn after(&self, days: f64) -> &ProjectedDay {
        let reached = self.by_day.iter().find(|d| d.day + 1e-6 >= days);
        reached.or(self.by_day.last()).expect("day 0 is always there")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectedDay {
    /// Days from now.
    pub day: f64,
    /// In the tanks, kt.
    pub water: f64,
    /// In the drones' bags and the bunker, kt: a burn that day brings it in.
    pub in_hand: f64,
    /// Handed to the refinery from each site since now, kt, in site order.
    /// The tanks lag the drones by the bunker, at most 150 t.
    pub delivered: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceYield {
    pub site: SiteId,
    /// Handed to the refinery during the wait, kt.
    pub delivered: f64,
    /// Days from now when the drones claim the last of its ice, to the hour.
    /// `Some(0.0)`: worked out already. `None`: it outlasts the wait.
    pub dry: Option<f64>,
}

/// The Meridian's water line for one stage: harvest sites, drones, the
/// refinery and the tanks. Cheap to clone, so the wait screen can run a copy forward.
#[derive(Debug, Clone)]
pub struct Harvest {
    config: HarvestConfig,
    /// The drones are working: false at stage 1 and after the recall.
    open: bool,
    /// Where the drones deliver: the refinery intake by the bay, world space.
    intake: DVec3,
    /// In the tanks, kt.
    water: f64,
    /// Delivered ice waiting for the melters, kt.
    bunker: f64,
    /// Every face cracked this stage. A `SiteId` is its index.
    sites: Vec<Site>,
    drones: Vec<Drone>,
    /// The swarm's spread now: its size relative to window open.
    spread: f64,
    /// The spread the sites' positions were laid at.
    laid_spread: f64,
    /// Goes up whenever a site or a drone's phase changes.
    revision: u32,
}

impl Harvest {
    /// `intake` is where drones unload: the refinery, next to the bay. The
    /// swarm starts at window open, spread 1.
    pub fn new(config: HarvestConfig, intake: DVec3) -> Self {
        debug_assert!(
            !config.water_line || (config.refinery_rate > 0.0 && config.drones > 0 && config.drone_capacity > 0.0),
            "a water line needs a working refinery and drones"
        );
        let drones = if config.water_line { config.drones as usize } else { 0 };
        Self {
            open: config.water_line,
            intake,
            water: config.starting_water,
            bunker: 0.0,
            sites: Vec::new(),
            drones: vec![Drone::IDLE; drones],
            spread: 1.0,
            laid_spread: 1.0,
            revision: 0,
            config,
        }
    }

    /// Opens a harvest site at a freshly cracked face, worth [`face_water`].
    /// Refused at a stage without a water line, for a position that isn't
    /// finite, or for a face below the minimum loose share.
    pub fn crack_face(&mut self, event: FaceCracked) -> Option<SiteId> {
        if !self.open || !event.position.is_finite() {
            return None;
        }
        let water = face_water(event.loose, event.burst)? * self.config.site_scale;
        let id = SiteId(self.sites.len() as u32);
        self.sites.push(Site {
            id,
            rock: event.rock,
            position: event.position,
            frame: event.frame,
            loose: event.loose.min(1.0),
            cells: event.cells,
            water,
            remaining: water,
            delivered: 0.0,
        });
        self.revision = self.revision.wrapping_add(1);
        Some(id)
    }

    /// Clean ice a tug hauled to the bay, kt. It goes straight into the
    /// tanks, the line's one water record. Non-finite or negative amounts are ignored.
    pub fn deposit(&mut self, kt: f64) {
        if kt.is_finite() && kt > 0.0 {
            self.water += kt;
        }
    }

    /// Takes up to `kt` from the tanks for the tugs' propellant. Tugs always
    /// get their propellant, so the tanks can run out but never below nothing.
    pub fn draw(&mut self, kt: f64) {
        if kt > 0.0 {
            self.water -= kt.min(self.water);
        }
    }

    /// Runs the line for `seconds` of real time, during play. The swarm
    /// doesn't drift in play, so trips are priced at today's spread. Bad
    /// values are ignored.
    pub fn step(&mut self, seconds: f64) {
        if self.open && seconds.is_finite() && seconds > 0.0 {
            self.run(seconds.min(PIECE));
        }
    }

    /// Runs a wait of `days` in one go, hour by hour, so it plays out like
    /// many small steps. `spread_at(t)` is the swarm's spread `t` days from
    /// now, for `t` from 0 to `days`: its size relative to window open (1 at
    /// day 0, about 2.7 at the close), such as the burn window's
    /// `spread_on(day + t)`. A trip is priced when the drone sets out, at
    /// that hour's spread over [`Self::laid_spread`]. Bad values are ignored,
    /// and a non-finite or non-positive spread keeps the last good one.
    pub fn advance(&mut self, days: f64, spread_at: impl Fn(f64) -> f64) {
        self.wait(days, spread_at, |_, _| {});
    }

    /// What a wait of `days` would bring in, run on a copy (`self` doesn't
    /// change) through the same pieces as [`Self::advance`]. A shorter wait's
    /// pieces are the first of a longer one's, so each whole day in the
    /// answer is exactly what a wait of that many days brings.
    pub fn project(&self, days: f64, spread_at: impl Fn(f64) -> f64) -> HarvestProjection {
        let sample = |run: &Harvest, day: f64| ProjectedDay {
            day,
            water: run.water,
            in_hand: run.in_hand(),
            delivered: run.sites.iter().zip(&self.sites).map(|(now, was)| now.delivered - was.delivered).collect(),
        };
        let mut dry: Vec<Option<f64>> = self.sites.iter().map(|s| s.worked_out().then_some(0.0)).collect();
        let mut by_day = vec![sample(self, 0.0)];
        let mut run = self.clone();
        let mut hours = 0;
        run.wait(days, spread_at, |run, day| {
            hours += 1;
            if run.open {
                for (dry, site) in dry.iter_mut().zip(&run.sites) {
                    if dry.is_none() && site.worked_out() {
                        *dry = Some(day);
                    }
                }
            }
            if hours % HOURS_PER_DAY as u32 == 0 || day >= days {
                by_day.push(sample(run, day));
            }
        });

        let ends = by_day.last().expect("day 0 is always there");
        let yields =
            |((site, &delivered), &dry): ((&Site, &f64), &Option<f64>)| FaceYield { site: site.id, delivered, dry };
        let faces = self.sites.iter().zip(&ends.delivered).zip(&dry).map(yields).collect();
        // The line is dry once its last face is: at once with none open.
        let last = dry.iter().copied().try_fold(0.0, |latest: f64, dry| dry.map(|day| latest.max(day)));
        HarvestProjection { by_day, faces, dry: last.filter(|_| self.open) }
    }

    /// The world laid the rocks out anew after a wait, for the swarm's new
    /// `spread` (absolute, as in [`Self::advance`]). `place` says where each
    /// site is now, on its rock. A drone in flight keeps the time its trip was
    /// priced at. Ignored for a spread that isn't positive, and a site keeps
    /// its place if the new one isn't finite.
    pub fn relay(&mut self, spread: f64, place: impl Fn(&Site) -> DVec3) {
        if !spread.is_finite() || spread <= 0.0 {
            return;
        }
        for site in &mut self.sites {
            let position = place(site);
            if position.is_finite() {
                site.position = position;
            }
        }
        self.laid_spread = spread;
        self.spread = spread;
        self.revision = self.revision.wrapping_add(1);
    }

    /// Ends the harvest at the departure burn. The drones finish the trip
    /// they're on and the refinery works on through the burn's weeks, so
    /// everything in hand reaches the tanks. Ice still on the faces is left behind.
    pub fn recall(&mut self) {
        self.water += self.in_hand();
        self.bunker = 0.0;
        for drone in &mut self.drones {
            if let Some(id) = drone.site {
                self.sites[id.0 as usize].delivered += drone.load;
            }
            *drone = Drone::IDLE;
        }
        self.open = false;
        self.revision = self.revision.wrapping_add(1);
    }

    /// In the tanks, kt.
    pub fn water(&self) -> f64 {
        self.water
    }

    /// Ice claimed from the faces but not yet refined, kt: in the drones and
    /// in the bunker. It reaches the tanks by the burn (see `recall`).
    pub fn in_hand(&self) -> f64 {
        self.bunker + self.drones.iter().map(|d| d.load).sum::<f64>()
    }

    /// Whether the drones are working: false at stage 1 and after the recall.
    pub fn open(&self) -> bool {
        self.open
    }

    /// Every face cracked this stage, worked out or not.
    pub fn sites(&self) -> &[Site] {
        &self.sites
    }

    pub fn drones(&self) -> &[Drone] {
        &self.drones
    }

    /// Changes whenever a site or a drone's phase does.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// The spread the sites' positions were laid at: 1 until the first relay.
    pub fn laid_spread(&self) -> f64 {
        self.laid_spread
    }

    pub fn config(&self) -> &HarvestConfig {
        &self.config
    }

    /// How far `site` is from the intake as the belt is laid now, m.
    pub fn distance(&self, site: &Site) -> f64 {
        site.position.distance(self.intake)
    }

    pub fn board(&self) -> WaterBoard {
        let in_hand = self.in_hand();
        let open = self.sites.iter().filter(|s| !s.worked_out());
        let on_faces: f64 = open.clone().map(|s| s.remaining).sum();
        let backlog_days = if self.open {
            // Each face at the pace of its own trip; what's in hand at the refinery's.
            let faces: f64 = open.clone().map(|s| s.remaining / self.supply_rate(s)).sum();
            in_hand / self.config.refinery_rate + faces
        } else {
            0.0
        };
        WaterBoard {
            supply: self.nearest_site().filter(|_| self.open).map_or(0.0, |s| self.supply_rate(&self.sites[s])),
            limit: self.limit(),
            faces: open.count(),
            backlog: on_faces + in_hand,
            backlog_days,
        }
    }

    /// Runs a wait: whole hours from now, then whatever is left of `days`.
    /// `after` sees the line at the end of each piece, `t` days from now.
    /// `advance` and `project` both come through here, so they can't disagree.
    fn wait(&mut self, days: f64, spread_at: impl Fn(f64) -> f64, mut after: impl FnMut(&Self, f64)) {
        if !days.is_finite() || days <= 0.0 {
            return;
        }
        let days = days.min(MAX_WAIT);
        let hours = (days * HOURS_PER_DAY + 1e-6).floor() as u32;
        for hour in 0..hours {
            self.set_spread(spread_at(f64::from(hour) / HOURS_PER_DAY));
            self.run(PIECE);
            after(self, f64::from(hour + 1) / HOURS_PER_DAY);
        }
        let rest = days * SECONDS_PER_DAY - f64::from(hours) * PIECE;
        if rest > 1e-2 {
            self.set_spread(spread_at(f64::from(hours) / HOURS_PER_DAY));
            self.run(rest);
            after(self, days);
        }
        self.set_spread(spread_at(days));
    }

    /// Runs the drones and the refinery for `t` seconds at today's spread.
    fn run(&mut self, t: f64) {
        if !self.open {
            return;
        }
        for index in 0..self.drones.len() {
            self.advance_drone(index, t);
        }
        self.refine(t);
    }

    fn set_spread(&mut self, spread: f64) {
        if spread.is_finite() && spread > 0.0 {
            self.spread = spread;
        }
    }

    /// Runs one drone for `t` seconds, through as many phases as fit.
    fn advance_drone(&mut self, index: usize, mut t: f64) {
        loop {
            let phase = self.drones[index].phase;
            match phase {
                DronePhase::Idle => {
                    if !self.set_out(index) {
                        return;
                    }
                }
                DronePhase::Holding => {
                    if !self.start_unloading(index) {
                        return;
                    }
                }
                _ => {
                    let drone = &mut self.drones[index];
                    let used = t.min(drone.left);
                    drone.left -= used;
                    t -= used;
                    if drone.left > 0.0 {
                        return;
                    }
                    match phase {
                        DronePhase::Outbound => drone.start(DronePhase::Loading, LOAD_TIME),
                        DronePhase::Loading => drone.start(DronePhase::Inbound, drone.leg),
                        DronePhase::Inbound => drone.start(DronePhase::Holding, 0.0),
                        DronePhase::Unloading => {
                            if !self.set_out(index) {
                                let saddle = self.drones[index].saddle;
                                self.drones[index] = Drone { saddle, ..Drone::IDLE };
                                self.drones[index].start(DronePhase::Stowing, STOW_TIME);
                            }
                        }
                        _ => *drone = Drone::IDLE,
                    }
                }
            }
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Sends a drone from its cell or its saddle to the nearest face with ice
    /// left, which makes the shortest trip and so the most water. The drone
    /// claims its load as it leaves. Returns whether there was a face to go to.
    fn set_out(&mut self, index: usize) -> bool {
        let Some(s) = self.nearest_site() else { return false };
        let leg = self.leg(self.sites[s].position);
        let site = &mut self.sites[s];
        let load = site.remaining.min(self.config.drone_capacity);
        site.remaining -= load;
        if site.remaining < DEPLETED * self.config.drone_capacity {
            site.remaining = 0.0;
        }
        let drone = &mut self.drones[index];
        (drone.site, drone.load, drone.leg) = (Some(site.id), load, leg);
        drone.start(DronePhase::Outbound, leg);
        true
    }

    /// Takes a waiting drone onto a free saddle and empties its bag, if the
    /// bunker has room for it. Returns whether it could.
    fn start_unloading(&mut self, index: usize) -> bool {
        let taken =
            |saddle: u8| self.drones.iter().any(|d| d.phase == DronePhase::Unloading && d.saddle == Some(saddle));
        let Some(saddle) = (0..SADDLES as u8).find(|&s| !taken(s)) else { return false };
        let drone = &mut self.drones[index];
        if self.bunker + drone.load > self.config.bunker * (1.0 + 1e-9) {
            return false;
        }
        self.bunker += drone.load;
        if let Some(id) = drone.site {
            self.sites[id.0 as usize].delivered += drone.load;
        }
        (drone.load, drone.saddle) = (0.0, Some(saddle));
        drone.start(DronePhase::Unloading, UNLOAD_TIME);
        true
    }

    /// Melts what the bunker holds, up to the refinery's rate, into the tanks.
    fn refine(&mut self, t: f64) {
        let melted = self.bunker.min(self.config.refinery_rate / SECONDS_PER_DAY * t);
        self.bunker -= melted;
        self.water += melted;
    }

    fn limit(&self) -> Limit {
        if !self.open {
            return Limit::Off;
        }
        match self.nearest_site() {
            None => Limit::Faces,
            Some(s) if self.fleet_rate(&self.sites[s]) >= self.config.refinery_rate => Limit::Refinery,
            Some(_) => Limit::Drones,
        }
    }

    /// The site with ice left that is closest to the intake; the first cracked on a tie.
    fn nearest_site(&self) -> Option<usize> {
        let distance = |s: &Site| s.position.distance_squared(self.intake);
        self.sites
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.worked_out())
            .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
            .map(|(i, _)| i)
    }

    /// One-way flight time from the intake to `position`, s. Every distance
    /// in the swarm has grown with its spread since the sites were laid.
    fn leg(&self, position: DVec3) -> f64 {
        position.distance(self.intake) * self.spread / self.laid_spread / DRONE_SPEED
    }

    /// kt/day the whole fleet could bring in from `site`, refinery aside.
    fn fleet_rate(&self, site: &Site) -> f64 {
        let cycle = 2.0 * self.leg(site.position) + LOAD_TIME + UNLOAD_TIME;
        self.drones.len() as f64 * self.config.drone_capacity / cycle * SECONDS_PER_DAY
    }

    /// kt/day the line makes while working `site`.
    fn supply_rate(&self, site: &Site) -> f64 {
        self.fleet_rate(site).min(self.config.refinery_rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One 30 Hz tick, s.
    const TICK: f64 = 1.0 / 30.0;

    /// Water in the tanks as the tests' line starts, kt.
    const ABOARD: f64 = 3.0;
    /// The stock refinery, kt/day.
    const REFINERY_RATE: f64 = 0.7;

    fn config(stage: usize) -> HarvestConfig {
        let plan = StagePlan::on_time(StageId::ALL[stage - 1]);
        HarvestConfig { starting_water: ABOARD, ..HarvestConfig::for_plan(&plan, 1.0) }
    }

    fn stage(stage: usize) -> Harvest {
        Harvest::new(config(stage), DVec3::ZERO)
    }

    /// A face `distance` metres from the intake, cracked to the minimum.
    fn face(rock: u32, distance: f64) -> FaceCracked {
        FaceCracked {
            rock: EntityId(rock),
            position: DVec3::new(distance, 0.0, 0.0),
            frame: FaceFrame { at: DVec3::NEG_X * 20.0, right: DVec3::Z, up: DVec3::Y },
            loose: MIN_LOOSE,
            cells: [0xFF; 8],
            burst: 0,
        }
    }

    /// Waits `days` with the swarm held at `spread`.
    fn wait(harvest: &mut Harvest, days: f64, spread: f64) {
        harvest.advance(days, |_| spread);
    }

    /// Lays the sites out for the swarm at `spread`, scaled about `centre`.
    fn relay(harvest: &mut Harvest, centre: DVec3, spread: f64) {
        let ratio = spread / harvest.laid_spread;
        harvest.relay(spread, |site| centre + (site.position - centre) * ratio);
    }

    /// Water made in `days` from two faces `distance` out, the swarm held at `spread`.
    fn harvested(distance: f64, spread: f64, days: f64) -> f64 {
        let mut harvest = stage(2);
        harvest.crack_face(face(1, distance));
        harvest.crack_face(face(2, distance));
        wait(&mut harvest, days, spread);
        harvest.water() - ABOARD
    }

    /// Stage 2's water target, from the burn window draft: R₀ = 19.6 kt on a
    /// 180-day leg, so 20 kt on day 0 and 31 kt at the 60-day close.
    fn target(day: f64) -> f64 {
        let x = day / 180.0;
        19.6 * (1.0 + 0.93 * x + 2.3 * x * x)
    }

    /// Stage 2's swarm, 2.7× wider at the 60-day close.
    fn spread(day: f64) -> f64 {
        1.0 + 1.7 * day / 60.0
    }

    /// Waits day by day to stage 2's close, re-laying the sites after each
    /// wait as the world will, with `crack` called before each day's wait.
    /// Returns the surplus over the target at each day, day 0 first.
    fn surplus_by_day(harvest: &mut Harvest, mut crack: impl FnMut(&mut Harvest)) -> Vec<f64> {
        let mut surplus = vec![harvest.water() - target(0.0)];
        for day in 0..60 {
            crack(harvest);
            let day = f64::from(day);
            harvest.advance(1.0, |t| spread(day + t));
            relay(harvest, DVec3::ZERO, spread(day + 1.0));
            surplus.push(harvest.water() - target(day + 1.0));
        }
        surplus
    }

    /// The day of the largest surplus, and the surplus.
    fn peak(surplus: &[f64]) -> (usize, f64) {
        surplus.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
    }

    #[test]
    fn stage_1_has_no_water_line() {
        let mut harvest = stage(1);
        assert_eq!(harvest.crack_face(face(1, 300.0)), None, "no harvesters to crack faces for");
        wait(&mut harvest, 10.0, 1.5);
        harvest.step(60.0);
        let board = harvest.board();
        assert_eq!(harvest.water(), ABOARD, "the carried water just sits in the tanks");
        assert_eq!((board.limit, board.backlog_days, harvest.open()), (Limit::Off, 0.0, false));
        assert!(harvest.drones().is_empty() && harvest.sites().is_empty());
        harvest.draw(0.002); // tugs still refuel from it
        harvest.deposit(0.05);
        assert!((harvest.water() - (ABOARD + 0.048)).abs() < 1e-12, "and hauled ice still counts");

        let projection = harvest.project(5.0, |_| 1.0);
        assert_eq!(projection.dry, None);
        assert!(projection.by_day.iter().all(|d| d.water == harvest.water()));
        assert!(stage(2).crack_face(face(1, 300.0)).is_some(), "cracking faces starts at stage 2");
    }

    #[test]
    fn play_runs_in_real_time() {
        let mut harvest = stage(2);
        harvest.crack_face(face(1, 100.0));
        for _ in 0..(60.0 / TICK).round() as usize {
            harvest.step(TICK);
        }
        let drone = &harvest.drones()[0];
        assert_eq!((drone.phase, drone.takes), (DronePhase::Outbound, 400.0));
        assert!((drone.left - 340.0).abs() < 1e-6, "a minute out at 0.25 m/s: {} s left", drone.left);

        // 100 m out, the first bags land after 400 + 1800 + 400 s. Then the
        // refinery melts at its 0.7 kt/day, about 8 kg/s.
        for _ in 0..((3600.0 - 60.0) / TICK).round() as usize {
            harvest.step(TICK);
        }
        let per_second = REFINERY_RATE / SECONDS_PER_DAY * 1e6;
        assert!((8.0..8.2).contains(&per_second), "{per_second} kg/s");
        let made = (harvest.water() - ABOARD) * 1e6;
        let expected = per_second * (3600.0 - 2600.0);
        assert!((made - expected).abs() < 0.01 * expected, "{made} kg in the last 1000 s, not {expected}");
    }

    #[test]
    fn the_refinery_caps_throughput() {
        let mut harvest = stage(2);
        harvest.crack_face(face(1, 300.0));
        harvest.crack_face(face(2, 300.0));
        wait(&mut harvest, 5.0, 1.0);
        let made = harvest.water() - ABOARD;
        assert!(made <= REFINERY_RATE * 5.0 + 1e-9, "never more than the refinery: {made}");
        assert!(made > REFINERY_RATE * 5.0 * 0.98, "the first bags arrive within the hour: {made}");

        let board = harvest.board();
        assert_eq!(board.limit, Limit::Refinery);
        assert_eq!(board.supply, REFINERY_RATE);
        let holding = harvest.drones().iter().filter(|d| d.phase == DronePhase::Holding).count();
        assert!(holding > 0, "spare drones wait with full bags");
    }

    #[test]
    fn with_no_faces_left_the_line_stalls() {
        let mut harvest = stage(2);
        wait(&mut harvest, 2.0, 1.0);
        assert_eq!(harvest.water(), ABOARD);
        assert_eq!(harvest.board().limit, Limit::Faces);

        harvest.crack_face(face(1, 300.0));
        wait(&mut harvest, 4.0, 1.0);
        assert_eq!(harvest.board().limit, Limit::Refinery);
        wait(&mut harvest, 2.0, 1.0);
        let board = harvest.board();
        assert_eq!((board.limit, board.faces), (Limit::Faces, 0), "the one face is worked out");

        let stalled = harvest.water();
        wait(&mut harvest, 4.0, 1.0);
        assert_eq!(harvest.water(), stalled, "nothing more comes in");
        assert_eq!(harvest.board().supply, 0.0, "and the board shows the line stopped");
    }

    #[test]
    fn a_face_depletes_and_all_its_water_reaches_the_tanks() {
        let mut harvest = stage(2);
        harvest.crack_face(face(7, 800.0));
        wait(&mut harvest, 3.0, 1.0);
        let remaining = harvest.sites()[0].remaining;
        assert!(0.0 < remaining && remaining < SITE_WATER, "the drones are drawing it down: {remaining}");

        wait(&mut harvest, 10.0, 1.0);
        let site = &harvest.sites()[0];
        assert!(site.worked_out(), "the face is worked out but stays on the list");
        assert!((site.delivered - SITE_WATER).abs() < 1e-9, "every bag was handed over: {}", site.delivered);
        let made = harvest.water() - ABOARD;
        assert!((made - SITE_WATER).abs() < 1e-9, "no ice lost or made: {made}");
        assert!(harvest.drones().iter().all(|d| d.phase == DronePhase::Idle && d.load == 0.0));
        assert_eq!(harvest.board().backlog, 0.0);
    }

    #[test]
    fn distant_faces_leave_the_drones_short() {
        let near = harvested(500.0, 1.0, 5.0);
        let far = harvested(3000.0, 1.0, 5.0);
        // 3 km out a round trip is 6.7 h plus 45 min at the ends: 8 bags of
        // 15 t every 7.4 h is 0.39 kt/day, under the refinery's 0.7.
        assert!((1.7..1.95).contains(&far), "far {far}");
        assert!(far < near * 0.6, "near {near}, far {far}");

        let mut harvest = stage(2);
        harvest.crack_face(face(1, 3000.0));
        assert_eq!(harvest.board().limit, Limit::Drones);
        let mut harvest = stage(2);
        harvest.crack_face(face(1, 500.0));
        assert_eq!(harvest.board().limit, Limit::Refinery);
    }

    #[test]
    fn a_spreading_swarm_lengthens_every_trip() {
        let close = harvested(1500.0, 1.0, 5.0);
        let spread = harvested(1500.0, 2.0, 5.0);
        assert!(spread < close * 0.6, "close {close}, spread {spread}");
        // Twice the spread doubles every distance.
        let far = harvested(3000.0, 1.0, 5.0);
        assert!((spread - far).abs() < 1e-6, "spread {spread}, twice as far {far}");
    }

    #[test]
    fn drones_work_the_nearest_face_first() {
        let mut harvest = stage(2);
        let far = harvest.crack_face(face(1, 1200.0)).unwrap();
        let near = harvest.crack_face(face(2, 400.0)).unwrap();
        wait(&mut harvest, 1.0, 1.0);
        let remaining = |id: SiteId| harvest.sites()[id.0 as usize].remaining;
        assert_eq!(remaining(far), SITE_WATER, "untouched while a nearer face has ice");
        assert!(remaining(near) < SITE_WATER);
        assert!(harvest.drones().iter().all(|d| d.site != Some(far)));
    }

    #[test]
    fn the_board_says_how_long_the_backlog_lasts() {
        let mut harvest = stage(2);
        harvest.crack_face(face(1, 300.0));
        harvest.crack_face(face(2, 300.0));
        let board = harvest.board();
        assert_eq!(board.faces, 2);
        assert!((board.backlog - 2.0 * SITE_WATER).abs() < 1e-12);
        assert!((board.backlog_days - 10.0).abs() < 1e-9, "7 kt at the refinery's 0.7 kt/day");

        wait(&mut harvest, 4.0, 1.0);
        let made = harvest.water() - ABOARD;
        let left = (2.0 * SITE_WATER - made) / REFINERY_RATE;
        assert!((harvest.board().backlog_days - left).abs() < 1e-9, "it runs down by what was made");

        // A far face goes at the drones' 0.39 kt/day, so the same ice lasts longer.
        let mut far = stage(2);
        far.crack_face(face(1, 3000.0));
        let days = far.board().backlog_days;
        assert!((8.9..9.1).contains(&days), "{days}");
    }

    #[test]
    fn the_same_inputs_give_the_same_line() {
        let play = || {
            let mut harvest = stage(2);
            for (rock, distance) in [(1, 900.0), (2, 400.0), (3, 1600.0)] {
                harvest.crack_face(face(rock, distance));
            }
            for day in 0..20 {
                if day == 7 {
                    harvest.crack_face(face(4, 700.0));
                }
                let day = f64::from(day);
                harvest.advance(1.0, |t| spread(day + t));
                relay(&mut harvest, DVec3::new(1450.0, 0.0, 0.0), spread(day + 1.0));
                harvest.step(600.0);
            }
            harvest
        };
        let (a, b) = (play(), play());
        assert_eq!(a.board(), b.board());
        assert_eq!(a.drones(), b.drones());
        assert_eq!(a.sites(), b.sites());
    }

    #[test]
    fn a_wait_plays_out_like_many_small_steps() {
        let fresh = || {
            let mut harvest = stage(2);
            harvest.crack_face(face(1, 1200.0));
            harvest.crack_face(face(2, 2500.0));
            harvest
        };
        let made = |harvest: &Harvest| harvest.water() - ABOARD;

        // A six-day wait against six days of one-minute real-time steps.
        let (mut wait, mut steps) = (fresh(), fresh());
        wait.advance(6.0, |_| 1.0);
        for _ in 0..6 * 24 * 60 {
            steps.step(60.0);
        }
        let (a, b) = (made(&steps), made(&wait));
        assert!((a - b).abs() < 0.03 * a, "minute steps {a}, one wait {b}");

        // A six-day wait in a spreading swarm against 600 short waits.
        let (mut wait, mut short) = (fresh(), fresh());
        wait.advance(6.0, |t| spread(20.0 + t));
        for piece in 0..600 {
            let from = 20.0 + f64::from(piece) * 0.01;
            short.advance(0.01, |t| spread(from + t));
        }
        let (a, b) = (made(&short), made(&wait));
        assert!((a - b).abs() < 0.03 * a, "short waits {a}, one wait {b}");
        assert!((wait.spread - spread(26.0)).abs() < 1e-12, "the wait ends at its spread");
    }

    #[test]
    fn projecting_a_wait_changes_nothing() {
        let mut harvest = stage(2);
        for (rock, distance) in [(1, 650.0), (2, 650.0), (3, 900.0)] {
            harvest.crack_face(face(rock, distance));
        }
        wait(&mut harvest, 2.0, 1.0);
        let before = harvest.clone();

        let projection = harvest.project(20.0, |t| spread(2.0 + t));
        assert_eq!(harvest.board(), before.board());
        assert_eq!(harvest.sites(), before.sites());
        assert_eq!(harvest.drones(), before.drones());
        assert_eq!((harvest.spread, harvest.laid_spread), (before.spread, before.laid_spread));

        // It is the same wait the crew would get.
        let mut waited = harvest.clone();
        waited.advance(20.0, |t| spread(2.0 + t));
        assert_eq!(projection.by_day[20].water, waited.water());
        assert_eq!(projection.by_day.len(), 21);
        assert_eq!(projection.by_day[0].water, harvest.water());
        assert!(projection.by_day.windows(2).all(|w| w[1].water >= w[0].water), "the tanks only fill");

        // Face by face, it adds up to what reached the refinery.
        assert_eq!(projection.faces.len(), 3);
        assert!(projection.faces.iter().zip(&projection.by_day[20].delivered).all(|(f, &d)| f.delivered == d));
        let delivered: f64 = projection.faces.iter().map(|f| f.delivered).sum();
        let reached = waited.water() - harvest.water() + waited.bunker - harvest.bunker;
        assert!((delivered - reached).abs() < 1e-9, "{delivered} vs {reached}");

        // 10.5 kt minus two days' work at 0.7 kt/day runs dry about 13 days on.
        let dry = projection.dry.expect("the faces run dry inside the wait");
        assert!((12.0..13.5).contains(&dry), "dry on day {dry}");
        assert!(waited.sites().iter().all(Site::worked_out));
        let runs_dry: Vec<f64> = projection.faces.iter().map(|f| f.dry.expect("every face runs dry")).collect();
        assert!(runs_dry[0] < runs_dry[1] && runs_dry[1] < runs_dry[2], "nearest first: {runs_dry:?}");
        assert_eq!(runs_dry[2], dry, "the line is dry when its last face is");

        let part = harvest.project(2.5, |_| 1.0);
        let days: Vec<f64> = part.by_day.iter().map(|d| d.day).collect();
        assert_eq!(days, [0.0, 1.0, 2.0, 2.5], "a part day at the end");
        assert_eq!(stage(2).project(3.0, |_| 1.0).dry, Some(0.0), "nothing cracked, nothing to wait for");
    }

    #[test]
    fn crack_quality_sets_the_yield() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert_eq!(face_water(MIN_LOOSE, 0), Some(SITE_WATER));
        assert!(close(face_water(1.0, 0).unwrap(), SITE_WATER * 4.0 / 3.0), "a third more at 100%");
        assert!(close(face_water(0.875, 0).unwrap(), SITE_WATER * 7.0 / 6.0), "in proportion between");
        assert!(close(face_water(1.0, 2).unwrap(), SITE_WATER * 4.0 / 3.0 * 0.95 * 0.95), "5% per burst pocket");
        assert_eq!(face_water(1.4, 0), face_water(1.0, 0), "a share tops out at 1");
        assert_eq!((face_water(0.74, 0), face_water(f64::NAN, 0)), (None, None));

        let mut harvest = stage(2);
        assert_eq!(harvest.crack_face(FaceCracked { loose: 0.7, ..face(1, 500.0) }), None, "not cracked yet");
        let id = harvest.crack_face(FaceCracked { loose: 0.95, burst: 1, ..face(2, 500.0) }).unwrap();
        let water = harvest.sites()[id.0 as usize].water;
        assert!(close(water, SITE_WATER * 0.95 / 0.75 * 0.95), "{water}");
        wait(&mut harvest, 10.0, 1.0);
        let made = harvest.water() - ABOARD;
        assert!((made - water).abs() < 1e-9, "the drones bring in all of it: {made}");
    }

    #[test]
    fn refinery_and_drones_upgrade_separately() {
        let line = |refinery_rate: f64, drones: u32| {
            let config = HarvestConfig { refinery_rate, drones, ..config(2) };
            let mut harvest = Harvest::new(config, DVec3::ZERO);
            for rock in 1..=3 {
                harvest.crack_face(face(rock, 650.0));
            }
            let limit = harvest.board().limit;
            wait(&mut harvest, 3.0, 1.0);
            (limit, (harvest.water() - ABOARD) / 3.0)
        };
        let (limit, stock) = line(REFINERY_RATE, 8);
        assert_eq!(limit, Limit::Refinery);
        assert!((stock - REFINERY_RATE).abs() < 0.03, "{stock}");

        // Melters alone: 8 drones bring 1.31 kt/day from 650 m, short of 1.4.
        let (limit, melters) = line(2.0 * REFINERY_RATE, 8);
        assert_eq!(limit, Limit::Drones);
        assert!((1.25..1.33).contains(&melters), "{melters}");

        // Drones alone change nothing while the refinery is the limit.
        let (limit, drones) = line(REFINERY_RATE, 12);
        assert_eq!(limit, Limit::Refinery);
        assert!((drones - stock).abs() < 0.01, "{drones} vs {stock}");

        let (limit, both) = line(2.0 * REFINERY_RATE, 12);
        assert_eq!(limit, Limit::Refinery);
        assert!((both - 2.0 * REFINERY_RATE).abs() < 0.04, "{both}");
    }

    #[test]
    fn sites_move_with_their_rocks() {
        let mut harvest = stage(2);
        harvest.crack_face(face(1, 650.0));
        harvest.crack_face(FaceCracked { position: DVec3::new(0.0, 0.0, -900.0), ..face(2, 0.0) });
        harvest.advance(3.0, |t| 1.0 + 0.3 * t);
        assert!((harvest.spread - 1.9).abs() < 1e-12);

        // Re-laid about the intake: the same trips, from new positions.
        let unmoved = harvest.clone();
        relay(&mut harvest, DVec3::ZERO, 1.9);
        assert!((harvest.sites()[0].position.x - 650.0 * 1.9).abs() < 1e-9);
        assert_eq!(harvest.laid_spread(), 1.9);
        let relaid = harvest.clone();
        relay(&mut harvest, DVec3::ZERO, 1.9);
        assert_eq!(harvest.sites(), relaid.sites(), "relaying to the same spread again does nothing");

        let (mut a, mut b) = (harvest.clone(), unmoved);
        wait(&mut a, 5.0, 1.9);
        wait(&mut b, 5.0, 1.9);
        assert!((a.water() - b.water()).abs() < 1e-6, "relaid {} vs not {}", a.water(), b.water());

        // About the swarm's centre, offsets scale from there.
        let centre = DVec3::new(1450.0, 0.0, 0.0);
        let mut c = stage(2);
        c.crack_face(face(1, 650.0));
        relay(&mut c, centre, 2.0);
        assert!((c.sites()[0].position - DVec3::new(1450.0 - 1600.0, 0.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn draws_deposits_and_bad_input_cannot_break_the_tanks() {
        let mut harvest = stage(2);
        harvest.draw(0.5);
        assert_eq!(harvest.water(), ABOARD - 0.5);
        harvest.draw(100.0);
        assert_eq!(harvest.water(), 0.0, "tanks run out but never go below nothing");
        harvest.draw(f64::NAN);
        harvest.draw(-1.0);
        harvest.deposit(0.06);
        for bad in [f64::NAN, -1.0, f64::INFINITY] {
            harvest.deposit(bad);
        }
        assert_eq!(harvest.water(), 0.06, "a hold of clean ice, and nothing else");

        assert_eq!(harvest.crack_face(FaceCracked { position: DVec3::NAN, ..face(1, 0.0) }), None);
        assert_eq!(harvest.crack_face(FaceCracked { loose: f64::NAN, ..face(1, 500.0) }), None);
        harvest.crack_face(face(2, 500.0));
        for seconds in [f64::NAN, -1.0, f64::INFINITY, 0.0] {
            harvest.step(seconds);
        }
        for (days, spread) in [(f64::NAN, 1.0), (-1.0, 1.0), (f64::INFINITY, 1.0), (0.1, f64::NAN), (0.1, 0.0)] {
            harvest.advance(days, |_| spread);
        }
        harvest.relay(1.0, |_| DVec3::NAN);
        harvest.relay(-1.0, |_| DVec3::ZERO);
        assert_eq!((harvest.spread, harvest.laid_spread), (1.0, 1.0));
        assert_eq!(harvest.sites()[0].position, face(2, 500.0).position);
        assert_eq!(harvest.project(f64::NAN, |_| f64::NAN).by_day.len(), 1);

        wait(&mut harvest, 1.0, 1.0);
        let board = harvest.board();
        assert!([board.supply, board.backlog, board.backlog_days].into_iter().all(f64::is_finite));
        assert!(harvest.water() > 0.06, "the line still works");
    }

    #[test]
    fn the_recall_brings_every_bag_home() {
        let mut harvest = stage(2);
        harvest.crack_face(face(1, 600.0));
        wait(&mut harvest, 1.0, 1.0);
        let in_hand = harvest.in_hand();
        assert!(in_hand > 0.0);
        assert!((harvest.board().backlog - harvest.sites()[0].remaining - in_hand).abs() < 1e-12);

        let before = harvest.water();
        harvest.recall();
        assert!((harvest.water() - before - in_hand).abs() < 1e-12);
        let site = &harvest.sites()[0];
        assert!((site.water - site.remaining - site.delivered).abs() < 1e-12, "every claimed bag is counted");
        assert!(harvest.drones().iter().all(|d| *d == Drone::IDLE));

        let recalled = harvest.water();
        wait(&mut harvest, 5.0, 1.0);
        assert_eq!(harvest.water(), recalled, "the faces are left behind");
        assert_eq!(harvest.board().limit, Limit::Off);
        assert_eq!(harvest.crack_face(face(2, 300.0)), None);
    }

    /// The promise the departure board makes. Any mix of faces, any spread
    /// and any length of wait, whole days or not: the projection and the wait
    /// come out the same to the last bit, tanks, faces and all.
    #[test]
    fn a_wait_brings_exactly_what_its_projection_said() {
        let mut rng = crate::game::field::Rng::new(7);
        for case in 0..60 {
            let mut harvest = stage(2);
            for rock in 0..(case % 9) {
                let loose = rng.range(MIN_LOOSE, 1.0);
                let cracked = FaceCracked { loose, burst: rock % 3, ..face(rock, rng.range(200.0, 3000.0)) };
                harvest.crack_face(cracked).unwrap();
            }
            // Drones caught mid-trip, as a crew that flew for a while leaves them.
            for _ in 0..200 {
                harvest.step(rng.range(1.0, 60.0));
            }
            let from = rng.range(0.0, 30.0);
            let whole = harvest.project(60.0 - from, |t| spread(from + t));
            for day in 0..=(60.0 - from).floor() as u32 {
                let mut waited = harvest.clone();
                waited.advance(f64::from(day), |t| spread(from + t));
                let promised = &whole.by_day[day as usize];
                assert_eq!((promised.day, promised.water), (f64::from(day), waited.water()), "case {case}, day {day}");
                for ((site, before), &delivered) in waited.sites().iter().zip(harvest.sites()).zip(&promised.delivered)
                {
                    assert_eq!(site.delivered - before.delivered, delivered);
                }
            }
            for days in [rng.range(0.0, 1.0), rng.range(1.0, 30.0), 60.0 - from] {
                let mut waited = harvest.clone();
                waited.advance(days, |t| spread(from + t));
                let promised = harvest.project(days, |t| spread(from + t));
                assert_eq!(promised.by_day.last().unwrap().water, waited.water(), "case {case}, {days} days");
            }
        }
    }

    #[test]
    fn a_wait_that_ends_mid_trip_leaves_the_drones_where_they_are() {
        let mut harvest = stage(2);
        harvest.crack_face(face(1, 1800.0)); // two hours each way
        wait(&mut harvest, 1.0 / 24.0, 1.0);
        let out = harvest.drones()[0].clone();
        assert_eq!((out.phase, out.takes, out.left), (DronePhase::Outbound, 7200.0, 3600.0));
        assert_eq!(harvest.water(), ABOARD);
        relay(&mut harvest, DVec3::ZERO, 2.0);
        assert_eq!(harvest.drones()[0], out, "a trip priced before the wait ended keeps its time");
        wait(&mut harvest, 1.0 / 24.0, 2.0);
        assert_eq!(harvest.drones()[0].phase, DronePhase::Loading);
    }

    #[test]
    fn a_drone_whose_face_runs_dry_in_flight_still_brings_its_claim() {
        // A face with a bag and a half: two drones claim all of it at once.
        let mut harvest =
            Harvest::new(HarvestConfig { drone_capacity: SITE_WATER / 1.5, bunker: 10.0, ..config(2) }, DVec3::ZERO);
        harvest.crack_face(face(1, 100.0));
        harvest.step(1.0);
        assert!(harvest.sites()[0].worked_out(), "nothing left to claim, though no drone has reached it");
        let flying: Vec<f64> = harvest.drones().iter().filter(|d| d.site.is_some()).map(|d| d.load).collect();
        assert_eq!(flying.len(), 2);
        assert!((flying[1] - SITE_WATER / 3.0).abs() < 1e-12, "the second takes what's left: {flying:?}");
        wait(&mut harvest, 10.0, 1.0);
        assert!((harvest.water() - ABOARD - SITE_WATER).abs() < 1e-9);
        assert!(harvest.drones().iter().all(|d| *d == Drone::IDLE), "and all are back in their cells");
    }

    #[test]
    fn two_drones_unload_at_a_time_and_an_idle_fleet_goes_to_its_cells() {
        let mut harvest = stage(2);
        harvest.crack_face(FaceCracked { burst: 90, ..face(1, 100.0) }); // 35 t: three bags
        let mut most = 0;
        let mut stowed = false;
        for _ in 0..(4 * 3600) {
            harvest.step(1.0);
            let unloading = harvest.drones().iter().filter(|d| d.phase == DronePhase::Unloading);
            most = most.max(unloading.clone().count());
            let saddles: Vec<_> = unloading.map(|d| d.saddle.unwrap()).collect();
            assert!(saddles.len() < 2 || saddles[0] != saddles[1], "one drone to a saddle");
            stowed |= harvest.drones().iter().any(|d| d.phase == DronePhase::Stowing);
        }
        assert_eq!((most, stowed), (SADDLES, true));
        assert!(harvest.drones().iter().all(|d| *d == Drone::IDLE));
    }

    #[test]
    fn a_quick_game_keeps_the_same_days_and_scales_the_water() {
        let made = |scale: f64| {
            let plan = StagePlan::on_time(StageId::MidBelt);
            let mut harvest = Harvest::new(HarvestConfig::for_plan(&plan, scale), DVec3::ZERO);
            harvest.crack_face(face(1, 700.0));
            harvest.crack_face(face(2, 1900.0));
            let projection = harvest.project(20.0, spread);
            (projection.dry, projection.by_day.iter().map(|d| d.water / scale).collect::<Vec<_>>())
        };
        let (whole, quick) = (made(1.0), made(0.001));
        assert_eq!(whole.0, quick.0);
        assert!(whole.1.iter().zip(&quick.1).all(|(a, b)| (a - b).abs() < 1e-9));
    }

    /// The design note's worked example. Nine faces cracked 650 m out keep
    /// the stock refinery fed until the swarm has spread them out of reach,
    /// and the 31.5 kt in them lasts 45 days at 0.7 kt/day. Then the target
    /// keeps rising with nothing coming in, so the surplus peaks.
    #[test]
    fn nine_faces_650_m_out_peak_stage_2_near_day_45() {
        let mut harvest = stage(2);
        for rock in 0..9 {
            let angle = f64::from(rock) * 40f64.to_radians();
            let position = 650.0 * DVec3::new(angle.cos(), 0.0, angle.sin());
            harvest.crack_face(FaceCracked { position, ..face(rock, 0.0) });
        }
        let projection = harvest.project(60.0, spread);
        let surplus = surplus_by_day(&mut harvest, |_| {});

        let (day, best) = peak(&surplus);
        assert!((40..=50).contains(&day), "peak on day {day}");
        assert!((6.5..8.5).contains(&best), "peak surplus {best} kt");
        assert!(surplus[day + 1..].windows(2).all(|w| w[1] < w[0]), "and falls after it");
        assert!(surplus[60] > 0.0 && surplus[60] < best - 3.0, "at the close: {}", surplus[60]);

        // The wait screen's projection from day 0 shows the same curve.
        let projected: Vec<f64> = projection.by_day.iter().map(|d| d.water - target(d.day)).collect();
        assert_eq!(peak(&projected).0, day);
        assert!((peak(&projected).1 - best).abs() < 0.01);
        let dry = projection.dry.expect("the faces run dry");
        assert!((day as f64 - 1.0..day as f64 + 0.5).contains(&dry), "dry on day {dry}");
        assert!(projection.faces.iter().all(|f| (f.delivered - SITE_WATER).abs() < 1e-9));
    }

    /// The contrast: a crew that always has a face waiting 1 km out, whatever
    /// the spread, never sees a peak. Finite faces are what make one.
    #[test]
    fn with_a_face_always_waiting_the_surplus_grows_to_the_close() {
        let mut harvest = stage(2);
        let mut rock = 0;
        let surplus = surplus_by_day(&mut harvest, |harvest| {
            // Keep a day's work in hand, as a crew cracking between waits would.
            if harvest.board().backlog < REFINERY_RATE {
                rock += 1;
                harvest.crack_face(face(rock, 1000.0));
            }
        });
        assert!(surplus[50..].windows(2).all(|w| w[1] > w[0]), "still growing at the close");
        assert!(surplus[60] > surplus[45] + 1.0, "day 45 {}, close {}", surplus[45], surplus[60]);
        assert!((11..=14).contains(&rock), "about one face every five days: {rock}");
    }
}
