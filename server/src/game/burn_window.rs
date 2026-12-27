//! The burn window: one stop, from arrival to the departure burn. The
//! Meridian flies fast legs to fixed arrival dates, so every day it stays at
//! a stop costs more reaction water, and its low-thrust drive needs time to
//! make the burn, so the window really does close.
//!
//! There is no compressed clock. Everything the crew lives through runs in
//! real time, and the window day advances at the real rate: a second is an
//! 86,400th of a day. Otherwise days pass only through waits. While every
//! crewed tug is docked, the crew votes to wait a block of days; the world
//! then moves everything forward by that much at once (world/window.rs).
//!
//! This module runs the two votes (to wait and to leave), keeps the departure
//! board, and reports how the departure went. The campaign's `StagePlan` says
//! what each line asks on any day (its floor and target) and how the swarm
//! spreads; the campaign decides what leaving below a target costs.
//!
//! Units: the campaign's `Lines`. Water is in kilotonnes and every other line
//! in standard tonnes (mass × grade ÷ the material's typical grade, worked out
//! by the world). Carbon and nitrogen count hauled feedstock, and clean ice
//! the tugs haul counts toward water.
//!
//! Design note: docs/design/systems/burn-window.md. Numbers come from
//! docs/research/time-gate-and-progression.md and docs/design/core-loop.md §1.

use std::collections::BTreeSet;

use super::campaign::{Departure, Line, Lines, StagePlan, Standing};
use super::tally::{RETURN_GRACE, Tally};
use crate::protocol::{CountedVote, LeaveReason, PlayerId, Tonnes};

const SECONDS_PER_DAY: f64 = 86_400.0;
pub const TONNES_PER_KILOTONNE: f64 = 1_000.0;
/// The shortest wait, unless the window closes sooner, days.
const SHORTEST_WAIT: f64 = 1.0;

impl From<Tonnes> for Lines {
    /// Today's three resources, which the world must already count in
    /// standard tonnes. Hauled clean ice counts toward the water line.
    fn from(t: Tonnes) -> Self {
        Lines { water: t.ice / TONNES_PER_KILOTONNE, nickel_iron: t.iron, pgm_ore: t.platinum, ..Lines::ZERO }
    }
}

/// Something the world has to act on, from [`BurnWindow::step`].
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The crew agreed a wait, and the window day jumped from `from_day` to
    /// `from_day + days`. The world moves everything else forward to match.
    /// A wait that reaches the close is followed by `Burn` on the next step,
    /// once what came in is aboard.
    Waited { from_day: f64, days: f64 },
    /// Burn now: reel in every tug, unload every hold, start the departure
    /// and hand `Outcome::departure()` to the campaign.
    Burn(Outcome),
}

/// What the world feeds the burn window each tick. The world doesn't step it
/// while nobody is connected, so the day waits for the crew.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    /// Real seconds since the last step.
    pub dt: f64,
    /// What the Meridian holds: water in its tanks, clean cuts in its bay,
    /// plus anything the campaign carried in.
    pub held: Lines,
    /// What is still in the tugs' holds. It counts at the burn, when every
    /// tug is reeled in and unloaded, but not on the board.
    pub in_holds: Lines,
    /// Connected players.
    pub crew: &'a [PlayerId],
    /// Those of the crew who have left the game alone for a while. A vote
    /// passes without them, after a countdown (tally.rs).
    pub idle: &'a [PlayerId],
    /// Every crewed tug is stowed in the bay.
    pub docked: bool,
    /// Some system keeps the Meridian here: nobody can vote to leave, and a
    /// vote under way can't pass. The close overrides it.
    pub blocked: bool,
}

/// One row of the departure board, in the line's unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoardLine {
    pub line: Line,
    /// Needed to make the trip at all, today.
    pub floor: f64,
    /// Needed to arrive on time and intact, today.
    pub target: f64,
    /// What the Meridian holds now.
    pub held: f64,
    /// How fast the target rises per day waited. Only water's does.
    pub target_per_day: f64,
    pub standing: Standing,
}

/// What the departure board shows of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    /// Window day: 0 is the stop's fixed arrival date.
    pub day: f64,
    pub days_left: f64,
    /// Swarm spread today, as a multiple of its size at window day 0.
    pub spread: f64,
    pub lines: Vec<BoardLine>,
    /// The longest wait the window allows, days.
    pub longest_wait: f64,
    /// The wait on the table, days (already capped at the close).
    pub wait: Option<f64>,
    /// Who has voted for it, in id order.
    pub wait_votes: Vec<PlayerId>,
    /// Who has voted to leave, in id order.
    pub leave_votes: Vec<PlayerId>,
    /// Seconds the count still waits for a player who dropped out.
    pub count_held: Option<f64>,
}

/// A line's floor and target on a future day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinePreview {
    pub line: Line,
    pub floor: f64,
    pub target: f64,
}

/// What a wait of some length would mean for the window, before anyone
/// commits. The world adds what would come in meanwhile.
#[derive(Debug, Clone, PartialEq)]
pub struct WaitPreview {
    /// Days the wait would run, capped at the close.
    pub days: f64,
    pub days_left: f64,
    pub spread: f64,
    pub lines: Vec<LinePreview>,
    /// It reaches the close, so the Meridian burns straight after.
    pub forces_burn: bool,
}

