//! Blows to a tug's hull: what it struck, where and how hard.
//!
//! Collisions (flight.rs for rocks, landmarks and the Meridian; rocks.rs for
//! freed blocks) call [`Ship::strike`] whenever they stop a tug's hull. Each
//! tick, [`World::report_impacts`] sends the hardest strike of each tug as a
//! [`MiningEvent::Impact`], unless the tug is only leaning on something: a
//! tug that keeps thrusting against a wall meets it again every tick, and
//! that is one blow, not thirty a second. A tug sliding along the Meridian's
//! hull scrapes over its unevenness, which isn't a string of blows either.
//!
//! Nothing here does damage. A system that does can read this tick's
//! `Impact` events from `World::events` once `report_impacts` has run.

use glam::DVec3;

use super::World;
use super::ship::Ship;
use crate::protocol::{EntityId, MiningEvent, Obstacle};

/// Slower than this is a touch, not a blow, m/s.
const MIN_SPEED: f64 = 0.4;
/// A tug that meets something slower than this may only be leaning on it, m/s:
/// boosting with its tanks dry, a tug meets a wall at 5 m/s every tick.
/// Anything faster is a blow.
pub(super) const LEANING: f64 = 5.5;
/// A blow slower than `LEANING` has to be this many times as fast as the tug
/// has lately been meeting things.
const FRESH: f64 = 2.0;
/// How quickly what the tug lately met is forgotten, 1/s.
const FORGET: f64 = 8.0;
/// A tug that met something less than this long ago is still up against it, s.
const IN_TOUCH: f64 = 0.3;
/// While a tug slides, meeting the surface at less than this share of its
/// sliding speed, and slower than `LEANING`, is a scrape over an uneven hull.
const SCRAPE: f64 = 0.2;

/// One contact that stopped a tug's hull.
#[derive(Debug, Clone, Copy)]
pub(super) struct Strike {
    pub(super) with: Obstacle,
    /// The rock or block struck.
    pub(super) other: Option<EntityId>,
    /// World.
    pub(super) at: DVec3,
    /// Unit vector out of the obstacle, the way the tug was pushed; world.
    pub(super) push: DVec3,
    /// How fast the hull was closing along `push`, m/s.
    pub(super) speed: f64,
    /// What the tug took, kN·s.
    pub(super) impulse: f64,
}

/// A tug's strikes since the last report.
#[derive(Debug, Default)]
pub(super) struct Strikes {
    hardest: Option<Strike>,
    /// Closing speed of what the tug lately met, m/s, up to `LEANING`; it
    /// falls away with time.
    lately: f64,
    /// How long ago the hull last met anything, s.
    clear: f64,
}

impl Strikes {
    /// Whether the tug is up against something, or was a moment ago.
    pub(super) fn in_touch(&self) -> bool {
        self.clear < IN_TOUCH
    }

    /// Whether a tug that meets a surface at `speed` while it moves along the
    /// surface at `along` (m/s) is only scraping along it.
    pub(super) fn scrapes(&mut self, speed: f64, along: f64) -> bool {
        let scrapes = self.in_touch() && speed < LEANING && speed < SCRAPE * along;
        if scrapes {
            self.clear = 0.0;
        }
        scrapes
    }

    /// This tick's hardest strike so far, to put back if a move is undone.
    pub(super) fn hardest(&self) -> Option<Strike> {
        self.hardest
    }

    pub(super) fn set_hardest(&mut self, strike: Option<Strike>) {
        self.hardest = strike;
    }

    /// The tick's hardest strike if it's a blow of its own; `dt` seconds pass.
    fn take_blow(&mut self, dt: f64) -> Option<Strike> {
        self.lately *= (-FORGET * dt).exp();
        self.clear += dt;
        let strike = self.hardest.take()?;
        self.clear = 0.0;
        let fresh = strike.speed >= LEANING || strike.speed > MIN_SPEED && strike.speed > self.lately * FRESH;
        self.lately = self.lately.max(strike.speed.min(LEANING));
        fresh.then_some(strike)
    }
}

impl Ship {
    /// Something stopped the hull this tick. The hardest strike counts.
    pub(super) fn strike(&mut self, strike: Strike) {
        if self.strikes.hardest.is_none_or(|h| strike.impulse > h.impulse) {
            self.strikes.hardest = Some(strike);
        }
    }
}

