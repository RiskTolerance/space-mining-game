//! Mining is cut and capture (docs/design/systems/cutter.md and rocks.md).
//! The cutter scans a rock's face and picks a block; the beam cuts it free
//! along a Kerf Line while the pilot holds the standoff; the block drifts
//! off tumbling, the cutter despins it with pulses, and the pilot catches it
//! on the open cargo deck, which stows it in the hold. Rocks spin and never
//! shrink. `cutter.rs` runs the beam and `rocks.rs` the rocks and blocks;
//! this module anchors the cut to the turning rock, routes their events and
//! keeps the hold. Crazing an ice face for the drones is a cutter's job too:
//! what becomes of a cracked face is in harvest.rs.

use glam::DVec3;

use super::World;
use super::flight::landmark_radius_towards;
use super::harvest::{Cracked, face_frame};
use super::impacts::Strike;
use super::ship::{CARGO_CAPACITY, Ship};
use crate::game::cutter::{self, BlockView, Conditions, Face, Job, Material, Mode};
use crate::game::field::Rng;
use crate::game::harvesters::FaceFrame;
use crate::game::meridian::LAYOUT;
use crate::game::rocks::{self, BlockBump, Catch, HullBox, ParentRock, RockEvent, TugView};
use crate::protocol::{
    AsteroidState, BlockPlanState, Blocked, CatchCheck, CatchState, CutMarkState, CutterJob, CutterMode, CutterState,
    EntityId, MiningEvent, Obstacle, PlayerId, Regime, Resource, ScanState, Seat, SegmentState, ServerMsg, ShipScan,
};

/// The hull as freed blocks meet it: four boxes round the crew module, the
/// forward frame, the aft housing and the deck slab, measured from tug.glb.
/// Unlike the one box rocks and the Meridian meet (`HULL_BOX_HALF` in
/// flight.rs), they leave the open cargo deck clear, so a block can come
/// aboard to be caught.
static HULL_PARTS: [HullBox; 4] = [
    HullBox { centre: DVec3::new(-4.65, 0.75, 1.1), half: DVec3::new(2.45, 2.57, 10.25) },
    HullBox { centre: DVec3::new(0.9, -0.59, -5.84), half: DVec3::new(3.09, 1.21, 1.99) },
    HullBox { centre: DVec3::new(1.84, 0.38, 7.51), half: DVec3::new(4.03, 2.32, 3.85) },
    HullBox { centre: DVec3::new(0.15, -1.51, -0.07), half: DVec3::new(2.34, 0.45, 3.67) },
];

/// Where the beam leaves the tug: the cutting head under the cab's chin (the
/// `Laser` anchor in tug.glb), ship-local. Range and arc are measured from here.
pub(super) const CUTTING_HEAD: DVec3 = DVec3::new(-4.53, -0.51, -9.13);
/// Where a block is caught: over the open cargo deck (the `Capture` anchor).
pub(super) const CATCH_POINT: DVec3 = DVec3::new(2.45, -0.1, -0.14);
/// How far off the nose the beam director swings, to the spot. Any further
/// round and the beam would cross the tug's own hull.
pub(super) const LASER_ARC: f64 = 100.0 * std::f64::consts::PI / 180.0; // rad
/// The beam needs the face this far above the tug's horizon, as the sine of
/// the angle (5°): any lower and it grazes off.
const MIN_FACE_SINE: f64 = 0.087;
/// The smallest block a scan offers: the rocks' minimum, before ice's shatter loss.
const MIN_SCAN_TONNES: f64 = rocks::MIN_BLOCK_MASS / 0.85;
/// The catch readout follows the nearest free block within this, m.
const CATCH_WATCH_RANGE: f64 = 100.0;
const FACE_SALT: u64 = 0x6661_6365;

/// Where a kerf is cut or a face is crazed: the rock, the face on it, and
/// which of the scan's blocks a kerf frees.
#[derive(Clone, Copy)]
pub(super) struct JobSite {
    pub(super) rock: EntityId,
    pub(super) frame: FaceFrame,
    pub(super) block: Option<u32>,
}

/// A face the cutter has read, and where it is.
pub(super) struct ScanSite {
    pub(super) rock: EntityId,
    pub(super) face: Face,
    pub(super) scan: cutter::Scan,
    /// The face's centre, in the rock's unturned frame.
    pub(super) anchor: DVec3,
    /// Seconds each of the scan's blocks would take to cut from now, as the
    /// TIME column shows them ([`Ship::time_blocks`]).
    pub(super) times: Vec<Option<f64>>,
}

impl World {
    /// The cutter seat's settings, from whoever works it. The auto-cutter
    /// overrides them while it has the beam.
    pub fn set_cutter(&mut self, player: PlayerId, controls: cutter::Controls) {
        let Some(p) = self.players.get(&player) else { return };
        let Some(ship) = self.ships.get_mut(&p.ship) else { return };
        if ship.controls(player, Seat::Cutter) && !ship.laser.auto {
            ship.laser.set_controls(controls);
        }
    }

