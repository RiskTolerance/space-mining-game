//! How tugs fly and what stops them: thrust, turning, and collisions with
//! rocks, landmarks and the Meridian.
//!
//! The flight model is Newtonian: nothing slows a tug but its own thrust.
//! Thrust burns propellant at the real rate for the drive's force and exhaust
//! speed, and acceleration comes from the tug's whole mass: hull, propellant
//! and cargo. Tugs refuel at the mothership.
//!
//! A flight computer (on by default) turns the pilot's stick into a velocity
//! to reach and hold, and brakes to a stop when they let go, spending
//! propellant like any other burn. It caps speed at what full thrust can stop
//! in `STOP_TIME`, so a laden tug is slower. With the computer off, the stick
//! is raw thrust and momentum carries.
//!
//! Tugs never swing round to brake. Jets on every face, forward-facing
//! braking thrusters included, push a tug any way without turning it, and
//! the beam director under the cab's chin swings anywhere within `LASER_ARC`
//! of the nose (no further, or it would fire through the hull). The nose only
//! follows the pilot's line of sight while they thrust forward along it. A
//! flip-and-burn, or a swing onto a rock the cutter picked, would throw a
//! first-person crew about.

use std::sync::LazyLock;

use glam::{DMat3, DQuat, DVec3};

use super::impacts::Strike;
use super::ship::{DRY_MASS, PROPELLANT_CAPACITY, Ship};
use super::{Mothership, World};
use crate::game::field;
use crate::game::meridian::{self, LAYOUT};
use crate::game::rocks::{self, ParentRock};
use crate::protocol::{EntityId, Obstacle, PlayerId, Seat, Vec3};

const THRUST_ACCEL: f64 = 30.0; // m/s² at full thrust, full tanks and an empty hold
const BOOST_FACTOR: f64 = 3.0;
/// The flight computer's speed limit is what full thrust can stop in this
/// long: 50 m/s for a fuelled, empty tug (150 boosting), less when laden.
const STOP_TIME: f64 = 5.0 / 3.0; // s
pub(super) const TURN_RATE: f64 = 4.0; // 1/s, how quickly a ship swings onto its new heading
/// Forward stick (thrust along the pilot's aim) needed before the nose follows the aim.
pub(super) const MIN_THRUST_TO_TURN: f64 = 0.05;
/// The tug's hull for collisions: a box round the Sidecar (tug.glb), ship-local
/// (nose -Z, up +Y). The tug's origin is on the thrust axis mid-deck, so the
/// box sits off it: the crew module is to port and the drives aft.
const HULL_BOX_CENTRE: DVec3 = DVec3::new(-0.61, 0.68, 1.105);
const HULL_BOX_HALF: DVec3 = DVec3::new(6.48, 2.64, 10.255);
/// The box's furthest corner from the tug's origin.
const HULL_REACH: f64 = 13.8;
const BOUNCE: f64 = 0.3; // share of impact speed kept when hitting something
/// Main drive thrust in kN (t·m/s²), set so a fuelled, empty tug gets THRUST_ACCEL.
pub(super) const MAIN_THRUST: f64 = THRUST_ACCEL * (DRY_MASS + PROPELLANT_CAPACITY);
/// Exhaust speed, m/s: hydrogen-oxygen at about 450 s specific impulse. A full
/// tank buys about 2,250 m/s empty and 830 m/s with a full hold.
pub(super) const EXHAUST_SPEED: f64 = 4_400.0;
/// With the tanks dry, cold-gas thrusters still give this share of main thrust.
const RESERVE_THRUST_SHARE: f64 = 0.12;
/// Most a tug's hull box is tested at: points over its surface no further apart.
const PROBE_SPACING: f64 = 2.0; // m
/// Near the Meridian no part of a tug's hull moves further than this in one
/// step, whether the tug flies or turns, so it can't step over a thin part:
/// the hull's field holds them as slabs about 2 m thick.
const SWEEP_STEP: f64 = 1.0; // m
/// Pushes tried per step to clear the Meridian's hull: a tug in a corner
/// needs one for each wall.
const MAX_PUSHES: usize = 4;
/// Overlap a step may add without counting as going deeper, m.
const CONTACT_SLOP: f64 = 0.01;

/// One player's control state, from `ClientMsg::Input`. Each part only counts
/// from a player who works that seat's controls.
#[derive(Debug, Clone, Copy)]
pub struct Controls {
    /// World-space, length ≤ 1.
    pub thrust: Vec3,
    /// World-space unit vector along the pilot's line of sight, or zero.
    pub aim: Vec3,
    pub boost: bool,
}

impl World {
    /// Ignores non-finite thrust and aim, clamps thrust to length 1 and
    /// normalises the aim. Each part of
    /// the input only counts from a player who works that seat's controls.
    pub fn set_input(&mut self, player: PlayerId, controls: Controls) {
        let thrust = DVec3::from(controls.thrust);
        let aim = DVec3::from(controls.aim);
        let Some(p) = self.players.get(&player) else { return };
        let Some(ship) = self.ships.get_mut(&p.ship) else { return };
        if ship.controls(player, Seat::Pilot) {
            if thrust.is_finite() {
                ship.thrust = thrust.clamp_length_max(1.0);
            }
            if aim.is_finite() {
                ship.aim = aim.normalize_or_zero();
            }
            ship.boost = controls.boost;
        }
    }

    /// Turns the flight computer on or off, if `player` flies their tug.
    pub fn set_assist(&mut self, player: PlayerId, on: bool) {
        let Some(p) = self.players.get(&player) else { return };
        let Some(ship) = self.ships.get_mut(&p.ship) else { return };
        if ship.controls(player, Seat::Pilot) {
            ship.assist = on;
        }
    }

