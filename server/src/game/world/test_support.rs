//! What the world modules' tests share: a world, tugs in it, and the moves a
//! test makes with them.

use glam::{DQuat, DVec3};

use super::contact::depth_over;
use super::docking::Dock;
use super::mining::CUTTING_HEAD;
use super::ship::Ship;
use super::turning::{LEVELLING, turn_onto};
use super::{Controls, World, WorldConfig};
use crate::game::campaign::Lines;
use crate::game::cutter::Job;
use crate::protocol::{CutterJob, DockPhase, EntityId, MissionPhase, PlayerId, Resource, Seat, Tonnes, Vec3};

pub const DT: f64 = 1.0 / 30.0;
pub const P1: PlayerId = PlayerId(1);
pub const P2: PlayerId = PlayerId(2);
pub const P3: PlayerId = PlayerId(3);
pub const P4: PlayerId = PlayerId(4);

pub fn world() -> World {
    World::new(WorldConfig { seed: 1, quota_scale: 1.0 })
}

pub fn tug_of(world: &World, player: PlayerId) -> EntityId {
    world.players[&player].ship
}

pub fn ship(world: &World, player: PlayerId) -> &Ship {
    &world.ships[&tug_of(world, player)]
}

pub fn ship_mut(world: &mut World, player: PlayerId) -> &mut Ship {
    let id = tug_of(world, player);
    world.ships.get_mut(&id).unwrap()
}

/// Where `player`'s tug is with the mothership.
pub fn dock_phase(world: &World, player: PlayerId) -> DockPhase {
    world.mothership.dock_phase(ship(world, player))
}

/// How far `player`'s tug is into the margin round the Meridian's hull, m.
pub fn margin_cut(world: &World, player: PlayerId) -> f64 {
    depth_over(0.0, world.mothership.local(ship(world, player)))
}

/// The tug `player` isn't aboard.
pub fn other_tug(world: &World, player: PlayerId) -> EntityId {
    let mine = tug_of(world, player);
    *world.ships.keys().find(|&&id| id != mine).unwrap()
}

/// Adds `player` and flies their tug out of the bay.
pub fn join(world: &mut World, player: PlayerId) {
    world.add_player(player).expect("a free seat");
    fly_out(world, player);
}

/// Puts `player`'s tug at rest in open space under the bay, nose towards the belt.
pub fn fly_out(world: &mut World, player: PlayerId) {
    let dock = world.mothership.dock_centre();
    let ship = ship_mut(world, player);
    ship.dock = Dock::Free;
    ship.position = dock + DVec3::new(30.0, -20.0, 11.0 - 22.0 * f64::from(ship.tug));
    ship.orientation = look_rotation(DVec3::X, DQuat::IDENTITY).unwrap();
    ship.velocity = DVec3::ZERO;
}

/// P1 alone in one tug, P2 alone in the other: two independent ships, both
/// flown out of the bay.
pub fn two_solo_tugs(world: &mut World) {
    world.add_player(P1);
    world.add_player(P2);
    let other = other_tug(world, P1);
    assert!(world.take_seat(P2, other, Seat::Pilot), "both tugs start at the mothership");
    assert_ne!(tug_of(world, P1), tug_of(world, P2));
    fly_out(world, P1);
    fly_out(world, P2);
}

/// The attitude a tug at `current` that nobody has rolled turns to for its
/// nose to point along `forward`.
pub fn look_rotation(forward: DVec3, current: DQuat) -> Option<DQuat> {
    turn_onto(forward, current, LEVELLING)
}

/// Input from a pilot looking where they thrust.
pub fn input(thrust: Vec3, boost: bool) -> Controls {
    let aim = Vec3(DVec3::from(thrust).normalize_or_zero().to_array());
    Controls { thrust, aim, turn: false, roll: 0.0, boost }
}

/// Thrust `thrust` while looking along `aim`.
pub fn aimed(thrust: DVec3, aim: DVec3) -> Controls {
    let (thrust, aim) = (Vec3(thrust.to_array()), Vec3(aim.to_array()));
    Controls { thrust, aim, turn: false, roll: 0.0, boost: false }
}

/// Turn in place to look along `aim`, rolling at the share `roll` of the full rate.
pub fn turning(aim: DVec3, roll: f64) -> Controls {
    Controls { turn: true, roll, ..aimed(DVec3::ZERO, aim) }
}

pub fn steps(world: &mut World, seconds: f64) {
    for _ in 0..(seconds / DT).round() as usize {
        world.step(DT);
    }
}

/// Steps until `done`, for at most `seconds`. Returns whether it happened.
pub fn step_until(world: &mut World, seconds: f64, done: impl Fn(&World) -> bool) -> bool {
    for _ in 0..(seconds / DT).round() as usize {
        world.step(DT);
        if done(world) {
            return true;
        }
    }
    false
}

