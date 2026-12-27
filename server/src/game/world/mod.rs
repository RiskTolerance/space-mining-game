//! World state and the per-tick simulation: the crew flies two mining tugs
//! out of the mothership, cuts ice and ore out of the belt, and hauls it back
//! to fill the departure board's lines. Docked, the crew votes to wait or to
//! leave. When everyone agrees, or the burn window closes, the mothership
//! burns out of the belt for the next stop.
//!
//! This file holds what every system shares: the [`World`], its step order
//! and the messages built from it. Each system has its own module, with its
//! constants, its part of the tick and its tests:
//!
//! - `ship.rs`: a tug's state, mass and seats;
//! - `crew.rs`: players joining, leaving and changing seats;
//! - `returning.rs`: players who come back, and the seat each gets;
//! - `news.rs`: what players are told of each other and of the Meridian's stores;
//! - `flight.rs`: thrust and collisions with rocks and landmarks;
//! - `turning.rs`: how a pilot turns and rolls a tug;
//! - `contact.rs`: a tug's hull against the Meridian's;
//! - `jets.rs`: what a tug's manoeuvring jets do, for the client to show;
//! - `impacts.rs`: blows to a tug's hull, reported as events;
//! - `deck.rs`: the blocks a tug has aboard, from catch to unloading;
//! - `docking.rs`: the bay's berths, docking and launching, unloading and refuelling;
//! - `berthing.rs`: the way a berth draws a tug in;
//! - `mining.rs`: the cutter's jobs, freed blocks and catches;
//! - `harvest.rs`: cracked ice faces, the drones that work them and the refinery;
//! - `mission.rs`: starting a stop, its phases and the departure;
//! - `window.rs`: the burn window: the stores, the board, waits and leaving,
//!   with the places later systems plug into them;
//! - `outfit.rs`: what the campaign's upgrades make of a tug;
//! - `shop.rs`: the shop between stops, the research queue and the votes there;
//! - `upkeep.rs`: the tugs' systems, their repairs, and who is told about them.
//!
//! A system adds its state as a field of `World` (or of `Ship`, one per tug),
//! its tick as a method called from [`World::step`], and what clients see of
//! it in [`World::snapshot`]. `Mothership::dock_phase` says where a tug is
//! with the Meridian; a system that flies or works a tug skips one whose
//! berth holds it (`Ship::held`).

mod berthing;
mod contact;
mod crew;
#[cfg(test)]
mod cut_pace;
mod deck;
mod docking;
mod flight;
mod harvest;
mod impacts;
mod jets;
mod mining;
mod mission;
mod news;
mod outfit;
#[cfg(test)]
mod pacing;
mod returning;
mod ship;
mod shop;
#[cfg(test)]
mod test_support;
mod turning;
mod upkeep;
#[cfg(test)]
mod upkeep_sim;
mod window;

use std::collections::{BTreeMap, BTreeSet};

use glam::{DQuat, DVec3};

use super::ballot::Ballot;
use super::burn_window::BurnWindow;
use super::campaign::{Campaign, Phase};
use super::cutter::{self, Head};
use super::field;
use super::harvesters::{Harvest, HarvestConfig};
use super::maintenance::Director;
use super::meridian::LAYOUT;
use super::rocks::{self, Rocks};
use super::saves::Save;
use super::tally::IDLE_COUNT;
use crate::protocol::{
    BlockState, CutterLimits, EntityId, EntityKind, EntityState, LandmarkCrater, LandmarkCut, LandmarkLobe,
    LandmarkShape, LandmarkState, MiningEvent, PlayerId, PlayerState, Rules, ServerMsg, ShipScan,
};
use crew::Player;
use docking::BERTH_SPEED;
pub use flight::Controls;
use flight::{MIN_THRUST_TO_TURN, TURN_RATE};
use harvest::{DRONE_CELLS, DRONE_SADDLES};
use mining::{CATCH_POINT, CUTTING_HEAD, LASER_ARC, asteroid_state, scan_state};
use mission::Mission;
use returning::Known;
use ship::{CARGO_CAPACITY, PROPELLANT_CAPACITY, Ship};
pub use shop::catalogue;
use turning::{ROLL_EASE, ROLL_RATE, ROLL_TAP};
use upkeep::Private;