    /// A cutter job request from whoever works the cutter seat. Anything that
    /// doesn't fit (a rock out of reach, a stale scan) is ignored.
    pub fn cutter_job(&mut self, player: PlayerId, job: CutterJob) {
        let Some(p) = self.players.get(&player) else { return };
        let ship_id = p.ship;
        let Some(ship) = self.ships.get_mut(&ship_id) else { return };
        if !ship.controls(player, Seat::Cutter) || ship.held() {
            return;
        }
        match job {
            CutterJob::Scan { rock } => {
                let Some(parent) = self.rocks.parent(rock) else { return };
                if let Some(mut site) = scan_face(ship, rock, parent) {
                    // Shattered ice has no clean block left in it.
                    if self.is_cracked(rock, site.anchor) {
                        site.scan.blocks.clear();
                    }
                    let ship = self.ships.get_mut(&ship_id).expect("looked up above");
                    ship.scan = Some(site);
                    ship.time_blocks();
                    self.scans_changed.insert(ship_id);
                }
            }
            CutterJob::Kerf { rock, block } => {
                let Some(site) = ship.scan.as_ref().filter(|s| s.rock == rock) else { return };
                let Some(plan) = site.scan.blocks.get(block as usize).cloned() else { return };
                let Some(parent) = self.rocks.parent(rock) else { return };
                if parent.remaining + 1e-9 < plan.tonnes.min(MIN_SCAN_TONNES) {
                    return;
                }
                let (face, frame) = (site.face, face_frame(ship, parent, site.anchor));
                ship.stop_cutting();
                if ship.laser.start_kerf(rock, &face, plan).is_err() {
                    return;
                }
                ship.job_site = Some(JobSite { rock, frame, block: Some(block) });
                // A hand on the beam starts from the auto-cutter's settings and nudges.
                let target = parent.position + parent.orientation() * frame.at;
                if let Some(start) = ship.laser.auto_controls(&Conditions::clean(ship.head(), target)) {
                    ship.laser.set_controls(cutter::Controls { firing: false, ..start });
                }
            }
            CutterJob::Despin { block } => {
                if self.rocks.block(block).is_some_and(|b| b.towed_by.is_none()) {
                    ship.stop_cutting();
                    ship.laser.start_despin(block);
                }
            }
            CutterJob::Craze { rock } => self.start_crazing(ship_id, rock),
            CutterJob::Finish => ship.call_done = true,
            CutterJob::Stop => ship.stop_cutting(),
            CutterJob::Auto { on } => ship.set_auto(on),
        }
    }

    /// Scans to send this tick: each tug whose scan changed.
    pub fn take_scans(&mut self) -> Vec<ServerMsg> {
        std::mem::take(&mut self.scans_changed)
            .into_iter()
            .filter_map(|id| self.ships.get(&id).map(|ship| (id, ship)))
            .map(|(id, ship)| ServerMsg::Scan(ShipScan { ship: id, scan: ship.scan.as_ref().map(scan_state) }))
            .collect()
    }

