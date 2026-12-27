//! The shop between two stops, and what the crew does with the campaign: the
//! upgrades, the spares, the research queue, and the votes to start the next
//! stop or a new expedition. campaign.rs has the rules, mid_belt.rs the
//! offers and their prices. This module takes the crew's requests, tells every
//! client how the campaign stands, and says when to save it.
//!
//! The Meridian coasts through the shop: the tugs stay in their berths,
//! nothing is around her, and no days pass. A stop starts when everyone at
//! work votes for it. During a stop the crew can still work the research
//! queue, have a spare stripped out when the stores hold none, and vote for a
//! new expedition from the bay.

use super::World;
use super::mission::Mission;
use super::outfit::{effects, tug_fit};
use super::window::{next_stop, tonnes};
use crate::game::burn_window::BurnWindow;
use crate::game::campaign::{
    Campaign, CampaignError, CrewSlot, Line, Lines, Phase, ResearchId, Spare, UpgradeId, refinery_share,
};
use crate::game::mid_belt;
use crate::game::saves::Save;
use crate::protocol::{
    Briefing, BriefingLine, BuyBlock, CampaignState, Catalogue, CrewVotes, DockPhase, LineAmount, MissionPhase,
    PlayerId, ResearchInfo, ResearchState, ServerMsg, SpareOffer, UpgradeInfo, UpgradeState,
};

/// The spares the shop deals in. The drive's superconductor isn't one: nothing
/// in today's game uses it up.
const SPARES: [Spare; 2] = [Spare::LaserCrystal, Spare::Electronics];

/// What the shop and the lab offer, for a client that has just joined.
pub fn catalogue() -> ServerMsg {
    let upgrade = |id: UpgradeId| {
        let info = id.info();
        UpgradeInfo {
            id,
            name: info.name.into(),
            summary: info.summary.into(),
            trade_off: info.trade_off.into(),
            requires: info.requires.to_vec(),
            research: info.research.to_vec(),
        }
    };
    let research = |id: ResearchId| {
        let info = id.info();
        ResearchInfo {
            id,
            name: info.name.into(),
            summary: info.summary.into(),
            trade_off: info.trade_off.into(),
            days: info.days,
            requires: info.requires.to_vec(),
            unlocks: mid_belt::UPGRADES.into_iter().filter(|u| u.info().research.contains(&id)).collect(),
        }
    };
    ServerMsg::Catalogue(Catalogue {
        upgrades: mid_belt::UPGRADES.into_iter().map(upgrade).collect(),
        research: mid_belt::RESEARCH.into_iter().map(research).collect(),
    })
}

/// The lines that hold anything, as the screens show them.
fn amounts(lines: Lines) -> Vec<LineAmount> {
    Line::ALL
        .into_iter()
        .filter(|&line| lines[line] > 0.0)
        .map(|line| LineAmount { line, amount: tonnes(line, lines[line]) })
        .collect()
}

impl World {
    /// The Meridian has left the belt behind: everything that waited for the
    /// leg is done, and the shop opens. An expedition that has ended starts
    /// over at its first stop instead.
    pub(super) fn open_shop(&mut self) {
        if self.campaign.phase() != Phase::Shop {
            self.start_stop();
            return;
        }
        self.clear_space();
        self.mission = Mission {
            phase: MissionPhase::Shop,
            departure: self.mission.departure.take(),
            ..Mission::new(BurnWindow::new(next_stop(&self.campaign, self.quota_scale)))
        };
        self.start_vote.clear();
        self.renew_vote.clear();
        self.berth_tugs();
        // The bay's work comes first, so whatever the shop shows is free to spend.
        self.overhaul();
        self.campaign_changed();
    }

    /// Counts the votes to start the next stop and to start a new expedition,
    /// by the departure board's rules, and acts on one that passes.
    pub(super) fn count_votes(&mut self, dt: f64) {
        let in_shop = self.mission.phase == MissionPhase::Shop;
        if !in_shop {
            self.start_vote.clear();
        }
        if !in_shop && !self.at_the_board() {
            // Votes are taken in the bay; a launch ends the round.
            self.renew_vote.clear();
        }
        let (crew, idle) = self.roll_call();
        let start = self.start_vote.step(dt, &crew, &idle);
        if self.renew_vote.step(dt, &crew, &idle) {
            self.renew_expedition();
        } else if start {
            self.start_stop();
        }
    }

    /// On station with every crewed tug docked: where the crew can vote.
    fn at_the_board(&self) -> bool {
        self.mission.on_station() && self.tugs_away().is_empty()
    }

    fn renew_expedition(&mut self) {
        self.renew_campaign();
        self.start_stop();
    }

    pub(super) fn crew_votes(&self) -> CrewVotes {
        CrewVotes {
            start: self.start_vote.votes(),
            new_expedition: self.renew_vote.votes(),
            count_held: self.start_vote.count_held().or(self.renew_vote.count_held()),
        }
    }

    /// Votes to start the next stop, or withdraws the vote. Returns whether
    /// anything changed.
    pub fn vote_start(&mut self, player: PlayerId, yes: bool) -> bool {
        self.touch(player);
        if !self.players.contains_key(&player) || (yes && self.mission.phase != MissionPhase::Shop) {
            return false;
        }
        if yes {
            self.renew_vote.vote(player, false);
        }
        self.start_vote.vote(player, yes)
    }

