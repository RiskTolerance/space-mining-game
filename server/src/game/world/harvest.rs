//! The water line in the world. A tug crazes an ice face with its cutter; the
//! rock gives the face up; the Meridian's drones fetch the loose ice and her
//! refinery makes water of it. harvesters.rs runs the drones, the refinery
//! and the tanks. This module checks which faces can be crazed, hands cracked
//! ones over, and tells clients what the drones are doing.
//!
//! What a wait brings in, and how the water reaches the departure board, is
//! in window.rs.

use glam::DVec3;

use super::World;
use super::mining::JobSite;
use super::ship::Ship;
use crate::game::burn_window::TONNES_PER_KILOTONNE;
use crate::game::cutter::{self, CELL, GRID, Job};
use crate::game::harvesters::{self, FaceFrame, HarvestProjection, Limit, SADDLES, face_water};
use crate::game::rocks::ParentRock;
use crate::protocol::{
    Blocked, CrazeCheck, CrazeState, DronePhase, EntityId, HarvestDrone, HarvestForecast, HarvestLimit, HarvestSite,
    HarvestState, MiningEvent, Resource, ServerMsg,
};

/// Where the drones lie when they have nothing to fetch, in the Meridian's
/// own frame: the ventral drone cells of her model. A drone points along her
/// nose (-Z) with its roof to starboard (+X). The stock fleet fills the first
/// eight cells; more drones fill the rest.
pub(super) const DRONE_CELLS: [DVec3; 12] = {
    let mut cells = [DVec3::ZERO; 12];
    let mut i = 0;
    while i < cells.len() {
        cells[i] = DVec3::new(3.5, -29.0 - 8.0 * (i % 4) as f64, 23.0 - 10.0 * (i / 4) as f64);
        i += 1;
    }
    cells
};
/// Where a drone lies while the ice gantry takes its bag, in the same frame.
pub(super) const DRONE_SADDLES: [DVec3; SADDLES] = [DVec3::new(4.0, -65.0, 2.0), DVec3::new(4.0, -77.0, 2.0)];
/// Two cracked faces on one rock are at least this far apart, centre to
/// centre, m: a face is 20 m across, and crazing loosens the ice round it too.
const FACE_SPACING: f64 = 25.0;

/// A face as the cutter cracked it, before the rock has given it up.
pub(super) struct Cracked {
    pub(super) site: JobSite,
    pub(super) loose: f64,
    pub(super) cells: [u8; GRID],
    pub(super) burst: u32,
}

impl JobSite {
    /// Where the beam's spot is while the cell `(row, column)` of the face is
    /// under it: on the rock's surface, straight under the cell's place on the
    /// flat grid, world space.
    pub(super) fn cell_at(&self, rock: &ParentRock, (row, column): (usize, usize)) -> DVec3 {
        let FaceFrame { at, right, up } = self.frame;
        let middle = (GRID - 1) as f64 / 2.0;
        let turn = rock.orientation();
        let normal = turn * right.cross(up);
        let mut spot = turn * (at + (right * (column as f64 - middle) + up * (middle - row as f64)) * CELL);
        // Down the face's normal to the surface: the grid is only a few
        // metres off it, so a few steps get there.
        for _ in 0..4 {
            let out = spot.normalize_or(normal);
            spot -= normal * (spot.length() - rock.surface_along(out)) / out.dot(normal).max(0.4);
        }
        let out = spot.normalize_or(normal);
        rock.position + out * rock.surface_along(out)
    }
}

/// The grid `ship` crazes at `at` on `rock` (in the rock's unturned frame):
/// flat against the face, with its rows level as the crew sees them.
pub(super) fn face_frame(ship: &Ship, rock: &ParentRock, at: DVec3) -> FaceFrame {
    let turn = rock.orientation();
    let normal = rock.normal_along(turn * at);
    let up = ship.orientation * DVec3::Y;
    let right = up.cross(normal).try_normalize().unwrap_or_else(|| normal.any_orthonormal_vector());
    let to_rock = turn.inverse();
    FaceFrame { at, right: to_rock * right, up: to_rock * normal.cross(right) }
}