/// From a departure to the start of the next stop: through the burn and the
/// summary to the shop, which everyone connected votes to leave.
pub fn fly_on(world: &mut World) {
    assert!(step_until(world, 60.0, |w| w.mission.phase == MissionPhase::Shop), "the shop never opened");
    let crew: Vec<PlayerId> = world.players.keys().copied().collect();
    for player in crew {
        assert!(world.vote_start(player, true));
    }
    world.step(DT);
    assert!(world.mission.on_station(), "the crew agreed to start");
}

/// Leaves the stop with `extra` t of nickel-iron and of ore over the
/// targets, and a tenth as many kt of water, and steps to the shop.
pub fn to_the_shop(world: &mut World, extra: f64) {
    for ship in world.ships.values_mut() {
        ship.dock = Dock::Docked;
    }
    let (plan, held) = (world.mission.window.plan().clone(), world.held());
    let mut brought = Lines::ZERO;
    for &line in plan.lines() {
        brought[line] = plan.target(line, world.mission.window.day()) - held[line];
    }
    world.bring_in(brought + Lines { water: extra / 10.0, nickel_iron: extra, pgm_ore: extra, ..Lines::ZERO });
    world.step(DT);
    let crew: Vec<PlayerId> = world.players.keys().copied().collect();
    for player in crew {
        assert!(world.vote_leave(player, true));
    }
    assert!(step_until(world, 60.0, |w| w.mission.phase == MissionPhase::Shop));
}

/// P1 and P2 in the shop with `extra` t of metal and of ore banked.
pub fn shop(extra: f64) -> World {
    let mut world = world();
    world.add_player(P1);
    world.add_player(P2);
    to_the_shop(&mut world, extra);
    world
}

/// The rock of `resource` nearest the mothership.
pub fn nearest_rock(world: &World, resource: Resource) -> EntityId {
    world
        .rocks
        .parents()
        .filter(|(_, r)| r.resource == Some(resource))
        .min_by(|(_, a), (_, b)| a.position.length().total_cmp(&b.position.length()))
        .unwrap()
        .0
}

/// Holds `rock` still, so its face stays put through a test.
pub fn hold_still(world: &mut World, rock: EntityId) {
    world.rocks.parent_mut(rock).unwrap().spin_rate = 1e-9;
}

/// Puts `player`'s tug at rest with its cutting head `standoff` m off
/// `rock`'s surface on the mothership's side, nose on the rock.
pub fn face_rock(world: &mut World, player: PlayerId, rock: EntityId, standoff: f64) {
    let r = world.rocks.parent(rock).unwrap();
    let head = r.position - DVec3::X * (r.surface_along(DVec3::NEG_X) + standoff);
    let ship = ship_mut(world, player);
    ship.orientation = look_rotation(DVec3::X, DQuat::IDENTITY).unwrap();
    ship.position = head - ship.orientation * CUTTING_HEAD;
    ship.velocity = DVec3::ZERO;
}

/// Fills `player`'s hold with `load` of typical grade: mass and haul alike.
pub fn load(world: &mut World, player: PlayerId, load: Tonnes) {
    let ship = ship_mut(world, player);
    ship.cargo = load;
    ship.haul = load;
}

/// `player` scans `rock` and cuts its first block with whatever has the beam.
pub fn start_cut(world: &mut World, player: PlayerId, rock: EntityId) {
    world.cutter_job(player, CutterJob::Scan { rock });
    assert!(ship(world, player).scan.is_some(), "the scan should reach the rock");
    world.cutter_job(player, CutterJob::Kerf { rock, block: 0 });
    assert!(matches!(ship(world, player).laser.job(), Job::Kerf(_)));
}

/// Cuts a block off `rock` with `player`'s auto-cutter and returns it.
pub fn cut_block(world: &mut World, player: PlayerId, rock: EntityId) -> EntityId {
    start_cut(world, player, rock);
    assert!(step_until(world, 180.0, |w| w.rocks.blocks().count() > 0), "no block came free");
    world.rocks.blocks().next().unwrap().0
}

/// Crazes the face of `rock` in front of `player`'s tug with the auto-crazer
/// until it is cracked.
pub fn crack_face(world: &mut World, player: PlayerId, rock: EntityId) {
    world.cutter_job(player, CutterJob::Auto { on: true });
    world.cutter_job(player, CutterJob::Scan { rock });
    world.cutter_job(player, CutterJob::Craze { rock });
    assert!(matches!(ship(world, player).laser.job(), Job::Crazing(_)), "the crazing should start");
    let cracked = world.harvest.sites().len() + 1;
    assert!(step_until(world, 180.0, |w| w.harvest.sites().len() == cracked), "the face never cracked");
}

/// Puts `player`'s tug at rest in the middle of the delivery zone, under the bay.
pub fn park_at_dock(world: &mut World, player: PlayerId) {
    let dock = world.mothership.dock_centre();
    let ship = ship_mut(world, player);
    ship.dock = Dock::Free;
    ship.position = dock;
    ship.velocity = DVec3::ZERO;
}