    pub(super) fn fly_ships(&mut self, dt: f64) {
        let turn = 1.0 - (-TURN_RATE * dt).exp();

        for ship in self.ships.values_mut() {
            if ship.held() {
                ship.jets.shut();
                continue;
            }
            if ship.thrust != DVec3::ZERO {
                ship.drift = None;
            }
            let mass = ship.mass();
            let max_force = ship.max_force() * ship.effects.thrust;
            let mut force = match ship.speed_limit() {
                // Thrust toward the commanded velocity, as hard as needed to get there this tick.
                Some(limit) => {
                    let wanted = ship.drift.unwrap_or(ship.thrust * limit);
                    ((wanted - ship.velocity) * mass / dt).clamp_length_max(max_force)
                }
                None => ship.thrust * max_force,
            };
            // While the beam is on its spot, harder jet firing would shake it
            // off: the tug holds station on fine-pointing thrust alone. A boost
            // pauses the beam instead.
            if ship.beam_on && !ship.boost {
                force = force.clamp_length_max(rocks::FINE_POINTING_ACCEL * mass);
            }
            let on_main_drive = ship.propellant > 0.0;
            if on_main_drive {
                let exhaust = ship.outfit.exhaust_speed;
                let burn = force.length() / exhaust * dt;
                if burn > ship.propellant {
                    // The last of the tanks buys only the thrust it can pay for.
                    force *= ship.propellant / burn;
                }
                ship.propellant = (ship.propellant - force.length() / exhaust * dt).max(0.0);
            }
            ship.velocity += force / mass * dt;
            // A jet stuck on pushes too, whatever the pilot wants.
            ship.velocity += ship.orientation * ship.effects.stuck_jet.unwrap_or_default() * dt;
            // The main drive pushes along the nose. Jets do the rest (braking,
            // reversing, strafing) and make no plume; neither does cold gas.
            let nose = ship.orientation * DVec3::NEG_Z;
            let main = if on_main_drive { force.dot(nose).max(0.0) } else { 0.0 };
            ship.throttle = main / MAIN_THRUST;
            ship.feel_jets(force, nose, MAIN_THRUST);
            let from = ship.orientation;

            // Turn onto the pilot's line of sight while they thrust forward
            // along it, and at no other time: not to brake, reverse or strafe,
            // and not to cut, since the laser turret aims itself.
            let turned = if ship.thrust.dot(ship.aim) > MIN_THRUST_TO_TURN {
                look_rotation(ship.aim, ship.orientation).map(|to| ship.orientation.slerp(to, turn).normalize())
            } else {
                None
            };
            let near = ship.position.distance(self.mothership.position)
                < LAYOUT.reach + HULL_REACH + ship.velocity.length() * dt + SWEEP_STEP;
            if near {
                move_past_meridian(ship, turned, &self.mothership, dt);
            } else {
                ship.position += ship.velocity * dt;
                ship.orientation = turned.unwrap_or(ship.orientation);
                ship.hull_slack = 0.0;
            }

            for (id, rock) in self.rocks.parents() {
                push_out_of_rock(ship, id, rock);
            }
            for landmark in &self.landmarks {
                push_out_of_landmark(ship, landmark);
            }
            ship.jets.work(force, main, from, ship.orientation, dt);
        }
    }
}

impl Ship {
    /// Thrust available right now, kN: the main drive (boosted or not) while
    /// there's propellant, cold-gas jets after.
    fn max_force(&self) -> f64 {
        match (self.propellant > 0.0, self.boost) {
            (true, true) => MAIN_THRUST * BOOST_FACTOR,
            (true, false) => MAIN_THRUST,
            (false, _) => MAIN_THRUST * RESERVE_THRUST_SHARE,
        }
    }

    /// The flight computer's speed limit, m/s, or `None` with it off: what the
    /// main drive (boosted or not) could stop in `STOP_TIME`. It holds when the
    /// tanks run dry, so a tug coasting home on cold gas keeps its speed
    /// rather than being braked to a crawl; it just changes speed slowly.
    pub(super) fn speed_limit(&self) -> Option<f64> {
        let drive = if self.boost { MAIN_THRUST * BOOST_FACTOR } else { MAIN_THRUST };
        self.assist.then(|| drive / self.mass() * STOP_TIME)
    }

    /// Velocity change the tanks can still buy at today's mass (rocket equation).
    pub(super) fn delta_v(&self) -> f64 {
        self.outfit.exhaust_speed * (self.mass() / (self.mass() - self.propellant)).ln()
    }

    /// Propellant to get back into the delivery zone and stop there, flying
    /// the computer's way without boost: turn the current velocity into a
    /// homeward cruise (at the speed limit, or slower if home is close), then
    /// brake. With no drag, distance itself is free; speed and mass cost.
    pub(super) fn propellant_home(&self, dock: DVec3) -> f64 {
        let offset = dock - self.position;
        let distance = (offset.length() - LAYOUT.dock_range).max(0.0);
        if self.held() || distance <= 0.0 {
            return 0.0;
        }
        let homeward = offset.normalize_or_zero();
        let accel = MAIN_THRUST / self.mass();
        let cruise = (accel * STOP_TIME).min((accel * distance).sqrt());
        let delta_v = (self.velocity - homeward * cruise).length() + cruise;
        self.mass() * (1.0 - (-delta_v / self.outfit.exhaust_speed).exp())
    }