impl World {
    /// Whether `ship` can craze the face at `at` on `rock` (in the rock's
    /// unturned frame). `None` if the rock isn't ice.
    pub(super) fn craze_check_at(&self, ship: EntityId, rock: EntityId, at: DVec3) -> Option<CrazeCheck> {
        let parent = self.rocks.parent(rock).filter(|r| r.resource == Some(Resource::Ice))?;
        if !self.harvest.open() {
            return Some(CrazeCheck::NoDrones);
        }
        if self.is_cracked(rock, at) {
            return Some(CrazeCheck::AlreadyCracked);
        }
        // Faces the other tugs are crazing on this rock are spoken for.
        let others = self.ships.iter().filter(|&(&id, s)| id != ship && matches!(s.laser.job(), Job::Crazing(_)));
        let taken: Vec<DVec3> =
            others.filter_map(|(_, s)| s.job_site).filter(|site| site.rock == rock).map(|site| site.frame.at).collect();
        Some(if taken.iter().any(|other| other.distance(at) < FACE_SPACING) {
            CrazeCheck::Taken
        } else if parent.faces_left() as usize <= taken.len() {
            CrazeCheck::NoFacesLeft
        } else {
            CrazeCheck::Ready
        })
    }

    /// Whether the ice at `at` on `rock` (unturned frame) is loose already.
    pub(super) fn is_cracked(&self, rock: EntityId, at: DVec3) -> bool {
        self.harvest.sites().iter().any(|s| s.rock == rock && s.frame.at.distance(at) < FACE_SPACING)
    }

    /// Whether the face `ship` last scanned can be crazed.
    pub(super) fn craze_check(&self, id: EntityId, ship: &Ship) -> Option<CrazeCheck> {
        let scan = ship.scan.as_ref()?;
        self.craze_check_at(id, scan.rock, scan.anchor)
    }

    /// Starts tug `id` crazing the face it last scanned on `rock`. A request
    /// the check refuses is ignored.
    pub(super) fn start_crazing(&mut self, id: EntityId, rock: EntityId) {
        let ship = &self.ships[&id];
        let Some(scan) = ship.scan.as_ref().filter(|s| s.rock == rock) else { return };
        let Some(parent) = self.rocks.parent(rock) else { return };
        if self.craze_check(id, ship) != Some(CrazeCheck::Ready) {
            return;
        }
        let (face, frame) = (scan.face, face_frame(ship, parent, scan.anchor));
        let ship = self.ships.get_mut(&id).expect("looked up above");
        ship.stop_cutting();
        if ship.laser.start_crazing(rock, &face).is_err() {
            return;
        }
        ship.job_site = Some(JobSite { rock, frame, block: None });
        // A hand on the beam starts at full power, from the top left cell.
        let power = ship.laser.head.power;
        let controls = cutter::Controls { firing: false, power, cell: (0, 0), ..*ship.laser.controls() };
        ship.laser.set_controls(controls);
    }

    /// Takes a cracked face off its rock and gives it to the drones. A rock
    /// with no face left gives nothing, and the cutter reads that it's spent.
    pub(super) fn face_cracked(&mut self, id: EntityId, cracked: Cracked) {
        let Cracked { site: JobSite { rock, frame, .. }, loose, cells, burst } = cracked;
        if self.rocks.crack_face(rock).is_err() {
            if let Some(ship) = self.ships.get_mut(&id) {
                ship.blocked = Some(Blocked::RockSpent);
            }
            return;
        }
        let Some(parent) = self.rocks.parent(rock) else { return };
        let position = parent.position + parent.orientation() * frame.at;
        let event = harvesters::FaceCracked { rock, position, frame, loose, cells, burst };
        if let Some(site) = self.harvest.crack_face(event) {
            let water = self.harvest.sites()[site.0 as usize].water * TONNES_PER_KILOTONNE;
            self.events.push(MiningEvent::FaceCracked { ship: id, rock, at: position.into(), water });
        }
        self.changed.insert(rock);
        // The rock has changed under every tug's scan of it.
        self.drop_scans_of(rock);
    }

    /// Runs the drones and the refinery in real time, while there is a crew to
    /// see them and a stop to work.
    pub(super) fn work_harvest(&mut self, dt: f64) {
        if self.mission.on_station() && !self.players.is_empty() {
            self.harvest.step(dt);
        }
    }