    /// Runs each crewed tug's cutter for a tick. The cut is anchored to its
    /// face on the turning rock, and the beam only reaches it while the face
    /// is turned towards the tug, in range and in the arc, and the pilot isn't
    /// boosting. Otherwise the cutter still steps, with no power, so its gauges
    /// stay live and a despin can end. Events are routed afterwards, since a
    /// freed block needs an id.
    pub(super) fn cut(&mut self, dt: f64) {
        let mut routed = Vec::new();
        // Kerfs on a face that another tug has cracked: no clean block is left in it.
        let kerf_on_cracked = |s: &Ship| {
            matches!(s.laser.job(), Job::Kerf(_))
                && s.job_site.is_some_and(|site| self.is_cracked(site.rock, site.frame.at))
        };
        let cracked: Vec<EntityId> =
            self.ships.iter().filter(|(_, ship)| kerf_on_cracked(ship)).map(|(&id, _)| id).collect();
        for (&id, ship) in &mut self.ships {
            if ship.held() || !ship.is_crewed() {
                if *ship.laser.job() != Job::Idle {
                    ship.stop_cutting();
                }
                (ship.beam_on, ship.blocked, ship.spot) = (false, None, None);
                continue;
            }
            let head = ship.head();
            let nose = ship.orientation * DVec3::NEG_Z;
            let reach = |target: DVec3| -> Option<Blocked> {
                if (target - head).length() > cutter::BEAM_RANGE {
                    Some(Blocked::OutOfRange)
                } else if nose.angle_between(target - head) > LASER_ARC {
                    Some(Blocked::OutOfArc)
                } else {
                    None
                }
            };
            let (target, blocked, view) = match ship.laser.job() {
                Job::Kerf(_) | Job::Crazing(_) => {
                    let Some(JobSite { rock: rock_id, frame, .. }) = ship.job_site else {
                        ship.stop_cutting();
                        continue;
                    };
                    let Some(rock) = self.rocks.parent(rock_id) else {
                        ship.stop_cutting();
                        continue;
                    };
                    let target = rock.position + rock.orientation() * frame.at;
                    // The face as drawn, which may lean off the line to the centre.
                    let normal = rock.normal_along(target - rock.position);
                    let spent = match ship.laser.job() {
                        Job::Crazing(_) => rock.faces_left() == 0,
                        _ => rock.remaining <= 0.0,
                    };
                    let blocked = if spent {
                        Some(Blocked::RockSpent)
                    } else if cracked.contains(&id) {
                        Some(Blocked::FaceCracked)
                    } else if (head - target).normalize_or_zero().dot(normal) < MIN_FACE_SINE {
                        Some(Blocked::FaceTurnedAway)
                    } else {
                        reach(target)
                    };
                    (target, blocked, None)
                }
                Job::Despin(despin) => match self.rocks.block(despin.block()) {
                    Some(block) => {
                        let target = block.position;
                        let at = ship.beam_conditions(target);
                        let material = Material::from(block.resource);
                        let impulse = ship.laser.pulse_impulse(material, &at);
                        let view = BlockView {
                            id: despin.block(),
                            material,
                            position: block.position,
                            spin: block.angular_velocity(),
                            radius: block.radius(),
                            tonnes: block.mass,
                            despin_aim: block.despin_aim(block.position - head, impulse),
                        };
                        let arc = (nose.angle_between(target - head) > LASER_ARC).then_some(Blocked::OutOfArc);
                        (target, arc, Some(view))
                    }
                    // Caught or lost: stepping with no block ends the job.
                    None => (head + nose, None, None),
                },
                Job::Idle => (head + nose * 50.0, None, None),
            };
            let blocked = if ship.boost && *ship.laser.job() != Job::Idle { Some(Blocked::Unsteady) } else { blocked };
            let mut at = ship.beam_conditions(target);
            if blocked.is_some() {
                at.power_cap = 0.0;
            }
            let site = ship.job_site;
            let called = std::mem::take(&mut ship.call_done).then(|| ship.laser.finish().ok()).flatten();
            let mut events = Vec::from_iter(called);
            events.extend(ship.laser.step(dt, &at, view.as_ref()));
            ship.feel_beam(&events, &at);
            let r = ship.laser.readout();
            ship.beam_on =
                r.mode != Mode::Idle && !matches!(r.regime, cutter::Regime::Off | cutter::Regime::OutOfRange);
            ship.blocked = blocked
                .or(ship.laser.cooling().then_some(Blocked::Cooling))
                .or(ship.laser.off_target().then_some(Blocked::OffTarget));
            ship.spot = match (r.mode, site) {
                (Mode::Idle, _) => None,
                (Mode::Crazing, Some(site)) => {
                    let cell = ship.laser.controls().cell;
                    Some(self.rocks.parent(site.rock).map_or(target, |rock| site.cell_at(rock, cell)))
                }
                _ => Some(target),
            };
            if *ship.laser.job() == Job::Idle {
                ship.job_site = None;
            }
            routed.extend(events.into_iter().map(|event| (id, site, event)));
        }

        for (ship_id, site, event) in routed {
            match event {
                cutter::Event::BlockFreed {
                    rock,
                    tonnes,
                    grade,
                    at,
                    direction,
                    push,
                    sloppiness,
                    instability,
                    shattered,
                    ..
                } => {
                    let block = self.allocate_id();
                    let freed = rocks::BlockFreed {
                        parent: rock,
                        mass: tonnes.min(rocks::MAX_BLOCK_MASS),
                        grade,
                        point: at,
                        direction,
                        push,
                        sloppiness,
                        instability,
                        shattered,
                    };
                    let ship = self.ships.get_mut(&ship_id).expect("routed from a ship");
                    ship.glazed.clear();
                    if !self.rocks.free_block(block, &freed) {
                        ship.blocked = Some(Blocked::RockSpent);
                        continue;
                    }
                    ship.laser.start_despin(block);
                    self.changed.insert(rock);
                    self.events.push(MiningEvent::BlockFreed { ship: ship_id, rock, block, at: at.into() });
                    // The face is used up: every tug's scan of this rock is stale.
                    self.drop_scans_of(rock);
                }
                cutter::Event::FaceCracked { loose, cells, burst, .. } => {
                    let site = site.expect("a crazing job has a site");
                    self.face_cracked(ship_id, Cracked { site, loose, cells, burst });
                }
                cutter::Event::Push { target, at, direction, impulse } => {
                    self.rocks.push(&rocks::Push { target, point: at, direction, impulse });
                }
                cutter::Event::SegmentCut { rock, .. } => {
                    let at = self.ships[&ship_id].spot.unwrap_or_default();
                    self.events.push(MiningEvent::SegmentCut { ship: ship_id, rock, at: at.into() });
                }
                cutter::Event::Glazed { rock, segment } => {
                    let ship = self.ships.get_mut(&ship_id).expect("routed from a ship");
                    ship.glazed.push(segment as u32);
                    let at = ship.spot.unwrap_or_default();
                    self.events.push(MiningEvent::Glazed { ship: ship_id, rock, at: at.into() });
                }
                cutter::Event::Despun { block } => self.events.push(MiningEvent::Despun { ship: ship_id, block }),
                cutter::Event::OutOfReach { block } => {
                    self.events.push(MiningEvent::OutOfReach { ship: ship_id, block });
                }
                // Heat, fouling, ejecta and current spikes went to the tug's systems (`Ship::feel_beam`).
                _ => {}
            }
        }
    }

