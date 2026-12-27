//! The burn window in the world: what the Meridian holds, the departure board
//! clients see, and what happens when the crew waits or the Meridian leaves.
//!
//! burn_window.rs counts the votes and keeps the day, campaign.rs settles what
//! a departure costs, and mid_belt.rs has the stop's numbers. This module joins
//! them to the tugs, the rocks and the Meridian's stores. Later systems plug in
//! at three places:
//!
//! - [`World::skip_time`] runs once when the crew waits. A system that lives
//!   through the skipped days (the drones and the refinery, the tugs'
//!   overhaul) has its step there, and whatever its step brings in or uses is
//!   in [`World::wait_brings`], which the crew's preview reads.
//! - [`World::board_notes`] lists the rows under the board's lines. A system
//!   adds a [`BoardNote`] of its own.
//! - [`World::departure_blocks`] lists reasons the Meridian can't leave. While
//!   a system gives one, nobody can vote to leave and the board says why.

use super::World;
use super::docking::Dock;
use super::harvest::forecast;
use crate::game::burn_window::{Event, Inputs, LineResult, Outcome, TONNES_PER_KILOTONNE};
use crate::game::campaign::{Campaign, DepartureReport, FailureChoice, Lines, Phase, ResearchId, StageId, StagePlan};
use crate::game::cutter::Material;
use crate::game::harvesters::{HarvestProjection, Limit, ProjectedDay};
use crate::game::mid_belt;
use crate::game::rocks::RockEvent;
use crate::protocol::{
    BoardLine, BoardNote, BoardState, CountedVote, CrewVotes, DepartureLine, DepartureState, DockPhase, Hold,
    LeaveReason, Line, MissionPhase, MissionState, PlayerId, Resource, ServerMsg, Standing, Tonnes, VoteCount,
    WaitChange, WaitLine, WaitPreview, WaitRecord,
};

/// The stop an expedition starts at, and goes round until the stops after it
/// are built. Stage 1 comes later, as the tutorial.
pub(super) const STOP: StageId = StageId::MidBelt;
/// How often docked crews get the outlook, s.
const OUTLOOK_INTERVAL: f64 = 1.0;

/// The days a wait skips.
struct TimeSkip {
    from_day: f64,
    days: f64,
    /// How wide the swarm is before and after.
    spread: [f64; 2],
}

/// An amount on a line as the board shows it: every line in tonnes.
pub(super) fn tonnes(line: Line, amount: f64) -> f64 {
    if line == Line::Water { amount * TONNES_PER_KILOTONNE } else { amount }
}

/// `t` as a note on the board shows it: to a tenth when there's little of it.
fn round_tonnes(t: f64) -> String {
    if t < 100.0 { format!("{t:.1}") } else { format!("{t:.0}") }
}

/// Standard tonnes in a block, on its line.
fn block_lines(resource: Resource, mass: f64, grade: f64) -> Lines {
    let mut load = Tonnes::default();
    load[resource] = Material::from(resource).standard_tonnes(mass, grade);
    load.into()
}

pub(super) fn new_expedition() -> Campaign {
    Campaign::starting_at(STOP)
}

/// Arrives at the next stop and starts it, from the shop.
pub(super) fn begin_stop(campaign: &mut Campaign, scale: f64) -> StagePlan {
    campaign.begin_stage_with(|plan| mid_belt::adjust(plan, scale)).expect("the shop is open")
}

/// The next stop as it would begin now, from the shop.
pub(super) fn next_stop(campaign: &Campaign, scale: f64) -> StagePlan {
    let mut plan = campaign.plan().expect("the shop is open");
    mid_belt::adjust(&mut plan, scale);
    plan
}

/// The projects `after` knows and `before` didn't, in the order they finished.
fn finished_since(before: &Campaign, after: &Campaign) -> Vec<ResearchId> {
    after.lab().known.iter().map(|order| order.research).filter(|&id| !before.known(id)).collect()
}

/// Leaves the stop `campaign` is at with `outcome`, and says what that cost.
/// Water short of the leg is borrowed from the radiation shield where one loan
/// covers it; otherwise the Meridian takes the long way round. (The crew
/// doesn't choose between them yet.)
fn settle(campaign: &mut Campaign, outcome: &Outcome) -> DepartureState {
    let before = campaign.clone();
    let report: DepartureReport = campaign.depart(outcome.departure()).expect("a stop under way can be left");
    let (mut shield_loan, mut late_days) = (0.0, 0.0);
    if campaign.phase() == Phase::Choosing {
        let choice = match (report.shield_loan, report.long_way_round) {
            (None, Some(offer)) => {
                (shield_loan, late_days) = (offer.loan, offer.late_days);
                FailureChoice::LongWayRound
            }
            (loan, _) => {
                shield_loan = loan.unwrap_or(0.0);
                FailureChoice::ShieldLoan
            }
        };
        campaign.choose(choice).expect("one of the two was offered");
    }
    let ended = report.ended.is_some();
    let owed = Lines { water: campaign.ledger().shield_loan, ..report.gaps };
    let line = |l: &LineResult| DepartureLine {
        line: l.line,
        floor: tonnes(l.line, l.floor),
        target: tonnes(l.line, l.target),
        held: tonnes(l.line, l.delivered),
        standing: l.standing,
        surplus: tonnes(l.line, report.surplus[l.line]),
        owed: if ended { 0.0 } else { tonnes(l.line, owed[l.line]) },
    };
    DepartureState {
        reason: outcome.reason,
        day: outcome.day,
        waited: campaign.ledger().history.last().map_or(0.0, |stop| stop.waited_days),
        lines: outcome.lines.iter().map(line).collect(),
        shield_loan: tonnes(Line::Water, shield_loan),
        late_days,
        ended,
        researched: finished_since(&before, campaign),
    }
}