/// Two seats in each tug.
pub const TUG_COUNT: u32 = 2;
pub const MAX_PLAYERS: u32 = TUG_COUNT * 2;

pub struct WorldConfig {
    pub seed: u64,
    /// Multiplies what a stop needs and what its waits bring; below 1 makes a
    /// stop quicker (testing).
    pub quota_scale: f64,
}

pub struct World {
    tick: u32,
    next_entity_id: u32,
    seed: u64,
    quota_scale: f64,
    /// The scale the next expedition starts with. One from a save keeps its own.
    next_quota_scale: f64,
    mothership: Mothership,
    // BTreeMaps so snapshots list things in a stable order.
    players: BTreeMap<PlayerId, Player>,
    /// Where each player the server has met sat last.
    known: Known,
    /// The tugs, in tug-number order. They live as long as the world.
    ships: BTreeMap<EntityId, Ship>,
    /// Parent rocks and freed blocks.
    rocks: Rocks,
    /// Rubble piles: solid and never mined. Only a wait moves them.
    landmarks: Vec<field::Landmark>,
    /// Rocks a block came off or a face cracked on this tick, reported in the snapshot.
    changed: BTreeSet<EntityId>,
    /// This tick's mining events, reported in the snapshot.
    events: Vec<MiningEvent>,
    /// Tugs whose scan changed, to send.
    scans_changed: BTreeSet<EntityId>,
    /// The voyage: what the expedition carries and owes between stops.
    campaign: Campaign,
    mission: Mission,
    /// The vote to start the next stop, from the shop.
    start_vote: Ballot,
    /// The vote to give the expedition up for a new one.
    renew_vote: Ballot,
    /// The campaign changed, for the clients and for the save.
    campaign_due: bool,
    save_due: bool,
    /// The cracked ice faces, the drones, the refinery and the water tanks.
    harvest: Harvest,
    /// The harvest's revision when clients were last sent it.
    harvest_sent: Option<u32>,
    /// The faults a drill plants, in place of the random director.
    drill: Option<Director>,
    /// Messages for one player each.
    private: Private,
    /// Seconds until a docked crew gets the next outlook.
    outlook_in: f64,
    /// Seconds since the last player left; `None` while anyone is connected.
    empty_for: Option<f64>,
    /// The field was generated or laid out anew; every client needs all of it.
    field_reset: bool,
}

struct Mothership {
    id: EntityId,
    position: DVec3,
    velocity: DVec3,
    orientation: DQuat,
    throttle: f64,
}

impl Mothership {
    fn to_world(&self, local: DVec3) -> DVec3 {
        self.position + self.orientation * local
    }
}

impl World {
    /// A new expedition, at its first stop.
    pub fn new(config: WorldConfig) -> Self {
        let mut world = Self::bare(config);
        world.start_stop();
        world
    }

    /// The saved expedition: in the shop as it was, or back at the start of
    /// the stop it was at, with the same belt and the plan the stop began on.
    pub fn resume(config: WorldConfig, save: Save) -> Self {
        let mut world = Self::bare(config);
        world.quota_scale = save.quota_scale;
        world.seed = save.belt_seed;
        world.campaign = save.campaign;
        world.known = Known::from_save(save.crew);
        // The save doesn't hold the tugs' systems. New ones draw their faults
        // from the belt's seed, so each stop's restart brings its own.
        world.renew_systems(world.seed);
        match world.campaign.phase() {
            Phase::Stage => {
                let plan = world.campaign.restart_stage().expect("a stop is under way");
                world.set_up_stop(plan);
                world.known.stop_started_over();
            }
            Phase::Shop => world.open_shop(),
            // The voyage is over.
            _ => world.start_stop(),
        }
        world
    }