    /// Forecasts each tug's cut under way, or the blocks its scan offers, as
    /// its heat sink, its window and the auto-cutter's switch stand now.
    pub(super) fn time_cuts(&mut self) {
        for (&id, ship) in &mut self.ships {
            let left = ship.laser.time_left(&ship.systems.cut_limits());
            ship.cut_left = cutter::steady(ship.cut_left, left);
            if ship.cut_left.is_none() && ship.time_blocks() {
                self.scans_changed.insert(id);
            }
        }
    }

    /// Forgets every tug's scan of `rock`: its faces have changed.
    pub(super) fn drop_scans_of(&mut self, rock: EntityId) {
        for (&id, ship) in &mut self.ships {
            if ship.scan.as_ref().is_some_and(|s| s.rock == rock) {
                ship.scan = None;
                self.scans_changed.insert(id);
            }
        }
    }

    /// Turns the rocks, flies the free blocks, bumps them off the tugs, the
    /// Meridian and the landmarks, and stows what the tugs catch.
    pub(super) fn move_rocks(&mut self, dt: f64) {
        let mut views = Vec::new();
        for (&id, ship) in &mut self.ships {
            if ship.held() {
                continue;
            }
            let towed = self.rocks.towed_mass(id);
            let view = TugView {
                id,
                position: ship.position,
                velocity: ship.velocity,
                mass: ship.mass() + towed,
                orientation: ship.orientation,
                hull: &HULL_PARTS,
                catch_point: ship.position + ship.orientation * CATCH_POINT,
                hold_space: CARGO_CAPACITY - ship.cargo.total() - towed,
                catch_speed: ship.outfit.catch_speed,
            };
            let (change, bump) = self.rocks.collide_tug(&view);
            ship.velocity += change;
            if let Some(BlockBump { block, at, push, speed, impulse }) = bump {
                ship.strike(Strike { with: Obstacle::Block, other: Some(block), at, push, speed, impulse });
            }
            views.push(TugView { velocity: ship.velocity, ..view });
        }
        let ms = &self.mothership;
        self.rocks.push_blocks_out(|p| {
            (p.distance(ms.position) < LAYOUT.reach + 20.0).then(|| {
                let (clearance, out) = ms.hull_clearance(p);
                (clearance, out, ms.velocity)
            })
        });
        for landmark in &self.landmarks {
            self.rocks.push_blocks_out(|p| {
                (p.distance(landmark.position) < landmark.reach + 10.0).then(|| {
                    let offset = p - landmark.position;
                    let out = offset.try_normalize().unwrap_or(DVec3::Y);
                    (offset.length() - landmark_radius_towards(landmark, p), out, DVec3::ZERO)
                })
            });
        }

        for event in self.rocks.step(dt, &views) {
            match event {
                RockEvent::Caught(caught) => {
                    let block = self.rocks.take(caught.block);
                    let Some(ship) = self.ships.get_mut(&caught.tug) else { continue };
                    if let Some(block) = &block {
                        ship.deck.stow(caught.block, block);
                    }
                    ship.velocity += caught.tug_velocity_change;
                    ship.cargo[caught.resource] += caught.mass;
                    ship.haul[caught.resource] +=
                        Material::from(caught.resource).standard_tonnes(caught.mass, caught.grade);
                    let at = ship.position + ship.orientation * CATCH_POINT;
                    self.events.push(MiningEvent::Caught { ship: caught.tug, block: caught.block, at: at.into() });
                }
                RockEvent::Lost(lost) => self.events.push(MiningEvent::Lost { block: lost.block }),
                RockEvent::Recovered(_) => {}
            }
        }
    }

    /// The free block nearest `ship`'s catch point, and whether it would be caught.
    pub(super) fn catch_state(&self, id: EntityId, ship: &Ship) -> Option<CatchState> {
        if ship.held() {
            return None;
        }
        let catch_point = ship.position + ship.orientation * CATCH_POINT;
        let towed = self.rocks.towed_mass(id);
        let view = TugView {
            id,
            position: ship.position,
            velocity: ship.velocity,
            mass: ship.mass() + towed,
            orientation: ship.orientation,
            hull: &HULL_PARTS,
            catch_point,
            hold_space: CARGO_CAPACITY - ship.cargo.total() - towed,
            catch_speed: ship.outfit.catch_speed,
        };
        let (block_id, block) =
            self.rocks.blocks().filter(|(_, b)| b.towed_by.is_none()).min_by(|(_, a), (_, b)| {
                a.position.distance(catch_point).total_cmp(&b.position.distance(catch_point))
            })?;
        let distance = (block.position.distance(catch_point) - block.radius()).max(0.0);
        if distance > CATCH_WATCH_RANGE {
            return None;
        }
        let check = match block.catch_check(&view) {
            Catch::Ready | Catch::Towed => CatchCheck::Ready,
            Catch::NoRoom => CatchCheck::NoRoom,
            Catch::OutOfReach => CatchCheck::OutOfReach,
            Catch::TooFast => CatchCheck::TooFast,
            Catch::Tumbling => CatchCheck::Tumbling,
        };
        Some(CatchState {
            block: block_id,
            check,
            relative_speed: (block.velocity - ship.velocity).length(),
            tip_speed: block.tip_speed(),
            distance,
        })
    }
}

