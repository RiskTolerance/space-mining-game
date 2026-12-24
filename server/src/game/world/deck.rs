//! The blocks a tug has aboard, in the order it caught them.
//!
//! The hold is counted in tonnes (`Ship::cargo`, `Ship::haul`); the deck
//! remembers which blocks those tonnes are, so clients can draw each block on
//! the tug from its catch until it's unloaded. The Meridian takes the last
//! block on first, which is the one on top.

use glam::DVec3;

use super::ship::Ship;
use crate::game::rocks::Block;
use crate::protocol::{EntityId, Resource, StowedBlock};

/// Less than this left of a block or a hold is nothing, t.
const CRUMB: f64 = 1e-9;

/// One block on a tug's deck.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OnDeck {
    id: EntityId,
    resource: Resource,
    /// What's still aboard, t.
    left: f64,
    half_extents: DVec3,
}

/// A tug's blocks, first on first.
#[derive(Debug, Default)]
pub(super) struct Deck(Vec<OnDeck>);

impl Deck {
    pub(super) fn stow(&mut self, id: EntityId, block: &Block) {
        let Block { resource, mass, half_extents, .. } = *block;
        self.0.push(OnDeck { id, resource, left: mass, half_extents });
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn state(&self) -> Vec<StowedBlock> {
        let state = |b: &OnDeck| StowedBlock {
            id: b.id,
            resource: b.resource,
            mass: b.left,
            half_extents: b.half_extents.into(),
        };
        self.0.iter().map(state).collect()
    }
}

impl Ship {
    /// Takes up to `most` tonnes off the tug, the last block on first. Returns
    /// what came off as a resource and its standard tonnes (what the board
    /// counts, in step with the mass) for each block touched.
    pub(super) fn take_off(&mut self, most: f64) -> Vec<(Resource, f64)> {
        let mut budget = most;
        let mut off = Vec::new();
        while budget > 0.0 {
            // Cargo that no block accounts for goes last.
            let loose = || Resource::ALL.into_iter().find(|&r| self.cargo[r] > 0.0).map(|r| (r, f64::INFINITY));
            let Some((r, left)) = self.deck.0.last().map(|b| (b.resource, b.left)).or_else(loose) else { break };
            let moved = left.min(budget).min(self.cargo[r]);
            if moved > 0.0 {
                let counted = self.haul[r] * moved / self.cargo[r];
                self.cargo[r] -= moved;
                self.haul[r] -= counted;
                budget -= moved;
                off.push((r, counted));
            }
            if self.cargo[r] <= CRUMB {
                (self.cargo[r], self.haul[r]) = (0.0, 0.0);
            }
            if let Some(top) = self.deck.0.last_mut() {
                top.left -= moved;
                if top.left <= CRUMB || self.cargo[r] == 0.0 {
                    self.deck.0.pop();
                }
            }
        }
        off
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Tonnes;

    /// A tug with these blocks caught, in order.
    fn loaded(blocks: &[(u32, Resource, f64)]) -> Ship {
        let mut ship = Ship::new(0);
        for &(id, resource, left) in blocks {
            ship.deck.0.push(OnDeck { id: EntityId(id), resource, left, half_extents: DVec3::ONE });
            ship.cargo[resource] += left;
            ship.haul[resource] += left * 1.5;
        }
        ship
    }

    fn ids(ship: &Ship) -> Vec<u32> {
        ship.deck.state().iter().map(|b| b.id.0).collect()
    }

    #[test]
    fn the_last_block_on_comes_off_first() {
        let mut ship = loaded(&[(1, Resource::Ice, 20.0), (2, Resource::Iron, 15.0), (3, Resource::Ice, 5.0)]);
        assert_eq!(ship.take_off(4.0), [(Resource::Ice, 6.0)]);
        assert_eq!(ids(&ship), [1, 2, 3], "a block stays until all of it is off");
        ship.take_off(2.0);
        assert_eq!(ids(&ship), [1, 2]);
        assert!((ship.cargo.ice - 20.0).abs() < 1e-9 && (ship.cargo.iron - 14.0).abs() < 1e-9);
        ship.take_off(14.0);
        assert_eq!(ids(&ship), [1]);
    }

    #[test]
    fn everything_comes_off_and_all_of_it_counts() {
        let mut ship = loaded(&[(1, Resource::Ice, 20.0), (2, Resource::Iron, 15.0), (3, Resource::Ice, 5.0)]);
        let mut counted = Tonnes::default();
        for _ in 0..50 {
            for (r, t) in ship.take_off(1.0) {
                counted[r] += t;
            }
        }
        assert!(ids(&ship).is_empty());
        assert_eq!((ship.cargo, ship.haul), (Tonnes::default(), Tonnes::default()));
        assert!((counted.ice - 37.5).abs() < 1e-9 && (counted.iron - 22.5).abs() < 1e-9, "{counted:?}");
    }

    #[test]
    fn cargo_without_a_block_still_comes_off() {
        let mut ship = loaded(&[(1, Resource::Platinum, 10.0)]);
        ship.cargo.ice = 5.0;
        ship.haul.ice = 5.0;
        ship.take_off(100.0);
        assert!(ids(&ship).is_empty());
        assert_eq!(ship.cargo.total(), 0.0);
        assert!(ship.take_off(1.0).is_empty(), "an empty tug has nothing to give");
    }
}