/// How one line stood at the burn, in its unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineResult {
    pub line: Line,
    pub floor: f64,
    pub target: f64,
    /// What the Meridian held at the burn, holds included.
    pub delivered: f64,
    pub standing: Standing,
}

/// How the departure went. Reported only: the campaign decides what it costs.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub reason: LeaveReason,
    /// Window day of the burn.
    pub day: f64,
    /// One per line on the board, in board order.
    pub lines: Vec<LineResult>,
    /// Everything held at the burn, on every line, holds included.
    pub delivered: Lines,
}

impl Outcome {
    /// What the campaign's `depart` takes.
    pub fn departure(&self) -> Departure {
        Departure { day: self.day, held: self.delivered }
    }
}

/// One stop's burn window, from arrival to the burn.
pub struct BurnWindow {
    plan: StagePlan,
    /// Window day.
    day: f64,
    /// The Meridian has burned.
    left: bool,
    /// What the Meridian held at the last step.
    held: Lines,
    /// Every crewed tug was docked at the last step.
    docked: bool,
    /// The wait on the table, days, as proposed (capped when it runs).
    wait: Option<f64>,
    /// BTreeSets so the board lists voters in order.
    wait_votes: BTreeSet<PlayerId>,
    leave_votes: BTreeSet<PlayerId>,
    /// Who was connected at the last step.
    crew: BTreeSet<PlayerId>,
    /// Some system held the Meridian here at the last step.
    blocked: bool,
    /// Seconds until votes count again after a player dropped out.
    grace: f64,
    /// The countdowns of the two votes.
    wait_tally: Tally,
    leave_tally: Tally,
}

impl BurnWindow {
    /// Opens the window on the plan's arrival day (0 on time, later after
    /// the long way round), holding what the Meridian carried in.
    pub fn new(plan: StagePlan) -> Self {
        let day = plan.arrival_offset_days.min(plan.window_days);
        let held = plan.carried;
        Self {
            plan,
            day,
            left: false,
            held,
            docked: false,
            wait: None,
            wait_votes: BTreeSet::new(),
            leave_votes: BTreeSet::new(),
            crew: BTreeSet::new(),
            blocked: false,
            grace: 0.0,
            wait_tally: Tally::default(),
            leave_tally: Tally::default(),
        }
    }

    pub fn plan(&self) -> &StagePlan {
        &self.plan
    }

    /// Adds `lines` to what this stop owes: its targets rise, its floors don't.
    pub fn owe(&mut self, lines: Lines) {
        self.plan.owed += lines;
    }

    pub fn day(&self) -> f64 {
        self.day
    }

    pub fn days_left(&self) -> f64 {
        (self.plan.window_days - self.day).max(0.0)
    }

    /// Swarm spread today, as a multiple of its size at window day 0 (1.0).
    pub fn spread(&self) -> f64 {
        self.plan.spread(self.day)
    }

    /// Swarm spread on any window day.
    pub fn spread_on(&self, day: f64) -> f64 {
        self.plan.spread(day)
    }

    /// The longest wait the window allows: up to the close, or nothing where
    /// the crew can't wait (stage 1) or once the Meridian has left.
    pub fn longest_wait(&self) -> f64 {
        if self.plan.waits && !self.left { self.days_left() } else { 0.0 }
    }

    /// Every crewed tug was docked at the last step, so the board is open.
    pub fn docked(&self) -> bool {
        self.docked && !self.left
    }

    /// A wait can be proposed or voted for now.
    pub fn can_wait(&self) -> bool {
        self.docked && self.longest_wait() > 0.0
    }

    /// Every floor on the board is met by what the Meridian holds, and no
    /// system keeps the Meridian here.
    pub fn leave_lit(&self) -> bool {
        let floors_met = |&line: &Line| self.plan.standing(line, self.day, self.held[line]) != Standing::BelowFloor;
        !self.blocked && self.plan.lines().iter().all(floors_met)
    }

    /// Puts a wait of `days` on the table, which counts as the proposer's
    /// vote. A different number clears everyone else's votes. Only at the
    /// docked board, where the stop allows waiting, and for a day at least.
    /// Returns the days it would run, capped at the close, or `None` if refused.
    pub fn propose_wait(&mut self, player: PlayerId, days: f64) -> Option<f64> {
        if !self.can_wait() || !days.is_finite() || days < SHORTEST_WAIT.min(self.days_left()) {
            return None;
        }
        if self.wait != Some(days) {
            self.wait = Some(days);
            self.wait_votes.clear();
            self.wait_tally.stop();
        }
        self.wait_votes.insert(player);
        self.leave_votes.remove(&player);
        Some(days.min(self.days_left()))
    }

    /// The wait on the table as it would run now, days: capped at the close.
    pub fn on_table(&self) -> Option<f64> {
        self.wait.map(|days| days.min(self.days_left()))
    }