    /// The middle of the hull box, in the world.
    fn hull_centre(&self) -> DVec3 {
        self.position + self.orientation * HULL_BOX_CENTRE
    }

    /// How far the hull box clears a sphere (negative when they overlap), and
    /// the world direction that moves the tug straight away from it.
    fn hull_clearance(&self, centre: DVec3, radius: f64) -> (f64, DVec3) {
        // The sphere's centre in the box's frame.
        let c = self.orientation.inverse() * (centre - self.position) - HULL_BOX_CENTRE;
        let gap = c - c.clamp(-HULL_BOX_HALF, HULL_BOX_HALF);
        let distance = gap.length();
        if distance > 1e-9 {
            return (distance - radius, self.orientation * (-gap / distance));
        }
        // The centre is inside the box: out through the nearest face.
        let room = HULL_BOX_HALF - c.abs();
        let axis = if room.x <= room.y && room.x <= room.z {
            DVec3::X
        } else if room.y <= room.z {
            DVec3::Y
        } else {
            DVec3::Z
        };
        let side = if c.dot(axis) >= 0.0 { 1.0 } else { -1.0 };
        (-(room.dot(axis) + radius), self.orientation * (-axis * side))
    }
}

impl Mothership {
    /// How far `point` is from the hull, m (negative inside it).
    pub(super) fn clearance(&self, point: DVec3) -> f64 {
        meridian::clearance(self.orientation.inverse() * (point - self.position))
    }

    /// How far `point` is from the hull, m (negative inside it), and the way out.
    pub(super) fn hull_clearance(&self, point: DVec3) -> (f64, DVec3) {
        let local = self.orientation.inverse() * (point - self.position);
        (meridian::clearance(local), self.orientation * meridian::normal(local))
    }
}

/// Rotation whose -Z points along `forward`, keeping roll close to `current`
/// with a gentle pull toward world up. `None` if `forward` is zero.
pub(super) fn look_rotation(forward: DVec3, current: DQuat) -> Option<DQuat> {
    let f = forward.try_normalize()?;
    let current_up = current * DVec3::Y;
    let right = [current_up + DVec3::Y * 0.5, current_up, current * DVec3::X]
        .into_iter()
        .find_map(|up| f.cross(up).try_normalize())?;
    let up = right.cross(f);
    Some(DQuat::from_mat3(&DMat3::from_cols(right, up, -f)))
}

/// Pushes `ship`'s hull out of a sphere and removes most of its speed into it.
fn push_out(ship: &mut Ship, centre: DVec3, radius: f64) {
    if ship.position.distance(centre) >= radius + HULL_REACH {
        return;
    }
    let (clearance, normal) = ship.hull_clearance(centre, radius);
    if clearance >= 0.0 {
        return;
    }
    ship.position -= normal * clearance;
    bounce(ship, Obstacle::Landmark, None, centre + normal * radius, normal, DVec3::ZERO);
}

/// Removes most of `ship`'s speed into a surface at `at` facing `out`, itself
/// moving at `velocity`, and notes the strike.
fn bounce(ship: &mut Ship, with: Obstacle, other: Option<EntityId>, at: DVec3, out: DVec3, velocity: DVec3) {
    let into = (ship.velocity - velocity).dot(out);
    if into < 0.0 {
        let change = -into * (1.0 + BOUNCE);
        ship.velocity += out * change;
        ship.strike(Strike { with, other, at, push: out, speed: -into, impulse: change * ship.mass() });
    }
}

/// Moves `ship` for a tick near the Meridian, turning it to `turned` on the
/// way. The move and the turn go together in steps that carry no part of the
/// hull further than SWEEP_STEP, so neither can swing the tug through a thin
/// part. A step that would leave the tug deeper in the hull than it was is
/// undone. If the turn was what wedged the tug, say with its tail against the
/// bay's wall, the tug flies on without turning until its tail is clear. If
/// not, the step ends the tick's movement. A tug's `hull_slack` lasts until
/// it's clear of the hull.
fn move_past_meridian(ship: &mut Ship, turned: Option<DQuat>, ms: &Mothership, dt: f64) {
    let from = ship.orientation;
    let mut turned = turned;
    let travel = ship.velocity.length() * dt + turned.map_or(0.0, |to| from.angle_between(to)) * HULL_REACH;
    let steps = (travel / SWEEP_STEP).ceil().max(1.0);
    let mut depth = depth_in_meridian(ship, ms).map_or(0.0, |(depth, _)| (depth - ship.hull_slack).max(0.0));
    for step in 1..=steps as usize {
        let before = (ship.position, ship.orientation, ship.velocity);
        let struck = ship.strikes.hardest();
        ship.position += ship.velocity * (dt / steps);
        if let Some(to) = turned {
            ship.orientation = from.slerp(to, step as f64 / steps).normalize();
        }
        let mut left = push_out_of_meridian(ship, ms);
        if left > depth + CONTACT_SLOP && turned.take().is_some() {
            (ship.position, ship.orientation, ship.velocity) = before;
            ship.strikes.set_hardest(struck); // the turn never happened, nor what it struck
            ship.position += ship.velocity * (dt / steps);
            left = push_out_of_meridian(ship, ms);
        }
        if left > depth + CONTACT_SLOP {
            let wedged = depth_in_meridian(ship, ms);
            (ship.position, ship.orientation) = (before.0, before.1);
            let lost = ms.velocity - ship.velocity;
            if let (Some(push), Some((_, at))) = (lost.try_normalize(), wedged) {
                let (speed, impulse) = (lost.length(), lost.length() * ship.mass());
                ship.strike(Strike { with: Obstacle::Meridian, other: None, at, push, speed, impulse });
            }
            ship.velocity = ms.velocity;
            break;
        }
        depth = left;
    }
    if ship.hull_slack > 0.0 && depth_in_meridian(ship, ms).is_none() {
        ship.hull_slack = 0.0;
    }
}