    /// The Meridian and her tugs, with nothing yet around them.
    fn bare(config: WorldConfig) -> Self {
        let mut campaign = window::new_expedition();
        campaign.visit(window::STOP);
        let window = BurnWindow::new(window::begin_stop(&mut campaign, config.quota_scale));
        let harvest = Harvest::new(HarvestConfig::for_plan(window.plan(), config.quota_scale), DRONE_SADDLES[0]);
        let mut world = Self {
            tick: 0,
            next_entity_id: 0,
            seed: config.seed,
            quota_scale: config.quota_scale,
            next_quota_scale: config.quota_scale,
            mothership: Mothership {
                id: EntityId(0),
                position: DVec3::ZERO,
                velocity: DVec3::ZERO,
                orientation: DQuat::IDENTITY,
                throttle: 0.0,
            },
            players: BTreeMap::new(),
            known: Known::default(),
            ships: BTreeMap::new(),
            rocks: Rocks::new(rocks::swarm_around(&[])),
            landmarks: Vec::new(),
            changed: BTreeSet::new(),
            events: Vec::new(),
            scans_changed: BTreeSet::new(),
            campaign,
            mission: Mission::new(window),
            start_vote: Ballot::default(),
            renew_vote: Ballot::default(),
            campaign_due: false,
            save_due: false,
            harvest,
            harvest_sent: None,
            outlook_in: 0.0,
            drill: None,
            private: Private::default(),
            empty_for: Some(0.0),
            field_reset: false,
        };
        world.mothership.id = world.allocate_id();
        for tug in 0..TUG_COUNT {
            let id = world.allocate_id();
            world.ships.insert(id, Ship::new(tug));
        }
        world
    }

    pub fn rules() -> Rules {
        Rules {
            max_players: MAX_PLAYERS,
            cargo_capacity: CARGO_CAPACITY,
            propellant_capacity: PROPELLANT_CAPACITY,
            beam_range: cutter::BEAM_RANGE,
            scan_range: cutter::BEAM_RANGE,
            laser_arc: LASER_ARC,
            cutting_head: CUTTING_HEAD.into(),
            cutter: CutterLimits {
                power: Head::STOCK.power,
                sweep: [cutter::MIN_SWEEP, cutter::MAX_SWEEP],
                spot: [cutter::MIN_SPOT, cutter::MAX_SPOT],
                focus: [cutter::MIN_STANDOFF, cutter::BEAM_RANGE],
            },
            catch_point: CATCH_POINT.into(),
            catch_reach: rocks::CATCH_REACH,
            catch_speed: rocks::CATCH_SPEED,
            catch_tip_speed: rocks::CATCH_TIP_SPEED,
            fine_pointing_accel: rocks::FINE_POINTING_ACCEL,
            dock_offset: LAYOUT.dock_centre.into(),
            dock_range: LAYOUT.dock_range,
            berths: LAYOUT.berths.iter().map(|berth| berth.position.into()).collect(),
            berth_speed: BERTH_SPEED,
            turn_rate: TURN_RATE,
            min_thrust_to_turn: MIN_THRUST_TO_TURN,
            roll_rate: ROLL_RATE,
            roll_ease: ROLL_EASE,
            roll_tap: ROLL_TAP,
            min_loose: cutter::FACE_CRACKED_SHARE,
            idle_count: IDLE_COUNT,
            drone_cells: DRONE_CELLS.map(Into::into).into(),
            drone_saddles: DRONE_SADDLES.map(Into::into).into(),
        }
    }

    /// True once after the asteroid field has been generated or laid out anew.
    pub fn take_field_reset(&mut self) -> bool {
        std::mem::take(&mut self.field_reset)
    }

    pub fn step(&mut self, dt: f64) {
        self.tick = self.tick.wrapping_add(1);
        self.changed.clear();
        self.events.clear();

        if self.keep_time(dt) {
            return;
        }
        self.watch_for_idle(dt);
        self.work_berths(dt);
        self.fly_ships(dt);
        self.cut(dt);
        self.move_rocks(dt);
        self.report_impacts(dt);
        self.unload(dt);
        self.refuel(dt);
        self.work_harvest(dt);
        self.run_systems(dt);
        self.time_cuts();
        self.advance_mission(dt);
        self.carry_docked_ships();
    }