    /// `yes` votes for the wait of `days` on the table, taking back a vote to
    /// leave, and `false` withdraws. A vote for any other wait is refused, as
    /// the table may have changed since the voter looked. The proposal goes
    /// with its last vote. Returns whether anything changed.
    pub fn vote_wait(&mut self, player: PlayerId, yes: bool, days: f64) -> bool {
        if !yes {
            let withdrew = self.wait_votes.remove(&player);
            self.drop_empty_proposal();
            return withdrew;
        }
        // Two waits past the close are the same wait, so both sides are capped.
        if self.on_table() != Some(days.min(self.days_left())) || !self.can_wait() {
            return false;
        }
        self.leave_votes.remove(&player);
        self.wait_votes.insert(player)
    }

    /// `yes` votes to leave, taking back a vote to wait, and `false`
    /// withdraws. A vote counts only at the docked board while LEAVE is lit;
    /// it then survives LEAVE going dark, and the burn waits until it's lit
    /// again. Returns whether anything changed.
    pub fn vote_leave(&mut self, player: PlayerId, yes: bool) -> bool {
        if !yes {
            return self.leave_votes.remove(&player);
        }
        if self.left || !self.docked || !self.leave_lit() {
            return false;
        }
        self.wait_votes.remove(&player);
        self.drop_empty_proposal();
        self.leave_votes.insert(player)
    }

    fn drop_empty_proposal(&mut self) {
        if self.wait_votes.is_empty() {
            self.wait = None;
        }
    }

    /// Advances one tick: moves the day on at the real rate, drops the votes
    /// of anyone who left, and acts on the window closing, an agreed vote to
    /// leave, or an agreed wait, in that order. No vote passes within
    /// `RETURN_GRACE` of a player dropping out of one.
    pub fn step(&mut self, input: &Inputs) -> Option<Event> {
        if self.left {
            return None;
        }
        self.held = input.held;
        self.docked = input.docked;
        self.blocked = input.blocked;
        let voting = self.wait.is_some() || !self.leave_votes.is_empty();
        self.grace = (self.grace - input.dt).max(0.0);
        if voting && self.crew.iter().any(|p| !input.crew.contains(p)) {
            self.grace = RETURN_GRACE;
        }
        self.crew = input.crew.iter().copied().collect();
        if !input.docked {
            // Votes are taken at the docked board; a launch ends the round.
            self.wait = None;
            self.wait_votes.clear();
            self.leave_votes.clear();
        }
        // Only connected players vote; a leaver's vote goes with them.
        self.wait_votes.retain(|p| input.crew.contains(p));
        self.leave_votes.retain(|p| input.crew.contains(p));
        self.drop_empty_proposal();

        let close = self.plan.window_days;
        self.day = (self.day + input.dt.max(0.0) / SECONDS_PER_DAY).min(close);
        if self.day >= close {
            return Some(self.burn(LeaveReason::WindowClosed, input));
        }
        let counting = self.docked && self.grace <= 0.0;
        if !(counting && self.leave_lit()) {
            self.leave_tally.stop();
        } else if self.leave_tally.step(input.dt, &self.leave_votes, input.crew, input.idle) {
            return Some(self.burn(LeaveReason::Voted, input));
        }
        if !(counting && self.can_wait()) {
            self.wait_tally.stop();
        } else if let Some(asked) = self.wait
            && self.wait_tally.step(input.dt, &self.wait_votes, input.crew, input.idle)
        {
            let from_day = self.day;
            let days = asked.min(self.days_left());
            self.day = if days >= self.days_left() { close } else { from_day + days };
            // A wait changes the board, so it starts a new round of votes.
            self.wait = None;
            self.wait_votes.clear();
            self.leave_votes.clear();
            return Some(Event::Waited { from_day, days });
        }
        None
    }

    /// The vote that is counting down to pass without an idle player, and the
    /// seconds it has left.
    pub fn count(&self) -> Option<(CountedVote, f64)> {
        let leave = self.leave_tally.seconds().map(|left| (CountedVote::Leave, left));
        let wait = || self.wait_tally.seconds().zip(self.on_table());
        leave.or_else(|| wait().map(|(left, days)| (CountedVote::Wait { days }, left)))
    }

    pub fn board(&self) -> Board {
        let (plan, day) = (&self.plan, self.day);
        let lines = plan
            .lines()
            .iter()
            .map(|&line| BoardLine {
                line,
                floor: plan.floor(line, day),
                target: plan.target(line, day),
                held: self.held[line],
                target_per_day: if self.left { 0.0 } else { plan.target_per_day(line, day) },
                standing: plan.standing(line, day, self.held[line]),
            })
            .collect();
        let voting = self.wait.is_some() || !self.leave_votes.is_empty();
        Board {
            day,
            days_left: self.days_left(),
            spread: self.spread(),
            lines,
            longest_wait: self.longest_wait(),
            wait: self.on_table(),
            wait_votes: self.wait_votes.iter().copied().collect(),
            leave_votes: self.leave_votes.iter().copied().collect(),
            count_held: (voting && self.grace > 0.0).then_some(self.grace),
        }
    }

    /// What a wait of `days` (capped at the close) does to the window: each
    /// line's floor and target on that day, and the swarm.
    pub fn preview_wait(&self, days: f64) -> WaitPreview {
        let longest = self.longest_wait();
        let days = if days.is_finite() { days.clamp(0.0, longest) } else { 0.0 };
        let day = if days > 0.0 && days >= longest { self.plan.window_days } else { self.day + days };
        let lines = self
            .plan
            .lines()
            .iter()
            .map(|&line| LinePreview { line, floor: self.plan.floor(line, day), target: self.plan.target(line, day) })
            .collect();
        WaitPreview {
            days,
            days_left: (self.plan.window_days - day).max(0.0),
            spread: self.plan.spread(day),
            lines,
            forces_burn: days > 0.0 && day >= self.plan.window_days,
        }
    }