/// Pushes `ship`'s hull out of the Meridian's, down to its slack, and removes
/// most of its speed into it (relative to the Meridian, which moves when it
/// burns). Returns how much deeper than its slack the hull still is, m: 0
/// unless the tug is wedged between two parts.
fn push_out_of_meridian(ship: &mut Ship, ms: &Mothership) -> f64 {
    for _ in 0..MAX_PUSHES {
        let Some((depth, at)) = depth_in_meridian(ship, ms) else { return 0.0 };
        let depth = depth - ship.hull_slack;
        if depth <= 0.0 {
            return 0.0;
        }
        let out = ms.hull_clearance(at).1;
        ship.position += out * depth;
        bounce(ship, Obstacle::Meridian, None, at + out * depth, out, ms.velocity);
    }
    depth_in_meridian(ship, ms).map_or(0.0, |(depth, _)| (depth - ship.hull_slack).max(0.0))
}

/// How deep `ship`'s hull is in the Meridian's at the deepest of its probes,
/// and where that probe is. `None`: clear.
fn depth_in_meridian(ship: &Ship, ms: &Mothership) -> Option<(f64, DVec3)> {
    let mut deepest: Option<(f64, DVec3)> = None;
    for probe in HULL_PROBES.iter() {
        let point = ship.position + ship.orientation * *probe;
        let depth = -ms.clearance(point);
        if depth > deepest.map_or(0.0, |(d, _)| d) {
            deepest = Some((depth, point));
        }
    }
    deepest
}

/// Points over a tug's hull box, ship-local, no more than PROBE_SPACING apart:
/// where the Meridian's distance field is tested.
pub(super) static HULL_PROBES: LazyLock<Vec<DVec3>> = LazyLock::new(|| {
    let cells = (HULL_BOX_HALF * 2.0 / PROBE_SPACING).ceil();
    let (nx, ny, nz) = (cells.x as u32, cells.y as u32, cells.z as u32);
    let mut probes = Vec::new();
    for i in 0..=nx {
        for j in 0..=ny {
            for k in 0..=nz {
                let surface = i == 0 || i == nx || j == 0 || j == ny || k == 0 || k == nz;
                if surface {
                    let t = DVec3::new(
                        f64::from(i) / f64::from(nx),
                        f64::from(j) / f64::from(ny),
                        f64::from(k) / f64::from(nz),
                    );
                    probes.push(HULL_BOX_CENTRE - HULL_BOX_HALF + t * HULL_BOX_HALF * 2.0);
                }
            }
        }
    }
    probes
});

/// Pushes `ship`'s hull out of `rock` as it's drawn, and removes most of its
/// speed into it.
fn push_out_of_rock(ship: &mut Ship, id: EntityId, rock: &ParentRock) {
    if ship.position.distance(rock.position) >= rock.outer_radius() + HULL_REACH {
        return;
    }
    let Some((depth, out)) = rock_overlap(ship, rock) else { return };
    // Out of the face, which may lean away from the line to the centre: the
    // hull slides along a slanted face rather than being shoved off it.
    let face = rock.normal_along(out);
    ship.position += face * (depth * out.dot(face).max(0.2));
    let at = rock.position + out * rock.surface_along(out);
    bounce(ship, Obstacle::Rock, Some(id), at, face, DVec3::ZERO);
}

/// How far `rock`'s surface reaches into `ship`'s hull box at the deepest of
/// a few probes, and the way out (from the rock's centre). The probes are
/// the box's point nearest the centre, its corners, edge midpoints and face
/// centres, so a shard's tip is caught wherever it pokes in. `None`: clear.
fn rock_overlap(ship: &Ship, rock: &ParentRock) -> Option<(f64, DVec3)> {
    let centre = ship.orientation.inverse() * (rock.position - ship.position) - HULL_BOX_CENTRE;
    let nearest = centre.clamp(-HULL_BOX_HALF, HULL_BOX_HALF);
    // Every combination of -1, 0 and 1 per axis but the centre: corners, edge
    // midpoints and face centres.
    let probes = (0..27)
        .filter(|&i| i != 13)
        .map(|i| DVec3::new((i % 3) as f64 - 1.0, (i / 3 % 3) as f64 - 1.0, (i / 9) as f64 - 1.0) * HULL_BOX_HALF)
        .chain([nearest]);
    let mut deepest: Option<(f64, DVec3)> = None;
    for probe in probes {
        let offset = ship.position + ship.orientation * (HULL_BOX_CENTRE + probe) - rock.position;
        let depth = rock.surface_along(offset) - offset.length();
        if depth > deepest.map_or(0.0, |(d, _)| d) {
            deepest = Some((depth, offset.try_normalize().unwrap_or(DVec3::Y)));
        }
    }
    deepest
}

/// Pushes `ship` out of a landmark, taken as a sphere as tall as its surface
/// towards the hull, and removes most of its speed into it.
fn push_out_of_landmark(ship: &mut Ship, landmark: &field::Landmark) {
    if ship.position.distance(landmark.position) >= landmark.reach + HULL_REACH {
        return;
    }
    // A push moves the middle of the hull, which can bring it over ground a little higher, so measure again after one.
    for _ in 0..3 {
        push_out(ship, landmark.position, landmark_radius_towards(landmark, ship.hull_centre()));
    }
}