impl Ship {
    /// The cutting head's position in the world.
    pub(super) fn head(&self) -> DVec3 {
        self.position + self.orientation * CUTTING_HEAD
    }

    /// Hands the beam to the auto-cutter or takes it back, from rest.
    pub(super) fn set_auto(&mut self, on: bool) {
        self.laser.auto = on;
        self.laser.set_controls(cutter::Controls { firing: false, ..*self.laser.controls() });
    }

    /// Forecasts the scan's blocks. Returns whether any time on show changed.
    fn time_blocks(&mut self) -> bool {
        let Some(site) = &mut self.scan else { return false };
        let limits = self.systems.cut_limits();
        let shown = std::mem::take(&mut site.times);
        let blocks = site.scan.blocks.iter().enumerate();
        site.times = blocks
            .map(|(i, plan)| cutter::steady(shown.get(i).copied().flatten(), self.laser.time_for(plan, &limits)))
            .collect();
        site.times != shown
    }

    /// Drops the cut under way, keeping the scan.
    pub(super) fn stop_cutting(&mut self) {
        self.laser.take_job();
        self.cut_left = None;
        self.job_site = None;
        self.call_done = false;
        self.glazed.clear();
        self.laser.set_controls(cutter::Controls { firing: false, ..*self.laser.controls() });
    }

    pub(super) fn cutter_state(&self) -> CutterState {
        let r = self.laser.readout();
        let c = self.laser.controls();
        let job = self.laser.job();
        let target = match job {
            Job::Kerf(_) | Job::Crazing(_) => self.job_site.map(|site| site.rock),
            Job::Despin(despin) => Some(despin.block()),
            _ => None,
        };
        CutterState {
            mode: match r.mode {
                Mode::Idle => CutterMode::Idle,
                Mode::Kerf => CutterMode::Kerf,
                Mode::Despin => CutterMode::Despin,
                Mode::Crazing => CutterMode::Crazing,
            },
            auto: self.laser.auto,
            firing: self.beam_on,
            blocked: self.blocked,
            target,
            block: self.job_site.and_then(|site| site.block),
            spot_at: self.spot.map(Into::into),
            regime: regime(r.regime),
            charge: r.charge,
            window: [r.window.0, r.window.1],
            line_energy: r.line_energy,
            line_band: [r.line_band.0, r.line_band.1],
            spot: r.spot,
            focal_band: [r.focal_band.0, r.focal_band.1],
            standoff: r.standoff,
            band: [r.band.0, r.band.1],
            progress: r.progress,
            time_left: self.cut_left,
            segment: [r.segment.0 as u32, r.segment.1 as u32],
            glazed: self.glazed.clone(),
            quality: r.quality,
            spin: r.spin,
            axial_spin: r.axial_spin,
            spin_after_pulse: r.spin_after_pulse,
            aim: r.aim.map(Into::into),
            power: c.power,
            sweep: c.sweep,
            spot_setting: c.spot,
            focus: c.focus,
            station_accel: 0.0,
            craze: None,
            craze_check: None,
        }
    }
}

/// Reads the face of `rock` nearest `ship`'s cutting head, if the tug's
/// sensors reach it: three blocks to choose from, none heavier than the rock has left.
fn scan_face(ship: &Ship, rock_id: EntityId, rock: &ParentRock) -> Option<ScanSite> {
    let resource = rock.resource?;
    let head = ship.head();
    let outward = (head - rock.position).try_normalize()?;
    let nose = ship.orientation * DVec3::NEG_Z;
    // The face nearest the head, on the rock as drawn.
    let spot = rock.position + outward * rock.surface_along(outward);
    if spot.distance(head) > ship.outfit.scan_range * ship.effects.sensor_range
        || nose.angle_between(spot - head) > LASER_ARC
    {
        return None;
    }
    let material = Material::from(resource);
    // Each block taken or face cracked leaves a fresh one to read.
    let read = u64::from(rock.blocks_taken) ^ (u64::from(rock.faces_cracked) << 12);
    let seed = Rng::new(FACE_SALT ^ (u64::from(rock_id.0) << 20) ^ read).next_u64();
    let face = Face::typical(material, seed);
    let mut scan = ship.laser.scan(&face);
    let left = rock.remaining;
    scan.blocks.retain(|_| left >= MIN_SCAN_TONNES);
    for plan in &mut scan.blocks {
        if plan.tonnes > left {
            let segments = plan.segments.clone();
            *plan = ship.laser.plan(material, left.floor().max(MIN_SCAN_TONNES), face.grade, segments);
        }
    }
    let anchor = rock.orientation().inverse() * (spot - rock.position);
    Some(ScanSite { rock: rock_id, face, scan, anchor, times: Vec::new() })
}