impl World {
    /// Puts a wait of `days` on the board, as `player`'s vote for it. Returns
    /// the days it would run, or `None` if refused.
    pub fn propose_wait(&mut self, player: PlayerId, days: f64) -> Option<f64> {
        if !self.players.contains_key(&player) || !self.mission.on_station() {
            return None;
        }
        self.touch(player);
        let proposed = self.mission.window.propose_wait(player, days);
        if proposed.is_some() {
            self.renew_vote.vote(player, false);
        }
        proposed
    }

    /// Votes for the wait of `days` on the board, or withdraws. A voter whose
    /// wait is no longer the one on the board is told so. Returns whether
    /// anything changed.
    pub fn vote_wait(&mut self, player: PlayerId, yes: bool, days: f64) -> bool {
        self.touch(player);
        let open = self.players.contains_key(&player) && self.mission.on_station();
        let window = &mut self.mission.window;
        let changed = open && window.vote_wait(player, yes, days);
        if changed && yes {
            self.renew_vote.vote(player, false);
        } else if open
            && yes
            && let Some(now) = window.on_table()
            && now != days.min(window.days_left())
        {
            self.private.outbox.push((player, ServerMsg::WaitVoteRefused { days, now }));
        }
        changed
    }

    /// Votes to leave, or withdraws. Returns whether anything changed.
    pub fn vote_leave(&mut self, player: PlayerId, yes: bool) -> bool {
        self.touch(player);
        let open = self.players.contains_key(&player) && self.mission.on_station();
        let changed = open && self.mission.window.vote_leave(player, yes);
        if changed && yes {
            self.renew_vote.vote(player, false);
        }
        changed
    }

    /// What waiting and leaving would mean, about once a second while the
    /// board is open; `None` the rest of the time.
    pub fn outlook(&mut self) -> Option<ServerMsg> {
        if !self.mission.window.docked() || self.outlook_in > 0.0 {
            return None;
        }
        self.outlook_in = OUTLOOK_INTERVAL;
        // Settled on a copy of the campaign, exactly as a real departure is.
        let outcome = self.mission.window.outcome(LeaveReason::Voted, self.held() + self.on_the_way());
        let leave = settle(&mut self.campaign.clone(), &outcome);
        let harvest = self.project_harvest();
        Some(ServerMsg::Outlook { waits: self.wait_previews(&harvest), leave, harvest: forecast(&harvest) })
    }

    /// Steps the burn window and acts on what the crew or the calendar decided.
    /// The day stands still while nobody is connected.
    pub(super) fn work_window(&mut self, dt: f64) {
        self.outlook_in = if self.mission.window.docked() { (self.outlook_in - dt).max(0.0) } else { 0.0 };
        if self.players.is_empty() {
            return;
        }
        let (crew, idle) = self.roll_call();
        let input = Inputs {
            dt,
            held: self.held(),
            in_holds: self.on_the_way(),
            crew: &crew,
            idle: &idle,
            docked: self.tugs_away().is_empty(),
            blocked: !self.departure_blocks().is_empty(),
        };
        match self.mission.window.step(&input) {
            Some(Event::Waited { from_day, days }) => self.skip_time(from_day, days),
            Some(Event::Burn(outcome)) => self.leave(&outcome),
            None => {}
        }
    }

    /// The stop as clients see it: the board, the last wait and the departure.
    pub(super) fn mission_state(&self) -> MissionState {
        let m = &self.mission;
        let (board, votes) = (self.board_state(), self.crew_votes());
        MissionState {
            phase: m.phase,
            elapsed: m.elapsed,
            timer: m.timer,
            delivered: m.delivered,
            propellant_issued: m.propellant_issued,
            count: self.vote_count(&board, &votes),
            board,
            votes,
            last_wait: m.last_wait.clone(),
            departure: m.departure.clone(),
        }
    }

    /// The vote that is about to pass without an idle player, if one is.
    fn vote_count(&self, board: &BoardState, votes: &CrewVotes) -> Option<VoteCount> {
        let start = self.start_vote.count().map(|left| (CountedVote::Start, left));
        let renew = || self.renew_vote.count().map(|left| (CountedVote::NewExpedition, left));
        let (vote, seconds) = self.mission.window.count().or(start).or_else(renew)?;
        let voters = match vote {
            CountedVote::Leave => &board.leave_votes,
            CountedVote::Wait { .. } => &board.wait_votes,
            CountedVote::Start => &votes.start,
            CountedVote::NewExpedition => &votes.new_expedition,
        };
        let idle = self.roll_call().1.into_iter().filter(|p| !voters.contains(p)).collect();
        Some(VoteCount { vote, seconds, idle })
    }

    /// HOOK. Rows under the board's lines. A system adds its own here.
    fn board_notes(&self) -> Vec<BoardNote> {
        if self.mission.phase == MissionPhase::Shop {
            return self.repair_notes();
        }
        let mut notes = Vec::new();
        let mut note = |label: &str, value: String, detail: &str, caution: bool| {
            notes.push(BoardNote { label: label.into(), value, detail: detail.into(), caution });
        };
        let plan = self.mission.window.plan();
        let harvest = self.harvest.board();
        let faces = format!("{} cracked {}", harvest.faces, if harvest.faces == 1 { "face" } else { "faces" });
        let rate = format!("{} t a day", round_tonnes(harvest.supply * TONNES_PER_KILOTONNE));
        let work = format!("{faces}, about {:.0} days of ice", harvest.backlog_days.ceil());
        match harvest.limit {
            Limit::Off => {}
            Limit::Faces => note("Ice drones", "idle".into(), "no loose ice left: craze the faces of ice rocks", true),
            Limit::Refinery => note("Ice drones", rate, &work, false),
            Limit::Drones => note("Ice drones", rate, &format!("{work}; the trips are long"), false),
        }
        let adrift = self.rocks.blocks().filter(|(_, b)| b.towed_by.is_none()).count();
        if adrift > 0 {
            note("Blocks adrift", adrift.to_string(), "a wait brings them in; leaving abandons them", true);
        }
        for ship in self.ships.values().filter(|s| !s.is_crewed()) {
            if self.mothership.dock_phase(ship) == DockPhase::Out {
                let label = format!("Tug {}", ship.tug + 1);
                note(&label, "left in the belt".into(), "a wait or the burn reels it in", true);
            }
        }
        let loan = plan.owed.water * TONNES_PER_KILOTONNE;
        if loan > 0.0 {
            note("Shield loan", format!("{loan:.0} t"), "borrowed water, added to today's water target", false);
        }
        let to_learn = mid_belt::RESEARCH.into_iter().any(|id| !self.campaign.known(id));
        if to_learn && self.campaign.research_queue().is_empty() {
            note("Research", "nothing queued".into(), "waits and the leg ahead pass without research; press U", true);
        }
        notes.extend(self.repair_notes());
        notes
    }

