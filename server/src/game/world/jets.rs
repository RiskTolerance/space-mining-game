//! What a tug's manoeuvring jets do each tick, for the client's gas puffs and
//! sounds.
//!
//! The flight model (flight.rs) works out one force and one turn for a tug.
//! The main drive gives the part of the force along the nose; the jets on the
//! hull give the rest of the force, and all of the turn. The client shares
//! both out among the jets the model shows (client/src/game/jets.ts).
//!
//! A jet stuck on (upkeep.rs) isn't in here: everyone gets the snapshot, and
//! the snapshot says nothing about a tug's systems.

use glam::{DQuat, DVec3};

use crate::protocol::JetState;

/// The jets' work this tick, in the tug's frame (nose -Z, up +Y).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Jets {
    /// Force from the jets, kN.
    push: DVec3,
    /// Angular acceleration, rad/s² about each axis.
    turn: DVec3,
    /// The turn's rate last tick, rad/s about each axis.
    rate: DVec3,
}

impl Jets {
    /// Works out the jets' share of a tick `dt` long in which a tug took
    /// `force` (kN, world) and turned from `from` to `to`. `main` is the part
    /// of `force` the main drive gave, along the nose.
    pub(super) fn work(&mut self, force: DVec3, main: f64, from: DQuat, to: DQuat, dt: f64) {
        self.push = from.inverse() * force - DVec3::NEG_Z * main;
        // The shorter way round: a quaternion and its negative are one attitude.
        let turned = from.inverse() * to;
        let turned = if turned.w < 0.0 { -turned } else { turned };
        let rate = turned.to_scaled_axis() / dt;
        self.turn = (rate - self.rate) / dt;
        self.rate = rate;
    }

    /// Shuts the jets: the Meridian holds the tug.
    pub(super) fn shut(&mut self) {
        *self = Self::default();
    }

    /// How fast the tug turned last tick, rad/s about each of its own axes.
    pub(super) fn turn_rate(&self) -> DVec3 {
        self.rate
    }

    pub(super) fn state(&self) -> JetState {
        JetState { push: self.push.into(), turn: self.turn.into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::flight::Controls;
    use crate::game::world::test_support::*;
    use crate::protocol::PlayerId;

    /// P1's tug at rest out in the belt, nose along -Z.
    fn tug_in_the_open() -> crate::game::world::World {
        let mut world = world();
        join(&mut world, P1);
        let s = ship_mut(&mut world, P1);
        s.position = DVec3::new(-1500.0, 0.0, 0.0);
        s.orientation = DQuat::IDENTITY;
        world
    }

    fn jets(world: &crate::game::world::World, player: PlayerId) -> (DVec3, DVec3) {
        let state = ship(world, player).jets.state();
        (state.push.into(), state.turn.into())
    }

    #[test]
    fn the_main_drive_flies_ahead_and_the_jets_do_the_rest() {
        let mut world = tug_in_the_open();
        world.set_input(P1, aimed(DVec3::NEG_Z, DVec3::NEG_Z));
        world.step(DT);
        let (push, _) = jets(&world, P1);
        assert!(ship(&world, P1).throttle > 0.9 && push.length() < 1e-6, "ahead is the main drive's: {push}");

        world.set_input(P1, aimed(DVec3::X, DVec3::NEG_Z));
        steps(&mut world, 0.2);
        let (push, _) = jets(&world, P1);
        assert!(push.x > 0.0, "strafing to starboard is a push to starboard: {push}");

        world.set_input(P1, aimed(DVec3::ZERO, DVec3::NEG_Z));
        steps(&mut world, 5.0);
        let (push, turn) = jets(&world, P1);
        assert!(push.length() < 1e-6 && turn.length() < 1e-6, "a tug at rest fires nothing: {push} {turn}");
    }

    #[test]
    fn braking_is_a_push_astern_from_the_jets() {
        let mut world = tug_in_the_open();
        world.set_input(P1, aimed(DVec3::NEG_Z, DVec3::NEG_Z));
        steps(&mut world, 1.0);
        world.set_input(P1, aimed(DVec3::ZERO, DVec3::NEG_Z));
        world.step(DT);
        let (push, _) = jets(&world, P1);
        assert!(push.z > 1000.0 && push.x.abs() + push.y.abs() < 1e-6, "braking pushes astern (+Z): {push}");
    }

    #[test]
    fn dry_tanks_leave_the_whole_push_to_the_jets() {
        let mut world = tug_in_the_open();
        ship_mut(&mut world, P1).propellant = 0.0;
        world.set_input(P1, aimed(DVec3::NEG_Z, DVec3::NEG_Z));
        world.step(DT);
        let (push, _) = jets(&world, P1);
        assert!(push.z < 0.0, "cold gas pushes ahead through the jets: {push}");
    }

    #[test]
    fn a_turn_starts_with_a_kick_one_way_and_ends_with_one_the_other() {
        let mut world = tug_in_the_open();
        // Look 30° to port while thrusting gently that way.
        let aim = DQuat::from_rotation_y(30f64.to_radians()) * DVec3::NEG_Z;
        world.set_input(P1, Controls { boost: false, ..aimed(aim * 0.2, aim) });
        world.step(DT);
        let (_, start) = jets(&world, P1);
        assert!(start.y > 1.0, "turning to port is a positive turn about +Y: {start}");
        steps(&mut world, 0.2);
        let (_, easing) = jets(&world, P1);
        assert!(easing.y < 0.0, "easing onto the aim is a turn the other way: {easing}");
        steps(&mut world, 5.0);
        let (_, still) = jets(&world, P1);
        assert!(still.length() < 1e-3, "on the aim, nothing turns the tug: {still}");
    }

    #[test]
    fn a_berthed_tugs_jets_are_shut() {
        let mut world = world();
        world.add_player(P1);
        world.set_input(P1, aimed(DVec3::X, DVec3::X));
        world.step(DT);
        let (push, turn) = jets(&world, P1);
        assert_eq!((push, turn), (DVec3::ZERO, DVec3::ZERO));
    }
}