pub(super) fn asteroid_state(id: EntityId, rock: &ParentRock) -> AsteroidState {
    AsteroidState {
        id,
        resource: rock.resource.unwrap_or(Resource::Ice),
        position: rock.position.into(),
        radius: rock.radius,
        remaining: rock.remaining,
        workable: rock.workable,
        mass: rock.mass,
        spin_axis: rock.spin_axis.into(),
        spin_rate: rock.spin_rate,
        spin_angle: rock.spin_angle,
        base_orientation: rock.base_orientation.into(),
        shape: rock.shape.map_or(0, u32::from),
        cuts: rock.cuts.iter().map(|c| CutMarkState { at: c.at.into(), radius: c.radius }).collect(),
        faces: rock.faces_total(),
        faces_left: rock.faces_left(),
    }
}

pub(super) fn scan_state(site: &ScanSite) -> ScanState {
    let scan = &site.scan;
    ScanState {
        rock: site.rock,
        resource: scan.material.resource().unwrap_or(Resource::Ice),
        resistance: scan.resistance,
        crack_density: scan.crack_density,
        instability: scan.instability,
        grade: scan.grade,
        band: [scan.band.0, scan.band.1],
        ready: scan.kit == cutter::Verdict::Ready,
        blocks: scan
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| BlockPlanState {
                tonnes: b.tonnes,
                grade: b.grade,
                time: site.times.get(i).copied().flatten(),
                band: [b.band.0, b.band.1],
                segments: b
                    .segments
                    .iter()
                    .map(|s| SegmentState { length: s.length, crack: s.crack, grain: s.grain, pocket: s.pocket })
                    .collect(),
            })
            .collect(),
    }
}

fn regime(regime: cutter::Regime) -> Regime {
    match regime {
        cutter::Regime::Off => Regime::Off,
        cutter::Regime::OutOfRange => Regime::OutOfRange,
        cutter::Regime::Soak => Regime::Soak,
        cutter::Regime::Dross => Regime::Dross,
        cutter::Regime::Window => Regime::Window,
        cutter::Regime::Glaze => Regime::Glaze,
        cutter::Regime::Spatter => Regime::Spatter,
        cutter::Regime::Steam => Regime::Steam,
    }
}

#[cfg(test)]
mod tests {
    use glam::DQuat;

    use super::*;
    use crate::game::world::Controls;
    use crate::game::world::test_support::*;
    use crate::protocol::{Tonnes, Vec3};

    #[test]
    fn cutting_never_turns_the_tug() {
        let mut world = world();
        join(&mut world, P1); // alone, so the auto-cutter has the beam
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        let ahead = ship(&world, P1).orientation * DVec3::NEG_Z;
        start_cut(&mut world, P1, rock);
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        assert!(s.beam_on, "the beam should be on its spot ({:?})", s.blocked);
        assert!((s.orientation * DVec3::NEG_Z).dot(ahead) > 0.999_999, "cutting turned the tug");
    }