    /// HOOK. Why the Meridian can't leave, in words for the crew. Nobody can
    /// vote to leave while a system lists a reason here; the window's close
    /// overrides them all.
    fn departure_blocks(&self) -> Vec<String> {
        Vec::new()
    }

    /// HOOK. What a wait adds to the stores, less what it uses, given the
    /// harvest at the end of it. The preview shows this and `skip_time`
    /// applies the same, so a system that gathers or spends during a wait
    /// changes both.
    fn wait_brings(&self, harvest: &ProjectedDay) -> Lines {
        let mut brings = self.in_holds();
        for (_, block) in self.rocks.blocks().filter(|(_, b)| b.towed_by.is_none()) {
            brings += block_lines(block.resource, block.mass, block.grade);
        }
        let top_up: f64 = self.ships.values().map(|s| (s.outfit.propellant_capacity - s.propellant).max(0.0)).sum();
        brings.water += harvest.water - self.harvest.water();
        brings.water -= self.propellant_water(top_up);
        brings.nickel_iron -= self.overhaul_bill().nickel_iron;
        brings
    }

    /// HOOK. Moves everything on by `days` at once. The order matters: tugs
    /// come in before anything reads the belt, and the belt moves last. The
    /// window has already moved its own day.
    ///
    /// The drones and the refinery work the belt as it was laid, spreading as
    /// they go. The tugs are overhauled while they lie docked.
    pub(super) fn skip_time(&mut self, from_day: f64, days: f64) {
        let window = &self.mission.window;
        let skip = TimeSkip { from_day, days, spread: [window.spread_on(from_day), window.spread_on(from_day + days)] };
        let before = self.held();

        self.stow_tugs();
        let repairs = self.overhaul();
        let window = &self.mission.window;
        self.harvest.advance(days, |t| window.spread_on(from_day + t));
        self.spread_belt(skip.spread[1]);
        // The tugs fill up last, from everything the days brought in.
        let mut top_up = 0.0;
        for ship in self.ships.values_mut() {
            top_up += ship.fill_tanks();
        }
        let water = self.harvest.water();
        self.issue_propellant(top_up);
        let used = Lines { water: water - self.harvest.water(), nickel_iron: repairs.nickel_iron, ..Lines::ZERO };
        let researched = self.campaign.research_days(skip.days).expect("a stop is under way");
        self.campaign_changed();

        let (after, plan) = (self.held(), self.mission.window.plan());
        let rise = |line| plan.target(line, skip.from_day + skip.days) - plan.target(line, skip.from_day);
        let change = |&line: &Line| WaitChange {
            line,
            gained: tonnes(line, after[line] - before[line]),
            used: tonnes(line, used[line]),
            target_rise: tonnes(line, rise(line)),
        };
        self.mission.last_wait = Some(WaitRecord {
            tick: self.tick,
            from_day: skip.from_day,
            days: skip.days,
            spread: skip.spread,
            lines: plan.lines().iter().map(change).collect(),
            researched,
        });
        self.outlook_in = 0.0;
    }

    /// Lays the belt out for the swarm grown to the spread `to`. The Meridian
    /// drifts with the debris around her, so she stays put and everything
    /// else moves out from her, cracked faces with their rocks. Drones bring
    /// in the blocks adrift.
    pub(super) fn spread_belt(&mut self, to: f64) {
        let (from, fixed) = (self.harvest.laid_spread(), self.mothership.position);
        for event in self.rocks.relay(from, to, fixed) {
            if let RockEvent::Recovered(b) = event {
                self.bring_in(block_lines(b.resource, b.mass, b.grade));
            }
        }
        let rocks = &self.rocks;
        self.harvest.relay(to, |site| {
            rocks.parent(site.rock).map_or(site.position, |rock| rock.position + rock.orientation() * site.frame.at)
        });
        for landmark in &mut self.landmarks {
            landmark.position = fixed + (landmark.position - fixed) * (to / from);
        }
        self.drop_scans();
        self.field_reset = true;
    }

    /// Docks every tug, flying or not, and empties its hold into the stores.
    fn stow_tugs(&mut self) {
        for ship in self.ships.values_mut() {
            ship.dock = Dock::Docked;
            ship.stop_cutting();
            self.harvest.deposit(Lines::from(ship.haul).water);
            for r in Resource::ALL {
                ship.delivered[r] += ship.haul[r];
                ship.unloaded[r] += ship.haul[r];
                self.mission.delivered[r] += ship.haul[r];
            }
            ship.cargo = Tonnes::default();
            ship.deck.clear();
            ship.haul = Tonnes::default();
        }
        self.report_deliveries();
    }