    /// The harvest run forward as far as the crew could wait.
    pub(super) fn project_harvest(&self) -> HarvestProjection {
        let window = &self.mission.window;
        let day = window.day();
        self.harvest.project(window.longest_wait(), |t| window.spread_on(day + t))
    }

    /// The harvest, if a face or a drone's phase has changed since the last call.
    pub fn take_harvest(&mut self) -> Option<ServerMsg> {
        let now = Some(self.harvest.revision());
        if self.harvest_sent == now {
            return None;
        }
        self.harvest_sent = now;
        Some(self.harvest_state())
    }

    /// Every cracked face and drone, for a client that needs them all.
    pub fn harvest_state(&self) -> ServerMsg {
        let harvest = &self.harvest;
        let tonnes = |kt: f64| kt * TONNES_PER_KILOTONNE;
        let site = |s: &harvesters::Site| HarvestSite {
            rock: s.rock,
            at: s.frame.at.into(),
            right: s.frame.right.into(),
            up: s.frame.up.into(),
            cells: s.cells.to_vec(),
            loose: s.loose,
            water: tonnes(s.water),
            unclaimed: tonnes(s.remaining),
            delivered: tonnes(s.delivered),
            distance: harvest.distance(s),
        };
        let drone = |d: &harvesters::Drone| HarvestDrone {
            phase: match d.phase {
                harvesters::DronePhase::Idle => DronePhase::Idle,
                harvesters::DronePhase::Outbound => DronePhase::Outbound,
                harvesters::DronePhase::Loading => DronePhase::Loading,
                harvesters::DronePhase::Inbound => DronePhase::Inbound,
                harvesters::DronePhase::Holding => DronePhase::Holding,
                harvesters::DronePhase::Unloading => DronePhase::Unloading,
                harvesters::DronePhase::Stowing => DronePhase::Stowing,
            },
            site: d.site.map(|s| s.0),
            saddle: d.saddle.map(u32::from),
            load: tonnes(d.load),
            takes: d.takes,
            left: d.left,
        };
        ServerMsg::Harvest(HarvestState {
            tick: self.tick,
            limit: match harvest.board().limit {
                Limit::Off => HarvestLimit::Off,
                Limit::Refinery => HarvestLimit::Refinery,
                Limit::Drones => HarvestLimit::Drones,
                Limit::Faces => HarvestLimit::Faces,
            },
            refinery_rate: tonnes(harvest.config().refinery_rate),
            sites: harvest.sites().iter().map(site).collect(),
            drones: harvest.drones().iter().map(drone).collect(),
        })
    }

    /// The face `ship` is crazing, cell by cell.
    pub(super) fn craze_state(&self, ship: &Ship) -> Option<CrazeState> {
        let Job::Crazing(craze) = ship.laser.job() else { return None };
        let site = ship.job_site?;
        let rock = self.rocks.parent(site.rock)?;
        let turn = rock.orientation();
        let (row, column) = ship.laser.controls().cell;
        let water = face_water(craze.loose_share(), craze.bursts()).unwrap_or(0.0);
        Some(CrazeState {
            centre: (rock.position + turn * site.frame.at).into(),
            right: (turn * site.frame.right).into(),
            up: (turn * site.frame.up).into(),
            cell_size: CELL,
            cell: [row as u8, column as u8],
            heat: craze.temperatures().iter().map(|t| t.round() as u8).collect(),
            loose: craze.loose_cells().to_vec(),
            pockets: craze.pocket_cells().to_vec(),
            burst_heat: cutter::POCKET_BURST_DT,
            bursts: craze.bursts(),
            water: water * self.harvest.config().site_scale * TONNES_PER_KILOTONNE,
        })
    }
}

