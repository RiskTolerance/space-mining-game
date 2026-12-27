//! Players who come back: after a lost connection, a reload of the page or a
//! restart of the server, a player gets their own seat again if it's still
//! free. The server knows a player by the token their page drew
//! ([`SeatToken`]), and keeps where each one sat last, in the save too.

use super::{MAX_PLAYERS, TUG_COUNT, World};
use crate::game::saves::Place;
use crate::protocol::{CrewSlot, News, PlayerId, SeatToken};

/// How many players the server keeps a place for: the crew, and those who
/// played before them.
const REMEMBERED: usize = 16;

/// Everyone the server has met, by their token.
#[derive(Default)]
pub(super) struct Known {
    /// Whoever joined last is at the end.
    places: Vec<Place>,
    /// Who hasn't heard yet that a restart of the server started the stop over.
    untold: Vec<SeatToken>,
}

impl Known {
    /// Takes up what a save remembers, less whatever this game has no seat for.
    pub(super) fn from_save(mut places: Vec<Place>) -> Self {
        places.retain(|p| p.tug < TUG_COUNT && p.slot < MAX_PLAYERS);
        Self { places, untold: Vec::new() }
    }

    pub(super) fn places(&self) -> Vec<Place> {
        self.places.clone()
    }

    /// The stop has started over behind the crew's back: each player hears of
    /// it when they come back.
    pub(super) fn stop_started_over(&mut self) {
        self.untold = self.places.iter().map(|p| p.token).collect();
    }

    /// Another stop, or the shop: how the last stop went is old news.
    pub(super) fn stop_is_over(&mut self) {
        self.untold.clear();
    }

    fn find(&self, token: SeatToken) -> Option<Place> {
        self.places.iter().copied().find(|p| p.token == token)
    }

    /// Takes `token`'s place out, and says whether its player has yet to hear
    /// that the stop started over.
    fn take(&mut self, token: SeatToken) -> bool {
        self.places.retain(|p| p.token != token);
        let untold = self.untold.contains(&token);
        self.untold.retain(|&t| t != token);
        untold
    }

    /// Notes where the players of `now` sit, and returns whether that was new.
    /// Beyond `REMEMBERED` the oldest place goes, of a player who isn't here.
    pub(super) fn note(&mut self, now: &[Place]) -> bool {
        let mut changed = false;
        for &place in now {
            match self.places.iter_mut().find(|p| p.token == place.token) {
                Some(known) if *known == place => {}
                Some(known) => (*known, changed) = (place, true),
                None => {
                    self.places.push(place);
                    changed = true;
                }
            }
        }
        while self.places.len() > REMEMBERED {
            let gone = |p: &Place| now.iter().all(|here| here.token != p.token);
            let Some(oldest) = self.places.iter().position(gone) else { break };
            self.places.remove(oldest);
        }
        changed
    }
}

/// How a player got aboard.
pub struct Joined {
    /// The same page's last connection, which the server hadn't missed yet. Its
    /// player is out of the world.
    pub replaces: Option<PlayerId>,
}

impl World {
    /// Seats `player`, whose page has `token` and comes after a page with the
    /// token `was`. A player the server has met gets their own seat and crew
    /// number back where those are free. Otherwise the player is told who sits
    /// there and which seat they have instead. Returns `None` if every seat is
    /// taken.
    ///
    /// A `was` that somebody plays with now belongs to them: this page is a copy
    /// of theirs, and its player is new.
    pub fn join(&mut self, player: PlayerId, token: SeatToken, was: Option<SeatToken>) -> Option<Joined> {
        let playing = |world: &World, token| {
            let with_token = world.players.iter().find(|(_, p)| p.token == Some(token));
            with_token.map(|(&id, _)| id)
        };
        let replaces = playing(self, token);
        if let Some(old) = replaces {
            self.take_off(old);
        }
        let met = |world: &World, t| world.known.find(t);
        let place = met(self, token).or_else(|| was.filter(|&t| playing(self, t).is_none()).and_then(|t| met(self, t)));

        let ship = self.seat(player, Some(token), place)?;
        let untold = place.is_some_and(|p| self.known.take(p.token));
        self.note_seats();
        let (seat, slot) = (self.players[&player].seat, self.players[&player].slot);
        let tug = self.ships[&ship].tug;
        if replaces.is_none() {
            let back = place.is_some();
            self.tell_others(player, News::Arrived { who: CrewSlot(slot), tug, seat, back });
        }
        if untold {
            self.tell_player(player, News::Restarted);
        }
        if let Some(place) = place.filter(|p| (p.tug, p.seat) != (tug, seat)) {
            let there = self.ships.values().find(|s| s.tug == place.tug).and_then(|s| s.seat(place.seat));
            if let Some(by) = there.and_then(|id| self.players.get(&id)) {
                let by = CrewSlot(by.slot);
                self.tell_player(player, News::Reseated { by, tug, seat });
            }
        }
        Some(Joined { replaces })
    }