    /// Votes to give the expedition up for a new one, or withdraws the vote.
    /// Returns whether anything changed.
    pub fn vote_new_expedition(&mut self, player: PlayerId, yes: bool) -> bool {
        self.touch(player);
        let open = self.mission.phase == MissionPhase::Shop || self.at_the_board();
        if !self.players.contains_key(&player) || (yes && !open) {
            return false;
        }
        if yes {
            self.start_vote.vote(player, false);
            self.mission.window.vote_leave(player, false);
            self.mission.window.vote_wait(player, false, 0.0);
        }
        self.renew_vote.vote(player, yes)
    }

    /// Buys an upgrade from the banked stock and fits it to both tugs.
    pub fn buy_upgrade(&mut self, player: PlayerId, id: UpgradeId) -> Result<(), CampaignError> {
        let buyer = self.at_work(player)?;
        if !mid_belt::UPGRADES.contains(&id) {
            return Err(CampaignError::NotSold(id));
        }
        self.campaign.buy_at(id, mid_belt::price(id, self.quota_scale), buyer)?;
        self.campaign_changed();
        Ok(())
    }

    /// Has the Meridian's workshop strip a spare out of her own equipment. In
    /// the shop the bay fits it at once if a tug waits for one. At a stop the
    /// bay fits it in its turn, and the price goes on this stop's targets.
    pub fn buy_spare(&mut self, player: PlayerId, spare: Spare) -> Result<(), CampaignError> {
        self.at_work(player)?;
        let tug = &self.ships[&self.players[&player].ship];
        if self.mothership.dock_phase(tug) != DockPhase::Docked {
            return Err(CampaignError::WrongPhase);
        }
        let price = mid_belt::spare_price(spare, self.quota_scale);
        self.campaign.salvage(spare, price)?;
        if self.mission.on_station() {
            self.mission.window.owe(price);
        } else {
            self.overhaul();
        }
        self.campaign_changed();
        Ok(())
    }

    pub fn queue_research(&mut self, player: PlayerId, id: ResearchId) -> Result<(), CampaignError> {
        let by = self.at_work(player)?;
        if !mid_belt::RESEARCH.contains(&id) {
            return Err(CampaignError::NotTaught(id));
        }
        self.campaign.queue_research(id, by)?;
        self.campaign_changed();
        Ok(())
    }

    /// Moves a queued project to place `to`, 0 being the one worked now.
    pub fn move_research(&mut self, player: PlayerId, id: ResearchId, to: u32) -> Result<(), CampaignError> {
        self.at_work(player)?;
        self.campaign.move_research(id, to as usize)?;
        self.campaign_changed();
        Ok(())
    }

    pub fn unqueue_research(&mut self, player: PlayerId, id: ResearchId) -> Result<(), CampaignError> {
        self.at_work(player)?;
        self.campaign.unqueue_research(id)?;
        self.campaign_changed();
        Ok(())
    }

    /// Whether the crew can work the campaign: at a stop and in the shop. The
    /// campaign has left the stop as soon as the burn starts, but the shop
    /// opens only after the summary.
    fn open_for_requests(&self) -> bool {
        matches!(self.mission.phase, MissionPhase::OnStation | MissionPhase::Shop)
    }

    /// Notes that `player` is at the keys, and says which crew member they
    /// are. Refuses while the crew can ask for nothing.
    fn at_work(&mut self, player: PlayerId) -> Result<CrewSlot, CampaignError> {
        self.touch(player);
        if !self.open_for_requests() {
            return Err(CampaignError::WrongPhase);
        }
        self.players.get(&player).map(|p| CrewSlot(p.slot)).ok_or(CampaignError::WrongPhase)
    }

    /// Something in the campaign changed: every client hears of it and the
    /// expedition is saved. In the shop the tugs and the next stop's plan
    /// follow; at a stop they stay as the stop began.
    pub(super) fn campaign_changed(&mut self) {
        if self.mission.phase == MissionPhase::Shop {
            self.mission.window = BurnWindow::new(next_stop(&self.campaign, self.quota_scale));
            self.fit_out();
            for ship in self.ships.values_mut() {
                ship.fill_tanks();
            }
            self.lay_water_line(&next_stop(&self.campaign, self.quota_scale));
        }
        self.campaign_due = true;
        self.save_due = true;
    }

    /// How the campaign stands, once after each change.
    pub fn take_campaign(&mut self) -> Option<ServerMsg> {
        std::mem::take(&mut self.campaign_due).then(|| self.campaign_msg())
    }

    /// The expedition to save, once after each change.
    pub fn take_save(&mut self) -> Option<Save> {
        std::mem::take(&mut self.save_due).then(|| Save {
            // A stop's belt took its seed as the stop began.
            belt_seed: if self.campaign.phase() == Phase::Stage { self.seed.wrapping_sub(1) } else { self.seed },
            quota_scale: self.quota_scale,
            campaign: self.campaign.clone(),
        })
    }