/// How the cracked faces fare in `projection`, for the departure board.
pub(super) fn forecast(projection: &HarvestProjection) -> HarvestForecast {
    HarvestForecast { dry: projection.dry, faces_dry: projection.faces.iter().map(|f| f.dry).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::campaign::Lines;
    use crate::game::cutter::Controls;
    use crate::game::harvesters::{self as line, MIN_LOOSE};
    use crate::game::maintenance::Director;
    use crate::game::world::WorldConfig;
    use crate::game::world::docking::Dock;
    use crate::game::world::test_support::*;
    use crate::protocol::{CutterJob, CutterMode, Line, MissionPhase, PlayerId, SystemPage, TugSystem};

    /// P1 alone in a tug, 50 m off the nearest ice rock, which holds still.
    fn at_ice() -> (World, EntityId) {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        (world, rock)
    }

    /// Turns `rock` until a face that nobody has cracked is in front of `player`.
    fn turn_to_fresh_face(world: &mut World, player: PlayerId, rock: EntityId) {
        let axes = [DVec3::Y, DVec3::Z];
        for step in 0..24 {
            let r = world.rocks.parent_mut(rock).unwrap();
            r.spin_axis = axes[step / 12];
            r.spin_angle = std::f64::consts::TAU * (step % 12) as f64 / 12.0;
            face_rock(world, player, rock, 50.0);
            world.cutter_job(player, CutterJob::Scan { rock });
            let check = world.craze_check(tug_of(world, player), ship(world, player));
            if check != Some(CrazeCheck::AlreadyCracked) {
                return;
            }
        }
        panic!("no fresh face left on the rock");
    }

    /// Fires on the checkerboard's cells by hand for two seconds each, until `done`.
    fn craze_by_hand(world: &mut World, player: PlayerId, done: impl Fn(&World) -> bool) {
        for n in 0..160 {
            let (row, half) = (n % 32 / 4, n % 4);
            let cell = (row, 2 * half + row % 2);
            world.set_cutter(player, Controls { firing: true, power: 0.15, cell, ..Controls::default() });
            for _ in 0..60 {
                world.step(DT);
                if done(world) {
                    return;
                }
            }
        }
        panic!("five minutes of crazing got nowhere");
    }

    fn progress(world: &World, player: PlayerId) -> f64 {
        ship(world, player).laser.readout().progress
    }

    #[test]
    fn the_auto_crazer_cracks_a_face_and_the_drones_set_out_for_it() {
        let (mut world, rock) = at_ice();
        assert!(world.harvest.drones().iter().all(|d| d.phase == line::DronePhase::Idle));
        world.take_harvest();
        let faces = world.rocks.parent(rock).unwrap().faces_left();
        let clean = world.rocks.parent(rock).unwrap().remaining;
        crack_face(&mut world, P1, rock);

        assert!(world.changed.contains(&rock), "the rock is reported with a face fewer");
        let ServerMsg::Snapshot { asteroids, events, .. } = world.snapshot() else { unreachable!() };
        assert_eq!((asteroids[0].faces, asteroids[0].faces_left), (faces, faces - 1));
        assert!(asteroids[0].remaining < clean, "and a share less clean ice");
        let cracked = events.iter().find_map(|e| match e {
            MiningEvent::FaceCracked { water, .. } => Some(*water),
            _ => None,
        });
        assert!((3_500.0..4_700.0).contains(&cracked.unwrap()), "{cracked:?} t");
        assert!(ship(&world, P1).scan.is_none(), "every scan of the rock is stale");
        assert_eq!(*ship(&world, P1).laser.job(), Job::Idle);

        world.step(DT);
        let Some(ServerMsg::Harvest(state)) = world.take_harvest() else { panic!("a cracked face is news") };
        assert!(state.drones.iter().all(|d| d.phase == DronePhase::Outbound && d.site == Some(0)), "{state:?}");
        assert!(state.drones[..8].iter().all(|d| d.saddle.is_none()), "each from its own cell");
        assert!((state.sites[0].unclaimed - state.sites[0].water + 8.0 * 15.0).abs() < 1e-6, "a bag each is claimed");
        let loose: u32 = state.sites[0].cells.iter().map(|row| row.count_ones()).sum();
        assert_eq!(f64::from(loose) / 64.0, state.sites[0].loose);
        steps(&mut world, 1.0);
        assert!(world.take_harvest().is_none(), "nothing more to tell until a drone gets there");
    }

    #[test]
    fn crazing_heats_the_tug_and_frosts_its_window_as_cutting_ice_does() {
        // Frost on the window and heat in the sink after `job` has run for half a minute.
        let after = |job: fn(EntityId) -> CutterJob| {
            let (mut world, rock) = at_ice();
            world.set_drill(Director::Scripted(Vec::new()));
            world.cutter_job(P1, CutterJob::Scan { rock });
            world.cutter_job(P1, job(rock));
            let mut fired = 0.0;
            while fired < 15.0 {
                world.step(DT);
                fired += if ship(&world, P1).beam_on { DT } else { 0.0 };
                assert_ne!(*ship(&world, P1).laser.job(), Job::Idle, "done after {fired:.0} s of beam");
            }
            let systems = &ship(&world, P1).systems;
            let SystemPage::Optics(optics) = systems.page(TugSystem::Optics) else { unreachable!() };
            let SystemPage::Thermal(thermal) = systems.page(TugSystem::Thermal) else { unreachable!() };
            (optics.deposits, optics.transmission, thermal.sink)
        };
        let ([frost, film, grit], transmission, sink) = after(|rock| CutterJob::Craze { rock });
        assert!(frost > 0.0 && (film, grit) == (0.0, 0.0), "ice leaves frost: {frost} {film} {grit}");
        assert!(transmission < 1.0, "which dims the beam");
        assert!(sink > 0.05, "and heat: the sink is {sink:.2} full");
        let ([cut_frost, ..], _, cut_sink) = after(|rock| CutterJob::Kerf { rock, block: 0 });
        // A cell gives off vapour only once it's hot, so part of each pulse leaves no frost.
        assert!((0.5..1.0).contains(&(frost / cut_frost)), "crazing's frost {frost:.4}, cutting's {cut_frost:.4}");
        assert!(sink < cut_sink, "the pauses between cells give the radiators time: {sink:.3}, {cut_sink:.3}");
    }

    #[test]
    fn a_hand_on_the_beam_calls_the_face_done_and_gets_more_for_more_loose_ice() {
        let (mut world, rock) = at_ice();
        world.cutter_job(P1, CutterJob::Auto { on: false });
        world.cutter_job(P1, CutterJob::Scan { rock });
        world.cutter_job(P1, CutterJob::Craze { rock });
        craze_by_hand(&mut world, P1, |w| progress(w, P1) > 0.4);
        let state = ship(&world, P1).cutter_state();
        assert_eq!((state.mode, state.target, state.block), (CutterMode::Crazing, Some(rock), None));
        let craze = world.craze_state(ship(&world, P1)).unwrap();
        assert_eq!((craze.heat.len(), craze.loose.len(), craze.water), (64, 8, 0.0));

        world.cutter_job(P1, CutterJob::Finish);
        world.step(DT);
        assert!(world.harvest.sites().is_empty() && progress(&world, P1) > 0.4, "too soon: the crazing carries on");

        craze_by_hand(&mut world, P1, |w| progress(w, P1) >= 0.9);
        let promised = world.craze_state(ship(&world, P1)).unwrap().water;
        world.set_cutter(P1, Controls::default());
        world.cutter_job(P1, CutterJob::Finish);
        world.step(DT);
        let site = &world.harvest.sites()[0];
        assert!((site.water * 1000.0 - promised).abs() < 1e-6 && site.loose >= 0.9);
        assert!(site.water > line::face_water(MIN_LOOSE, 0).unwrap() * 1.1);
    }

    #[test]
    fn a_cracked_face_has_no_clean_blocks_and_cannot_be_cracked_twice() {
        let (mut world, rock) = at_ice();
        crack_face(&mut world, P1, rock);
        world.cutter_job(P1, CutterJob::Scan { rock });
        let id = tug_of(&world, P1);
        assert_eq!(world.craze_check(id, ship(&world, P1)), Some(CrazeCheck::AlreadyCracked));
        assert!(ship(&world, P1).scan.as_ref().unwrap().scan.blocks.is_empty());
        world.cutter_job(P1, CutterJob::Craze { rock });
        assert_eq!(*ship(&world, P1).laser.job(), Job::Idle);

        turn_to_fresh_face(&mut world, P1, rock);
        assert!(!ship(&world, P1).scan.as_ref().unwrap().scan.blocks.is_empty(), "the other side is still whole");
    }

    #[test]
    fn a_rock_runs_out_of_faces() {
        let (mut world, rock) = at_ice();
        let faces = world.rocks.parent(rock).unwrap().faces_total();
        world.rocks.parent_mut(rock).unwrap().faces_cracked = faces - 1;
        crack_face(&mut world, P1, rock);
        assert_eq!(world.rocks.parent(rock).unwrap().faces_left(), 0);
        turn_to_fresh_face(&mut world, P1, rock);
        let id = tug_of(&world, P1);
        assert_eq!(world.craze_check(id, ship(&world, P1)), Some(CrazeCheck::NoFacesLeft));
        world.cutter_job(P1, CutterJob::Craze { rock });
        assert_eq!(*ship(&world, P1).laser.job(), Job::Idle, "refused");

        // Even a face reported by a rock that has none left gives nothing.
        let frame = FaceFrame { at: DVec3::X * 20.0, right: DVec3::Z, up: DVec3::Y };
        let site = JobSite { rock, frame, block: None };
        world.face_cracked(id, Cracked { site, loose: 1.0, cells: [255; 8], burst: 0 });
        assert_eq!(world.harvest.sites().len(), 1);
        assert_eq!(ship(&world, P1).blocked, Some(Blocked::RockSpent));
    }

    #[test]
    fn only_ice_crazes() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Iron);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 40.0);
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert_eq!(world.craze_check(tug_of(&world, P1), ship(&world, P1)), None);
        world.cutter_job(P1, CutterJob::Craze { rock });
        assert_eq!(*ship(&world, P1).laser.job(), Job::Idle);
    }

    #[test]
    fn two_crews_cannot_craze_one_face_or_a_rocks_last_one_twice() {
        let mut world = world();
        two_solo_tugs(&mut world);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        for player in [P1, P2] {
            face_rock(&mut world, player, rock, 50.0);
            world.cutter_job(player, CutterJob::Scan { rock });
        }
        world.cutter_job(P1, CutterJob::Craze { rock });
        let second = tug_of(&world, P2);
        assert_eq!(world.craze_check(second, ship(&world, P2)), Some(CrazeCheck::Taken));
        world.cutter_job(P2, CutterJob::Craze { rock });
        assert_eq!(*ship(&world, P2).laser.job(), Job::Idle, "the first crew has it");

        // Another side of the rock is free, unless this is the last face.
        let far = -ship(&world, P2).scan.as_ref().unwrap().anchor;
        assert_eq!(world.craze_check_at(second, rock, far), Some(CrazeCheck::Ready));
        let faces = world.rocks.parent(rock).unwrap().faces_total();
        world.rocks.parent_mut(rock).unwrap().faces_cracked = faces - 1;
        assert_eq!(world.craze_check_at(second, rock, far), Some(CrazeCheck::NoFacesLeft));

        // The first crew gives up, and the face is there to take.
        world.cutter_job(P1, CutterJob::Stop);
        assert_eq!(world.craze_check(second, ship(&world, P2)), Some(CrazeCheck::Ready));
    }

    #[test]
    fn cracking_a_face_stops_the_other_tugs_kerf_on_it() {
        let mut world = world();
        two_solo_tugs(&mut world);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        for player in [P1, P2] {
            face_rock(&mut world, player, rock, 50.0);
            world.cutter_job(player, CutterJob::Scan { rock });
        }
        // P2 has begun a kerf on the face, and leaves it standing while P1 cracks the face.
        world.cutter_job(P2, CutterJob::Kerf { rock, block: 0 });
        steps(&mut world, 2.0);
        assert!(ship(&world, P2).beam_on);
        world.cutter_job(P2, CutterJob::Auto { on: false });
        crack_face(&mut world, P1, rock);
        world.cutter_job(P2, CutterJob::Auto { on: true });
        let freed = step_until(&mut world, 240.0, |w| w.rocks.blocks().count() > 0);
        assert!(!freed, "a clean block came out of shattered ice");
        assert!(!ship(&world, P2).beam_on);
        assert_eq!(ship(&world, P2).blocked, Some(Blocked::FaceCracked), "the cutter reads why");
    }

    #[test]
    fn the_beam_follows_the_cells_across_the_rock_as_it_turns() {
        let (mut world, rock) = at_ice();
        world.cutter_job(P1, CutterJob::Auto { on: false });
        world.cutter_job(P1, CutterJob::Scan { rock });
        world.cutter_job(P1, CutterJob::Craze { rock });
        world.rocks.parent_mut(rock).unwrap().spin_rate = 0.02;
        let spot = |world: &mut World, cell: (usize, usize)| {
            world.set_cutter(P1, Controls { firing: true, power: 0.15, cell, ..Controls::default() });
            world.step(DT);
            let state = world.craze_state(ship(world, P1)).unwrap();
            let at = ship(world, P1).spot.unwrap();
            let r = world.rocks.parent(rock).unwrap();
            assert!((at.distance(r.position) - r.surface_towards(at)).abs() < 0.1, "on the surface");
            let from = at - DVec3::from(state.centre);
            (from.dot(state.right.into()), from.dot(state.up.into()))
        };
        // Row 0 is the top row and column 0 the leftmost. The rock's lumps
        // move a spot sideways a little.
        let (x, y) = spot(&mut world, (0, 0));
        assert!((-11.0..-5.0).contains(&x) && (5.0..11.0).contains(&y), "{x}, {y}");
        steps(&mut world, 5.0);
        let (x, y) = spot(&mut world, (7, 5));
        assert!((1.5..6.0).contains(&x) && (-11.0..-5.0).contains(&y), "{x}, {y}");
    }

    /// What the board promises for each day is what a wait of that many days
    /// brings, to the last bit, with drones caught wherever they happen to be.
    #[test]
    fn every_wait_on_the_board_brings_what_it_promised() {
        for seed in 1..=3 {
            let make = || {
                let mut world = World::new(WorldConfig { seed, quota_scale: 1.0 });
                join(&mut world, P1);
                for _ in 0..=seed {
                    let fresh = |(_, r): &(EntityId, &ParentRock)| {
                        r.resource == Some(Resource::Ice) && r.faces_cracked == 0 && r.faces_total() > 0
                    };
                    let nearest = world.rocks.parents().filter(fresh);
                    let rock = nearest.min_by(|(_, a), (_, b)| a.position.length().total_cmp(&b.position.length()));
                    let rock = rock.unwrap().0;
                    hold_still(&mut world, rock);
                    face_rock(&mut world, P1, rock, 50.0);
                    crack_face(&mut world, P1, rock);
                }
                steps(&mut world, 30.0);
                ship_mut(&mut world, P1).dock = Dock::Docked;
                ship_mut(&mut world, P1).propellant = 3.0;
                world.step(DT);
                world
            };
            let world = make();
            let promised = world.wait_previews(&world.project_harvest());
            for days in [1.0, 2.0, 7.0, 13.0, 21.0, 34.0, 55.0] {
                let mut world = make();
                world.skip_time(world.mission.window.day(), days);
                let preview = &promised[days as usize - 1];
                assert_eq!(preview.days, days);
                let water = preview.lines.iter().find(|l| l.line == Line::Water).unwrap().held;
                let held = world.held().water * TONNES_PER_KILOTONNE;
                assert!((held - water).abs() < 1e-9 * water, "seed {seed}, {days} days: {held} t of {water} t");
                for (site, gave) in world.harvest.sites().iter().zip(&preview.faces) {
                    assert!((site.delivered * TONNES_PER_KILOTONNE - gave).abs() <= 0.05 + 1e-9);
                }
            }
        }
    }

    /// The burn that follows a wait to the close calls the drones in, so the
    /// board counts their bags and the bunker for that wait too.
    #[test]
    fn the_wait_to_the_close_counts_what_the_burn_brings_in() {
        let mut world = world();
        join(&mut world, P1);
        // Enough ice that the drones are still busy at the close.
        for _ in 0..14 {
            let fresh = world
                .rocks
                .parents()
                .find(|(_, r)| r.resource == Some(Resource::Ice) && r.faces_cracked == 0 && r.faces_total() > 0);
            let rock = fresh.unwrap().0;
            hold_still(&mut world, rock);
            face_rock(&mut world, P1, rock, 50.0);
            crack_face(&mut world, P1, rock);
        }
        ship_mut(&mut world, P1).dock = Dock::Docked;
        world.step(DT);
        let promised = world.wait_previews(&world.project_harvest()).pop().unwrap();
        assert!(promised.forces_burn);
        world.propose_wait(P1, promised.days);
        world.step(DT);
        let (tanks, in_hand) = (world.harvest.water(), world.harvest.in_hand());
        assert!(in_hand > 0.05, "the drones are out: {in_hand} kt");
        world.step(DT);
        let left = world.mission.departure.as_ref().unwrap();
        for (line, promised) in left.lines.iter().zip(&promised.lines) {
            assert_eq!(line.line, promised.line);
            let (held, board) = (line.held, promised.held);
            assert!((held - board).abs() < 0.5, "{held} t left with, {board} t on the board, {tanks} kt in the tanks");
        }
    }

    #[test]
    fn a_wait_carries_the_faces_out_with_their_rocks_and_ends_with_drones_mid_trip() {
        let (mut world, rock) = at_ice();
        crack_face(&mut world, P1, rock);
        ship_mut(&mut world, P1).dock = Dock::Docked;
        world.step(DT);
        let before = world.harvest.distance(&world.harvest.sites()[0]);
        world.propose_wait(P1, 2.0);
        world.step(DT);
        let site = &world.harvest.sites()[0];
        let r = world.rocks.parent(rock).unwrap();
        assert!((site.position.distance(r.position) - r.surface_towards(site.position)).abs() < 1e-6, "on its rock");
        assert!(world.harvest.distance(site) > before * 1.05, "further to fly");
        assert!(world.harvest.drones().iter().any(|d| d.left > 0.0), "caught mid-trip");
        let board = world.mission_state().board;
        assert!(board.notes.iter().any(|n| n.label == "Ice drones" && n.detail.starts_with("1 cracked face,")));

        // They fly on in real time, and clients can follow their clocks.
        world.take_harvest();
        let ServerMsg::Harvest(state) = world.harvest_state() else { unreachable!() };
        let flying = state.drones.iter().position(|d| d.left > 5.0).unwrap();
        steps(&mut world, 3.0);
        let ServerMsg::Harvest(now) = world.harvest_state() else { unreachable!() };
        assert!((state.drones[flying].left - now.drones[flying].left - 3.0).abs() < 1e-6);
        assert_eq!(now.tick - state.tick, 90);
    }

    #[test]
    fn a_crew_that_leaves_with_drones_out_keeps_what_they_carry_and_no_more() {
        let (mut world, rock) = at_ice();
        crack_face(&mut world, P1, rock);
        let docked = |world: &mut World| ship_mut(world, P1).dock = Dock::Docked;
        docked(&mut world);
        world.step(DT);
        world.propose_wait(P1, 2.0);
        world.step(DT);
        world.bring_in(Lines { water: 25.0, nickel_iron: 90.0, pgm_ore: 70.0, ..Lines::ZERO });
        world.step(DT);
        let (tanks, in_hand) = (world.harvest.water(), world.harvest.in_hand());
        let left = world.harvest.sites()[0].remaining;
        assert!(in_hand > 0.0 && left > 0.0);
        assert!(world.vote_leave(P1, true));
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing);
        let water = world.mission.departure.as_ref().unwrap().lines[0];
        assert!((water.held - (tanks + in_hand) * 1000.0).abs() < 0.1, "every bag in flight counts, once");
        assert!((world.held().water - tanks - in_hand).abs() < 1e-3);
        assert_eq!(world.harvest.sites()[0].remaining, left, "the ice on the face stays behind");
        assert!(world.harvest.drones().iter().all(|d| d.phase == line::DronePhase::Idle));

        step_until(&mut world, 60.0, |w| w.mission.on_station());
        assert!(world.harvest.sites().is_empty() && world.harvest.open(), "the next stop starts afresh");
        assert!(world.take_harvest().is_some());
    }

    #[test]
    fn the_drones_stop_while_nobody_is_connected() {
        let (mut world, rock) = at_ice();
        crack_face(&mut world, P1, rock);
        world.step(DT);
        let left = world.harvest.drones()[0].left;
        world.remove_player(P1);
        steps(&mut world, 5.0);
        assert_eq!(world.harvest.drones()[0].left, left);
    }
}