    #[test]
    fn the_beam_cant_reach_behind_the_tug() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Iron);
        hold_still(&mut world, rock);
        let r = world.rocks.parent(rock).unwrap();
        let (centre, radius) = (r.position, r.surface_along(DVec3::NEG_X));
        // The rock dead astern, its surface 40 m behind the drives.
        let tug = ship_mut(&mut world, P1);
        tug.orientation = look_rotation(DVec3::NEG_X, DQuat::IDENTITY).unwrap();
        tug.position = centre - DVec3::X * (radius + 52.0);
        tug.velocity = DVec3::ZERO;
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_none(), "the beam would cross the hull");

        // The pilot looks at the rock and nudges forward: the nose comes round.
        world.set_input(P1, aimed(DVec3::X * 0.1, DVec3::X));
        steps(&mut world, 1.5);
        world.set_input(P1, input(Vec3([0.0; 3]), false));
        steps(&mut world, 1.0);
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_some(), "facing the rock, the beam reaches it");
    }

    #[test]
    fn the_pilot_flies_and_the_cutter_cuts() {
        let mut world = world();
        join(&mut world, P1);
        world.add_player(P2);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);

        world.set_input(P2, input(Vec3([1.0, 0.0, 0.0]), true));
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false));
        let s = ship(&world, P1);
        assert_eq!(s.thrust, DVec3::Y, "only the pilot's thrust counts");
        assert!(!s.boost);
        assert!(!s.laser.auto, "a crewed cutter seat cuts by hand");

        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_none(), "only the cutter seat scans");
        world.cutter_job(P2, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_some());

        // Alone in the tug, the remaining player works both seats, and the
        // auto-cutter takes the beam.
        world.remove_player(P1);
        assert_eq!(ship(&world, P2).thrust, DVec3::ZERO, "the departing pilot's thrust is dropped");
        assert!(ship(&world, P2).laser.auto);
        world.cutter_job(P2, CutterJob::Auto { on: false });
        assert!(!ship(&world, P2).laser.auto, "and the cutter can take it back");
    }

    #[test]
    fn a_scan_offers_only_what_the_rock_has_left() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Platinum);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 40.0);
        world.rocks.parent_mut(rock).unwrap().remaining = 12.0;
        world.cutter_job(P1, CutterJob::Scan { rock });
        let scan = &ship(&world, P1).scan.as_ref().unwrap().scan;
        assert!(!scan.blocks.is_empty());
        assert!(scan.blocks.iter().all(|b| (MIN_SCAN_TONNES..=12.0).contains(&b.tonnes)), "{:?}", scan.blocks);

        world.rocks.parent_mut(rock).unwrap().remaining = 0.5;
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.as_ref().unwrap().scan.blocks.is_empty(), "nothing left to offer");
        world.cutter_job(P1, CutterJob::Kerf { rock, block: 0 });
        assert_eq!(*ship(&world, P1).laser.job(), Job::Idle);
    }

    #[test]
    fn a_scan_anchors_on_the_face_as_drawn() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        world.cutter_job(P1, CutterJob::Scan { rock });
        let r = world.rocks.parent(rock).unwrap();
        let anchor = r.orientation() * ship(&world, P1).scan.as_ref().unwrap().anchor;
        let head = ship(&world, P1).head();
        assert!((anchor.length() - r.surface_towards(head)).abs() < 1e-9);
        assert!(((r.position + anchor).distance(head) - 50.0).abs() < 0.5, "the face is 50 m from the head");
    }

    #[test]
    fn a_cut_frees_a_block_and_scars_the_rock_without_shrinking_it() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        let r = world.rocks.parent(rock).unwrap();
        let (before, radius) = (r.remaining, r.radius);

        // Out of reach, a scan sees nothing.
        let far = ship(&world, P1).position - DVec3::X * 200.0;
        ship_mut(&mut world, P1).position = far;
        world.cutter_job(P1, CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_none());

        face_rock(&mut world, P1, rock, 50.0);
        let block = cut_block(&mut world, P1, rock);
        assert!(world.changed.contains(&rock), "the cut rock is reported");
        assert!(world.events.iter().any(|e| matches!(e, MiningEvent::BlockFreed { .. })));
        let r = world.rocks.parent(rock).unwrap();
        let b = world.rocks.block(block).unwrap();
        assert!((before - r.remaining - b.mass).abs() < 1e-6, "mass is conserved");
        assert_eq!(r.radius, radius, "rocks don't shrink");
        assert_eq!(r.cuts.len(), 1, "it's scarred where the block came off");
        assert!(ship(&world, P1).scan.is_none(), "the face is used up");
        assert!(matches!(ship(&world, P1).laser.job(), Job::Despin(_)), "the cutter moves on to despinning it");
    }

    #[test]
    fn a_player_who_looks_away_cant_spin_a_freed_block_up() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Platinum);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 40.0);
        let id = cut_block(&mut world, P1, rock);
        let block = world.rocks.block_mut(id).unwrap();
        // About 0.2 rad/s, for a solid ball of the block's size.
        block.angular_momentum = DVec3::Y * 0.2 * 0.4 * block.mass * block.radius().powi(2);
        world.cutter_job(P1, CutterJob::Auto { on: false });
        world.cutter_job(P1, CutterJob::Despin { block: id });

        // The player looks 130 degrees away, so their line of sight comes no
        // nearer than their eye, which sits a few metres from the cutting head.
        let fire = |world: &mut World, on_block: bool| {
            let block = world.rocks.block(id).unwrap();
            let aim = if on_block { DVec3::ZERO } else { ship(world, P1).head() + DVec3::Y * 2.0 - block.position };
            world.set_cutter(P1, cutter::Controls { firing: true, power: 0.15, aim, ..cutter::Controls::default() });
            world.step(DT);
        };
        let tumble = |w: &World| w.rocks.block(id).unwrap().angular_momentum;
        let before = tumble(&world);
        for _ in 0..(14.0 / DT) as u32 {
            fire(&mut world, false);
        }
        assert_eq!(tumble(&world), before, "14 seconds on the trigger don't touch the block");
        assert_eq!(ship(&world, P1).cutter_state().blocked, Some(Blocked::OffTarget), "the seat is told why");

        fire(&mut world, true);
        let state = ship(&world, P1).cutter_state();
        assert_eq!((state.firing, state.blocked), (true, None), "a shot aimed at the block fires");
    }

    #[test]
    fn a_worked_out_rock_stays() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        world.rocks.parent_mut(rock).unwrap().remaining = 3.0;
        cut_block(&mut world, P1, rock);
        let r = world.rocks.parent(rock).expect("rocks never go");
        assert!(r.remaining < 1.0, "{} t left", r.remaining);
        let ServerMsg::Field { asteroids, .. } = world.field() else { unreachable!() };
        assert!(asteroids.iter().any(|a| a.id == rock), "still in the field");
    }

    #[test]
    fn a_kerf_on_a_turning_rock_pauses_while_its_face_is_away() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        face_rock(&mut world, P1, rock, 50.0);
        let r = world.rocks.parent_mut(rock).unwrap();
        (r.spin_axis, r.spin_rate) = (DVec3::Y, 0.4);
        start_cut(&mut world, P1, rock);
        world.step(DT);
        assert!(ship(&world, P1).beam_on, "the face starts towards the tug");

        let away = |w: &World| ship(w, P1).blocked == Some(Blocked::FaceTurnedAway);
        assert!(step_until(&mut world, 10.0, away), "the face turns away");
        let progress = ship(&world, P1).laser.readout().progress;
        steps(&mut world, 1.0);
        assert!(away(&world) && !ship(&world, P1).beam_on);
        assert_eq!(ship(&world, P1).laser.readout().progress, progress, "no cutting while it's away");
        assert!(step_until(&mut world, 20.0, |w| ship(w, P1).beam_on), "it comes round again");
        steps(&mut world, 1.0);
        assert!(ship(&world, P1).laser.readout().progress > progress, "and the cut carries on");
    }

    #[test]
    fn a_caught_block_fills_the_hold_by_mass_and_the_haul_by_grade() {
        let mut world = world();
        two_solo_tugs(&mut world);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        let block = cut_block(&mut world, P1, rock);

        // Calm it, carry it clear of the rock, and bring P2's deck to it.
        let b = world.rocks.block_mut(block).unwrap();
        b.angular_momentum = DVec3::ZERO;
        b.position -= DVec3::X * 15.0;
        let (at, velocity, mass, grade) = (b.position, b.velocity, b.mass, b.grade);
        let tug = ship_mut(&mut world, P2);
        tug.orientation = DQuat::IDENTITY;
        tug.position = at - CATCH_POINT;
        tug.velocity = velocity;
        tug.cargo = Tonnes { ice: CARGO_CAPACITY - 0.5, ..Tonnes::default() };
        world.step(DT);
        assert!(world.rocks.block(block).is_some(), "no room: no catch");
        assert_eq!(world.catch_state(tug_of(&world, P2), ship(&world, P2)).unwrap().check, CatchCheck::NoRoom);

        let tug = ship_mut(&mut world, P2);
        tug.cargo = Tonnes::default();
        tug.velocity = velocity;
        world.step(DT);
        assert!(world.rocks.block(block).is_none(), "caught and stowed");
        let s = ship(&world, P2);
        assert!((s.cargo.ice - mass).abs() < 1e-9);
        assert!((s.haul.ice - Material::Ice.standard_tonnes(mass, grade)).abs() < 1e-9);
        let stowed = s.deck.state();
        assert_eq!((stowed.len(), stowed[0].id, stowed[0].resource), (1, block, Resource::Ice), "on the deck");
        assert!((stowed[0].mass - mass).abs() < 1e-9);
        assert!(world.events.iter().any(|e| matches!(e, MiningEvent::Caught { .. })));
        world.step(DT);
        assert_eq!(*ship(&world, P1).laser.job(), Job::Idle, "P1's despin ends with its block gone");
    }

    #[test]
    fn fine_pointing_holds_the_tug_while_the_beam_fires_and_boost_lets_go() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        start_cut(&mut world, P1, rock);
        steps(&mut world, 0.5);
        assert!(ship(&world, P1).beam_on);

        world.set_input(P1, aimed(DVec3::Y, DVec3::X));
        steps(&mut world, 1.0);
        let speed = ship(&world, P1).velocity.length();
        assert!(speed <= rocks::FINE_POINTING_ACCEL * 1.0 + 1e-6, "{speed} m/s in a second");

        world.set_input(P1, Controls { boost: true, ..aimed(DVec3::Y, DVec3::X) });
        steps(&mut world, 0.5);
        let s = ship(&world, P1);
        assert_eq!(s.blocked, Some(Blocked::Unsteady));
        assert!(s.velocity.length() > 5.0, "boost lifts the cap and pauses the beam");
    }

    #[test]
    fn a_seat_handover_starts_the_beam_from_rest() {
        let mut world = world();
        join(&mut world, P1);
        world.add_player(P2);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        start_cut(&mut world, P2, rock);
        let firing = cutter::Controls { firing: true, ..*ship(&world, P2).laser.controls() };
        world.set_cutter(P2, firing);
        assert!(ship(&world, P2).laser.controls().firing);
        assert!(world.take_seat(P1, tug_of(&world, P1), Seat::Cutter));
        assert!(!ship(&world, P1).laser.controls().firing, "the new hands start from rest");
        assert!(matches!(ship(&world, P1).laser.job(), Job::Kerf(_)), "the cut carries on");
    }

    #[test]
    fn uncrewed_tugs_dont_cut() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        let tug = tug_of(&world, P1);
        start_cut(&mut world, P1, rock);
        world.remove_player(P1);
        world.step(DT);
        assert_eq!(*world.ships[&tug].laser.job(), Job::Idle);
        assert!(!world.ships[&tug].beam_on);
    }
}
