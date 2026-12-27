//! A yes-or-no vote of the connected crew, by the rules in tally.rs. Like a
//! vote at the departure board, a ballot passes nothing for a few seconds
//! after a player drops out of it.

use std::collections::BTreeSet;

use super::tally::{RETURN_GRACE, Tally};
use crate::protocol::PlayerId;

#[derive(Debug, Default)]
pub struct Ballot {
    /// A BTreeSet so the screens list voters in order.
    votes: BTreeSet<PlayerId>,
    /// Who was connected at the last step.
    crew: Vec<PlayerId>,
    /// Seconds until votes count again after a player dropped out.
    grace: f64,
    tally: Tally,
}

impl Ballot {
    /// Votes, or withdraws the vote. Returns whether anything changed.
    pub fn vote(&mut self, player: PlayerId, yes: bool) -> bool {
        if yes { self.votes.insert(player) } else { self.votes.remove(&player) }
    }

    /// Ends the round.
    pub fn clear(&mut self) {
        self.votes.clear();
        self.grace = 0.0;
        self.tally.stop();
    }

    /// Drops the votes of anyone who left, and returns whether the crew agrees.
    pub fn step(&mut self, dt: f64, crew: &[PlayerId], idle: &[PlayerId]) -> bool {
        self.grace = (self.grace - dt).max(0.0);
        if !self.votes.is_empty() && self.crew.iter().any(|p| !crew.contains(p)) {
            self.grace = RETURN_GRACE;
        }
        self.crew = crew.to_vec();
        self.votes.retain(|p| crew.contains(p));
        if self.grace > 0.0 {
            self.tally.stop();
            return false;
        }
        self.tally.step(dt, &self.votes, crew, idle)
    }

    /// Who has voted, in id order.
    pub fn votes(&self) -> Vec<PlayerId> {
        self.votes.iter().copied().collect()
    }

    /// Seconds the count still waits for a player who dropped out.
    pub fn count_held(&self) -> Option<f64> {
        (!self.votes.is_empty() && self.grace > 0.0).then_some(self.grace)
    }

    /// Seconds until the vote passes without an idle player, while it counts down.
    pub fn count(&self) -> Option<f64> {
        self.tally.seconds()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tally::IDLE_COUNT;
    use super::*;

    const P1: PlayerId = PlayerId(1);
    const P2: PlayerId = PlayerId(2);
    const DT: f64 = 0.1;

    #[test]
    fn a_vote_passes_when_everyone_at_work_agrees() {
        let mut ballot = Ballot::default();
        assert!(!ballot.step(DT, &[P1, P2], &[]), "nobody has voted");
        assert!(ballot.vote(P1, true) && !ballot.vote(P1, true));
        assert!(!ballot.step(DT, &[P1, P2], &[]), "P2 hasn't agreed");
        let mut seconds = 0.0;
        while !ballot.step(DT, &[P1, P2], &[P2]) {
            assert!(ballot.count().is_some() && seconds < 60.0, "an idle player doesn't hold it up for good");
            seconds += DT;
        }
        assert!((seconds - IDLE_COUNT).abs() < 0.15, "the count took {seconds} s");
        assert!(!ballot.step(DT, &[P1, P2], &[P1, P2]), "nothing passes with everyone idle");
        ballot.vote(P2, true);
        assert!(ballot.step(DT, &[P1, P2], &[]));
        ballot.vote(P1, false);
        assert!(!ballot.step(DT, &[P1, P2], &[]), "withdrawn");
    }

    #[test]
    fn nothing_passes_just_after_a_player_drops_out() {
        let mut ballot = Ballot::default();
        ballot.vote(P1, true);
        ballot.step(DT, &[P1, P2], &[]);
        assert!(!ballot.step(DT, &[P1], &[]), "a lost connection doesn't decide the vote");
        assert_eq!(ballot.count_held(), Some(RETURN_GRACE));
        let mut waited = 0.0;
        while !ballot.step(DT, &[P1], &[]) {
            waited += DT;
        }
        assert!((waited - RETURN_GRACE).abs() < 0.2, "held for {waited} s");
        assert_eq!(ballot.count_held(), None);
    }
}