    pub fn snapshot(&self) -> ServerMsg {
        let ms = &self.mothership;
        let mut entities = vec![EntityState {
            id: ms.id,
            kind: EntityKind::Mothership,
            position: ms.position.into(),
            velocity: ms.velocity.into(),
            orientation: ms.orientation.into(),
            throttle: ms.throttle,
            spin: None,
        }];
        entities.extend(self.ships.iter().map(|(&id, ship)| EntityState {
            id,
            kind: EntityKind::Ship,
            position: ship.position.into(),
            velocity: ship.velocity.into(),
            orientation: ship.orientation.into(),
            throttle: ship.throttle,
            spin: None,
        }));
        entities.extend(self.rocks.blocks().map(|(id, block)| EntityState {
            id,
            kind: EntityKind::Block,
            position: block.position.into(),
            velocity: block.velocity.into(),
            orientation: block.orientation.into(),
            throttle: 0.0,
            spin: Some(block.angular_velocity().into()),
        }));
        let blocks = self
            .rocks
            .blocks()
            .map(|(id, b)| BlockState {
                id,
                resource: b.resource,
                mass: b.mass,
                grade: b.grade,
                half_extents: b.half_extents.into(),
                parent: b.parent,
            })
            .collect();

        let players = self
            .players
            .iter()
            .map(|(&id, p)| PlayerState {
                id,
                slot: p.slot,
                ship: p.ship,
                seat: p.seat,
                idle: p.is_idle(),
                head: p.head,
            })
            .collect();
        let dock = self.mothership.dock_centre();
        let ships = self
            .ships
            .iter()
            .map(|(&id, ship)| {
                let mut state = ship.state(id, ms);
                state.catch = self.catch_state(id, ship);
                if let Some(parent) = ship.job_site.and_then(|site| self.rocks.parent(site.rock)) {
                    state.cutting.station_accel = parent.station_accel(ship.laser.readout().standoff);
                }
                state.cutting.craze = self.craze_state(ship);
                state.cutting.craze_check = self.craze_check(id, ship);
                state
            })
            .collect();

        debug_assert!(
            entities.iter().all(|e| {
                all_finite(e.position.0.into_iter().chain(e.velocity.0).chain(e.orientation.0).chain([e.throttle]))
            }) && self.ships.values().all(|s| all_finite([s.propellant, s.delta_v(), s.propellant_home(dock)])),
            "non-finite numbers would reach clients as null"
        );

        ServerMsg::Snapshot {
            tick: self.tick,
            entities,
            players,
            ships,
            asteroids: self
                .changed
                .iter()
                .filter_map(|&id| self.rocks.parent(id).map(|rock| asteroid_state(id, rock)))
                .collect(),
            blocks,
            events: self.events.clone(),
            mission: Box::new(self.mission_state()),
        }
    }

    /// Every asteroid, for a client that needs the whole field.
    pub fn field(&self) -> ServerMsg {
        ServerMsg::Field {
            tick: self.tick,
            asteroids: self
                .rocks
                .parents()
                .filter(|(_, rock)| rock.resource.is_some())
                .map(|(id, rock)| asteroid_state(id, rock))
                .collect(),
            landmarks: self.landmarks.iter().map(landmark_state).collect(),
            scans: self
                .ships
                .iter()
                .map(|(&id, ship)| ShipScan { ship: id, scan: ship.scan.as_ref().map(scan_state) })
                .collect(),
        }
    }

    fn allocate_id(&mut self) -> EntityId {
        let id = EntityId(self.next_entity_id);
        self.next_entity_id += 1;
        id
    }
}

fn landmark_state(landmark: &field::Landmark) -> LandmarkState {
    let shape = &landmark.shape;
    LandmarkState {
        position: landmark.position.into(),
        radius: landmark.radius,
        orientation: landmark.orientation.into(),
        shape: LandmarkShape {
            squash: shape.squash,
            stretch: shape.stretch,
            profile: shape.profile,
            lobes: shape
                .lobes
                .iter()
                .map(|l| LandmarkLobe { centre: l.centre.into(), radii: l.radii.into() })
                .collect(),
            cuts: shape.cuts.iter().map(|c| LandmarkCut { normal: c.normal.into(), offset: c.offset }).collect(),
            craters: shape
                .craters
                .iter()
                .map(|c| LandmarkCrater { centre: c.centre.into(), size: c.size, depth: c.depth })
                .collect(),
        },
        seed: landmark.seed,
    }
}

/// serde_json writes NaN and infinity as `null`, which the client doesn't expect.
fn all_finite(values: impl IntoIterator<Item = f64>) -> bool {
    values.into_iter().all(f64::is_finite)
}