impl World {
    /// Reports this tick's blows as events.
    pub(super) fn report_impacts(&mut self, dt: f64) {
        for (&id, ship) in &mut self.ships {
            let Some(Strike { with, other, at, push, speed, impulse }) = ship.strikes.take_blow(dt) else { continue };
            let hull = ship.orientation.inverse() * (at - ship.position);
            self.events.push(MiningEvent::Impact {
                ship: id,
                with,
                other,
                at: at.into(),
                hull: hull.into(),
                push: push.into(),
                speed,
                impulse,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DQuat;

    use super::*;
    use crate::game::meridian::LAYOUT;
    use crate::game::world::contact::hull_points;
    use crate::game::world::test_support::*;
    use crate::protocol::{Resource, Vec3};

    #[derive(Debug)]
    struct Blow {
        ship: EntityId,
        with: Obstacle,
        other: Option<EntityId>,
        at: DVec3,
        hull: DVec3,
        push: DVec3,
        speed: f64,
        impulse: f64,
    }

    /// Steps for `seconds` and collects the impacts reported.
    fn blows(world: &mut World, seconds: f64) -> Vec<Blow> {
        let mut all = Vec::new();
        for _ in 0..(seconds / DT).round() as usize {
            world.step(DT);
            all.extend(world.events.iter().filter_map(|event| match *event {
                MiningEvent::Impact { ship, with, other, at, hull, push, speed, impulse } => Some(Blow {
                    ship,
                    with,
                    other,
                    at: at.into(),
                    hull: hull.into(),
                    push: push.into(),
                    speed,
                    impulse,
                }),
                _ => None,
            }));
        }
        all
    }

    /// P1's tug coasting at a rock at `speed`, its assist off. Returns the rock.
    fn fly_at_rock(world: &mut World, speed: f64) -> EntityId {
        join(world, P1);
        let rock = nearest_rock(world, Resource::Iron);
        hold_still(world, rock);
        face_rock(world, P1, rock, 12.0);
        let ship = ship_mut(world, P1);
        ship.assist = false;
        ship.velocity = DVec3::X * speed;
        rock
    }

    #[test]
    fn hitting_a_rock_reports_where_which_way_and_how_hard() {
        let mut world = world();
        let rock = fly_at_rock(&mut world, 10.0);
        let mass = ship(&world, P1).mass();
        let all = blows(&mut world, 3.0);
        assert_eq!(all.len(), 1, "one blow: {all:?}");
        let blow = &all[0];
        assert_eq!((blow.ship, blow.with, blow.other), (tug_of(&world, P1), Obstacle::Rock, Some(rock)));
        assert!(blow.push.x < 0.0 && blow.push.is_normalized(), "pushed back out of the rock: {}", blow.push);
        assert!(blow.speed > 1.0 && blow.speed <= 10.0 + 1e-9, "{}", blow.speed);
        assert!((blow.impulse - blow.speed * mass * 1.3).abs() < 1e-6 * blow.impulse, "momentum taken: {blow:?}");
        assert!(blow.hull.z < -5.0, "the nose struck: {}", blow.hull);
        let r = world.rocks.parent(rock).unwrap();
        assert!((blow.at - r.position).length() <= r.outer_radius() + 1e-6, "on the rock: {}", blow.at);
    }

    #[test]
    fn a_harder_hit_reports_more() {
        let hit = |speed| {
            let mut world = world();
            fly_at_rock(&mut world, speed);
            blows(&mut world, 4.0).into_iter().next().expect("a blow")
        };
        let (soft, hard) = (hit(4.0), hit(16.0));
        assert!((hard.speed / soft.speed - 4.0).abs() < 0.5, "{} against {}", hard.speed, soft.speed);
        assert!(hard.impulse > soft.impulse * 3.0);
    }

    #[test]
    fn a_touch_is_not_a_blow() {
        let mut world = world();
        fly_at_rock(&mut world, 0.3);
        let all = blows(&mut world, 45.0);
        assert!(all.is_empty(), "{all:?}");
    }

    #[test]
    fn leaning_on_a_rock_reports_the_blow_and_then_nothing() {
        for boost in [false, true] {
            let mut world = world();
            fly_at_rock(&mut world, 0.0);
            let mut push = aimed(DVec3::X, DVec3::X);
            push.boost = boost;
            world.set_input(P1, push);
            let start = ship(&world, P1).position;
            // Held square to the rock, or the tug would slide off its round face.
            let mut lean = |seconds| {
                let mut speeds = Vec::new();
                for _ in 0..(seconds / DT) as usize {
                    speeds.extend(blows(&mut world, DT).iter().map(|b| b.speed));
                    let s = ship_mut(&mut world, P1);
                    (s.position.y, s.position.z) = (start.y, start.z);
                    (s.velocity.y, s.velocity.z) = (0.0, 0.0);
                }
                speeds
            };
            let settling = lean(3.0);
            assert!((1..=6).contains(&settling.len()) && settling[0] > 10.0, "the blow, and bounces: {settling:?}");
            let resting = lean(5.0);
            assert!(resting.is_empty(), "leaning isn't: {resting:?}");
        }
    }

    #[test]
    fn a_bounce_after_a_crash_is_a_blow_of_its_own() {
        let strike = |speed| Strike {
            with: Obstacle::Rock,
            other: None,
            at: DVec3::ZERO,
            push: DVec3::X,
            speed,
            impulse: speed * 45.0,
        };
        let mut strikes = Strikes { hardest: Some(strike(23.0)), lately: 0.0, clear: 0.0 };
        assert!(strikes.take_blow(DT).is_some(), "the crash");
        strikes.hardest = Some(strike(3.0));
        assert!(strikes.take_blow(DT).is_none(), "scraping along straight after is part of it");
        for _ in 0..12 {
            assert!(strikes.take_blow(DT).is_none(), "nothing struck");
        }
        strikes.hardest = Some(strike(6.0));
        assert!(strikes.take_blow(DT).is_some(), "0.4 s later the tug is thrown back against the rock");
        strikes.hardest = Some(strike(23.0));
        assert!(strikes.take_blow(DT).is_some(), "a second crash");
        strikes.hardest = Some(strike(10.0));
        assert!(strikes.take_blow(DT).is_some(), "too hard to be the tug leaning, however soon after the crash");
    }

    #[test]
    fn hitting_the_meridian_reports_the_meridian() {
        let mut world = world();
        join(&mut world, P1);
        // Climb into the hull from below, outside the bay.
        let start = world.mothership.to_world(DVec3::new(0.0, -LAYOUT.reach * 0.35, 60.0));
        let ship = ship_mut(&mut world, P1);
        ship.assist = false;
        ship.position = start;
        ship.orientation = DQuat::IDENTITY;
        ship.velocity = DVec3::Y * 12.0;
        let all = blows(&mut world, 12.0);
        let first = all.first().expect("the tug should have met the hull");
        assert_eq!((first.with, first.other), (Obstacle::Meridian, None));
        assert!(first.speed > 0.4 && first.speed <= 12.0 + 1e-6, "{first:?}");
        let on_box = hull_points().any(|point| point.distance(first.hull) < 1.0);
        assert!(on_box, "the point is on the tug's hull: {}", first.hull);
    }

    #[test]
    fn bumping_a_block_names_the_block_and_takes_less_than_a_wall_would() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 14.0);
        let block = cut_block(&mut world, P1, rock);
        // Above the belt's rocks, still inside the swarm, with the block ahead of the cab.
        let open = DVec3::new(1900.0, 200.0, 0.0);
        let ship = ship_mut(&mut world, P1);
        (ship.position, ship.orientation, ship.velocity) = (open, DQuat::IDENTITY, DVec3::NEG_Z * 5.0);
        ship.assist = false;
        let mass = ship.mass();
        let b = world.rocks.block_mut(block).unwrap();
        (b.position, b.velocity) = (open + DVec3::new(-4.65, 0.0, -18.0), DVec3::ZERO);
        let all = blows(&mut world, 3.0);
        let blow = all.first().expect("a bump");
        assert_eq!((blow.with, blow.other), (Obstacle::Block, Some(block)));
        assert!(blow.impulse > 0.0 && blow.impulse < 5.0 * mass, "{blow:?}");
        assert!(blow.push.z > 0.9, "pushed back by the block: {}", blow.push);
    }

    #[test]
    fn a_berthed_tug_reports_nothing() {
        let mut world = world();
        world.add_player(P1);
        world.set_input(P1, input(Vec3([1.0, 0.0, 0.0]), true));
        assert!(blows(&mut world, 3.0).is_empty());
    }
}
