//! News for the crew: who comes, goes and changes seats, what a crewmate buys,
//! what the Meridian counts from a tug's hold, and what the bay spends on
//! repairs. Each piece of news goes once to every player it concerns, and
//! never to the player who did the thing.

use super::World;
use super::crew::Player;
use crate::protocol::{DockPhase, News, PlayerId, RepairStock, ServerMsg};

/// Less cargo than this isn't worth a line, t.
const WORTH_TELLING: f64 = 0.05;

impl World {
    /// Tells `news` to every player that `concerns` picks.
    fn tell(&mut self, news: News, concerns: impl Fn(PlayerId, &Player) -> bool) {
        let readers = self.players.iter().filter(|&(&id, p)| concerns(id, p));
        self.private.outbox.extend(readers.map(|(&id, _)| (id, ServerMsg::News(news))));
    }

    pub(super) fn tell_player(&mut self, reader: PlayerId, news: News) {
        self.tell(news, |id, _| id == reader);
    }

    pub(super) fn tell_everyone(&mut self, news: News) {
        self.tell(news, |_, _| true);
    }

    /// Tells everyone but `who`, whose doing it is.
    pub(super) fn tell_others(&mut self, who: PlayerId, news: News) {
        self.tell(news, |id, _| id != who);
    }

    /// Tells everyone what the Meridian counted from each tug that she has
    /// emptied, or that left her with the rest of its load.
    pub(super) fn report_deliveries(&mut self) {
        let mut delivered = Vec::new();
        for ship in self.ships.values_mut() {
            let done = ship.cargo.total() <= 0.0 || self.mothership.dock_phase(ship) == DockPhase::Out;
            if done && ship.unloaded.total() > 0.0 {
                delivered.push((ship.tug, std::mem::take(&mut ship.unloaded)));
            }
        }
        for (tug, counted) in delivered {
            if counted.total() >= WORTH_TELLING {
                self.tell_everyone(News::Delivered { tug, counted });
            }
        }
    }

