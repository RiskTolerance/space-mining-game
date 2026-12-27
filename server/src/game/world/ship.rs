//! A tug: its state, its mass and its two seats.
//!
//! The pilot flies; the cutter runs the mining laser. A player alone in a tug
//! works both, until an autopilot can cover the empty seat. Tugs belong to
//! the crew, not to a player: they exist from the start, wait docked in the
//! mothership's bay while nobody is aboard, and keep their hold and tally
//! through crew changes.

use glam::{DQuat, DVec3};

use super::Mothership;
use super::deck::Deck;
use super::docking::Dock;
use super::impacts::Strikes;
use super::jets::Jets;
use super::mining::{JobSite, ScanSite};
use super::outfit::{Outfit, systems_fit};
use super::turning::Steering;
use super::upkeep::Strain;
use crate::game::campaign::Loadout;
use crate::game::cutter::{self, Cutter, Head};
use crate::game::maintenance::{Director, Effects, ShipSystems};
use crate::protocol::{Blocked, EntityId, PlayerId, Seat, ShipState, Tonnes};

// Mass and propellant, as the tugs leave Earth: upgrades change the first two
// (`Outfit`). Tugs burn hydrogen and oxygen made from mined water.
pub(super) const DRY_MASS: f64 = 27.0; // t
pub(super) const PROPELLANT_CAPACITY: f64 = 18.0; // t
pub(super) const CARGO_CAPACITY: f64 = 60.0; // t

pub(super) struct Ship {
    pub(super) tug: u32,
    /// What the shop's upgrades have made of the tug.
    pub(super) outfit: Outfit,
    pub(super) pilot: Option<PlayerId>,
    pub(super) cutter: Option<PlayerId>,
    pub(super) position: DVec3,
    pub(super) velocity: DVec3,
    pub(super) orientation: DQuat,
    /// World-space, length ≤ 1. Set by whoever flies: a velocity to hold
    /// with the assist on, raw thrust with it off.
    pub(super) thrust: DVec3,
    /// Unit vector along the pilot's line of sight, or zero.
    pub(super) aim: DVec3,
    /// How the pilot turns and rolls the tug.
    pub(super) steering: Steering,
    pub(super) boost: bool,
    /// Flight computer on.
    pub(super) assist: bool,
    pub(super) throttle: f64,
    /// What the manoeuvring jets did this tick.
    pub(super) jets: Jets,
    /// What the hull struck this tick.
    pub(super) strikes: Strikes,
    pub(super) cargo: Tonnes,
    /// The blocks that `cargo` is.
    pub(super) deck: Deck,
    /// Tonnes left in the tanks.
    pub(super) propellant: f64,
    /// Standard tonnes the hold counts for on the board (see `ShipState::haul`);
    /// `cargo` is the blocks' mass.
    pub(super) haul: Tonnes,
    pub(super) delivered: Tonnes,
    /// Standard tonnes that the Meridian has counted since the tug came
    /// alongside, until the crew hears of them.
    pub(super) unloaded: Tonnes,
    pub(super) laser: Cutter,
    /// The face the cutter last scanned.
    pub(super) scan: Option<ScanSite>,
    /// Where the kerf under way is cutting, or the face being crazed.
    pub(super) job_site: Option<JobSite>,
    /// The cutter called the face being crazed done, to act on this tick.
    pub(super) call_done: bool,
    /// Seconds left of the cut under way, as its readout shows them.
    pub(super) cut_left: Option<f64>,
    /// Kerf segments glazed on the cut under way.
    pub(super) glazed: Vec<u32>,
    /// The beam was on its spot last tick: station-keeping is held to
    /// fine-pointing this tick.
    pub(super) beam_on: bool,
    /// Why the beam couldn't reach its spot last tick.
    pub(super) blocked: Option<Blocked>,
    /// Where the spot sat last tick.
    pub(super) spot: Option<DVec3>,
    /// Flying, or held by its berth in the mothership's bay.
    pub(super) dock: Dock,
    /// The velocity a launched tug's push left it with. The flight computer
    /// holds it until the pilot takes the stick or the tug is out of the bay.
    pub(super) drift: Option<DVec3>,
    /// How far into the Meridian's hull margin the tug may sit, m. A berth is
    /// closer to the bay's walls than a flying tug gets, so a launched tug
    /// has some until it's clear of them. So does a tug that was jammed in a
    /// tight gap (see `contact.rs`).
    pub(super) hull_slack: f64,
    /// The tug's running systems, and what the last tick left them able to do.
    pub(super) systems: ShipSystems,
    pub(super) effects: Effects,
    /// What the tug has done to its systems so far this tick.
    pub(super) strain: Strain,
    /// Fragments striking the hull, per second.
    pub(super) debris: f64,
    /// Overhauled, and not flown since.
    pub(super) overhauled: bool,
}