    /// The burn: every tug and drone is called in with what it carries, and
    /// the campaign settles what the departure costs. Loose ice still on the
    /// faces is left behind.
    fn leave(&mut self, outcome: &Outcome) {
        self.stow_tugs();
        self.harvest.recall();
        self.mission.departure = Some(settle(&mut self.campaign, outcome));
        self.campaign.visit(STOP);
        self.campaign_changed();
        self.start_departure();
    }

    /// Everyone connected, and those of them who are idle.
    pub(super) fn roll_call(&self) -> (Vec<PlayerId>, Vec<PlayerId>) {
        let idle = self.players.iter().filter(|(_, p)| p.is_idle()).map(|(&id, _)| id).collect();
        (self.players.keys().copied().collect(), idle)
    }

    /// Water the tugs' propellant takes out of the tanks, kt. `QUOTA_SCALE`
    /// scales it like the rest of the water line, so a quick game keeps the
    /// same shape.
    fn propellant_water(&self, propellant: f64) -> f64 {
        propellant * self.quota_scale / TONNES_PER_KILOTONNE
    }

    /// Pumps `propellant` tonnes into the tugs, out of the tanks. Tugs always
    /// get propellant, so water can run out but never go below nothing.
    pub(super) fn issue_propellant(&mut self, propellant: f64) {
        self.mission.propellant_issued += propellant;
        self.harvest.draw(self.propellant_water(propellant));
    }

    /// Adds `lines` to the Meridian's stores: water to the tanks, the rest to
    /// what this stop has brought in.
    pub(super) fn bring_in(&mut self, lines: Lines) {
        self.harvest.deposit(lines.water);
        self.mission.brought_in += Lines { water: 0.0, ..lines };
    }

    /// What the Meridian holds on each line. The water is what's in the
    /// harvest's tanks, which hauled ice goes into and propellant comes out of.
    pub(super) fn held(&self) -> Lines {
        let m = &self.mission;
        let mut stores = m.window.plan().carried + Lines::from(m.delivered) + m.brought_in;
        stores.nickel_iron -= m.repair_iron;
        Lines { water: self.harvest.water(), ..stores }
    }

    /// What the burn still brings in: the tugs' holds, and the ice the drones
    /// and the refinery have in hand.
    fn on_the_way(&self) -> Lines {
        let mut lines = self.in_holds();
        lines.water += self.harvest.in_hand();
        lines
    }

    /// What is in the tugs' holds, crewed or not.
    fn in_holds(&self) -> Lines {
        self.ships.values().fold(Lines::ZERO, |sum, ship| sum + Lines::from(ship.haul))
    }

    /// The crewed tugs not in their berths, which close both votes.
    pub(super) fn tugs_away(&self) -> Vec<Hold> {
        let away = self.ships.iter().filter(|(_, s)| s.is_crewed() && !matches!(s.dock, Dock::Docked));
        away.map(|(&ship, _)| Hold::TugAway { ship }).collect()
    }

    fn board_state(&self) -> BoardState {
        let window = &self.mission.window;
        let board = window.board();
        let (mut wait_holds, mut leave_holds) = (Vec::new(), Vec::new());
        if self.mission.phase == MissionPhase::OnStation {
            wait_holds = self.tugs_away();
            leave_holds = wait_holds.clone();
            if !window.plan().waits {
                wait_holds.insert(0, Hold::NoWaiting);
            }
            for l in board.lines.iter().filter(|l| l.standing == Standing::BelowFloor) {
                leave_holds.push(Hold::BelowFloor { line: l.line, short: tonnes(l.line, l.floor - l.held) });
            }
            leave_holds.extend(self.departure_blocks().into_iter().map(|reason| Hold::System { reason }));
        }
        BoardState {
            stage: window.plan().stage.number(),
            day: board.day,
            days_left: board.days_left,
            spread: board.spread,
            lines: board
                .lines
                .iter()
                .map(|l| BoardLine {
                    line: l.line,
                    floor: tonnes(l.line, l.floor),
                    target: tonnes(l.line, l.target),
                    held: tonnes(l.line, l.held),
                    target_per_day: tonnes(l.line, l.target_per_day),
                    standing: l.standing,
                })
                .collect(),
            notes: self.board_notes(),
            longest_wait: board.longest_wait,
            wait: board.wait,
            wait_votes: board.wait_votes,
            leave_votes: board.leave_votes,
            wait_holds,
            leave_holds,
            count_held: board.count_held,
        }
    }

    /// One preview for each whole number of days the window allows, then the
    /// wait that reaches the close.
    pub(super) fn wait_previews(&self, harvest: &HarvestProjection) -> Vec<WaitPreview> {
        let longest = self.mission.window.longest_wait();
        let whole = (1..).map(f64::from).take_while(|&days| days < longest);
        whole.chain([longest]).map(|days| self.preview_wait(days, harvest)).collect()
    }

    fn preview_wait(&self, days: f64, harvest: &HarvestProjection) -> WaitPreview {
        let preview = self.mission.window.preview_wait(days);
        let harvest = harvest.after(preview.days);
        let mut held = (self.held() + self.wait_brings(harvest)).positive();
        if preview.forces_burn {
            // The burn straight after the wait calls the drones in with their bags.
            held.water += harvest.in_hand;
        }
        WaitPreview {
            days: preview.days,
            days_left: preview.days_left,
            spread: preview.spread,
            lines: preview
                .lines
                .iter()
                .map(|l| WaitLine {
                    line: l.line,
                    floor: tonnes(l.line, l.floor),
                    target: tonnes(l.line, l.target),
                    held: tonnes(l.line, held[l.line]),
                })
                .collect(),
            forces_burn: preview.forces_burn,
            researched: self.campaign.preview_research(preview.days),
            faces: harvest.delivered.iter().map(|&kt| (tonnes(Line::Water, kt) * 10.0).round() / 10.0).collect(),
        }
    }

