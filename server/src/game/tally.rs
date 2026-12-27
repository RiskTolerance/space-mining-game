//! When a vote of the crew passes: the same for the votes at the departure
//! board (burn_window.rs) and the yes-or-no ones (ballot.rs).
//!
//! Every connected player has to agree, and a solo player decides alone. A
//! player who is idle doesn't hold the others up, but no vote passes without
//! that player unannounced: the vote counts down first, and anything the idle
//! player does stops the count. With the whole crew idle nothing passes, so
//! nobody comes back to a decision made while the cabs were empty.

use std::collections::BTreeSet;

use crate::protocol::PlayerId;

/// When a player drops out during a vote, nothing passes for this long, s.
/// Their client reconnects by itself within a few seconds, as a new player
/// whose vote is needed again, so a lost connection doesn't decide the vote.
pub(super) const RETURN_GRACE: f64 = 10.0;
/// How long a vote counts down before it passes without an idle player, s.
pub const IDLE_COUNT: f64 = 10.0;

/// The countdown of one vote.
#[derive(Debug, Default)]
pub(super) struct Tally {
    /// Seconds until the vote passes without its idle players, while it counts down.
    left: Option<f64>,
}

impl Tally {
    /// Counts `votes` for a tick, and returns whether the vote passes.
    pub fn step(&mut self, dt: f64, votes: &BTreeSet<PlayerId>, crew: &[PlayerId], idle: &[PlayerId]) -> bool {
        if !agreed(votes, crew, idle) {
            self.left = None;
            return false;
        }
        if crew.iter().all(|p| votes.contains(p)) {
            self.left = None;
            return true;
        }
        let left = self.left.map_or(IDLE_COUNT, |left| left - dt);
        self.left = (left > 0.0).then_some(left);
        left <= 0.0
    }

    /// Stops the countdown; the next one starts from the top.
    pub fn stop(&mut self) {
        self.left = None;
    }

    pub fn seconds(&self) -> Option<f64> {
        self.left
    }
}

/// Every connected player who isn't idle has voted, and there is one.
fn agreed(votes: &BTreeSet<PlayerId>, crew: &[PlayerId], idle: &[PlayerId]) -> bool {
    let mut present = crew.iter().filter(|p| !idle.contains(p)).peekable();
    present.peek().is_some() && present.all(|p| votes.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    const P1: PlayerId = PlayerId(1);
    const P2: PlayerId = PlayerId(2);
    const DT: f64 = 0.1;

    /// Steps with P1's vote in and P2 idle until the vote passes, and returns the seconds it took.
    fn seconds_to_pass(tally: &mut Tally) -> f64 {
        let votes = BTreeSet::from([P1]);
        let mut seconds = 0.0;
        while !tally.step(DT, &votes, &[P1, P2], &[P2]) {
            seconds += DT;
            assert!(seconds < 60.0, "the vote never passed");
        }
        seconds
    }

    #[test]
    fn a_vote_counts_down_before_it_passes_without_an_idle_player() {
        let mut tally = Tally::default();
        assert!(!tally.step(DT, &BTreeSet::from([P1]), &[P1, P2], &[]), "P2 is here and hasn't voted");
        assert_eq!(tally.seconds(), None, "and nothing counts down");
        assert!((seconds_to_pass(&mut tally) - IDLE_COUNT).abs() < 0.15);
        assert_eq!(tally.seconds(), None, "the count is spent");
    }

    #[test]
    fn an_idle_player_who_comes_back_stops_the_count() {
        let mut tally = Tally::default();
        let votes = BTreeSet::from([P1]);
        for _ in 0..90 {
            assert!(!tally.step(DT, &votes, &[P1, P2], &[P2]));
        }
        assert!(tally.seconds().is_some_and(|left| left < 1.5));
        assert!(!tally.step(DT, &votes, &[P1, P2], &[]));
        assert_eq!(tally.seconds(), None);
        assert!(seconds_to_pass(&mut tally) > 9.0, "the next count starts from the top");
    }

    #[test]
    fn a_vote_that_everyone_answered_passes_at_once() {
        let everyone = BTreeSet::from([P1, P2]);
        assert!(Tally::default().step(DT, &everyone, &[P1, P2], &[]));
        assert!(Tally::default().step(DT, &everyone, &[P1, P2], &[P2]), "P2 voted, then went idle");
        assert!(Tally::default().step(DT, &BTreeSet::from([P1]), &[P1], &[]), "a solo player decides alone");
    }

    #[test]
    fn nothing_passes_with_the_whole_crew_idle() {
        let mut tally = Tally::default();
        for _ in 0..600 {
            assert!(!tally.step(DT, &BTreeSet::from([P1, P2]), &[P1, P2], &[P1, P2]));
        }
        assert!(!tally.step(DT, &BTreeSet::new(), &[], &[]), "nor with nobody aboard");
    }
}