    fn burn(&mut self, reason: LeaveReason, input: &Inputs) -> Event {
        self.left = true;
        self.wait = None;
        self.wait_votes.clear();
        self.leave_votes.clear();
        self.wait_tally.stop();
        self.leave_tally.stop();
        Event::Burn(self.outcome(reason, input.held + input.in_holds))
    }

    /// How the stop ends if the Meridian burns today with `delivered` aboard.
    pub fn outcome(&self, reason: LeaveReason, delivered: Lines) -> Outcome {
        let (plan, day) = (&self.plan, self.day);
        let lines = plan
            .lines()
            .iter()
            .map(|&line| LineResult {
                line,
                floor: plan.floor(line, day),
                target: plan.target(line, day),
                delivered: delivered[line],
                standing: plan.standing(line, day, delivered[line]),
            })
            .collect();
        Outcome { reason, day, lines, delivered }
    }
}

#[cfg(test)]
mod tests {
    use super::super::campaign::{Campaign, FailureChoice, Phase as CampaignPhase, StageId};
    use super::super::tally::IDLE_COUNT;
    use super::*;

    const DT: f64 = 1.0 / 30.0;
    const P1: PlayerId = PlayerId(1);
    const P2: PlayerId = PlayerId(2);
    const P3: PlayerId = PlayerId(3);

    fn plan(stage: StageId) -> StagePlan {
        StagePlan::on_time(stage)
    }

    /// Every target met on any day of the window.
    fn plenty(plan: &StagePlan) -> Lines {
        let mut held = Lines::ZERO;
        for &line in plan.lines() {
            held[line] = plan.target(line, plan.window_days) + 1.0;
        }
        held
    }

    /// Exactly every floor on `day`.
    fn floors(plan: &StagePlan, day: f64) -> Lines {
        let mut held = Lines::ZERO;
        for &line in plan.lines() {
            held[line] = plan.floor(line, day);
        }
        held
    }