impl Ship {
    pub(super) fn new(tug: u32) -> Self {
        let loadout = Loadout::stock();
        let outfit = Outfit::of(&loadout);
        let systems = ShipSystems::new(u64::from(tug), systems_fit(&loadout), Director::Random);
        Self {
            tug,
            outfit,
            pilot: None,
            cutter: None,
            position: DVec3::ZERO,
            velocity: DVec3::ZERO,
            orientation: DQuat::IDENTITY,
            thrust: DVec3::ZERO,
            aim: DVec3::ZERO,
            steering: Steering::default(),
            boost: false,
            assist: true,
            throttle: 0.0,
            jets: Jets::default(),
            strikes: Strikes::default(),
            cargo: Tonnes::default(),
            deck: Deck::default(),
            propellant: outfit.propellant_capacity,
            haul: Tonnes::default(),
            delivered: Tonnes::default(),
            unloaded: Tonnes::default(),
            laser: Cutter::new(Head::STOCK),
            scan: None,
            job_site: None,
            call_done: false,
            cut_left: None,
            glazed: Vec::new(),
            beam_on: false,
            blocked: None,
            spot: None,
            dock: Dock::Docked,
            drift: None,
            hull_slack: 0.0,
            effects: systems.effects(),
            systems,
            strain: Strain::default(),
            debris: 0.0,
            overhauled: false,
        }
    }

    /// One player works both seats: the auto-cutter takes the beam by default.
    pub(super) fn solo(&self) -> bool {
        self.pilot.is_none() != self.cutter.is_none()
    }

    /// Hull, propellant and cargo, in tonnes.
    pub(super) fn mass(&self) -> f64 {
        self.outfit.dry_mass + self.propellant + self.cargo.total()
    }

    pub(super) fn seat(&self, seat: Seat) -> Option<PlayerId> {
        match seat {
            Seat::Pilot => self.pilot,
            Seat::Cutter => self.cutter,
        }
    }

    pub(super) fn seat_mut(&mut self, seat: Seat) -> &mut Option<PlayerId> {
        match seat {
            Seat::Pilot => &mut self.pilot,
            Seat::Cutter => &mut self.cutter,
        }
    }

    pub(super) fn is_crewed(&self) -> bool {
        self.pilot.is_some() || self.cutter.is_some()
    }

    /// Whether `player` works the controls of `seat`: their own seat, or an
    /// empty one in their tug (nothing else covers it yet).
    pub(super) fn controls(&self, player: PlayerId, seat: Seat) -> bool {
        match self.seat(seat) {
            Some(holder) => holder == player,
            None => self.seat(seat.other()) == Some(player),
        }
    }

    /// Drops what `seat` was commanding, so a new occupant starts from rest.
    pub(super) fn clear_controls(&mut self, seat: Seat) {
        match seat {
            Seat::Pilot => {
                self.thrust = DVec3::ZERO;
                self.aim = DVec3::ZERO;
                self.steering.ask(false, 0.0);
                self.boost = false;
                self.assist = true;
            }
            // The job carries on; the beam starts from rest under its new hands.
            Seat::Cutter => self.laser.set_controls(cutter::Controls { firing: false, ..*self.laser.controls() }),
        }
    }

    pub(super) fn state(&self, id: EntityId, ms: &Mothership) -> ShipState {
        ShipState {
            id,
            tug: self.tug,
            pilot: self.pilot,
            cutter: self.cutter,
            cargo: self.cargo,
            stowed: self.deck.state(),
            propellant: self.propellant,
            delta_v: self.delta_v(),
            propellant_home: self.propellant_home(ms.dock_centre()),
            assist: self.assist,
            rolled: self.steering.rolled(),
            turn_blocked: self.steering.blocked(),
            speed_limit: self.speed_limit(),
            haul: self.haul,
            delivered: self.delivered,
            cutting: self.cutter_state(),
            catch: None,
            jets: self.jets.state(),
            dock: ms.dock_phase(self),
        }
    }
}
