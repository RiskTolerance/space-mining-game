//! Players and their seats: joining, leaving, and changing seat or tug.

use std::f64::consts::PI;

use super::docking::Dock;
use super::ship::Ship;
use super::upkeep::Desk;
use super::{MAX_PLAYERS, World};
use crate::protocol::{DockPhase, EntityId, PlayerId, Seat};

/// A player who hasn't touched the game for this long is idle, and the crew's
/// votes pass without them, s.
const IDLE_AFTER: f64 = 120.0;

#[derive(Clone, Copy)]
pub(super) struct Player {
    pub(super) slot: u32,
    pub(super) ship: EntityId,
    pub(super) seat: Seat,
    pub(super) desk: Desk,
    /// Seconds since the player last touched the game.
    untouched: f64,
    /// Which way the player's head is turned (`PlayerState::head`).
    pub(super) head: [f64; 2],
}

impl Player {
    pub(super) fn is_idle(&self) -> bool {
        self.untouched >= IDLE_AFTER
    }
}

impl World {
    /// Notes that `player` is at the keys: they aren't idle.
    pub fn touch(&mut self, player: PlayerId) {
        if let Some(p) = self.players.get_mut(&player) {
            p.untouched = 0.0;
        }
    }

    /// Turns `player`'s head for the rest of the crew to see. A hundredth of a
    /// radian is as fine as they can tell, and keeps the snapshots short.
    pub fn turn_head(&mut self, player: PlayerId, head: [f64; 2]) {
        let Some(p) = self.players.get_mut(&player) else { return };
        if head.into_iter().all(f64::is_finite) {
            p.head = head.map(|angle| (angle.clamp(-PI, PI) * 100.0).round() / 100.0);
        }
    }