    pub fn campaign_msg(&self) -> ServerMsg {
        let (campaign, scale) = (&self.campaign, self.quota_scale);
        let in_shop = self.mission.phase == MissionPhase::Shop;
        let ledger = campaign.ledger();
        ServerMsg::Campaign(Box::new(CampaignState {
            stop: ledger.history.len() as u32 + u32::from(in_shop),
            stock: if in_shop {
                let lines = self.mission.window.plan().lines().iter();
                lines.map(|&line| LineAmount { line, amount: tonnes(line, ledger.stock[line]) }).collect()
            } else {
                Vec::new()
            },
            spares: ledger.spares,
            upgrades: mid_belt::UPGRADES.into_iter().map(|id| self.upgrade_state(id)).collect(),
            spare_offers: SPARES
                .into_iter()
                .map(|spare| {
                    let price = mid_belt::spare_price(spare, scale);
                    let (panels_lost, refinery_lost) = self.debt_breaks(spare);
                    SpareOffer {
                        spare,
                        price: amounts(price),
                        owed: amounts(campaign.salvage_debt(price)),
                        panels_lost,
                        refinery_lost,
                        left: if self.open_for_requests() { campaign.salvage_left(spare) } else { 0 },
                    }
                })
                .collect(),
            research: mid_belt::RESEARCH.into_iter().map(|id| self.research_state(id)).collect(),
            queue: campaign.research_queue().iter().map(|order| order.research).collect(),
            fit: tug_fit(&campaign.loadout()),
            briefing: in_shop.then(|| self.briefing()),
        }))
    }

    /// What the crew would lose at once if the workshop stripped out a `spare`
    /// now, because what the stock can't cover is a gap: the radiator panels
    /// each tug flies without while nickel-iron is owed, and the share of the
    /// refinery's rate missing while platinum ore is.
    fn debt_breaks(&self, spare: Spare) -> (u32, f64) {
        let mut after = self.campaign.clone();
        if after.salvage(spare, mid_belt::spare_price(spare, self.quota_scale)).is_err() {
            return (0, 0.0);
        }
        let panels = |campaign: &Campaign| campaign.loadout().radiator_panels_down;
        let share = |campaign: &Campaign| refinery_share(campaign.ledger().gaps.pgm_ore);
        (panels(&after).saturating_sub(panels(&self.campaign)), share(&self.campaign) - share(&after))
    }

    fn upgrade_state(&self, id: UpgradeId) -> UpgradeState {
        let campaign = &self.campaign;
        let list = mid_belt::price(id, self.quota_scale);
        let cost = campaign.cost_at(list);
        let closed = self.mission.phase != MissionPhase::Shop;
        let owned = campaign.owns(id);
        let blocked = campaign.refusals(id, list).into_iter().filter_map(|refusal| match refusal {
            CampaignError::Requires(upgrade) => Some(BuyBlock::Upgrade { upgrade }),
            CampaignError::NeedsResearch(research) => Some(BuyBlock::Research { research }),
            // The stock is on the board during a stop, so it covers nothing yet.
            CampaignError::Short(line) if !closed => {
                Some(BuyBlock::Short { line, short: tonnes(line, cost.lines[line] - campaign.ledger().stock[line]) })
            }
            CampaignError::NoSpare(spare) => Some(BuyBlock::NoSpare { spare }),
            _ => None,
        });
        let (without, with) = campaign.compare_upgrade(id);
        UpgradeState {
            id,
            price: amounts(cost.lines),
            spares: cost.spares,
            effects: effects(&without, &with, self.quota_scale),
            bought_by: campaign.buyer(id),
            blocked: (closed && !owned).then_some(BuyBlock::Closed).into_iter().chain(blocked).collect(),
        }
    }

    fn research_state(&self, id: ResearchId) -> ResearchState {
        let campaign = &self.campaign;
        let (without, with) = campaign.compare_research(id);
        ResearchState {
            id,
            done_days: campaign.lab().progress(id),
            known: campaign.known(id),
            queued_by: campaign.queued_by(id),
            needs: match campaign.can_queue(id) {
                Err(CampaignError::NeedsResearch(missing)) => Some(missing),
                _ => None,
            },
            effects: effects(&without, &with, self.quota_scale),
        }
    }