    fn docked(held: Lines, crew: &[PlayerId]) -> Inputs<'_> {
        Inputs { dt: DT, held, in_holds: Lines::ZERO, crew, idle: &[], docked: true, blocked: false }
    }

    fn burned(event: Option<Event>) -> Outcome {
        match event {
            Some(Event::Burn(outcome)) => outcome,
            other => panic!("the Meridian should have burned, got {other:?}"),
        }
    }

    fn waited(event: Option<Event>) -> (f64, f64) {
        match event {
            Some(Event::Waited { from_day, days }) => (from_day, days),
            other => panic!("the crew should have waited, got {other:?}"),
        }
    }

    #[test]
    fn the_day_runs_at_the_real_rate_and_otherwise_only_waits_move_it() {
        let mut window = BurnWindow::new(plan(StageId::MidBelt));
        let crew = [P1];
        let hour = Inputs { dt: 60.0, ..docked(Lines::ZERO, &crew) };
        for _ in 0..60 {
            assert_eq!(window.step(&hour), None);
        }
        assert!((window.day() - 1.0 / 24.0).abs() < 1e-12, "an hour of play is an hour: {}", window.day());
        assert!((window.board().days_left - (60.0 - 1.0 / 24.0)).abs() < 1e-12);

        window.propose_wait(P1, 10.0).unwrap();
        let (from, days) = waited(window.step(&docked(Lines::ZERO, &crew)));
        assert!((from - 1.0 / 24.0).abs() < 1e-6 && days == 10.0);
        assert!((window.day() - (from + 10.0)).abs() < 1e-12, "the days pass at once");
    }

    #[test]
    fn a_wait_needs_every_connected_players_vote_at_the_docked_board() {
        let mut window = BurnWindow::new(plan(StageId::MidBelt));
        let crew = [P1, P2];
        let out = Inputs { docked: false, ..docked(Lines::ZERO, &crew) };
        window.step(&out);
        assert_eq!(window.propose_wait(P1, 10.0), None, "not with a crewed tug out");

        window.step(&docked(Lines::ZERO, &crew));
        assert_eq!(window.propose_wait(P1, 10.0), Some(10.0));
        assert_eq!(window.step(&docked(Lines::ZERO, &crew)), None, "P2 hasn't agreed");
        assert_eq!((window.board().wait, window.board().wait_votes), (Some(10.0), vec![P1]));
        assert!(window.vote_wait(P2, true, 10.0));
        let (_, days) = waited(window.step(&docked(Lines::ZERO, &crew)));
        assert_eq!(days, 10.0);
        assert_eq!(window.board().wait, None, "the proposal is spent");
        assert!(!window.vote_wait(P1, true, 10.0), "nothing on the table to vote for");

        // A solo player decides alone: proposing is voting.
        let mut solo = BurnWindow::new(plan(StageId::MidBelt));
        solo.step(&docked(Lines::ZERO, &[P1]));
        solo.propose_wait(P1, 5.0);
        assert_eq!(waited(solo.step(&docked(Lines::ZERO, &[P1]))).1, 5.0);
    }

    #[test]
    fn changing_the_proposal_clears_the_votes_and_votes_go_with_their_voter() {
        let mut window = BurnWindow::new(plan(StageId::MidBelt));
        let crew = [P1, P2, P3];
        window.step(&docked(Lines::ZERO, &crew));
        window.propose_wait(P1, 10.0);
        window.vote_wait(P2, true, 10.0);
        window.propose_wait(P3, 12.0);
        assert_eq!(window.board().wait_votes, [P3], "a new number is a new vote");
        window.propose_wait(P1, 12.0);
        assert_eq!(window.board().wait_votes, [P1, P3], "the same number is a vote for it");

        assert!(window.vote_wait(P1, false, 12.0));
        assert_eq!(window.board().wait_votes, [P3], "a vote can be withdrawn");
        assert!(window.vote_wait(P2, true, 12.0));
        assert_eq!(window.step(&docked(Lines::ZERO, &[P1, P2])), None, "P3 left, and P1 hasn't voted");
        assert_eq!(window.board().wait_votes, [P2], "P3's vote left with P3");
        window.vote_wait(P2, false, 12.0);
        assert_eq!(window.board().wait, None, "nobody backs the proposal any more");
        window.propose_wait(P2, 5.0);

        // A launch ends the round.
        let out = Inputs { docked: false, ..docked(Lines::ZERO, &[P1, P2]) };
        window.step(&out);
        let board = window.board();
        assert_eq!((board.wait, board.wait_votes.len(), window.can_wait()), (None, 0, false));
    }

    #[test]
    fn a_player_backs_waiting_or_leaving_but_not_both() {
        let p = plan(StageId::MidBelt);
        let held = plenty(&p);
        let crew = [P1, P2];
        let mut window = BurnWindow::new(p);
        window.step(&docked(held, &crew));
        window.propose_wait(P1, 10.0);
        window.vote_leave(P2, true);
        assert_eq!(window.step(&docked(held, &crew)), None, "they disagree, so the Meridian stays");
        window.vote_leave(P1, true);
        assert_eq!((window.board().wait, window.board().leave_votes), (None, vec![P1, P2]), "P1 came round");
        window.propose_wait(P2, 4.0);
        assert_eq!((window.board().wait_votes, window.board().leave_votes), (vec![P2], vec![P1]), "and P2 went back");
    }

    /// Steps with `input` until something happens, and returns the seconds it took.
    fn seconds_until(window: &mut BurnWindow, input: &Inputs) -> (f64, Event) {
        let mut seconds = 0.0;
        loop {
            if let Some(event) = window.step(input) {
                return (seconds, event);
            }
            seconds += input.dt;
            assert!(seconds < 60.0, "nothing happened");
        }
    }

    #[test]
    fn votes_pass_without_idle_players_but_never_with_everyone_idle() {
        let p = plan(StageId::MidBelt);
        let held = plenty(&p);
        let crew = [P1, P2, P3];
        let idle = |idle| Inputs { idle, ..docked(held, &crew) };
        let mut window = BurnWindow::new(p);
        window.step(&idle(&[]));
        window.propose_wait(P1, 10.0);
        assert_eq!(window.step(&idle(&[P3])), None, "P2 is here and hasn't voted");
        assert_eq!(window.step(&idle(&[P1, P2, P3])), None, "nobody is here to see it");
        let (seconds, event) = seconds_until(&mut window, &idle(&[P2, P3]));
        assert_eq!(waited(Some(event)).1, 10.0, "P1 is the only one here");
        assert!((seconds - IDLE_COUNT).abs() < 0.1, "and the count took {seconds} s");

        // An idle player's vote the other way doesn't hold the crew either.
        window.vote_leave(P1, true);
        window.vote_leave(P2, true);
        window.propose_wait(P3, 4.0);
        assert_eq!(window.step(&idle(&[])), None);
        let (seconds, event) = seconds_until(&mut window, &idle(&[P3]));
        assert_eq!(burned(Some(event)).reason, LeaveReason::Voted);
        assert!((seconds - IDLE_COUNT).abs() < 0.1, "the count took {seconds} s");
        assert_eq!(window.count(), None);
    }

    #[test]
    fn the_board_counts_down_a_vote_that_only_an_idle_player_holds() {
        let p = plan(StageId::MidBelt);
        let held = plenty(&p);
        let crew = [P1, P2];
        let idle = |idle| Inputs { idle, ..docked(held, &crew) };
        let mut window = BurnWindow::new(p);
        window.step(&idle(&[]));
        window.vote_leave(P1, true);
        window.step(&idle(&[]));
        assert_eq!(window.count(), None, "P2 is here and may still answer");
        for _ in 0..150 {
            assert_eq!(window.step(&idle(&[P2])), None);
        }
        let Some((CountedVote::Leave, left)) = window.count() else { panic!("{:?}", window.count()) };
        assert!((left - 5.0).abs() < 0.1, "{left} s left after five");
        assert_eq!(window.step(&idle(&[])), None, "P2 is back");
        assert_eq!(window.count(), None);

        // A changed proposal is a new question, with a count of its own.
        window.propose_wait(P1, 10.0);
        for _ in 0..150 {
            window.step(&idle(&[P2]));
        }
        window.propose_wait(P1, 20.0);
        window.step(&idle(&[P2]));
        assert_eq!(window.count(), Some((CountedVote::Wait { days: 20.0 }, IDLE_COUNT)));

        // A launch ends the count with its vote.
        window.step(&Inputs { docked: false, ..idle(&[P2]) });
        assert_eq!(window.count(), None);
    }

    #[test]
    fn a_dropped_connection_never_decides_a_vote() {
        let p = plan(StageId::MidBelt);
        let held = plenty(&p);
        let mut window = BurnWindow::new(p);
        window.step(&docked(held, &[P1, P2]));
        window.vote_leave(P1, true);
        assert_eq!(window.step(&docked(held, &[P1])), None, "P2 was holding out and dropped");
        assert!(window.board().count_held.is_some_and(|left| left > 9.0));

        // P2's client comes back as a new player, who has to be asked again.
        for _ in 0..90 {
            assert_eq!(window.step(&docked(held, &[P1])), None);
        }
        for _ in 0..600 {
            assert_eq!(window.step(&docked(held, &[P1, P3])), None, "P3 hasn't voted");
        }
        assert_eq!(window.board().count_held, None);

        // Someone who doesn't come back stops counting.
        window.step(&docked(held, &[P1]));
        let mut seconds = 0.0;
        let outcome = loop {
            seconds += DT;
            assert!(seconds < 20.0, "the vote should pass once P3 is gone for good");
            if let Some(event) = window.step(&docked(held, &[P1])) {
                break burned(Some(event));
            }
        };
        assert!((RETURN_GRACE - 0.1..RETURN_GRACE + 0.1).contains(&seconds), "after {seconds} s");
        assert_eq!(outcome.reason, LeaveReason::Voted);
    }

    #[test]
    fn a_blocked_meridian_waits_but_leaves_only_at_the_close() {
        let p = plan(StageId::MidBelt);
        let held = plenty(&p);
        let blocked = Inputs { blocked: true, ..docked(held, &[P1]) };
        let mut window = BurnWindow::new(p);
        window.step(&docked(held, &[P1]));
        window.vote_leave(P1, true);
        assert_eq!(window.step(&blocked), None, "a vote under way doesn't pass");
        window.vote_leave(P1, false);
        assert!(!window.vote_leave(P1, true), "and nobody can vote again");
        window.propose_wait(P1, 100.0);
        waited(window.step(&blocked));
        assert_eq!(burned(window.step(&blocked)).reason, LeaveReason::WindowClosed, "the close overrides a block");
    }

    #[test]
    fn a_wait_is_a_day_at_least_unless_the_window_closes_sooner() {
        let mut window = BurnWindow::new(plan(StageId::MidBelt));
        window.step(&docked(Lines::ZERO, &[P1]));
        for days in [0.0, -3.0, 0.2, f64::NAN, f64::INFINITY] {
            assert_eq!(window.propose_wait(P1, days), None, "{days} days");
        }
        assert_eq!(window.propose_wait(P1, 1.0), Some(1.0));
        let mut late = BurnWindow::new(StagePlan { arrival_offset_days: 59.5, ..plan(StageId::MidBelt) });
        late.step(&docked(Lines::ZERO, &[P1]));
        assert!(late.propose_wait(P1, late.days_left()).is_some_and(|days| days < 0.51));
    }

    #[test]
    fn stage_1_has_no_waiting() {
        let mut window = BurnWindow::new(plan(StageId::InnerBelt));
        window.step(&docked(Lines::ZERO, &[P1]));
        assert_eq!(window.propose_wait(P1, 1.0), None);
        assert_eq!(window.longest_wait(), 0.0);
        assert!(!window.can_wait() && window.board().longest_wait == 0.0);
        assert_eq!(window.preview_wait(10.0).days, 0.0);
    }

    #[test]
    fn a_wait_is_capped_at_the_close_and_reaching_it_forces_the_burn() {
        let p = plan(StageId::MidBelt);
        let held = plenty(&p);
        let mut window = BurnWindow::new(p);
        window.step(&docked(held, &[P1, P2]));
        let capped = window.propose_wait(P1, 100.0).unwrap();
        assert!((capped - window.days_left()).abs() < 1e-12, "capped at the close: {capped}");
        window.vote_wait(P2, true, capped);
        let (_, days) = waited(window.step(&docked(held, &[P1, P2])));
        assert!((days - 60.0).abs() < 1e-3);
        assert_eq!(window.day(), 60.0, "exactly the close");

        let outcome = burned(window.step(&docked(held, &[P1, P2])));
        assert_eq!((outcome.reason, outcome.day), (LeaveReason::WindowClosed, 60.0));
        assert!(outcome.lines.iter().all(|l| l.standing == Standing::MetTarget));
        assert_eq!(window.step(&docked(held, &[P1, P2])), None, "it burns once");
    }

    #[test]
    fn leave_lights_on_the_floors_and_an_agreed_leave_burns_at_once() {
        let p = plan(StageId::OuterBelt);
        let crew = [P1, P2];
        let mut held = floors(&p, 0.0);
        held.carbon -= 1.0;
        let mut window = BurnWindow::new(p.clone());
        window.step(&docked(held, &crew));
        assert!(!window.leave_lit());
        assert!(!window.vote_leave(P1, true), "LEAVE is dark");
        let board = window.board();
        assert_eq!(board.lines.len(), 4, "no nitrogen line before stage 4");
        for l in &board.lines {
            let expected = if l.line == Line::Carbon { Standing::BelowFloor } else { Standing::BetweenFloorAndTarget };
            assert_eq!(l.standing, expected, "{:?}", l.line);
        }

        held.carbon += 1.0;
        window.step(&docked(held, &crew));
        assert!(window.leave_lit(), "a floor met exactly is met");
        assert!(window.vote_leave(P1, true));
        assert_eq!(window.step(&docked(held, &crew)), None, "P2 hasn't voted");
        assert_eq!(window.board().leave_votes, [P1]);

        // P1's vote survives LEAVE going dark, but nobody can add to it then.
        let mut dipped = held;
        dipped.nickel_iron -= 1.0;
        assert_eq!(window.step(&docked(dipped, &crew)), None);
        assert!(!window.vote_leave(P2, true));
        assert_eq!(window.board().leave_votes, [P1]);

        window.step(&docked(held, &crew));
        assert!(window.vote_leave(P2, true));
        let outcome = burned(window.step(&docked(held, &crew)));
        assert_eq!(outcome.reason, LeaveReason::Voted);
        assert!(outcome.day < 1e-3, "no T-minus: it burns on the vote");
        assert!(outcome.lines.iter().all(|l| l.standing == Standing::BetweenFloorAndTarget));

        // Not from the field.
        let mut window = BurnWindow::new(p);
        window.step(&Inputs { docked: false, ..docked(held, &[P1]) });
        assert!(!window.vote_leave(P1, true), "votes are taken at the docked board");
    }

    #[test]
    fn the_outcome_classifies_every_line_and_counts_the_holds() {
        let p = plan(StageId::MidBelt);
        let day = 0.0;
        let held = Lines {
            water: p.target(Line::Water, day) + 0.5,
            nickel_iron: (p.floor(Line::NickelIron, day) + p.target(Line::NickelIron, day)) / 2.0,
            pgm_ore: p.floor(Line::PgmOre, day) - 10.0,
            carbon: 7.0, // not asked here
            ..Lines::ZERO
        };
        let in_holds = Lines::from(Tonnes { ice: 100.0, iron: 0.0, platinum: 4.0 });
        let mut window = BurnWindow::new(p.clone());
        // The window closes in real time with the tugs out.
        let mut late = BurnWindow::new(StagePlan { arrival_offset_days: 60.0 - 1e-9, ..p });
        let input = Inputs { in_holds, docked: false, ..docked(held, &[P1]) };
        let outcome = burned(late.step(&input));
        assert_eq!(outcome.reason, LeaveReason::WindowClosed);
        assert_eq!(outcome.lines.len(), 3);

        window.step(&input);
        let outcome = window.outcome(LeaveReason::Voted, held + in_holds);
        let standing = |line| outcome.lines.iter().find(|l| l.line == line).unwrap();
        assert_eq!(standing(Line::Water).standing, Standing::MetTarget);
        let over = |line| standing(line).delivered - standing(line).target;
        assert!((over(Line::Water) - 0.6).abs() < 1e-6, "0.5 kt in the tanks and 0.1 in the holds");
        assert_eq!(standing(Line::NickelIron).standing, Standing::BetweenFloorAndTarget);
        assert!((over(Line::NickelIron) + 180.0).abs() < 1e-9, "halfway from 540 t to 900 t");
        assert_eq!(standing(Line::PgmOre).standing, Standing::BelowFloor);
        let short = standing(Line::PgmOre).floor - standing(Line::PgmOre).delivered;
        assert!((short - 6.0).abs() < 1e-9, "10 t short, 4 t in a hold");
        assert_eq!(outcome.departure().held.carbon, 7.0, "lines off the board still reach the campaign");
    }

    #[test]
    fn the_swarm_spreads_only_as_days_pass() {
        let mut window = BurnWindow::new(plan(StageId::MidBelt));
        assert_eq!(window.spread(), 1.0, "1.0 at window day 0");
        window.step(&docked(Lines::ZERO, &[P1]));
        assert!(window.spread() - 1.0 < 1e-6, "real time barely moves it");
        window.propose_wait(P1, 30.0);
        window.step(&docked(Lines::ZERO, &[P1]));
        assert!((window.spread() - 1.85).abs() < 1e-5, "halfway to 2.7 at half the window");
        assert!((window.spread_on(60.0) - 2.7).abs() < 1e-12, "2.7 at the close");

        // After the long way round the window opens on the day it arrives, swarm already aged.
        let late = BurnWindow::new(StagePlan { arrival_offset_days: 20.0, ..plan(StageId::MidBelt) });
        assert_eq!((late.day(), late.days_left()), (20.0, 40.0));
        assert!((late.spread() - (1.0 + 1.7 / 3.0)).abs() < 1e-9);
        assert!(late.board().lines[0].target > late.plan().water_open, "and the leg is 20 days short");
    }

    #[test]
    fn the_wait_preview_projects_targets_floors_and_the_swarm() {
        let p = plan(StageId::MidBelt);
        let mut window = BurnWindow::new(p.clone());
        window.step(&docked(Lines::ZERO, &[P1]));
        let today = window.day();

        let preview = window.preview_wait(13.0);
        assert_eq!(preview.days, 13.0);
        assert!((preview.days_left - (60.0 - today - 13.0)).abs() < 1e-12);
        let water = preview.lines[0];
        assert_eq!(water.line, Line::Water);
        assert!((water.target - p.target(Line::Water, today + 13.0)).abs() < 1e-12);
        assert!((water.floor - p.floor(Line::Water, today + 13.0)).abs() < 1e-12);
        assert_eq!(preview.lines[1].target, 900.0, "metal doesn't rise with waiting");
        assert!((preview.spread - p.spread(today + 13.0)).abs() < 1e-12);
        assert!(!preview.forces_burn);

        let all = window.preview_wait(1e6);
        assert_eq!((all.days_left, all.spread), (0.0, p.spread(60.0)));
        assert!(all.forces_burn && (all.days - window.longest_wait()).abs() < 1e-12);
        assert_eq!(window.preview_wait(f64::NAN).days, 0.0);
    }

    #[test]
    fn the_board_shows_floors_targets_votes_and_the_swarm() {
        let p = plan(StageId::MidBelt);
        let mut held = plenty(&p);
        held.pgm_ore = p.floor(Line::PgmOre, 0.0);
        let mut window = BurnWindow::new(p.clone());
        window.step(&docked(held, &[P1, P2]));
        window.propose_wait(P2, 7.0);
        window.vote_leave(P1, true);

        let board = window.board();
        assert!(window.leave_lit() && window.can_wait());
        assert_eq!((board.wait, board.wait_votes.clone(), board.leave_votes.clone()), (Some(7.0), vec![P2], vec![P1]));
        assert_eq!(board.spread, window.spread());
        let [water, iron, pgm] = board.lines[..] else { panic!("three lines at stage 2") };
        assert_eq!((water.line, iron.line, pgm.line), (Line::Water, Line::NickelIron, Line::PgmOre));
        assert_eq!((water.standing, iron.standing), (Standing::MetTarget, Standing::MetTarget));
        assert_eq!(pgm.standing, Standing::BetweenFloorAndTarget);
        assert!((water.target_per_day - p.target_per_day(Line::Water, board.day)).abs() < 1e-12);
        assert!(water.target_per_day > 0.1, "about +0.11 kt per day waited");
        assert_eq!(iron.target_per_day, 0.0);
    }

    #[test]
    fn a_campaign_stop_runs_through_the_burn_window() {
        let mut campaign = Campaign::new();
        let crew = [P1, P2];

        // Stage 1: no waiting, water already aboard; leave once the clean cuts are in.
        let mut window = BurnWindow::new(campaign.begin_stage().unwrap());
        let mut held = window.plan().carried;
        held.nickel_iron = 800.0;
        held.pgm_ore = 170.0;
        window.step(&docked(held, &crew));
        assert_eq!(window.board().lines[0].standing, Standing::MetTarget, "stage 1's water shows as already met");
        window.vote_leave(P1, true);
        window.vote_leave(P2, true);
        let outcome = burned(window.step(&docked(held, &crew)));
        let report = campaign.depart(outcome.departure()).unwrap();
        assert!(report.met_targets);
        assert!((report.surplus.nickel_iron - 100.0).abs() < 1e-9);

        // Stage 2: wait for the drones, leave between floor and target on water, take the loan.
        let mut window = BurnWindow::new(campaign.begin_stage().unwrap());
        let mut held = window.plan().carried;
        held.nickel_iron += 900.0;
        held.pgm_ore += 240.0;
        window.step(&docked(held, &crew));
        window.propose_wait(P1, 10.0);
        window.vote_wait(P2, true, 10.0);
        let (from, days) = waited(window.step(&docked(held, &crew)));
        held.water += 0.7 * days; // the world runs the harvesters forward
        assert!(from < 1e-3 && held.water < window.board().lines[0].target);
        window.step(&docked(held, &crew));
        assert!(window.leave_lit(), "the water floor is low while the jacket can lend");
        window.vote_leave(P1, true);
        window.vote_leave(P2, true);
        let outcome = burned(window.step(&docked(held, &crew)));
        let report = campaign.depart(outcome.departure()).unwrap();
        assert!(report.shield_loan.is_some() && report.long_way_round.is_some());
        campaign.choose(FailureChoice::ShieldLoan).unwrap();
        assert_eq!(campaign.phase(), CampaignPhase::Shop);
        let next = campaign.plan().unwrap();
        assert!(next.owed.water > 0.0, "the loan rides on the next water target");
    }

    #[test]
    fn todays_resources_map_onto_the_lines() {
        let lines = Lines::from(Tonnes { ice: 1_200.0, iron: 900.0, platinum: 240.0 });
        assert_eq!(lines, Lines { water: 1.2, nickel_iron: 900.0, pgm_ore: 240.0, carbon: 0.0, nitrogen: 0.0 });
        assert_eq!((lines + lines)[Line::PgmOre], 480.0);
    }
}