    /// Forgets every tug's scan: the faces scanned have moved.
    pub(super) fn drop_scans(&mut self) {
        for (&id, ship) in &mut self.ships {
            ship.stop_cutting();
            ship.scan = None;
            ship.beam_on = false;
            ship.blocked = None;
            ship.spot = None;
            self.scans_changed.insert(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::game::maintenance::FaultKind;
    use crate::game::world::WorldConfig;
    use crate::game::world::ship::PROPELLANT_CAPACITY;
    use crate::game::world::test_support::*;
    use crate::protocol::Seat;

    /// Fills every line to `share` of the way from nothing (0) to its target (1).
    fn stock(world: &mut World, share: f64) {
        let (window, held) = (&world.mission.window, world.held());
        let mut brought = Lines::ZERO;
        for &line in window.plan().lines() {
            brought[line] = (window.plan().target(line, window.day()) * share - held[line]).max(0.0);
        }
        world.bring_in(brought);
    }

    /// P1 and P2 aboard one docked tug, a tick into the stop.
    fn pair() -> World {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.step(DT);
        world
    }

    fn held(world: &World, line: Line) -> f64 {
        world.board_state().lines.iter().find(|l| l.line == line).unwrap().held
    }

    #[test]
    fn a_wait_does_what_its_preview_said() {
        let mut world = world();
        two_solo_tugs(&mut world);
        // P2 leaves a loaded tug in the belt, a block is adrift, and P1's tug
        // is docked half unloaded with its tanks low.
        ship_mut(&mut world, P2).position = DVec3::new(-1500.0, 0.0, 0.0);
        load(&mut world, P2, Tonnes { ice: 0.0, iron: 31.0, platinum: 0.0 });
        world.remove_player(P2);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        cut_block(&mut world, P1, rock);
        crack_face(&mut world, P1, rock);
        load(&mut world, P1, Tonnes { ice: 40.0, iron: 0.0, platinum: 12.0 });
        ship_mut(&mut world, P1).propellant = 2.0;
        ship_mut(&mut world, P1).dock = Dock::Docked;
        world.step(DT);
        assert!(world.board_state().notes.iter().any(|n| n.label == "Blocks adrift" && n.value == "1"));
        assert!(world.board_state().notes.iter().any(|n| n.label == "Tug 2"));

        let before = world.board_state();
        world.propose_wait(P1, 12.0).unwrap();
        let preview = world.preview_wait(12.0, &world.project_harvest());
        assert!((3_500.0..4_700.0).contains(&preview.faces[0]), "the drones empty the face: {:?}", preview.faces);
        world.step(DT);

        let after = world.board_state();
        assert!((after.day - before.day - 12.0).abs() < 1e-5);
        assert!((after.spread - preview.spread).abs() < 1e-6 && (after.days_left - preview.days_left).abs() < 1e-5);
        world.step(DT); // the board shows what the last step held
        for (line, promised) in world.board_state().lines.iter().zip(&preview.lines) {
            assert_eq!(line.line, promised.line);
            assert!((line.held - promised.held).abs() < 1e-3, "{line:?} against {promised:?}");
            assert!((line.target - promised.target).abs() < 1e-3, "{line:?} against {promised:?}");
        }
        let record = world.mission.last_wait.clone().unwrap();
        for (change, was) in record.lines.iter().zip(&before.lines) {
            // The hold unloaded for one more tick before the wait: a tonne or so.
            assert!((was.held + change.gained - held(&world, was.line)).abs() < 1.5, "{change:?}");
        }
        assert!(world.ships.values().all(|s| matches!(s.dock, Dock::Docked) && s.cargo.total() == 0.0));
        assert_eq!(world.rocks.blocks().count(), 0, "the drones brought the block in");
    }

    #[test]
    fn a_wait_widens_the_belt_around_the_meridian() {
        let mut world = pair();
        world.take_field_reset();
        let rocks: Vec<_> = world.rocks.parents().map(|(id, r)| (id, r.position)).collect();
        let piles: Vec<_> = world.landmarks.iter().map(|l| l.position).collect();
        let tug = ship(&world, P1).position;
        world.propose_wait(P1, 30.0);
        world.vote_wait(P2, true, 30.0);
        world.step(DT);

        let scale = world.mission.window.spread();
        assert!((scale - 1.85).abs() < 1e-4);
        for (id, was) in rocks {
            assert!(world.rocks.parent(id).unwrap().position.distance(was * scale) < 1e-2);
        }
        for (now, was) in world.landmarks.iter().zip(piles) {
            assert!(now.position.distance(was * scale) < 1e-2);
        }
        assert_eq!((world.mothership.position, ship(&world, P1).position), (DVec3::ZERO, tug), "nothing aboard moves");
        assert!(world.take_field_reset(), "clients get the new field");
        assert_eq!(world.campaign.ledger().history.last().unwrap().waited_days, 30.0, "and the lab its days");
    }

    #[test]
    fn a_wait_runs_only_when_everyone_wants_it() {
        let mut world = pair();
        world.propose_wait(P1, 5.0);
        steps(&mut world, 1.0);
        assert_eq!((world.board_state().wait, world.board_state().wait_votes), (Some(5.0), vec![P1]));
        stock(&mut world, 1.0);
        world.step(DT);
        assert!(world.vote_leave(P2, true));
        steps(&mut world, 1.0);
        let board = world.board_state();
        assert_eq!((board.wait_votes, board.leave_votes), (vec![P1], vec![P2]), "they disagree and stay");
        assert_eq!(world.mission.phase, MissionPhase::OnStation);
        world.vote_wait(P2, true, 5.0);
        world.step(DT);
        assert!((world.board_state().day - 5.0).abs() < 1e-3, "P2 came round");
        assert!(world.board_state().wait.is_none() && world.board_state().leave_votes.is_empty());
    }

    #[test]
    fn a_vote_counts_only_for_the_wait_its_voter_saw() {
        let mut world = pair();
        world.propose_wait(P1, 5.0);
        world.step(DT);
        let seen = world.board_state().wait.unwrap();
        // P1's change reaches the server ahead of P2's vote for the five days.
        world.propose_wait(P1, 40.0);
        assert!(!world.vote_wait(P2, true, seen));
        steps(&mut world, 1.0);
        let board = world.board_state();
        assert!(board.day < 0.01, "no days pass on a vote for another wait");
        assert_eq!((board.wait, board.wait_votes), (Some(40.0), vec![P1]));
        let refused = ServerMsg::WaitVoteRefused { days: 5.0, now: 40.0 };
        assert_eq!(world.take_private().iter().filter(|m| **m == (P2, refused.clone())).count(), 1, "P2 is told");

        assert!(world.vote_wait(P2, true, 40.0));
        world.step(DT);
        assert!((world.board_state().day - 40.0).abs() < 0.01);
    }

    /// The close comes nearer between the board P2 reads and the vote P2 sends.
    #[test]
    fn a_vote_for_the_wait_to_the_close_counts_though_the_days_left_run_down() {
        let mut world = pair();
        world.propose_wait(P1, 100.0);
        world.step(DT);
        let seen = world.board_state().wait.unwrap();
        steps(&mut world, 5.0);
        assert!(world.board_state().wait.unwrap() < seen);
        assert!(world.vote_wait(P2, true, seen));
        assert!(world.take_private().iter().all(|(_, m)| !matches!(m, ServerMsg::WaitVoteRefused { .. })));
    }

    #[test]
    fn a_player_idle_for_two_minutes_no_longer_holds_up_a_vote() {
        let mut world = pair();
        // Nobody touches anything for a minute, then P1 asks for a wait.
        steps(&mut world, 60.0);
        world.propose_wait(P1, 5.0);
        steps(&mut world, 55.0);
        assert!(world.board_state().day < 0.01, "P2 may only be thinking it over");
        steps(&mut world, 10.0);
        assert!(world.board_state().day < 0.01, "P2 has been away for two minutes, and the vote counts down");
        let count = world.mission_state().count.unwrap();
        assert_eq!((count.vote, count.idle), (CountedVote::Wait { days: 5.0 }, vec![P2]));
        assert!((count.seconds - 5.0).abs() < 0.1, "{} s left", count.seconds);
        steps(&mut world, 5.1);
        assert!((world.board_state().day - 5.0).abs() < 0.01);
        assert_eq!(world.mission_state().count, None);

        // Back at the keys, P2 has a say again.
        world.touch(P2);
        world.propose_wait(P1, 5.0);
        steps(&mut world, 60.0);
        assert!(world.board_state().day < 5.01, "P2 is back and hasn't agreed");
    }

    #[test]
    fn anything_an_idle_player_does_stops_a_vote_that_counts_down_without_them() {
        let mut world = pair();
        stock(&mut world, 1.0);
        world.step(DT);
        steps(&mut world, 118.0);
        world.vote_leave(P1, true);
        steps(&mut world, 11.0);
        let count = world.mission_state().count.unwrap();
        assert_eq!((count.vote, count.idle), (CountedVote::Leave, vec![P2]));
        assert!(count.seconds < 1.5 && world.mission.on_station(), "{} s left", count.seconds);
        world.touch(P2);
        steps(&mut world, 60.0);
        assert!(world.mission.on_station() && world.mission_state().count.is_none(), "P2 is back and has a say");
        world.vote_leave(P2, true);
        world.step(DT);
        assert_eq!(world.mission.phase, MissionPhase::Departing, "a vote that everyone answered passes at once");
    }

    #[test]
    fn a_wait_says_how_much_of_each_line_the_tugs_used() {
        let mut world = pair();
        world.propose_wait(P1, 1.0).unwrap();
        world.vote_wait(P2, true, 1.0);
        // The tanks take 0.2 t in the tick before the days pass.
        ship_mut(&mut world, P1).propellant = 17.4;
        ship_mut(&mut world, P1).dock = Dock::Docked;
        world.step(DT);
        let wait = world.mission.last_wait.clone().unwrap();
        let water = &wait.lines[0];
        assert!((water.used - 0.4).abs() < 1e-6, "{water:?}");
        assert!((water.gained + water.used).abs() < 1e-6, "no ice came in, so the water fell by just that: {water:?}");
        assert_eq!(wait.lines[1].used, 0.0);

        // Heavy work takes parts and iron.
        world.bring_in(Lines { nickel_iron: 50.0, ..Lines::ZERO });
        ship_mut(&mut world, P1).systems.inject(FaultKind::PumpWear);
        world.step(DT);
        world.propose_wait(P1, 1.0).unwrap();
        world.vote_wait(P2, true, 1.0);
        world.step(DT);
        let iron = world.mission.last_wait.as_ref().unwrap().lines[1];
        assert!(iron.used > 1.0 && (iron.gained + iron.used).abs() < 1e-6, "{iron:?}");
    }

    #[test]
    fn a_tug_that_is_out_closes_both_votes_and_the_board_names_it() {
        let mut world = world();
        two_solo_tugs(&mut world);
        ship_mut(&mut world, P1).dock = Dock::Docked;
        stock(&mut world, 1.0);
        world.step(DT);
        let out = Hold::TugAway { ship: tug_of(&world, P2) };
        assert_eq!((world.board_state().wait_holds, world.board_state().leave_holds), (vec![out.clone()], vec![out]));
        assert_eq!(world.propose_wait(P1, 5.0), None);
        assert!(!world.vote_leave(P1, true));
        assert!(world.outlook().is_none());

        ship_mut(&mut world, P2).dock = Dock::Docked;
        world.step(DT);
        assert!(world.board_state().wait_holds.is_empty() && world.board_state().leave_holds.is_empty());
        assert!(world.propose_wait(P1, 5.0).is_some());
        assert_eq!(world.propose_wait(P3, 5.0), None, "a stranger has no vote");
        assert!(!world.vote_leave(P3, true) && !world.vote_wait(P3, true, 5.0));
    }

    #[test]
    fn the_board_says_how_far_short_each_floor_is() {
        let mut world = pair();
        let holds = world.board_state().leave_holds;
        assert_eq!(holds.len(), 3);
        let Hold::BelowFloor { line: Line::Water, short } = holds[0] else { panic!("{holds:?}") };
        assert!((short - 6_600.0).abs() < 1e-6, "3,000 t aboard of the 9,600 t floor");
        assert!(!world.vote_leave(P1, true));
        stock(&mut world, 0.61);
        world.step(DT);
        assert!(world.board_state().leave_holds.is_empty() && world.vote_leave(P1, true));
    }

    #[test]
    fn a_launch_ends_a_vote() {
        let mut world = pair();
        world.propose_wait(P2, 9.0);
        assert!(world.launch(P1));
        world.step(DT);
        assert_eq!((world.board_state().wait, world.board_state().wait_votes), (None, vec![]));
        assert!(!world.vote_wait(P1, true, 9.0), "a vote that was on its way when the tug left counts for nothing");
        steps(&mut world, 1.0);
        assert!(world.board_state().day < 0.01);
    }

    #[test]
    fn a_dropped_player_is_asked_again_when_they_come_back() {
        let mut world = pair();
        world.propose_wait(P1, 9.0);
        world.remove_player(P2);
        steps(&mut world, 2.0);
        assert!(world.board_state().day < 0.01 && world.board_state().count_held.is_some(), "the count waits for P2");
        world.add_player(P3); // the same person on a new connection
        steps(&mut world, 20.0);
        assert!(world.board_state().day < 0.01, "and P3 hasn't agreed");
        world.vote_wait(P3, true, 9.0);
        world.step(DT);
        assert!(world.board_state().day > 8.9);
    }

    #[test]
    fn a_player_who_joins_during_a_vote_has_a_say() {
        let mut world = pair();
        world.propose_wait(P1, 9.0);
        world.add_player(P3);
        world.vote_wait(P2, true, 9.0);
        steps(&mut world, 1.0);
        assert_eq!(
            (world.board_state().wait, world.board_state().wait_votes.len()),
            (Some(9.0), 2),
            "P3 is docked too"
        );
        world.vote_wait(P3, true, 9.0);
        world.step(DT);
        assert!(world.board_state().day > 8.9);
    }

    #[test]
    fn a_player_who_joins_a_tug_left_in_the_belt_has_to_bring_it_home_first() {
        let mut world = world();
        two_solo_tugs(&mut world);
        ship_mut(&mut world, P1).dock = Dock::Docked;
        ship_mut(&mut world, P2).position = DVec3::new(-1500.0, 0.0, 0.0);
        let left = tug_of(&world, P2);
        world.remove_player(P2);
        world.add_player(P3); // takes the seat beside P1
        world.step(DT);
        assert!(world.board_state().wait_holds.is_empty(), "an empty tug doesn't close the votes");
        world.propose_wait(P1, 9.0);
        world.add_player(P4); // takes the tug left out
        world.step(DT);
        assert_eq!(world.board_state().wait_holds, [Hold::TugAway { ship: left }]);
        assert_eq!(world.board_state().wait, None);
    }

    #[test]
    fn changing_seats_and_tugs_keeps_a_players_vote() {
        let mut world = pair();
        world.propose_wait(P1, 9.0);
        let other = other_tug(&world, P1);
        assert!(world.take_seat(P1, other, Seat::Pilot));
        world.step(DT);
        assert_eq!(world.board_state().wait_votes, [P1]);
        world.vote_wait(P2, true, 9.0);
        world.step(DT);
        assert!(world.board_state().day > 8.9);
    }

    #[test]
    fn propellant_comes_out_of_the_water_line_and_never_runs_out() {
        let mut world = pair();
        ship_mut(&mut world, P1).propellant = 8.0;
        steps(&mut world, 3.0);
        assert!((held(&world, Line::Water) - 2_990.0).abs() < 1e-6);
        world.harvest.draw(2.985);
        ship_mut(&mut world, P1).propellant = 8.0;
        steps(&mut world, 3.0);
        assert_eq!(held(&world, Line::Water), 0.0);
        assert_eq!(ship(&world, P1).propellant, PROPELLANT_CAPACITY, "nobody is stranded");
    }

    #[test]
    fn hauled_ice_counts_as_water() {
        let mut world = pair();
        load(&mut world, P1, Tonnes { ice: 25.0, iron: 10.0, platinum: 5.0 });
        steps(&mut world, 3.0);
        assert!((held(&world, Line::Water) - 3_025.0).abs() < 1e-6);
        assert!((held(&world, Line::NickelIron) - 10.0).abs() < 1e-9);
        assert!((held(&world, Line::PgmOre) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn docked_crews_get_the_outlook_about_once_a_second() {
        let mut world = pair();
        let ServerMsg::Outlook { waits, .. } = world.outlook().unwrap() else { panic!("not an outlook") };
        assert_eq!(waits.len(), 60, "59 whole days and the close");
        assert!(waits.windows(2).all(|w| w[0].days < w[1].days && w[0].spread < w[1].spread));
        assert!(waits[59].forces_burn && !waits[58].forces_burn);
        let sent = (0..100).filter(|_| {
            world.step(DT);
            world.outlook().is_some()
        });
        assert_eq!(sent.count(), 3);
        world.launch(P1);
        world.step(DT);
        assert!(world.outlook().is_none());
    }

    #[test]
    fn leaving_below_a_target_borrows_water_and_leaves_metal_owed() {
        let mut world = pair();
        stock(&mut world, 0.75);
        world.step(DT);
        world.outlook_in = 0.0;
        let ServerMsg::Outlook { leave: promised, .. } = world.outlook().unwrap() else { panic!("not an outlook") };
        assert_eq!(world.campaign.phase(), Phase::Stage, "a preview changes nothing");
        world.vote_leave(P1, true);
        world.vote_leave(P2, true);
        world.step(DT);
        let left = world.mission.departure.clone().unwrap();
        assert!((left.shield_loan - promised.shield_loan).abs() < 1e-3, "{left:?} against {promised:?}");
        assert!(left.lines.iter().zip(&promised.lines).all(|(a, b)| (a.owed - b.owed).abs() < 1e-3));
        assert_eq!((left.reason, left.ended, left.late_days), (LeaveReason::Voted, false, 0.0));
        assert!((left.shield_loan - 4_900.0).abs() < 0.1, "a quarter of the leg's 19,600 t");
        assert!(left.lines.iter().all(|l| l.standing == Standing::BetweenFloorAndTarget && l.surplus == 0.0));
        assert!((left.lines[1].owed - 18.75).abs() < 1e-9);

        fly_on(&mut world);
        world.step(DT);
        let board = world.board_state();
        assert!((board.lines[0].target - 24_500.0).abs() < 0.2 && (board.lines[1].target - 93.75).abs() < 1e-9);
        assert!((board.lines[1].floor - 45.0).abs() < 1e-9, "what's owed never raises a floor");
        assert!(board.notes.iter().any(|n| n.label == "Shield loan" && n.value == "4900 t"));
    }

    #[test]
    fn surplus_goes_with_the_crew_to_the_next_stop() {
        let mut world = pair();
        stock(&mut world, 1.0);
        world.mission.brought_in.nickel_iron += 40.0;
        world.step(DT);
        world.vote_leave(P1, true);
        world.vote_leave(P2, true);
        world.step(DT);
        assert!((world.mission.departure.as_ref().unwrap().lines[1].surplus - 40.0).abs() < 1e-9);
        fly_on(&mut world);
        assert!((held(&world, Line::NickelIron) - 40.0).abs() < 1e-9);
        assert_eq!(world.board_state().day, 0.0, "on time");
    }

    #[test]
    fn waiting_out_the_window_burns_and_a_missed_floor_ends_the_expedition() {
        let mut world = pair();
        world.propose_wait(P1, 60.0);
        world.vote_wait(P2, true, 60.0);
        world.step(DT);
        assert!(world.mission.on_station(), "the days pass first");
        assert!(world.mission.last_wait.is_some());
        world.step(DT);
        let left = world.mission.departure.clone().unwrap();
        assert_eq!((left.reason, left.ended, left.day), (LeaveReason::WindowClosed, true, 60.0));
        assert!((left.waited - 60.0).abs() < 1e-5);
        step_until(&mut world, 60.0, |w| w.mission.on_station());
        assert_eq!(world.campaign.ledger().history.len(), 1, "a new expedition");
        assert!((held(&world, Line::Water) - 3_000.0).abs() < 1e-9 && world.board_state().day == 0.0);
    }

    #[test]
    fn leaving_late_and_short_takes_the_long_way_to_a_wider_belt() {
        let mut world = pair();
        world.propose_wait(P1, 30.0);
        world.vote_wait(P2, true, 30.0);
        world.step(DT);
        // Metal and ore are in; water is at its floor, further under its risen target than one loan covers.
        world.bring_in(Lines { water: 6.65, nickel_iron: 75.0, pgm_ore: 70.0, ..Lines::ZERO });
        world.step(DT);
        world.vote_leave(P1, true);
        world.vote_leave(P2, true);
        world.step(DT);
        let left = world.mission.departure.clone().unwrap();
        assert!((left.late_days - 32.5).abs() < 0.1, "{left:?}");
        assert!((left.shield_loan - 9_950.0).abs() < 1.0, "the loan tops the tanks up to the day-0 water");
        fly_on(&mut world);
        let board = world.board_state();
        assert!((board.day - left.late_days).abs() < 1e-3 && board.spread > 1.9);
        let nearest = world.rocks.parents().map(|(_, r)| r.position.length()).fold(f64::INFINITY, f64::min);
        let on_time = World::new(WorldConfig { seed: 2, quota_scale: 1.0 });
        let usual = on_time.rocks.parents().map(|(_, r)| r.position.length()).fold(f64::INFINITY, f64::min);
        assert!((nearest / usual - board.spread).abs() < 1e-3, "the belt has drifted that far already");
    }

    #[test]
    fn a_quick_game_scales_every_amount_alike() {
        let at = |quota_scale: f64| {
            let mut world = World::new(WorldConfig { seed: 1, quota_scale });
            world.add_player(P1);
            fly_out(&mut world, P1);
            let rock = nearest_rock(&world, Resource::Ice);
            hold_still(&mut world, rock);
            face_rock(&mut world, P1, rock, 50.0);
            crack_face(&mut world, P1, rock);
            ship_mut(&mut world, P1).dock = Dock::Docked;
            ship_mut(&mut world, P1).propellant = 8.0;
            steps(&mut world, 3.0);
            let wait = world.preview_wait(20.0, &world.project_harvest());
            wait.lines.iter().flat_map(|l| [l.floor, l.target, l.held]).collect::<Vec<_>>()
        };
        for (whole, tenth) in at(1.0).into_iter().zip(at(0.1)) {
            assert!((whole * 0.1 - tenth).abs() < 1e-6, "{whole} and {tenth}");
        }
    }
}