    /// The next stop as the board would open on it.
    fn briefing(&self) -> Briefing {
        let window = &self.mission.window;
        let (plan, board) = (window.plan(), window.board());
        Briefing {
            stage: plan.stage.number(),
            name: plan.info().name.into(),
            window_days: plan.window_days,
            days_left: board.days_left,
            late_days: plan.arrival_offset_days.max(0.0),
            spread: board.spread,
            research_days: plan.next_leg_days - plan.arrival_offset_days,
            panels_down: plan.loadout.radiator_panels_down,
            refinery_lost: 1.0 - refinery_share(plan.owed.pgm_ore),
            lines: board
                .lines
                .iter()
                .map(|l| BriefingLine {
                    line: l.line,
                    floor: tonnes(l.line, l.floor),
                    target: tonnes(l.line, l.target),
                    owed: tonnes(l.line, plan.owed[l.line]),
                    held: tonnes(l.line, l.held),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::campaign::StageId;
    use crate::game::harvesters;
    use crate::game::maintenance::FaultKind;
    use crate::game::world::mining::scan_state;
    use crate::game::world::test_support::*;
    use crate::game::world::{World, WorldConfig};
    use crate::protocol::{Circuit, Resource};

    const CONFIG: WorldConfig = WorldConfig { seed: 1, quota_scale: 1.0 };

    /// Leaves the stop with `extra` t of nickel-iron and of ore over the
    /// targets, and a tenth as many kt of water, and steps to the shop.
    fn to_the_shop(world: &mut World, extra: f64) {
        for ship in world.ships.values_mut() {
            ship.dock = crate::game::world::docking::Dock::Docked;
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
    fn shop(extra: f64) -> World {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        to_the_shop(&mut world, extra);
        world
    }

    fn state(world: &World) -> CampaignState {
        let ServerMsg::Campaign(state) = world.campaign_msg() else { panic!("not the campaign") };
        *state
    }

    fn card(world: &World, id: UpgradeId) -> UpgradeState {
        state(world).upgrades.into_iter().find(|u| u.id == id).unwrap()
    }

    fn saved_and_loaded(world: &mut World) -> World {
        world.campaign_changed();
        let json = world.take_save().unwrap().to_json();
        World::resume(CONFIG, Save::from_json(&json).unwrap())
    }

    #[test]
    fn everything_on_offer_can_be_reached_and_shows_what_it_does() {
        for id in mid_belt::UPGRADES {
            assert!(id.info().requires.iter().all(|r| mid_belt::UPGRADES.contains(r)), "{id:?}");
            assert!(id.info().research.iter().all(|r| mid_belt::RESEARCH.contains(r)), "{id:?}");
        }
        let world = world();
        let state = state(&world);
        for upgrade in &state.upgrades {
            assert!(
                upgrade.effects.iter().any(|row| !row.cost),
                "{:?} gains nothing: {:?}",
                upgrade.id,
                upgrade.effects
            );
            assert!(!upgrade.price.is_empty() && upgrade.price.iter().all(|p| p.amount > 0.0));
        }
        let ServerMsg::Catalogue(catalogue) = catalogue() else { panic!("not the catalogue") };
        for (info, project) in catalogue.research.iter().zip(&state.research) {
            assert!(info.requires.iter().all(|r| mid_belt::RESEARCH.contains(r)));
            assert!(!info.unlocks.is_empty() || !project.effects.is_empty(), "{:?} does nothing", info.id);
        }
    }

    #[test]
    fn a_bought_upgrade_is_paid_from_the_stock_and_fitted_to_both_tugs() {
        let mut world = shop(60.0);
        let before = state(&world);
        assert_eq!((before.stop, before.fit.catch_speed), (2, 0.5));
        assert!(world.take_campaign().is_some() && world.take_campaign().is_none(), "sent once a change");
        let net = card(&world, UpgradeId::CatchNet);
        assert!(net.blocked.is_empty() && net.effects.iter().any(|row| row.from == "0.5" && row.to == "1.0 m/s"));

        world.buy_upgrade(P2, UpgradeId::CatchNet).unwrap();
        let after = state(&world);
        assert_eq!(after.fit.catch_speed, 1.0);
        assert!(world.ships.values().all(|s| s.outfit.catch_speed == 1.0 && s.outfit.dry_mass > 27.0));
        let iron = |s: &CampaignState| s.stock.iter().find(|l| l.line == Line::NickelIron).unwrap().amount;
        assert!((iron(&before) - iron(&after) - net.price[0].amount).abs() < 1e-9);
        assert_eq!(card(&world, UpgradeId::CatchNet).bought_by, Some(CrewSlot(1)), "P2 bought it");
        assert!(world.take_campaign().is_some());
        assert_eq!(world.buy_upgrade(P1, UpgradeId::CatchNet), Err(CampaignError::Owned(UpgradeId::CatchNet)));

        // The next stop flies it, and what is left of the stock is on the board.
        world.vote_start(P1, true);
        world.vote_start(P2, true);
        world.step(DT);
        assert!(world.mission.on_station());
        assert!((world.held().nickel_iron - iron(&after)).abs() < 1e-9);
        assert!(world.ships.values().all(|s| s.outfit.catch_speed == 1.0));
    }

    #[test]
    fn a_card_lists_every_reason_it_cant_be_bought() {
        let mut world = shop(0.0);
        let price = |id| mid_belt::price(id, 1.0).lines;
        assert_eq!(
            card(&world, UpgradeId::Cutter1000).blocked,
            [
                BuyBlock::Upgrade { upgrade: UpgradeId::Cutter400 },
                BuyBlock::Upgrade { upgrade: UpgradeId::HeatSink },
                BuyBlock::Research { research: ResearchId::Carbonyl },
                BuyBlock::Short { line: Line::NickelIron, short: price(UpgradeId::Cutter1000).nickel_iron },
                BuyBlock::Short { line: Line::PgmOre, short: price(UpgradeId::Cutter1000).pgm_ore },
            ]
        );
        let refused = world.buy_upgrade(P1, UpgradeId::Cutter1000);
        assert_eq!(refused, Err(CampaignError::Requires(UpgradeId::Cutter400)));
        assert_eq!(world.buy_upgrade(P1, UpgradeId::CatchNet), Err(CampaignError::Short(Line::NickelIron)));
        assert_eq!(
            world.buy_upgrade(P1, UpgradeId::VolatilesStill),
            Err(CampaignError::NotSold(UpgradeId::VolatilesStill)),
            "an upgrade nobody would notice isn't sold"
        );
        assert_eq!(world.buy_upgrade(P3, UpgradeId::CatchNet), Err(CampaignError::WrongPhase), "not in the crew");

        // At a stop the shop is shut, and the card says so once.
        fly_on(&mut world);
        assert_eq!(card(&world, UpgradeId::CatchNet).blocked, [BuyBlock::Closed]);
        assert_eq!(world.buy_upgrade(P1, UpgradeId::CatchNet), Err(CampaignError::WrongPhase));
    }

    #[test]
    fn the_next_stop_starts_when_everyone_at_work_agrees() {
        let mut world = shop(0.0);
        assert!(!world.vote_leave(P1, true) && world.propose_wait(P1, 2.0).is_none(), "the board is shut");
        assert!(world.vote_start(P1, true));
        steps(&mut world, 60.0);
        assert_eq!(world.mission.phase, MissionPhase::Shop, "P2 hasn't agreed");
        assert_eq!(world.crew_votes().start, [P1]);
        // P2 leaves the keys alone for two minutes, while P1 plays.
        for _ in 0..70 {
            world.touch(P1);
            steps(&mut world, 1.0);
        }
        assert!(world.mission.on_station(), "an idle player doesn't hold up the start");
    }

    #[test]
    fn a_player_who_joins_in_the_shop_lands_there_and_has_a_say() {
        let mut world = shop(0.0);
        world.vote_start(P1, true);
        assert!(world.add_player(P3).is_some());
        assert!(world.vote_start(P2, true));
        steps(&mut world, 1.0);
        assert_eq!(world.mission.phase, MissionPhase::Shop);
        assert!(world.vote_start(P3, true));
        world.step(DT);
        assert!(world.mission.on_station());
    }

    #[test]
    fn a_new_expedition_takes_the_whole_crews_vote() {
        let mut world = shop(60.0);
        world.buy_upgrade(P1, UpgradeId::CatchNet).unwrap();
        world.vote_start(P1, true);
        world.vote_new_expedition(P1, true);
        assert!(world.crew_votes().start.is_empty(), "one player can't ask for both");
        steps(&mut world, 1.0);
        assert!(world.campaign.owns(UpgradeId::CatchNet), "P2 hasn't agreed");
        world.vote_new_expedition(P2, true);
        world.step(DT);
        assert!(world.mission.on_station() && !world.campaign.owns(UpgradeId::CatchNet));
        assert_eq!((state(&world).stop, state(&world).fit.catch_speed), (1, 0.5));

        // At a stop the vote is taken in the bay only.
        steps(&mut world, 1.0);
        assert!(world.vote_new_expedition(P1, true));
        assert!(world.launch(P1));
        world.step(DT);
        assert!(world.crew_votes().new_expedition.is_empty(), "a launch ends the round");
        assert!(!world.vote_new_expedition(P1, true));
    }

    #[test]
    fn research_done_by_the_next_shop_changes_the_next_stop() {
        let mut world = world();
        world.add_player(P1);
        world.step(DT);
        let warned = |w: &World| w.mission_state().board.notes.iter().any(|n| n.label == "Research" && n.caution);
        assert!(warned(&world), "the board says nothing is being researched");
        assert_eq!(
            world.queue_research(P1, ResearchId::GlassFibre),
            Err(CampaignError::NotTaught(ResearchId::GlassFibre))
        );
        world.queue_research(P1, ResearchId::PulsedMode).unwrap();
        world.queue_research(P1, ResearchId::Machining).unwrap();
        world.move_research(P1, ResearchId::Machining, 0).unwrap();
        assert_eq!(state(&world).queue, [ResearchId::Machining, ResearchId::PulsedMode]);
        assert!(!warned(&world));

        // Machining takes 90 days, and a day waited counts twice.
        world.propose_wait(P1, 45.0).unwrap();
        world.step(DT);
        assert_eq!(world.mission.last_wait.as_ref().unwrap().researched, [ResearchId::Machining]);
        assert!(state(&world).research[0].known);
        world.unqueue_research(P1, ResearchId::PulsedMode).unwrap();
        world.queue_research(P1, ResearchId::PulsedMode).unwrap();
        world.step(DT);

        // The 135 days left of the leg aren't enough for the next project's 150.
        to_the_shop(&mut world, 0.0);
        assert!(world.mission.departure.as_ref().unwrap().researched.is_empty());
        let pulsed = state(&world).research.into_iter().find(|r| r.id == ResearchId::PulsedMode).unwrap();
        assert!((pulsed.done_days - 135.0).abs() < 0.1, "{pulsed:?}");
        assert!(!card(&world, UpgradeId::HeatSink).blocked.iter().any(|b| matches!(b, BuyBlock::Research { .. })));
    }

    #[test]
    fn drive_tuning_asks_less_water_and_shuts_the_window_sooner() {
        let mut world = shop(0.0);
        let before = state(&world).briefing.unwrap();
        let (_, with) = world.campaign.compare_research(ResearchId::DriveTuning);
        assert!(with.water_per_leg_scale < 1.0);
        world.campaign = {
            let mut json: serde_json::Value = serde_json::from_str(&world.campaign.to_json()).unwrap();
            let known = json["lab"]["known"].as_array_mut().unwrap();
            known.push(serde_json::json!({ "research": "driveTuning", "queuedBy": 0 }));
            crate::game::campaign::Campaign::from_json(&json.to_string()).unwrap()
        };
        world.campaign_changed();
        let after = state(&world).briefing.unwrap();
        assert!((after.lines[0].target / before.lines[0].target - 0.83).abs() < 1e-6);
        assert!((after.window_days / before.window_days - 0.9).abs() < 1e-9);
    }

    /// Burns out the laser circuit of P1's tug for good, in a crew with no
    /// electronics left.
    fn dead_laser(world: &mut World) {
        while world.campaign.use_spare(Spare::Electronics).is_ok() {}
        let burn = FaultKind::Short { circuit: Circuit::Laser, trips: 100 };
        ship_mut(world, P1).systems.inject(burn);
        fly_out(world, P1);
        ship_mut(world, P1).position.x = -1500.0;
        steps(world, 70.0);
        ship_mut(world, P1).dock = crate::game::world::docking::Dock::Docked;
        steps(world, 120.0);
        assert_eq!(ship(world, P1).effects.cutter_power, 0.0, "the laser is dead");
    }

    #[test]
    fn a_crew_with_no_spares_and_nothing_banked_gets_its_laser_back_in_the_shop() {
        let mut world = world();
        world.add_player(P1);
        world.step(DT);
        dead_laser(&mut world);
        to_the_shop(&mut world, 0.0);
        world.step(DT); // the bay lists what it couldn't do
        let notes = world.mission_state().board.notes;
        let held = notes.iter().find(|n| n.value == "repairs on hold").expect("a row for the damaged tug");
        assert!(held.caution && held.detail.contains("laser won't fire") && held.detail.contains("electronics"));
        let offer = state(&world).spare_offers[1].clone();
        assert_eq!(offer.spare, Spare::Electronics);
        assert!(offer.left > 0 && offer.owed[0].amount > 0.0, "{offer:?}");
        let panels = |w: &World| w.campaign.loadout().radiator_panels_down;
        assert_eq!((offer.panels_lost, panels(&world)), (1, 0), "a debt of nickel-iron costs a panel");
        assert_eq!(offer.refinery_lost, 0.25, "a debt of ore slows the refinery to 75%");
        let refinery = |w: &World| w.harvest.config().refinery_rate;
        assert_eq!((refinery(&world), state(&world).briefing.unwrap().refinery_lost), (0.7, 0.0));

        world.buy_spare(P1, Spare::Electronics).unwrap();
        assert_eq!(panels(&world), 1, "as the offer said");
        let next = &state(&world).spare_offers[1];
        assert_eq!((next.panels_lost, next.refinery_lost), (0, 0.0), "the next debt breaks nothing more");
        assert!((refinery(&world) - 0.7 * 0.75).abs() < 1e-9, "the drones' refinery follows at once");
        assert_eq!(state(&world).briefing.unwrap().refinery_lost, 0.25);
        assert_eq!(state(&world).spares.electronics, 0, "the bay fitted it at once");
        assert!(ship(&world, P1).effects.cutter_power > 0.0);
        let owed = state(&world).briefing.unwrap().lines[1].owed;
        assert!((owed - offer.owed[0].amount).abs() < 1e-9, "the next stop owes for it");
    }

    #[test]
    fn a_dead_laser_is_never_dead_for_good_at_a_stop_either() {
        let mut world = world();
        world.add_player(P1);
        world.step(DT);
        assert_eq!(world.buy_spare(P1, Spare::Electronics), Err(CampaignError::NoSpare(Spare::Electronics)));
        // However many the crew has had before.
        for _ in 0..8 {
            dead_laser(&mut world);
            let target = |w: &World| w.mission_state().board.lines[1].target;
            let (before, floor) = (target(&world), world.mission_state().board.lines[1].floor);
            let price = state(&world).spare_offers[1].price[0].amount;
            world.buy_spare(P1, Spare::Electronics).unwrap();
            steps(&mut world, 120.0);
            assert!(ship(&world, P1).effects.cutter_power > 0.0, "the bay fitted it");
            assert!((target(&world) - before - price).abs() < 1e-9, "the price is on this stop's target");
            assert_eq!(world.mission_state().board.lines[1].floor, floor, "a debt never raises a floor");
        }
        // The campaign settles what the board showed.
        let target = world.mission_state().board.lines[1].target;
        to_the_shop(&mut world, 0.0);
        let left = world.mission.departure.as_ref().unwrap().lines[1];
        assert!((left.target - target).abs() < 1e-9 && left.owed == 0.0, "{left:?}");
    }

    #[test]
    fn a_restart_in_the_shop_comes_back_to_the_shop() {
        let mut world = shop(60.0);
        world.buy_upgrade(P1, UpgradeId::CatchNet).unwrap();
        world.queue_research(P1, ResearchId::Machining).unwrap();
        let mut back = saved_and_loaded(&mut world);
        assert_eq!(back.mission.phase, MissionPhase::Shop);
        assert_eq!(state(&back), state(&world));
        assert!(back.ships.values().all(|s| s.outfit.catch_speed == 1.0));
        back.add_player(P1);
        back.vote_start(P1, true);
        back.step(DT);
        assert!(back.mission.on_station());
        assert_eq!(back.seed, 3, "the belt it would have had");
    }

    #[test]
    fn a_restart_during_a_stop_starts_that_stop_again() {
        let mut world = shop(60.0);
        world.buy_upgrade(P1, UpgradeId::CatchNet).unwrap();
        fly_on(&mut world);
        let (campaign, board) = (state(&world), world.mission_state().board);
        world.step(DT);
        let rocks: Vec<_> = world.rocks.parents().map(|(_, r)| r.position).collect();
        world.queue_research(P1, ResearchId::Machining).unwrap();
        world.queue_research(P1, ResearchId::PulsedMode).unwrap();
        world.bring_in(Lines { water: 1.0, ..Lines::ZERO });
        world.propose_wait(P1, 50.0);
        world.vote_wait(P2, true, 50.0);
        world.step(DT);
        assert!(world.campaign.known(ResearchId::Machining));
        while world.campaign.use_spare(Spare::Electronics).is_ok() {}
        world.buy_spare(P1, Spare::Electronics).unwrap();

        let mut back = saved_and_loaded(&mut world);
        assert!(back.mission.on_station());
        let again = back.mission_state().board;
        assert_eq!((again.day, &again.lines), (board.day, &board.lines), "the stop's own plan, from its first day");
        assert!(back.rocks.parents().map(|(_, r)| r.position).eq(rocks), "the same belt");
        let after = state(&back);
        assert_eq!((after.stop, after.spares, &after.upgrades), (campaign.stop, campaign.spares, &campaign.upgrades));
        assert_eq!(after.queue, [ResearchId::Machining, ResearchId::PulsedMode], "nothing researched counts twice");
        assert!(after.research.iter().all(|r| r.done_days == 0.0 && !r.known));

        // It goes on from there like any other stop.
        back.add_player(P1);
        to_the_shop(&mut back, 0.0);
        assert_eq!(state(&back).stop, campaign.stop + 1);
    }

    /// The Meridian's line of ice drones, as the crew sees it.
    fn drones(world: &World) -> (usize, bool, usize) {
        let harvest = &world.harvest;
        let resting = harvest.drones().iter().all(|d| d.phase == harvesters::DronePhase::Idle);
        (harvest.drones().len(), resting, harvest.sites().len())
    }

    /// Cracks the nearest ice face, with P1 flying and P2 at the cutter, and
    /// waits a day, so that the drones are out and carry ice.
    fn drones_at_work(world: &mut World) {
        let rock = nearest_rock(world, Resource::Ice);
        hold_still(world, rock);
        fly_out(world, P1);
        face_rock(world, P1, rock, 50.0);
        crack_face(world, P2, rock);
        ship_mut(world, P1).dock = crate::game::world::docking::Dock::Docked;
        steps(world, 1.0);
        world.propose_wait(P1, 1.0).unwrap();
        world.vote_wait(P2, true, 1.0);
        world.step(DT);
        assert!(world.mission.last_wait.is_some());
        assert!(world.harvest.drones().iter().any(|d| d.load > 0.0), "{:?}", world.harvest.drones());
        assert_eq!(drones(world), (world.harvest.drones().len(), false, 1));
    }

    #[test]
    fn the_burn_brings_in_the_drones_ice_and_leaves_the_faces_behind() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.step(DT);
        drones_at_work(&mut world);
        let ice = world.harvest.sites()[0].remaining;
        assert!(ice > 1.0, "most of the face is still loose");

        world.bring_in(Lines { water: 20.0, nickel_iron: 100.0, pgm_ore: 100.0, ..Lines::ZERO });
        world.step(DT);
        let (tanks, in_hand) = (world.harvest.water(), world.harvest.in_hand());
        assert!(in_hand > 0.0);
        world.vote_leave(P1, true);
        world.vote_leave(P2, true);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing);
        let line = world.mission.departure.as_ref().unwrap().lines[0];
        assert!((line.held - (tanks + in_hand) * 1000.0).abs() < 1.0, "every bag counts: {line:?}");

        // What the leg didn't need is in the stock, through a restart too.
        let banked = line.held - line.target;
        let back = saved_and_loaded(&mut world);
        assert!(step_until(&mut world, 60.0, |w| w.mission.phase == MissionPhase::Shop));
        for world in [&world, &back] {
            assert!((state(world).stock[0].amount - banked).abs() < 1e-6);
            assert!((world.harvest.water() * 1000.0 - banked - 3000.0).abs() < 1e-6, "with the reserve");
            assert_eq!(drones(world), (8, true, 0), "the next stop has faces of its own");
        }
    }

    #[test]
    fn a_wait_to_the_close_banks_the_water_the_board_promised() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.step(DT);
        world.propose_wait(P1, 58.0).unwrap();
        world.vote_wait(P2, true, 58.0);
        world.step(DT);
        // A face cracked this late still has drones out at the close.
        drones_at_work(&mut world);
        world.bring_in(Lines { water: 40.0, nickel_iron: 100.0, pgm_ore: 100.0, ..Lines::ZERO });
        world.step(DT);
        let promised = world.wait_previews(&world.project_harvest()).pop().unwrap();
        assert!(promised.forces_burn);
        world.propose_wait(P1, promised.days).unwrap();
        world.vote_wait(P2, true, promised.days);
        world.step(DT);
        let in_hand = world.harvest.in_hand() * 1000.0;
        assert!(in_hand > 10.0, "the drones are out: {in_hand} t");
        world.step(DT);
        let board = &promised.lines[0];
        let summary = world.mission.departure.as_ref().unwrap().lines[0];
        assert!((summary.held - board.held).abs() < 1.0, "{} t left with, {} t on the board", summary.held, board.held);
        assert!((summary.target - board.target).abs() < 1.0);
        assert!(step_until(&mut world, 60.0, |w| w.mission.phase == MissionPhase::Shop));
        let banked = state(&world).stock[0].amount;
        assert!((banked - (summary.held - summary.target)).abs() < 1e-6, "the shop has what the leg didn't need");
    }

    #[test]
    fn a_restart_at_a_stop_gives_back_its_ice_faces_and_every_drone() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.step(DT);
        world.queue_research(P1, ResearchId::Machining).unwrap();
        to_the_shop(&mut world, 60.0);
        world.buy_upgrade(P1, UpgradeId::DroneFlight).unwrap();
        assert_eq!(drones(&world), (12, true, 0), "the new drones lie in their cells at once");
        fly_on(&mut world);
        let tanks = world.harvest.water();
        let faces = |w: &World| w.rocks.parents().map(|(_, r)| r.faces_left()).sum::<u32>();
        let whole = faces(&world);

        drones_at_work(&mut world);
        assert_eq!(faces(&world), whole - 1);
        let mut back = saved_and_loaded(&mut world);
        assert_eq!((drones(&back), faces(&back)), ((12, true, 0), whole), "the stop starts again");
        assert!((back.harvest.water() - tanks).abs() < 1e-9, "with the water she arrived with");
        assert_eq!(back.mission_state().board.day, 0.0, "and every day of the window");
        // The crew can crack the same face again.
        back.add_player(P1);
        back.add_player(P2);
        back.step(DT);
        drones_at_work(&mut back);
    }

    #[test]
    fn the_cutters_panel_shows_the_reach_the_optics_card_promised() {
        let mut world = shop(60.0);
        let card = card(&world, UpgradeId::Optics);
        let reach = card.effects.iter().find(|row| row.label == "Nickel-iron cut from up to").unwrap();
        assert_eq!((reach.from.as_str(), reach.to.as_str(), reach.cost), ("43", "40 m", true));
        world.buy_upgrade(P1, UpgradeId::Optics).unwrap();
        fly_on(&mut world);

        let rock = nearest_rock(&world, Resource::Iron);
        hold_still(&mut world, rock);
        fly_out(&mut world, P1);
        face_rock(&mut world, P1, rock, 30.0);
        start_cut(&mut world, P2, rock);
        steps(&mut world, 1.0);
        let tug = ship(&world, P1);
        let scan = scan_state(tug.scan.as_ref().unwrap());
        let cutter = tug.cutter_state();
        for far in [scan.band[1], scan.blocks[0].band[1], cutter.band[1]] {
            assert_eq!(format!("{far:.0} m"), reach.to, "in flight");
        }
        assert!((cutter.power - 0.135).abs() < 1e-9, "the beam's power is the card's too");
    }

    #[test]
    fn a_restart_during_the_burn_comes_back_to_the_shop_and_one_after_the_end_starts_over() {
        let mut world = world();
        world.add_player(P1);
        world.bring_in(Lines { water: 20.0, nickel_iron: 200.0, pgm_ore: 200.0, ..Lines::ZERO });
        world.step(DT);
        world.vote_leave(P1, true);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing);
        let back = saved_and_loaded(&mut world);
        assert_eq!((back.mission.phase, state(&back).stop), (MissionPhase::Shop, 2));

        world = World::new(CONFIG);
        world.add_player(P1);
        world.step(DT);
        world.propose_wait(P1, 60.0);
        steps(&mut world, 1.0);
        assert!(matches!(world.campaign.phase(), Phase::Ended(_)), "a floor missed at the close");
        let back = saved_and_loaded(&mut world);
        assert!(back.mission.on_station());
        assert_eq!(back.campaign.ledger().history.len(), 1);
        assert_eq!(back.campaign.stage(), StageId::MidBelt);
    }

    #[test]
    fn a_saved_expedition_keeps_its_scale_and_a_new_one_takes_the_servers() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.1 });
        world.add_player(P1);
        world.step(DT);
        let small = world.mission_state().board.lines[1].target;
        let mut back = saved_and_loaded(&mut world);
        assert_eq!(back.mission_state().board.lines[1].target, small);
        back.add_player(P1);
        back.step(DT);
        back.vote_new_expedition(P1, true);
        back.step(DT);
        assert!((back.mission_state().board.lines[1].target - 10.0 * small).abs() < 1e-9);
    }

    #[test]
    fn an_expedition_that_missed_a_floor_gives_way_to_one_on_the_servers_scale() {
        let mut world = World::new(WorldConfig { seed: 1, quota_scale: 0.1 });
        world.add_player(P1);
        world.step(DT);
        let small = world.mission_state().board.lines[1].target;
        let mut back = saved_and_loaded(&mut world);
        back.add_player(P1);
        back.step(DT);
        // The window closes on empty stores.
        back.propose_wait(P1, 60.0).unwrap();
        steps(&mut back, 1.0);
        assert!(matches!(back.campaign.phase(), Phase::Ended(_)));
        assert!(step_until(&mut back, 60.0, |w| w.mission.on_station()), "the next expedition starts by itself");
        assert_eq!(back.campaign.ledger().history.len(), 1);
        assert!((back.mission_state().board.lines[1].target - 10.0 * small).abs() < 1e-9);
    }

    #[test]
    fn nothing_is_sold_or_stripped_until_the_shop_opens() {
        let mut world = world();
        world.add_player(P1);
        world.bring_in(Lines { water: 20.0, nickel_iron: 300.0, pgm_ore: 300.0, ..Lines::ZERO });
        world.step(DT);
        world.vote_leave(P1, true);
        world.step(DT);
        for phase in [MissionPhase::Departing, MissionPhase::Complete] {
            assert!(step_until(&mut world, 30.0, |w| w.mission.phase == phase));
            let before = world.campaign.clone();
            assert_eq!(world.buy_upgrade(P1, UpgradeId::CatchNet), Err(CampaignError::WrongPhase), "{phase:?}");
            assert_eq!(world.buy_spare(P1, Spare::Electronics), Err(CampaignError::WrongPhase), "{phase:?}");
            assert_eq!(world.queue_research(P1, ResearchId::Machining), Err(CampaignError::WrongPhase), "{phase:?}");
            assert_eq!(world.campaign, before);
            assert_eq!(card(&world, UpgradeId::CatchNet).blocked, [BuyBlock::Closed], "the card says so");
            assert!(state(&world).briefing.is_none() && state(&world).spare_offers.iter().all(|o| o.left == 0));
        }
        assert!(step_until(&mut world, 30.0, |w| w.mission.phase == MissionPhase::Shop));
        world.buy_upgrade(P1, UpgradeId::CatchNet).unwrap();
        world.buy_spare(P1, Spare::Electronics).unwrap();
        world.queue_research(P1, ResearchId::Machining).unwrap();
    }
}