    /// Notes where everyone sits, for when they come back.
    pub(super) fn note_seats(&mut self) {
        let place = |p: &super::Player| {
            Some(Place { token: p.token?, tug: self.ships[&p.ship].tug, seat: p.seat, slot: p.slot })
        };
        let now: Vec<Place> = self.players.values().filter_map(place).collect();
        self.save_due |= self.known.note(&now);
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::game::saves::Save;
    use crate::game::world::WorldConfig;
    use crate::game::world::test_support::*;
    use crate::protocol::{DockPhase, Seat, ServerMsg};

    const A: SeatToken = SeatToken::test(0xa);
    const B: SeatToken = SeatToken::test(0xb);
    const C: SeatToken = SeatToken::test(0xc);
    /// The tokens of A's and B's tabs after a reload.
    const A2: SeatToken = SeatToken::test(0xa2);
    const B2: SeatToken = SeatToken::test(0xb2);

    /// Tug number, seat and crew number.
    fn place(world: &World, player: PlayerId) -> (u32, Seat, u32) {
        let p = &world.players[&player];
        (world.ships[&p.ship].tug, p.seat, p.slot)
    }

    fn told(world: &mut World, reader: PlayerId) -> Vec<News> {
        let sent = world.take_private().into_iter().filter(|(to, _)| *to == reader);
        sent.filter_map(|(_, msg)| if let ServerMsg::News(news) = msg { Some(news) } else { None }).collect()
    }

    /// A alone in tug 1, out in the belt, and B alone in tug 2, docked.
    fn apart() -> World {
        let mut world = world();
        world.join(P1, A, None).unwrap();
        world.join(P2, B, None).unwrap();
        let second = other_tug(&world, P1);
        assert!(world.take_seat(P2, second, Seat::Pilot));
        fly_out(&mut world, P1);
        ship_mut(&mut world, P1).position = DVec3::new(-1500.0, 0.0, 0.0);
        world.step(DT);
        world.take_private();
        world
    }

    fn restarted(world: &mut World) -> World {
        let json = world.take_save().expect("the seats changed").to_json();
        World::resume(WorldConfig { seed: 1, quota_scale: 1.0 }, Save::from_json(&json).unwrap())
    }

    #[test]
    fn a_player_who_reloads_goes_back_to_their_own_seat_in_the_belt() {
        let mut world = apart();
        world.remove_player(P1);
        steps(&mut world, 1.0);
        world.take_private();
        world.join(P3, A2, Some(A)).unwrap();
        assert_eq!(place(&world, P3), (0, Seat::Pilot, 0), "not the free seat beside B");
        assert_eq!(dock_phase(&world, P3), DockPhase::Out);
        let back = News::Arrived { who: CrewSlot(0), tug: 0, seat: Seat::Pilot, back: true };
        assert_eq!(told(&mut world, P2), [back]);

        // The reloaded page's own token is the one that counts from now on.
        world.remove_player(P3);
        world.join(P4, A2, None).unwrap();
        assert_eq!(place(&world, P4), (0, Seat::Pilot, 0));
    }

    #[test]
    fn a_page_that_connects_again_takes_over_from_its_old_connection() {
        let mut world = apart();
        let joined = world.join(P3, A, None).unwrap();
        assert_eq!(joined.replaces, Some(P1), "the server hadn't noticed that P1's connection was gone");
        assert_eq!((place(&world, P3), world.player_count()), ((0, Seat::Pilot, 0), 2));
        assert!(!world.remove_player(P1), "P1 is out of the world");
        assert_eq!(told(&mut world, P2), [], "nobody came or went");
        assert_eq!(told(&mut world, P3), []);
    }

    #[test]
    fn a_copy_of_a_tab_in_play_is_a_new_player() {
        let mut world = apart();
        world.join(P3, C, Some(A)).unwrap();
        assert_eq!((place(&world, P1), place(&world, P3)), ((0, Seat::Pilot, 0), (0, Seat::Cutter, 2)));
        assert_eq!(told(&mut world, P3), [], "nobody took a seat of theirs");
        world.remove_player(P1);
        world.join(P4, A2, Some(A)).unwrap();
        assert_eq!(place(&world, P4), (0, Seat::Pilot, 0), "the copy hasn't cost A the seat");
    }

    #[test]
    fn a_seat_somebody_took_stays_theirs_and_the_player_who_had_it_is_told() {
        let mut world = world();
        world.join(P1, A, None).unwrap();
        world.join(P2, B, None).unwrap();
        world.remove_player(P1);
        let tug = tug_of(&world, P2);
        assert!(world.take_seat(P2, tug, Seat::Pilot));
        world.take_private();
        world.join(P3, A2, Some(A)).unwrap();
        assert_eq!((place(&world, P2), place(&world, P3)), ((0, Seat::Pilot, 1), (0, Seat::Cutter, 0)));
        assert_eq!(told(&mut world, P3), [News::Reseated { by: CrewSlot(1), tug: 0, seat: Seat::Cutter }]);
    }

    #[test]
    fn two_players_who_had_the_same_seat_both_get_one() {
        let mut world = world();
        world.join(P1, A, None).unwrap();
        world.remove_player(P1);
        world.join(P2, B, None).unwrap();
        world.remove_player(P2);
        world.join(P3, B2, Some(B)).unwrap();
        world.join(P4, A2, Some(A)).unwrap();
        assert_eq!((place(&world, P3), place(&world, P4)), ((0, Seat::Pilot, 0), (0, Seat::Cutter, 1)));
        assert_eq!(told(&mut world, P4), [News::Reseated { by: CrewSlot(0), tug: 0, seat: Seat::Cutter }]);
    }

    #[test]
    fn a_full_crew_leaves_no_room_for_a_player_who_comes_back_until_somebody_goes() {
        let mut world = world();
        world.join(P1, A, None).unwrap();
        world.remove_player(P1);
        for (i, player) in [P2, P3, P4, PlayerId(5)].into_iter().enumerate() {
            world.join(player, SeatToken::test(100 + i as u128), None).unwrap();
        }
        assert!(world.join(PlayerId(6), A2, Some(A)).is_none());
        world.remove_player(P2);
        world.join(PlayerId(7), A2, Some(A)).unwrap();
        assert_eq!(place(&world, PlayerId(7)), (0, Seat::Pilot, 0), "the server still knew A");
    }

    #[test]
    fn everyone_gets_their_own_seat_back_after_a_restart_and_hears_of_it_once() {
        let mut world = apart();
        let mut back = restarted(&mut world);
        back.join(PlayerId(8), B, None).unwrap();
        back.join(PlayerId(9), A2, Some(A)).unwrap();
        assert_eq!(place(&back, PlayerId(8)), (1, Seat::Pilot, 1));
        assert_eq!(place(&back, PlayerId(9)), (0, Seat::Pilot, 0));
        assert!(back.ships.values().all(|s| back.mothership.dock_phase(s) == DockPhase::Docked));
        assert_eq!(told(&mut back, PlayerId(9)), [News::Restarted]);

        back.remove_player(PlayerId(9));
        back.join(PlayerId(10), A2, None).unwrap();
        back.join(PlayerId(11), C, None).unwrap();
        let sent = back.take_private();
        assert!(!sent.iter().any(|(_, msg)| *msg == ServerMsg::News(News::Restarted)), "{sent:?}");
    }

    #[test]
    fn a_restart_in_the_shop_needs_no_word() {
        let mut world = world();
        world.join(P1, A, None).unwrap();
        to_the_shop(&mut world, 0.0);
        let mut back = restarted(&mut world);
        back.join(P1, A, None).unwrap();
        assert_eq!(told(&mut back, P1), []);
    }

    #[test]
    fn the_server_forgets_whoever_left_longest_ago_first() {
        let mut world = world();
        world.join(P1, A, None).unwrap();
        for i in 0..30 {
            world.join(P2, SeatToken::test(1000 + i), None).unwrap();
            world.remove_player(P2);
        }
        let known = world.known.places();
        assert_eq!(known.len(), REMEMBERED);
        assert_eq!((known[0].token, known[REMEMBERED - 1].token), (A, SeatToken::test(1029)), "A is still here");
    }

    #[test]
    fn a_save_with_a_seat_this_game_doesnt_have_still_loads() {
        let place = |tug, slot| Place { token: A, tug, seat: Seat::Pilot, slot };
        assert_eq!(Known::from_save(vec![place(7, 0), place(0, 9), place(1, 3)]).places(), [place(1, 3)]);
    }
}