/// The landmark's surface height in the direction of `point`.
pub(super) fn landmark_radius_towards(landmark: &field::Landmark, point: DVec3) -> f64 {
    let local = landmark.orientation.inverse() * (point - landmark.position);
    landmark.radius * landmark.surface(local.try_normalize().unwrap_or(DVec3::Y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::field::Rng;
    use crate::game::world::ship::CARGO_CAPACITY;
    use crate::game::world::test_support::*;
    use crate::protocol::Resource;

    #[test]
    fn thrust_moves_ship_and_turns_its_nose_onto_the_thrust() {
        let mut world = world();
        join(&mut world, P1);
        let start = ship(&world, P1).position;

        world.set_input(P1, input(Vec3([0.0, 0.0, 1.0]), false));
        steps(&mut world, 1.0);

        let s = ship(&world, P1);
        assert!(s.position.z > start.z + 1.0, "ship should have moved +Z");
        let forward = s.orientation * DVec3::NEG_Z;
        assert!(forward.dot(DVec3::Z) > 0.95, "ship should face +Z, faces {forward}");
    }

    #[test]
    fn the_nose_follows_the_aim_not_the_thrust() {
        let mut world = world();
        join(&mut world, P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);

        // Forward and to the side at once, looking straight ahead along +Z.
        world.set_input(P1, aimed((DVec3::Z + DVec3::X).normalize(), DVec3::Z));
        steps(&mut world, 1.5);
        let nose = ship(&world, P1).orientation * DVec3::NEG_Z;
        assert!(nose.dot(DVec3::Z) > 0.99, "the nose should follow the aim, faces {nose}");
    }

    #[test]
    fn reversing_strafing_and_braking_never_turn_the_tug() {
        let mut world = world();
        join(&mut world, P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        let nose = |world: &World| ship(world, P1).orientation * DVec3::NEG_Z;
        let ahead = nose(&world);
        let side = ahead.any_orthonormal_vector();

        let facing_ahead = |world: &World, what: &str| {
            assert!(nose(world).dot(ahead) > 0.999_999, "{what} turned the tug to face {}", nose(world));
        };

        // Fly ahead, then let go: the computer brakes on the forward jets.
        world.set_input(P1, aimed(ahead, ahead));
        steps(&mut world, 1.0);
        assert!(ship(&world, P1).throttle > 0.0, "flying ahead is on the main drive");
        world.set_input(P1, aimed(DVec3::ZERO, ahead));
        steps(&mut world, 0.5);
        facing_ahead(&world, "braking");
        assert_eq!(ship(&world, P1).throttle, 0.0, "braking is on the jets: no plume");
        steps(&mut world, 1.5);
        assert!(ship(&world, P1).velocity.length() < 1e-6, "the computer should have braked to a stop");

        // Back up, then strafe, still looking ahead.
        world.set_input(P1, aimed(-ahead, ahead));
        steps(&mut world, 1.0);
        facing_ahead(&world, "reversing");
        assert_eq!(ship(&world, P1).throttle, 0.0, "reversing is on the jets: no plume");
        world.set_input(P1, aimed(side, ahead));
        steps(&mut world, 1.0);
        facing_ahead(&world, "strafing");
    }

    #[test]
    fn boost_goes_faster_and_cargo_slows_you_down() {
        let speed_after = |boost: bool, cargo: f64| {
            let mut world = world();
            join(&mut world, P1);
            ship_mut(&mut world, P1).cargo.iron = cargo;
            world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), boost));
            steps(&mut world, 1.0);
            ship(&world, P1).velocity.length()
        };
        assert!(speed_after(true, 0.0) > speed_after(false, 0.0) * 2.0);
        assert!(speed_after(false, CARGO_CAPACITY) < speed_after(false, 0.0) * 0.7);
    }

    #[test]
    fn input_is_clamped_and_validated() {
        let mut world = world();
        join(&mut world, P1);

        world.set_input(P1, input(Vec3([10.0, 0.0, 0.0]), false));
        assert!((ship(&world, P1).thrust.length() - 1.0).abs() < 1e-9);

        world.set_input(P1, input(Vec3([f64::NAN, 0.0, 0.0]), false));
        assert!(ship(&world, P1).thrust.is_finite(), "NaN input must be ignored");
    }

    #[test]
    fn only_the_pilot_sets_the_flight_computer_and_a_new_pilot_gets_it_on() {
        let mut world = world();
        join(&mut world, P1);
        world.add_player(P2);
        let tug = tug_of(&world, P1);

        world.set_assist(P2, false);
        assert!(world.ships[&tug].assist, "the cutter can't switch it off");
        world.set_assist(P1, false);
        assert!(!world.ships[&tug].assist);
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false));
        assert!(!world.ships[&tug].assist, "flying doesn't switch it back on");

        assert!(world.take_seat(P2, tug, Seat::Pilot));
        assert!(world.ships[&tug].assist, "a new pilot starts with it on");
    }

    #[test]
    fn tugs_cant_fly_into_a_landmark() {
        let mut world = world();
        join(&mut world, P1);
        let landmark = world.landmarks.first().expect("every level has landmarks").clone();
        // Just inside its surface over a pole, falling in.
        let pole = landmark.orientation * DVec3::Y;
        let tug = ship_mut(&mut world, P1);
        tug.position = landmark.position + pole * landmark.radius * landmark.surface(DVec3::Y) * 0.95;
        tug.velocity = -pole * 20.0;
        world.set_input(P1, input(Vec3([0.0; 3]), false));
        world.step(DT);

        let s = ship(&world, P1);
        let surface = landmark_radius_towards(&landmark, s.hull_centre());
        let (clearance, _) = s.hull_clearance(landmark.position, surface);
        assert!(clearance >= -1e-6, "the hull is {} m inside", -clearance);
        assert!(s.velocity.dot(pole) >= 0.0, "it should be heading back out");
    }

    #[test]
    fn rocks_are_kept_off_the_whole_hull_not_just_its_middle() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        // As a sphere, so the hull's reach is all that's measured.
        world.rocks.parent_mut(rock).unwrap().shape = None;
        let (centre, radius) = (world.rocks.parent(rock).unwrap().position, world.rocks.parent(rock).unwrap().radius);
        // The crew module reaches 7.1 m to port: drift sideways into the rock.
        let s = ship_mut(&mut world, P1);
        let port = s.orientation * DVec3::NEG_X;
        s.position = centre - port * (radius + 6.5);
        s.velocity = port * 2.0;
        world.set_input(P1, input(Vec3([0.0; 3]), false));
        world.step(DT);

        let s = ship(&world, P1);
        let gap = (centre - s.position).dot(port) - radius;
        assert!(gap >= 7.09 - 1e-6, "the rock is {:.2} m into the crew module", 7.09 - gap);
        assert!(s.velocity.dot(port) <= 0.0, "it should be heading away");
    }

    #[test]
    fn tugs_meet_rocks_as_drawn_not_as_spheres() {
        let mut world = world();
        join(&mut world, P1);
        // Its sides in a spread of directions.
        let dirs: Vec<DVec3> = (0..200)
            .map(|k| {
                let z = 2.0 * (f64::from(k) + 0.5) / 200.0 - 1.0;
                let phi = f64::from(k) * 2.399_963;
                let s = (1.0 - z * z).sqrt();
                DVec3::new(s * phi.cos(), s * phi.sin(), z)
            })
            .collect();
        let thinnest = |r: &ParentRock| dirs.iter().map(|&d| r.surface_along(d)).fold(f64::INFINITY, f64::min);
        // A long rock, so one side is drawn well inside its sphere.
        let (rock, r) = world
            .rocks
            .parents()
            .find(|(_, r)| thinnest(r) < 0.55 * r.radius)
            .map(|(id, r)| (id, r.clone()))
            .expect("a shard in the field");
        hold_still(&mut world, rock);
        let by_surface = |a: &&DVec3, b: &&DVec3| r.surface_along(**a).total_cmp(&r.surface_along(**b));
        let thin = *dirs.iter().min_by(by_surface).unwrap();
        let far = *dirs.iter().max_by(by_surface).unwrap();

        // Puts the hull's nose face `gap` m off the surface along `dir`, nose on.
        let place = |world: &mut World, dir: DVec3, gap: f64| {
            let s = ship_mut(world, P1);
            s.orientation = look_rotation(-dir, DQuat::IDENTITY).unwrap();
            s.velocity = DVec3::ZERO;
            let nose = HULL_BOX_HALF.z - HULL_BOX_CENTRE.z;
            s.position = r.position + dir * (r.surface_along(dir) + gap + nose);
        };

        // Parked 3 m off the thin side, well inside the old sphere: it stays.
        assert!(r.surface_along(thin) + 3.0 < r.radius);
        place(&mut world, thin, 3.0);
        let before = ship(&world, P1).position;
        world.step(DT);
        assert!(ship(&world, P1).position.distance(before) < 1e-6, "pushed off empty space");
        assert!(rock_overlap(ship(&world, P1), &r).is_none());

        // Nosed 1 m into its furthest side: pushed back out of it.
        place(&mut world, far, -1.0);
        for _ in 0..5 {
            world.step(DT);
        }
        let into = rock_overlap(ship(&world, P1), &r).map_or(0.0, |(depth, _)| depth);
        assert!(into < 0.05, "the hull is {into} m into the rock");
    }

    #[test]
    fn a_fast_tug_cant_be_pushed_through_a_radiator_panel() {
        let mut world = world();
        join(&mut world, P1);
        let ms = &world.mothership;
        // A starboard radiator panel, edge-on to the belt: the thinnest part of the hull.
        let (y, z) = (0.0, 120.0);
        let panel = (0..240)
            .map(|i| 100.0 - f64::from(i) * 0.125)
            .min_by(|a, b| {
                ms.hull_clearance(DVec3::new(*a, y, z)).0.total_cmp(&ms.hull_clearance(DVec3::new(*b, y, z)).0)
            })
            .unwrap();
        let (thin, _) = ms.hull_clearance(DVec3::new(panel, y, z));
        assert!(thin < 0.0, "a thin panel reads as a solid slab: {thin} m at x {panel}");

        // Nose on, boosting at it from 40 m out: several metres a tick.
        let s = ship_mut(&mut world, P1);
        s.orientation = look_rotation(DVec3::NEG_X, DQuat::IDENTITY).unwrap();
        s.position = DVec3::new(panel + 40.0, y, z);
        s.velocity = DVec3::NEG_X * 120.0;
        world.set_input(P1, input(Vec3([-1.0, 0.0, 0.0]), true));
        // It bounces off the panel's near side, within a second. (Left to
        // drift, it can slide along the panel into the gap at its boom.)
        for _ in 0..30 {
            world.step(DT);
            if ship(&world, P1).velocity.x > 0.0 {
                break;
            }
        }
        let s = ship(&world, P1);
        assert!(s.velocity.x > 0.0, "bounced back off the panel: {}", s.velocity);
        let nearest = HULL_PROBES.iter().map(|p| (s.position + s.orientation * *p).x).fold(f64::INFINITY, f64::min);
        assert!(nearest > panel, "the hull's nearest point {nearest} is still outboard of the panel at {panel}");
    }

    #[test]
    fn a_turning_tug_cant_swing_through_a_radiator_panel() {
        let mut world = world();
        join(&mut world, P1);
        // Lying along the starboard panel's outboard face, just clear of it.
        let s = ship_mut(&mut world, P1);
        s.orientation = DQuat::IDENTITY;
        s.position = DVec3::new(94.2, 9.8, 81.6);
        s.velocity = DVec3::ZERO;
        // Turning to face the panel would swing the nose through it.
        world.set_input(P1, aimed(DVec3::NEG_X * 0.3, DVec3::NEG_X));
        for tick in 0..90 {
            world.step(DT);
            let s = ship(&world, P1);
            assert!(s.position.x > 86.0, "tick {tick}: the tug went through the panel to {}", s.position);
            let depth = depth_in_meridian(s, &world.mothership).map_or(0.0, |(depth, _)| depth);
            assert!(depth < 0.05, "tick {tick}: the hull is {depth} m into the panel");
        }
    }

    #[test]
    fn a_tug_rammed_about_the_meridian_never_ends_a_tick_in_its_hull() {
        let mut world = world();
        join(&mut world, P1);
        let mut rng = Rng::new(7);
        let mut axis = || rng.next_u64() as f64 / u64::MAX as f64 * 2.0 - 1.0;
        for run in 0..12 {
            let towards = DVec3::new(axis(), axis(), axis()).normalize_or(DVec3::X);
            let aim_point = DVec3::new(axis() * 60.0, axis() * 40.0, axis() * 200.0);
            let s = ship_mut(&mut world, P1);
            s.position = aim_point - towards * 320.0;
            s.velocity = towards * 120.0;
            s.propellant = PROPELLANT_CAPACITY;
            for tick in 0..150 {
                // Swing the nose about while pressing on.
                let aim = (towards + DVec3::new(axis(), axis(), axis())).normalize_or(towards);
                world.set_input(P1, Controls { boost: true, ..aimed(aim, aim) });
                world.step(DT);
                let depth = depth_in_meridian(ship(&world, P1), &world.mothership).map_or(0.0, |(depth, _)| depth);
                assert!(depth < 0.05, "run {run}, tick {tick}: {depth} m into the hull");
            }
        }
    }

    #[test]
    fn ships_bounce_off_asteroids_and_the_mothership() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        let (centre, radius) = (world.rocks.parent(rock).unwrap().position, world.rocks.parent(rock).unwrap().radius);

        let s = ship_mut(&mut world, P1);
        s.position = centre - DVec3::X * (radius + 10.0);
        world.set_input(P1, input(Vec3([1.0, 0.0, 0.0]), true));
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        let into = rock_overlap(s, world.rocks.parent(rock).unwrap()).map_or(0.0, |(depth, _)| depth);
        assert!(into < 0.05, "ship went {into} m inside a rock");

        let s = ship_mut(&mut world, P1);
        s.position = DVec3::new(-100.0, 0.0, 0.0);
        s.velocity = DVec3::ZERO;
        world.set_input(P1, input(Vec3([1.0, 0.0, 0.0]), true));
        steps(&mut world, 3.0);
        let s = ship(&world, P1);
        let into = HULL_PROBES
            .iter()
            .map(|p| -world.mothership.hull_clearance(s.position + s.orientation * *p).0)
            .fold(0.0, f64::max);
        assert!(into < 0.05, "ship went {into} m into the Meridian's hull");
        assert!(s.position.x < 0.0, "ship went through the hull");
    }

    /// Thrusts `player`'s tug along +Y for a second, out in the belt where nothing refuels it.
    fn burn_for_a_second(world: &mut World, player: PlayerId, boost: bool) {
        ship_mut(world, player).position = DVec3::new(-1500.0, 0.0, 0.0);
        ship_mut(world, player).velocity = DVec3::ZERO;
        world.set_input(player, input(Vec3([0.0, 1.0, 0.0]), boost));
        steps(world, 1.0);
    }

    #[test]
    fn thrust_burns_propellant_and_boost_burns_it_faster() {
        let flow = MAIN_THRUST / EXHAUST_SPEED;
        for (boost, expected) in [(false, flow), (true, flow * BOOST_FACTOR)] {
            let mut world = world();
            join(&mut world, P1);
            burn_for_a_second(&mut world, P1, boost);
            let burned = PROPELLANT_CAPACITY - ship(&world, P1).propellant;
            assert!((burned - expected).abs() < 1e-6, "boost {boost}: burned {burned} t, expected {expected}");
        }
    }

    #[test]
    fn dry_tanks_leave_only_cold_gas() {
        let speed_after = |propellant: f64| {
            let mut world = world();
            join(&mut world, P1);
            ship_mut(&mut world, P1).propellant = propellant;
            burn_for_a_second(&mut world, P1, true);
            let s = ship(&world, P1);
            (s.velocity.length(), s.throttle, s.propellant)
        };
        let (wet, wet_throttle, _) = speed_after(PROPELLANT_CAPACITY);
        let (dry, dry_throttle, left) = speed_after(0.0);
        assert!(dry > 0.0 && dry < wet * 0.1, "cold gas should crawl: {dry} m/s against {wet}");
        assert_eq!((dry_throttle, left), (0.0, 0.0), "no plume and nothing burned");
        assert!(wet_throttle > 1.0);
    }

    #[test]
    fn the_last_of_the_tanks_buys_only_what_it_can_pay_for() {
        let mut world = world();
        join(&mut world, P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        let sip = 0.001; // t: less than one tick at full boost burns
        ship_mut(&mut world, P1).propellant = sip;
        let mass = ship(&world, P1).mass();
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), true));
        world.step(DT);
        let s = ship(&world, P1);
        assert_eq!(s.propellant, 0.0);
        let most = EXHAUST_SPEED * (mass / (mass - sip)).ln();
        assert!(
            s.velocity.length() <= most + 1e-9,
            "{} m/s from {sip} t; the rocket equation allows {most}",
            s.velocity.length()
        );
    }

    #[test]
    fn running_dry_keeps_the_speed_you_had() {
        let mut world = world();
        join(&mut world, P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        ship_mut(&mut world, P1).propellant = 0.0;
        ship_mut(&mut world, P1).velocity = DVec3::new(0.0, 45.0, 0.0);
        world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), false));
        steps(&mut world, 2.0);
        assert!(ship(&world, P1).velocity.y > 44.0, "holding course on cold gas doesn't brake the coast");
    }

    #[test]
    fn the_cost_of_getting_home_is_speed_not_distance() {
        let mut world = world();
        join(&mut world, P1);
        let dock = world.mothership.dock_centre();
        let s = ship_mut(&mut world, P1);
        s.position = dock;
        assert_eq!(s.propellant_home(dock), 0.0, "already home");

        s.position = dock + DVec3::X * 1000.0;
        let near = s.propellant_home(dock);
        s.position = dock + DVec3::X * 2500.0;
        let far = s.propellant_home(dock);
        assert!(near > 0.0 && (far - near).abs() < 1e-9, "past the run-up, distance is free: {near} vs {far}");

        s.velocity = DVec3::X * 40.0;
        let drifting_away = s.propellant_home(dock);
        assert!(drifting_away > far, "drift away from home has to be cancelled first");

        // The deepest haul (out empty, back full) takes a sliver of a tank.
        s.velocity = DVec3::ZERO;
        s.cargo.ice = CARGO_CAPACITY;
        let back_laden = s.propellant_home(dock);
        assert!(far + back_laden < PROPELLANT_CAPACITY * 0.2, "out {far} t + back {back_laden} t");
    }

    #[test]
    fn letting_go_brakes_to_a_stop_and_that_costs_propellant() {
        let mut world = world();
        join(&mut world, P1);
        burn_for_a_second(&mut world, P1, false);
        let moving = ship(&world, P1).velocity.length();
        let before = ship(&world, P1).propellant;
        assert!(moving > 20.0);

        world.set_input(P1, input(Vec3([0.0; 3]), false));
        steps(&mut world, 2.0);
        let s = ship(&world, P1);
        assert!(s.velocity.length() < 1e-6, "the computer should have stopped the tug, still at {}", s.velocity);
        let spent = before - s.propellant;
        let expected = s.mass() * moving / EXHAUST_SPEED; // the rocket equation, near enough for a small burn
        assert!((spent - expected).abs() < expected * 0.05, "braking burned {spent} t, expected about {expected}");
    }

    #[test]
    fn the_speed_limit_follows_braking_ability() {
        let top_speed = |boost: bool, cargo: f64| {
            let mut world = world();
            join(&mut world, P1);
            ship_mut(&mut world, P1).cargo.iron = cargo;
            ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
            world.set_input(P1, input(Vec3([0.0, 1.0, 0.0]), boost));
            steps(&mut world, 6.0);
            let s = ship(&world, P1);
            (s.velocity.length(), s.speed_limit().unwrap())
        };
        let (empty, limit) = top_speed(false, 0.0);
        assert!((empty - limit).abs() < 0.5 && (empty - 50.0).abs() < 2.0, "empty tug tops out at {empty} m/s");
        let (boosted, _) = top_speed(true, 0.0);
        assert!(boosted > empty * 2.8, "boost should triple it: {boosted}");
        let (laden, _) = top_speed(false, CARGO_CAPACITY);
        assert!(laden < empty * 0.5, "a full hold is slower: {laden}");
    }

    #[test]
    fn with_the_assist_off_momentum_carries() {
        let mut world = world();
        join(&mut world, P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        world.set_assist(P1, false);
        let raw = |thrust: [f64; 3]| input(Vec3(thrust), false);

        world.set_input(P1, raw([0.0, 1.0, 0.0]));
        steps(&mut world, 1.0);
        let coasting = ship(&world, P1).velocity.length();
        world.set_input(P1, raw([0.0; 3]));
        steps(&mut world, 2.0);
        assert!((ship(&world, P1).velocity.length() - coasting).abs() < 1e-9, "nothing slows a coasting tug");
        assert_eq!(ship(&world, P1).speed_limit(), None);

        world.set_input(P1, raw([0.0, 1.0, 0.0]));
        steps(&mut world, 2.0);
        assert!(ship(&world, P1).velocity.length() > 60.0, "no speed limit without the computer");
    }

    #[test]
    fn look_rotation_points_the_nose() {
        for dir in [DVec3::X, DVec3::NEG_Z, DVec3::Y, DVec3::NEG_Y, DVec3::new(1.0, 2.0, -3.0)] {
            let q = look_rotation(dir, DQuat::IDENTITY).unwrap();
            let nose = q * DVec3::NEG_Z;
            assert!(nose.dot(dir.normalize()) > 1.0 - 1e-9, "{dir} → {nose}");
            assert!((q.length() - 1.0).abs() < 1e-9);
        }
        assert!(look_rotation(DVec3::ZERO, DQuat::IDENTITY).is_none());
    }
}