    /// Counts how long each player has left the game alone.
    pub(super) fn watch_for_idle(&mut self, dt: f64) {
        for player in self.players.values_mut() {
            player.untouched += dt;
        }
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    /// Seats `player` in the first free seat, filling one tug (pilot, then
    /// cutter) before the next, so a pair shares a tug. A free seat beside
    /// someone comes before an empty tug, which may have been left out in the
    /// belt. Replaces any seat they already had. Returns their tug, or `None`
    /// if every seat is taken.
    pub fn add_player(&mut self, player: PlayerId) -> Option<EntityId> {
        self.remove_player(player);
        let slot = (0..MAX_PLAYERS).find(|s| self.players.values().all(|p| p.slot != *s))?;
        let free_seat = |s: &Ship| Seat::ALL.into_iter().find(|&seat| s.seat(seat).is_none());
        let (ship, seat) = self
            .ships
            .iter()
            .filter(|(_, s)| s.is_crewed())
            .chain(self.ships.iter().filter(|(_, s)| !s.is_crewed()))
            .find_map(|(&id, s)| free_seat(s).map(|seat| (id, seat)))?;

        self.board(player, ship, seat);
        let desk = Desk::default();
        self.players.insert(player, Player { slot, ship, seat, desk, untouched: 0.0, head: [0.0; 2] });
        self.empty_for = None;
        Some(ship)
    }

    pub fn remove_player(&mut self, player: PlayerId) {
        if let Some(p) = self.players.remove(&player) {
            self.leave_seat(player, p.ship, p.seat);
        }
        if self.players.is_empty() && self.empty_for.is_none() {
            self.empty_for = Some(0.0);
        }
    }

    /// Moves `player` to `seat` in `ship`. Within their own tug the move always
    /// works, swapping with whoever sits there. Changing tugs needs a free seat
    /// and both tugs at the mothership. Returns whether the player moved.
    pub fn take_seat(&mut self, player: PlayerId, ship: EntityId, seat: Seat) -> bool {
        let Some(&p) = self.players.get(&player) else { return false };
        if !self.ships.contains_key(&ship) || (p.ship == ship && p.seat == seat) {
            return false;
        }

        if p.ship == ship {
            let tug = self.ships.get_mut(&ship).expect("checked above");
            let other = tug.seat(seat);
            *tug.seat_mut(seat) = Some(player);
            *tug.seat_mut(p.seat) = other;
            tug.clear_controls(Seat::Pilot);
            tug.clear_controls(Seat::Cutter);
            if let Some(other) = other.and_then(|o| self.players.get_mut(&o)) {
                other.seat = p.seat;
            }
        } else {
            let (here, there) = (&self.ships[&p.ship], &self.ships[&ship]);
            if there.seat(seat).is_some()
                || self.mothership.dock_phase(here) == DockPhase::Out
                || self.mothership.dock_phase(there) == DockPhase::Out
            {
                return false;
            }
            self.leave_seat(player, p.ship, p.seat);
            self.board(player, ship, seat);
        }
        let moved = self.players.get_mut(&player).expect("checked above");
        if moved.ship != ship {
            moved.desk = moved.desk.moved();
        }
        moved.ship = ship;
        moved.seat = seat;
        true
    }

    /// Puts `player` in an empty `seat`. The tug stays where it is: a docked
    /// one waits in its berth for its pilot to launch.
    fn board(&mut self, player: PlayerId, ship: EntityId, seat: Seat) {
        let Some(tug) = self.ships.get_mut(&ship) else { return };
        *tug.seat_mut(seat) = Some(player);
        let solo = tug.solo();
        tug.set_auto(solo);
    }

    /// Frees `player`'s seat. A tug left empty alongside the mothership is
    /// docked, hold and all (one its berth is drawing in gets there by
    /// itself). One left out in the belt stays there, its flight computer
    /// braking it to a stop, until someone boards it or the mothership reels
    /// it in for the burn: leaving is no free trip home.
    fn leave_seat(&mut self, player: PlayerId, ship: EntityId, seat: Seat) {
        let Some(tug) = self.ships.get(&ship) else { return };
        let alongside = self.mothership.dock_phase(tug) == DockPhase::Alongside;
        let tug = self.ships.get_mut(&ship).expect("checked above");
        if tug.seat(seat) == Some(player) {
            *tug.seat_mut(seat) = None;
            tug.clear_controls(seat);
            let solo = tug.solo();
            tug.set_auto(solo);
        }
        if !tug.is_crewed() && alongside {
            tug.dock = Dock::Docked;
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::game::world::TUG_COUNT;
    use crate::game::world::test_support::*;

    #[test]
    fn players_fill_one_tug_before_the_next_and_the_crew_is_capped() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P1);
        assert_eq!(world.player_count(), 1, "rejoining replaces the old seat");
        assert_eq!(world.ships.len(), TUG_COUNT as usize, "tugs exist whoever is aboard");

        for p in [P2, P3, P4] {
            assert!(world.add_player(p).is_some());
        }
        let first = tug_of(&world, P1);
        assert_eq!((tug_of(&world, P2), world.players[&P2].seat), (first, Seat::Cutter));
        assert_eq!(world.players[&P1].seat, Seat::Pilot);
        let second = tug_of(&world, P3);
        assert_ne!(second, first);
        assert_eq!(
            (world.players[&P3].seat, tug_of(&world, P4), world.players[&P4].seat),
            (Seat::Pilot, second, Seat::Cutter)
        );
        assert!(world.add_player(PlayerId(99)).is_none(), "fifth player should be turned away");

        // A freed seat and crew number are reused.
        world.remove_player(P2);
        assert_eq!(world.ships[&first].cutter, None);
        assert!(world.add_player(PlayerId(99)).is_some());
        assert_eq!(world.players[&PlayerId(99)].slot, 1);
        assert_eq!(world.ships[&first].cutter, Some(PlayerId(99)));
    }

    #[test]
    fn seats_swap_in_a_tug_but_tugs_only_change_at_the_mothership() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let first = tug_of(&world, P1);
        let second = other_tug(&world, P1);
        assert_eq!(
            world.mothership.dock_phase(&world.ships[&second]),
            DockPhase::Docked,
            "an empty tug waits in the bay"
        );

        assert!(world.take_seat(P2, first, Seat::Pilot));
        assert_eq!((world.ships[&first].pilot, world.ships[&first].cutter), (Some(P2), Some(P1)));
        assert_eq!(world.players[&P1].seat, Seat::Cutter);

        assert!(world.take_seat(P2, second, Seat::Pilot), "at the mothership, the free tug can be boarded");
        assert_eq!(tug_of(&world, P2), second);
        assert_eq!(dock_phase(&world, P2), DockPhase::Docked, "it stays in its berth until its pilot launches");
        assert_eq!(world.ships[&first].pilot, None);

        // Out in the belt, nobody changes tugs.
        fly_out(&mut world, P2);
        ship_mut(&mut world, P2).position = DVec3::new(-1500.0, 0.0, 0.0);
        assert!(!world.take_seat(P1, second, Seat::Cutter));
        assert_eq!(tug_of(&world, P1), first);

        // Back alongside, a taken seat is still refused, and a free one isn't.
        park_at_dock(&mut world, P1);
        park_at_dock(&mut world, P2);
        assert!(!world.take_seat(P1, second, Seat::Pilot), "an occupied seat in another tug is refused");
        assert!(world.take_seat(P1, second, Seat::Cutter));
    }

    #[test]
    fn a_joining_player_takes_a_seat_beside_someone_before_an_empty_tug() {
        let mut world = world();
        two_solo_tugs(&mut world);
        world.remove_player(P1);
        world.add_player(P3);
        assert_eq!(tug_of(&world, P3), tug_of(&world, P2));
        assert_eq!(world.players[&P3].seat, Seat::Cutter);
    }

    #[test]
    fn the_crew_see_which_way_a_player_looks() {
        let mut world = world();
        world.add_player(P1);
        world.turn_head(P1, [0.504, -0.251]);
        assert_eq!(world.players[&P1].head, [0.5, -0.25]);
        world.turn_head(P1, [f64::NAN, 0.0]);
        assert_eq!(world.players[&P1].head, [0.5, -0.25], "NaN input must be ignored");
        world.turn_head(P1, [-1e9, 0.0]);
        assert!((world.players[&P1].head[0] + PI).abs() < 0.01, "a head turns half round at most");
    }
}