    /// Tells everyone what an overhaul on the way to the next stop used up. (A
    /// wait's own record says what the wait's overhaul used.)
    pub(super) fn report_overhaul(&mut self, spent: RepairStock) {
        if spent != RepairStock::NONE {
            self.tell_everyone(News::Overhauled { spent });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::maintenance::FaultKind;
    use crate::game::world::docking::Dock;
    use crate::game::world::test_support::*;
    use crate::protocol::{BayJob, CrewSlot, EntityId, Seat, SeatRefusal, Spare, Tonnes, UpgradeId};

    const PILOT: Seat = Seat::Pilot;
    const CUTTER: Seat = Seat::Cutter;

    /// The news since the last call, with its reader.
    fn news(world: &mut World) -> Vec<(PlayerId, News)> {
        let sent = world.take_private().into_iter();
        sent.filter_map(|(to, msg)| if let ServerMsg::News(news) = msg { Some((to, news)) } else { None }).collect()
    }

    fn refusals(world: &mut World) -> Vec<(PlayerId, SeatRefusal)> {
        let sent = world.take_private().into_iter();
        sent.filter_map(|(to, msg)| if let ServerMsg::SeatRefused { reason } = msg { Some((to, reason)) } else { None })
            .collect()
    }

    #[test]
    fn the_rest_of_the_crew_hears_who_comes_and_goes() {
        let mut world = world();
        world.add_player(P1);
        assert_eq!(news(&mut world), [], "nobody else is there to hear it");
        world.add_player(P2);
        let arrived = News::Arrived { who: CrewSlot(1), tug: 0, seat: CUTTER, back: false };
        assert_eq!(news(&mut world), [(P1, arrived)]);
        world.add_player(P3);
        news(&mut world);

        world.remove_player(P1);
        let left = News::Left { who: CrewSlot(0), tug: 0, seat: PILOT, empty: false };
        assert_eq!(news(&mut world), [(P2, left), (P3, left)], "the other tug's crew hears it too");
        world.remove_player(P2);
        assert_eq!(news(&mut world), [(P3, News::Left { who: CrewSlot(1), tug: 0, seat: CUTTER, empty: true })]);
        world.remove_player(P2);
        assert_eq!(news(&mut world), [], "nobody leaves twice");
    }

    #[test]
    fn a_seat_swap_is_told_to_the_player_it_moved_and_a_change_of_tugs_to_everyone() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.add_player(P3);
        news(&mut world);
        let (first, second) = (tug_of(&world, P1), tug_of(&world, P3));
        assert!(world.take_seat(P2, first, PILOT));
        assert_eq!(news(&mut world), [(P1, News::Swapped { who: CrewSlot(1), seat: CUTTER })]);

        assert!(world.take_seat(P2, second, CUTTER));
        let moved = News::Moved { who: CrewSlot(1), from: 0, left: PILOT, empty: false, tug: 1, seat: CUTTER };
        assert_eq!(news(&mut world), [(P1, moved), (P3, moved)]);
        assert!(world.take_seat(P1, first, PILOT));
        assert_eq!(news(&mut world), [], "nobody else sits in that tug");
    }

    #[test]
    fn a_player_who_cant_change_tugs_is_told_why() {
        let mut world = world();
        for p in [P1, P2, P3] {
            world.add_player(p);
        }
        let (first, second) = (tug_of(&world, P1), tug_of(&world, P3));
        assert!(!world.take_seat(P1, second, PILOT));
        assert_eq!(refusals(&mut world), [(P1, SeatRefusal::SeatTaken { tug: 1, seat: PILOT })]);
        world.add_player(P4);
        assert!(!world.take_seat(P1, second, PILOT));
        assert_eq!(refusals(&mut world), [(P1, SeatRefusal::TugFull { tug: 1 })]);

        fly_out(&mut world, P3);
        ship_mut(&mut world, P3).position = glam::DVec3::new(-1500.0, 0.0, 0.0);
        assert!(!world.take_seat(P1, second, CUTTER) && !world.take_seat(P3, first, CUTTER));
        let out = SeatRefusal::TugOut { tug: 1 };
        assert_eq!(refusals(&mut world), [(P1, out), (P3, out)], "the tug that is out is why");
        assert!(!world.take_seat(P1, first, PILOT) && !world.take_seat(P1, EntityId(999), PILOT));
        assert_eq!(refusals(&mut world), [], "the player's own seat, and a tug that isn't");
    }

    #[test]
    fn the_rest_of_the_crew_hears_what_a_player_bought() {
        let mut world = shop(60.0);
        news(&mut world);
        world.buy_upgrade(P2, UpgradeId::CatchNet).unwrap();
        assert_eq!(news(&mut world), [(P1, News::BoughtUpgrade { who: CrewSlot(1), upgrade: UpgradeId::CatchNet })]);
        assert!(world.buy_upgrade(P2, UpgradeId::CatchNet).is_err());
        assert_eq!(news(&mut world), [], "nothing was bought twice");
        while world.campaign.use_spare(Spare::Electronics).is_ok() {}
        world.buy_spare(P1, Spare::Electronics).unwrap();
        assert_eq!(news(&mut world), [(P2, News::BoughtSpare { who: CrewSlot(0), spare: Spare::Electronics })]);
    }

    #[test]
    fn everyone_hears_once_what_the_meridian_counted_from_a_tug() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.step(DT);
        news(&mut world);
        load(&mut world, P1, Tonnes { ice: 0.0, iron: 22.0, platinum: 3.0 });
        world.step(DT);
        assert_eq!(news(&mut world), [], "the hold isn't empty yet");
        steps(&mut world, 30.0);
        let told = news(&mut world);
        assert_eq!(told.iter().map(|(to, _)| *to).collect::<Vec<_>>(), [P1, P2]);
        for (_, line) in told {
            let News::Delivered { tug: 0, counted } = line else { panic!("{line:?}") };
            assert!((counted.iron - 22.0).abs() < 1e-6 && (counted.platinum - 3.0).abs() < 1e-6, "{counted:?}");
        }

        // A tug that leaves early is told what came off, and a wait empties a hold at once.
        load(&mut world, P1, Tonnes { ice: 40.0, iron: 0.0, platinum: 0.0 });
        steps(&mut world, 1.0);
        fly_out(&mut world, P1);
        ship_mut(&mut world, P1).position = glam::DVec3::new(-1500.0, 0.0, 0.0);
        world.step(DT);
        let left = ship(&world, P1).haul.ice;
        let ice = |told: Vec<(PlayerId, News)>| match told[..] {
            [(P1, News::Delivered { counted, .. }), (P2, _)] => counted.ice,
            _ => panic!("{told:?}"),
        };
        assert!(left > 1.0 && (ice(news(&mut world)) - (40.0 - left)).abs() < 1e-6);
        ship_mut(&mut world, P1).dock = Dock::Docked;
        world.propose_wait(P1, 2.0);
        world.step(DT);
        world.propose_wait(P1, 2.0).unwrap();
        world.vote_wait(P2, true, 2.0);
        world.step(DT);
        assert!(world.mission.last_wait.is_some());
        assert!((ice(news(&mut world)) - left).abs() < 1e-6);
    }

    #[test]
    fn everyone_hears_what_a_repair_took_from_the_stores() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.step(DT);
        load(&mut world, P1, Tonnes { ice: 0.0, iron: 22.0, platinum: 0.0 });
        steps(&mut world, 30.0);
        news(&mut world);
        let before = world.held().nickel_iron;
        ship_mut(&mut world, P1).systems.inject(FaultKind::Jet { jet: 2, stuck_on: false });
        steps(&mut world, 120.0);
        let told = news(&mut world);
        let [(P1, News::Repaired { tug: 0, job: BayJob::ReplaceJet { jet: 2 }, spent }), (P2, _)] = told[..] else {
            panic!("{told:?}")
        };
        assert!(spent.nickel_iron > 0.0);
        assert!((before - world.held().nickel_iron - spent.nickel_iron).abs() < 1e-9, "the board lost as much");
    }
}
