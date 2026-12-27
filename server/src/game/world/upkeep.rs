//! Keeping the tugs running (docs/design/systems/maintenance.md): each tug's
//! systems are fed by what the tug really does, their effects are felt in the
//! flying and the cutting, the crew works their switches, and the bay services
//! a tug alongside. `maintenance.rs` models the systems; this module joins them
//! to the world and decides who is told what.
//!
//! Nothing here goes in the broadcast snapshot. Each player is sent only what
//! they may know, by [`World::take_private`]:
//!
//! - their own tug's alerts, switches and limits;
//! - the gauges of the one panel they have open ([`Desk`]);
//! - the other tug's, read-only, while they are patched into it;
//! - the answer to a probe, only if the probe was theirs;
//! - a hint, only while nobody else is at work in their own tug.
//!
//! Every repair can be done by one player from either seat, so an idle
//! crewmate never holds one up. The systems count a player with an idle
//! crewmate as a crew of one: faults come at that pace, with that crew's hints.

use glam::DVec3;
use tracing::{debug, info};

use super::World;
use super::outfit::systems_fit;
use super::ship::Ship;
use crate::game::campaign::Spare;
use crate::game::cutter::{Conditions, Contaminant, Event};
use crate::game::maintenance::{Crew, Director, Effects, Inputs, Reply, ShipSystems};
use crate::protocol::{
    BoardNote, Deposit, DockPhase, EntityId, MissionPhase, News, PanelUse, PlayerId, RepairStock, ServerMsg,
    SystemAction, SystemEvent, SystemRefusal, SystemsState, TugSystem,
};

const SYSTEMS_SALT: u64 = 0x7475_6773;
/// Share of the time the jets fire while they hold the beam on its spot (tuning).
const STATION_KEEPING_DUTY: f64 = 0.7;
/// Fragments the belt itself throws at a tug per second: at rest, and more for
/// each m/s the tug flies (tuning).
const BELT_STRIKES: f64 = 0.02;
const BELT_STRIKES_PER_SPEED: f64 = 0.0006;
/// Strikes count toward the debris a tug is flying through for about this long, s.
const DEBRIS_MEMORY: f64 = 10.0;
/// Seconds an ultrasonic reading takes: a player listens at one panel at a time (tuning).
const PROBE_TIME: f64 = 0.8;
/// Actions one player's panel may ask for in a tick; the rest are dropped. A
/// person presses a few keys a second, so even a second's stall on the line
/// piles up fewer.
const ACTIONS_PER_TICK: u32 = 10;
/// Ticks between the messages that tell a player about a tug's systems: ten a second.
const TELL_EVERY: u32 = 3;
/// A message that says nothing new still goes out this often, in ticks, in
/// case the last one was lost.
const REPEAT_AFTER: u32 = 30;

/// What a player is doing with the systems, and how well they know them.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Desk {
    /// The system whose panel they have open.
    open: Option<TugSystem>,
    /// The other tug, while they are patched into its systems.
    patched: Option<EntityId>,
    /// Seconds flown out of the bay since joining.
    practice: f64,
    /// Seconds until their probe can listen again.
    probe_busy: f64,
    /// Something they asked for changed what they see: tell them this tick.
    due: bool,
    /// Actions they asked for this tick.
    asked: u32,
}

impl Desk {
    /// The desk after a move to another tug: everything there is shut.
    pub(super) fn moved(self) -> Self {
        Desk { practice: self.practice, asked: self.asked, ..Desk::default() }
    }
}

/// What a tug did to itself this tick, for its systems.
#[derive(Default)]
pub(super) struct Strain {
    /// Beam the laser put out, W.
    beam: f64,
    /// Waste heat into the coolant loop, J.
    heat: f64,
    /// Share of a clean window coated, and with what.
    fouling: f64,
    deposit: Option<Deposit>,
    /// Surges on the laser's current.
    spikes: f64,
    /// Fragments the cut threw at the tug, and from where.
    strikes: f64,
    from: DVec3,
    /// Share of the tick the manoeuvring jets fired.
    jet_duty: f64,
}

/// What the players have been told, and what is waiting to be sent.
#[derive(Default)]
pub(super) struct Private {
    pub(super) outbox: Vec<(PlayerId, ServerMsg)>,
    /// Each player's last states, and the tick they went out.
    told: Vec<(PlayerId, u32, Vec<SystemsState>)>,
}

impl Ship {
    /// The beam's conditions on `target`, as the tug's systems leave them.
    pub(super) fn beam_conditions(&self, target: DVec3) -> Conditions {
        let e = &self.effects;
        Conditions {
            transmission: e.transmission,
            loop_heat: e.loop_heat,
            power_cap: e.cutter_power,
            ..Conditions::clean(self.head(), target)
        }
    }

    /// Notes what the cutter's tick does to the tug: heat, deposits on the
    /// window, fragments and surges.
    pub(super) fn feel_beam(&mut self, events: &[Event], at: &Conditions) {
        for event in events {
            match *event {
                Event::WasteHeat { megajoules } => {
                    self.strain.heat += megajoules * 1e6;
                    self.strain.beam = at.capped(&self.laser.head, self.laser.controls().power) * 1e6;
                }
                Event::Fouling { amount, contaminant } => {
                    self.strain.fouling += amount;
                    self.strain.deposit = Some(match contaminant {
                        Contaminant::Frost => Deposit::Frost,
                        Contaminant::MetalFilm => Deposit::Film,
                        Contaminant::Grit | Contaminant::Soot => Deposit::Grit,
                    });
                }
                Event::Ejecta { .. } => {
                    self.strain.strikes += 1.0;
                    self.strain.from = at.target;
                }
                Event::CurrentSpike => self.strain.spikes += 1.0,
                _ => {}
            }
        }
    }

    /// Notes how hard the manoeuvring jets work for `force` with the nose along
    /// `nose`: everything the main drive can't do, as a share of its thrust,
    /// and the short pulses that hold the beam on its spot.
    pub(super) fn feel_jets(&mut self, force: DVec3, nose: DVec3, main_thrust: f64) {
        let sideways = force - nose * force.dot(nose).max(0.0);
        let holding = if self.beam_on { STATION_KEEPING_DUTY } else { 0.0 };
        self.strain.jet_duty = (sideways.length() / main_thrust).clamp(holding, 1.0);
    }
}

impl World {
    /// Plays the same script of faults in each tug, now and on every
    /// expedition after, in place of the random director (`FAULT_DRILL`).
    pub fn set_drill(&mut self, drill: Director) {
        info!(?drill, "fault drill");
        self.drill = Some(drill);
        self.renew_systems(self.seed);
    }

    /// The tugs' systems at the start of a stop: new for an expedition's first,
    /// and overhauled on the leg to each one after.
    pub(super) fn ready_systems(&mut self, seed: u64) {
        if self.campaign.ledger().history.len() > 1 {
            self.overhaul();
        } else {
            self.renew_systems(seed);
        }
    }

    /// New tugs, with the upgrades the expedition owns.
    pub(super) fn renew_systems(&mut self, seed: u64) {
        let fit = systems_fit(&self.campaign.loadout());
        for ship in self.ships.values_mut() {
            let director = self.drill.clone().unwrap_or(Director::Random);
            // Each tug draws its own faults, and a stop's seed replays them.
            let seed = (seed ^ SYSTEMS_SALT).wrapping_add(u64::from(ship.tug) << 32);
            ship.systems = ShipSystems::new(seed, fit, director);
            ship.effects = ship.systems.effects();
            ship.strain = Strain::default();
            ship.debris = 0.0;
            ship.overhauled = false;
        }
    }

    /// An overhaul, during a wait or a leg with the tugs docked: every job the
    /// Meridian's parts allow on both tugs at once, heavy work included, with
    /// everything cold and wear back to fresh. Returns what the jobs drew.
    pub(super) fn overhaul(&mut self) -> RepairStock {
        let mut stock = self.stock();
        let mut spent = RepairStock::NONE;
        for ship in self.ships.values_mut() {
            let report = ship.systems.overhaul(&mut stock);
            debug!(tug = ship.tug, done = ?report.done, held = ?report.held, "overhauled");
            spent.add(report.spent);
            ship.effects = ship.systems.effects();
            ship.overhauled = true;
        }
        self.spend(spent);
        spent
    }

    /// What an overhaul would take from the stores now, with the tugs' holds
    /// emptied into them first, as a wait does.
    pub(super) fn overhaul_bill(&self) -> RepairStock {
        let mut stock = self.stock();
        stock.nickel_iron += self.ships.values().map(|ship| ship.haul.iron).sum::<f64>();
        let mut bill = RepairStock::NONE;
        for ship in self.ships.values() {
            bill.add(ship.systems.clone().overhaul(&mut stock).spent);
        }
        bill
    }

    /// The departure board's rows about repairs: what they have used, tugs
    /// with work the bay can't do yet, and tugs fresh from an overhaul.
    pub(super) fn repair_notes(&self) -> Vec<BoardNote> {
        let mut notes = Vec::new();
        let stock = self.stock();
        if self.mission.repair_iron > 0.0 {
            notes.push(BoardNote {
                label: "Repairs".into(),
                value: format!("{:.0} t nickel-iron used", self.mission.repair_iron),
                detail: format!(
                    "spares left: laser crystals {}, electronics {}",
                    stock.laser_crystals, stock.electronics
                ),
                caution: false,
            });
        }
        for ship in self.ships.values() {
            let label = format!("Tug {}", ship.tug + 1);
            let held = ship.systems.bay(stock).map(|bay| bay.held).unwrap_or_default();
            // Bus A is the one job too heavy for a turnaround.
            let bus = held.iter().any(|job| job.heavy && stock.covers(job.needs));
            let short = held.len() - usize::from(bus);
            if bus {
                let bus = "a wait or the leg ahead repairs bus A";
                notes.push(BoardNote {
                    label,
                    value: "needs an overhaul".into(),
                    detail: match short {
                        0 => bus.into(),
                        1 => format!("{bus}; another repair is short of parts, and M shows which"),
                        _ => format!("{bus}; {short} other repairs are short of parts, and M shows which"),
                    },
                    caution: true,
                });
            } else if short > 0 {
                let lacks = |part: fn(RepairStock) -> u32| held.iter().any(|job| part(job.needs) > part(stock));
                let (lack, remedy) = if lacks(|s| s.laser_crystals) {
                    ("the stores lack a laser crystal", "; the shop can strip one out of the Meridian")
                } else if lacks(|s| s.electronics) {
                    ("the stores lack electronics", "; the shop can strip some out of the Meridian")
                } else {
                    ("the stores are short of nickel-iron", "")
                };
                // The shop itself shows these notes beside the spares.
                let remedy = if self.mission.phase == MissionPhase::Shop { "" } else { remedy };
                let dead = if ship.effects.cutter_power > 0.0 { "" } else { "the laser won't fire, and " };
                let detail = format!("{dead}{lack}{remedy}");
                notes.push(BoardNote { label, value: "repairs on hold".into(), detail, caution: true });
            } else if ship.overhauled {
                notes.push(BoardNote {
                    label,
                    value: "overhaul done".into(),
                    detail: "every system is like new".into(),
                    caution: false,
                });
            }
        }
        notes
    }

    /// One tick of every tug's systems: serviced alongside, resting with
    /// nobody aboard, and otherwise fed by what the tug did this tick.
    pub(super) fn run_systems(&mut self, dt: f64) {
        for player in self.players.values_mut() {
            let desk = &mut player.desk;
            desk.probe_busy = (desk.probe_busy - dt).max(0.0);
            if self.mothership.dock_phase(&self.ships[&player.ship]) == DockPhase::Out {
                desk.practice += dt;
            }
        }

        // Fragments spread out from where the beam strikes, so the tug that
        // threw them meets each one and the other tug its share.
        let thrown: Vec<(EntityId, DVec3, f64, f64)> = self
            .ships
            .iter()
            .filter(|(_, s)| s.strain.strikes > 0.0)
            .map(|(&id, s)| (id, s.strain.from, s.head().distance(s.strain.from), s.strain.strikes))
            .collect();

        let mut stock = self.stock();
        let mut spent = RepairStock::NONE;
        let mut repairs = Vec::new();
        for (&id, ship) in &mut self.ships {
            let strain = std::mem::take(&mut ship.strain);
            let phase = self.mothership.dock_phase(ship);
            ship.overhauled &= phase == DockPhase::Docked;
            let aboard = || self.players.values().filter(|p| p.ship == id);
            let crew = match (aboard().count(), aboard().filter(|p| !p.is_idle()).count()) {
                (0, _) => Crew::Empty,
                (_, 0) => Crew::Idle,
                (_, 1) => Crew::Solo,
                _ => Crew::Pair,
            };
            if phase != DockPhase::Out {
                let report = ship.systems.service(dt, &mut stock);
                for job in &report.done {
                    debug!(tug = ship.tug, ?job, "bay job done");
                }
                let paid = report.done.iter().filter(|job| job.cost() != RepairStock::NONE);
                repairs.extend(paid.map(|&job| News::Repaired { tug: ship.tug, job, spent: job.cost() }));
                spent.add(report.spent);
                ship.debris = 0.0;
            } else if crew == Crew::Empty {
                ship.systems.rest(dt);
            } else {
                let struck: f64 = thrown
                    .iter()
                    .map(|&(from, at, standoff, strikes)| {
                        let share = if from == id { 1.0 } else { (standoff / ship.position.distance(at)).powi(2) };
                        strikes * share.min(1.0)
                    })
                    .sum();
                let belt = BELT_STRIKES + BELT_STRIKES_PER_SPEED * ship.velocity.length();
                ship.debris += (struck / dt + belt - ship.debris) * (1.0 - (-dt / DEBRIS_MEMORY).exp());
                let inputs = Inputs {
                    crew,
                    beam_power: strain.beam,
                    waste_heat: strain.heat / dt,
                    fouling: strain.fouling / dt,
                    deposit: strain.deposit,
                    debris_flux: ship.debris,
                    jet_duty: strain.jet_duty,
                    current_spikes: strain.spikes / dt,
                    practice: aboard().filter(|p| !p.is_idle()).map(|p| p.desk.practice).fold(f64::INFINITY, f64::min),
                };
                ship.systems.step(&inputs, dt);
            }
            let effects = ship.systems.effects();
            // With nobody aboard, the flight computer shuts every jet valve once the tug has stopped.
            let stuck_jet = effects.stuck_jet.filter(|_| crew != Crew::Empty);
            ship.effects = Effects { stuck_jet, ..effects };
        }
        self.spend(spent);
        for repair in repairs {
            self.tell_everyone(repair);
        }
        self.tell_crews();
    }

    /// What the Meridian may spend on repairs: the board's nickel-iron, or in
    /// the shop the banked stock's, and the campaign's spares. Nothing while
    /// she is departing.
    pub(super) fn stock(&self) -> RepairStock {
        let ledger = self.campaign.ledger();
        let nickel_iron = match self.mission.phase {
            MissionPhase::OnStation => self.held().nickel_iron,
            MissionPhase::Shop => ledger.stock.nickel_iron,
            MissionPhase::Departing | MissionPhase::Complete => return RepairStock::NONE,
        };
        RepairStock {
            nickel_iron,
            laser_crystals: ledger.spares.laser_crystals,
            electronics: ledger.spares.electronics,
        }
    }

    fn spend(&mut self, spent: RepairStock) {
        if spent == RepairStock::NONE {
            return;
        }
        self.mission.repair_iron += spent.nickel_iron;
        // Iron spent at a stop is on the board, which every snapshot carries.
        let in_shop = self.mission.phase == MissionPhase::Shop;
        if in_shop {
            self.campaign.spend_iron(spent.nickel_iron).expect("the shop is open");
        }
        self.campaign_due |= in_shop || spent.laser_crystals + spent.electronics > 0;
        for (spare, count) in [(Spare::LaserCrystal, spent.laser_crystals), (Spare::Electronics, spent.electronics)] {
            for _ in 0..count {
                self.campaign.use_spare(spare).expect("the bay spends only what is in stock");
            }
        }
    }

    /// Does what `player` asked with their own tug's systems, from either
    /// seat, and tells whoever may know.
    pub fn interact(&mut self, player: PlayerId, action: SystemAction) {
        self.touch(player);
        let Some(p) = self.players.get_mut(&player) else { return };
        p.desk.asked += 1;
        if p.desk.asked > ACTIONS_PER_TICK {
            return;
        }
        let ship_id = p.ship;
        let Some(ship) = self.ships.get_mut(&ship_id) else { return };
        let probing = matches!(action, SystemAction::Probe { .. });
        let before = ship.systems.switches();
        let answer =
            if probing && p.desk.probe_busy > 0.0 { Err(SystemRefusal::Busy) } else { ship.systems.apply(action) };
        match answer {
            Ok(Reply::Signal(signal)) => {
                p.desk.probe_busy = PROBE_TIME;
                if let SystemAction::Probe { zone, panel } = action {
                    let reading = ServerMsg::Probe { ship: ship_id, zone, panel, signal };
                    self.private.outbox.push((player, reading));
                }
            }
            Ok(Reply::Done) => {
                // A switch already where they wanted it is no news.
                let threw_nothing = before == ship.systems.switches();
                let is_switch = !matches!(
                    action,
                    SystemAction::Purge
                        | SystemAction::WarmWindow
                        | SystemAction::IndexSlide
                        | SystemAction::Reroute { .. }
                        | SystemAction::Patch { .. }
                );
                if is_switch && threw_nothing {
                    return;
                }
                for (id, _) in self.watching(ship_id) {
                    self.private.outbox.push((
                        id,
                        ServerMsg::SystemEvent { ship: ship_id, event: SystemEvent::Acted { player, action } },
                    ));
                    self.players.get_mut(&id).expect("just listed").desk.due = true;
                }
            }
            Err(reason) => self.private.outbox.push((player, ServerMsg::SystemRefused { action, reason })),
        }
    }

    /// Opens one system's panel for `player`, or shuts it.
    pub fn open_system(&mut self, player: PlayerId, system: Option<TugSystem>) {
        if let Some(p) = self.players.get_mut(&player) {
            p.desk.open = system;
            p.desk.due = true;
        }
    }

    /// Patches `player` into the other tug's systems, or drops the patch.
    pub fn patch_in(&mut self, player: PlayerId, ship: Option<EntityId>) {
        if ship.is_some_and(|id| !self.ships.contains_key(&id)) {
            return;
        }
        if let Some(p) = self.players.get_mut(&player) {
            p.desk.patched = ship.filter(|&id| id != p.ship);
            p.desk.due = true;
        }
    }

    /// Messages for one player each, since the last call.
    pub fn take_private(&mut self) -> Vec<(PlayerId, ServerMsg)> {
        std::mem::take(&mut self.private.outbox)
    }

    /// Everyone who sees `ship`'s systems: its crew (`true`), and whoever is
    /// patched in from the other tug (`false`).
    fn watching(&self, ship: EntityId) -> Vec<(PlayerId, bool)> {
        self.players
            .iter()
            .filter(|(_, p)| p.ship == ship || p.desk.patched == Some(ship))
            .map(|(&id, p)| (id, p.ship == ship))
            .collect()
    }

    /// Queues each player's news: what happened in the tugs they watch, and
    /// how those tugs stand.
    fn tell_crews(&mut self) {
        let ids: Vec<EntityId> = self.ships.keys().copied().collect();
        for ship in ids {
            let notices = self.ships.get_mut(&ship).expect("just listed").systems.take_notices();
            if notices.is_empty() {
                continue;
            }
            for (player, _) in self.watching(ship) {
                let news = notices.iter().map(|&event| (player, ServerMsg::SystemEvent { ship, event }));
                self.private.outbox.extend(news);
            }
        }

        self.private.told.retain(|(player, ..)| self.players.contains_key(player));
        let mut news = Vec::new();
        for (&player, p) in &self.players {
            let my_turn = self.tick.wrapping_add(p.slot).is_multiple_of(TELL_EVERY);
            if !my_turn && !p.desk.due {
                continue;
            }
            let own_page = p.desk.open.filter(|_| p.desk.patched.is_none());
            let mut states = vec![self.systems_state(p.ship, own_page, false)];
            if let Some(other) = p.desk.patched {
                states.push(self.systems_state(other, p.desk.open, true));
            }
            let stale = self.private.told.iter().any(|(id, tick, last)| {
                *id == player && *last == states && self.tick.wrapping_sub(*tick) < REPEAT_AFTER
            });
            if !stale {
                news.push((player, states));
            }
        }
        for (player, states) in news {
            self.private.told.retain(|(id, ..)| *id != player);
            self.private.outbox.extend(states.iter().map(|s| (player, ServerMsg::Systems(s.clone()))));
            self.private.told.push((player, self.tick, states));
        }
        for player in self.players.values_mut() {
            player.desk.due = false;
            player.desk.asked = 0;
        }
    }

    /// How `ship`'s systems stand, for someone with `open`'s panel up: one of
    /// its crew, or with `read_only` a player patched in from the other tug.
    fn systems_state(&self, ship: EntityId, open: Option<TugSystem>, read_only: bool) -> SystemsState {
        let systems = &self.ships[&ship].systems;
        SystemsState {
            ship,
            read_only,
            lights: systems.lights(),
            alerts: systems.alerts(),
            switches: systems.switches(),
            limits: systems.limits(),
            page: open.map(|system| systems.page(system)),
            panels: self
                .players
                .iter()
                .filter(|(_, p)| p.ship == ship && p.desk.patched.is_none())
                .filter_map(|(&player, p)| p.desk.open.map(|system| PanelUse { player, system }))
                .collect(),
            hint: if read_only { None } else { systems.hint() },
            bay: systems.bay(self.stock()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::campaign::Lines;
    use crate::game::maintenance::{FaultKind, Fit};
    use crate::game::saves::Save;
    use crate::game::world::WorldConfig;
    use crate::game::world::test_support::*;
    use crate::protocol::{
        Blocked, Circuit, CutterJob, HullPatch, OpticsWork, PowerBus, Resource, Seat, Symptom, SystemHint, SystemPage,
        SystemStatus,
    };

    fn systems(world: &mut World, player: PlayerId) -> &mut ShipSystems {
        &mut ship_mut(world, player).systems
    }

    /// Steps for `seconds` with everyone at the keys, and returns what each
    /// player was sent.
    fn listen(world: &mut World, seconds: f64) -> Vec<(PlayerId, ServerMsg)> {
        listen_without(world, seconds, &[])
    }

    /// Steps for `seconds` while the players in `away` touch nothing.
    fn listen_without(world: &mut World, seconds: f64, away: &[PlayerId]) -> Vec<(PlayerId, ServerMsg)> {
        let mut heard = world.take_private();
        let busy: Vec<PlayerId> = world.players.keys().copied().filter(|id| !away.contains(id)).collect();
        for _ in 0..(seconds / DT).round() as usize {
            for &player in &busy {
                world.touch(player);
            }
            world.step(DT);
            heard.extend(world.take_private());
        }
        heard
    }

    /// The last state `player` was sent of `ship`.
    fn last_state(heard: &[(PlayerId, ServerMsg)], player: PlayerId, ship: EntityId) -> Option<&SystemsState> {
        heard.iter().rev().find_map(|(to, msg)| match msg {
            ServerMsg::Systems(state) if *to == player && state.ship == ship => Some(state),
            _ => None,
        })
    }

    /// Puts `player`'s tug at rest far above the belt, out of the Meridian's reach.
    fn go_far(world: &mut World, player: PlayerId) {
        fly_out(world, player);
        let tug = ship_mut(world, player);
        tug.position.y += 5_000.0;
    }

    /// P1 and P2 crew one tug, P3 flies the other alone, both far out.
    fn pair_and_solo() -> World {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        world.add_player(P3);
        go_far(&mut world, P1);
        go_far(&mut world, P3);
        assert_eq!(tug_of(&world, P1), tug_of(&world, P2));
        assert_ne!(tug_of(&world, P1), tug_of(&world, P3));
        world
    }

    const BREAKER: SystemAction = SystemAction::SetBreaker { circuit: Circuit::Sensors, closed: false };

    #[test]
    fn cutting_heats_the_loop_and_coats_the_window() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Iron);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 30.0);
        start_cut(&mut world, P1, rock);
        steps(&mut world, 30.0);
        let tug = ship(&world, P1);
        // Nickel-iron cut for half a minute: about 3.3 GJ of heat against
        // 1.5 GJ rejected, on an 8.5 GJ sink.
        assert!((0.1..0.4).contains(&tug.effects.loop_heat), "sink at {:.2}", tug.effects.loop_heat);
        let SystemPage::Optics(optics) = tug.systems.page(TugSystem::Optics) else { panic!() };
        let [frost, film, grit] = optics.deposits;
        assert!(film > 0.01 && frost == 0.0 && grit == 0.0, "{:?}", optics.deposits);
        let SystemPage::Jets(jets) = tug.systems.page(TugSystem::Jets) else { panic!() };
        assert!(jets.duty > 0.5 && jets.temps[0] > 320.0, "holding the beam on its spot works the jets");
    }

    #[test]
    fn the_auto_cutter_rests_a_hot_heat_sink_and_finishes_the_block() {
        let mut world = world();
        join(&mut world, P1);
        // A small sink, so one nickel-iron block fills it.
        ship_mut(&mut world, P1).systems.set_fit(Fit::STOCK.scaled(0.3, 1.0));
        let rock = nearest_rock(&world, Resource::Iron);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 30.0);
        start_cut(&mut world, P1, rock);
        let resting = |w: &World| ship(w, P1).blocked == Some(Blocked::Cooling);
        assert!(step_until(&mut world, 120.0, resting), "the sink never filled");
        assert!(ship(&world, P1).effects.cutter_power > 0.9, "the beam stops before the derate weakens it");
        assert!(step_until(&mut world, 60.0, |w| ship(w, P1).beam_on), "the sink cooled and the beam stayed off");
        // Firing on at the power the radiators can carry would never clear the kerf.
        assert!(step_until(&mut world, 600.0, |w| w.rocks.blocks().count() > 0), "no block came free");
    }

    #[test]
    fn faults_are_felt_in_the_cut_the_flying_and_the_scan() {
        let mut world = world();
        join(&mut world, P1);
        let rock = nearest_rock(&world, Resource::Ice);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 50.0);
        start_cut(&mut world, P1, rock);
        steps(&mut world, 1.0);
        assert!(ship(&world, P1).beam_on);

        // The main breaker takes the beam with it, and the cut waits where it was.
        world.interact(P1, SystemAction::SetMain { closed: false });
        steps(&mut world, 0.2);
        assert!(!ship(&world, P1).beam_on);
        let progress = ship(&world, P1).cutter_state().progress;
        steps(&mut world, 2.0);
        assert_eq!(ship(&world, P1).cutter_state().progress, progress);
        world.interact(P1, SystemAction::SetMain { closed: true });
        steps(&mut world, 1.0);
        assert!(ship(&world, P1).beam_on, "the auto-cutter carries on");

        // With the scanners dark the backup set reaches a quarter as far.
        world.cutter_job(P1, crate::protocol::CutterJob::Stop);
        world.interact(P1, BREAKER);
        steps(&mut world, 0.1);
        ship_mut(&mut world, P1).scan = None;
        world.cutter_job(P1, crate::protocol::CutterJob::Scan { rock });
        assert!(ship(&world, P1).scan.is_none(), "50 m is too far now");

        // With the jets dark the tug pulls half as hard.
        fly_out(&mut world, P1);
        let pull = |world: &mut World| {
            ship_mut(world, P1).velocity = DVec3::ZERO;
            world.set_input(P1, input(crate::protocol::Vec3([1.0, 0.0, 0.0]), false));
            steps(world, 0.5);
            ship(world, P1).velocity.length()
        };
        let whole = pull(&mut world);
        world.interact(P1, SystemAction::SetBreaker { circuit: Circuit::Jets, closed: false });
        steps(&mut world, 0.1);
        let half = pull(&mut world);
        assert!((half / whole - 0.5).abs() < 0.05, "{half:.1} against {whole:.1} m/s");
    }

    #[test]
    fn a_stuck_jet_pushes_the_tug_until_it_is_switched_off() {
        let mut world = world();
        world.add_player(P1);
        go_far(&mut world, P1);
        world.set_assist(P1, false);
        systems(&mut world, P1).inject(FaultKind::Jet { jet: 2, stuck_on: true });
        steps(&mut world, 60.0);
        let speed = |world: &World| ship(world, P1).velocity.length();
        let drift = speed(&world);
        assert!(drift > 1.0, "drifting at {drift:.1} m/s");
        world.interact(P1, SystemAction::SetJet { jet: 2, enabled: false });
        steps(&mut world, 0.1);
        let after = speed(&world);
        steps(&mut world, 5.0);
        assert_eq!(speed(&world), after);
    }

    /// Everything the players are sent over a while, with one hidden fault.
    fn told_with(fault: FaultKind, listening: impl Fn(&mut World)) -> Vec<(PlayerId, ServerMsg)> {
        let mut world = pair_and_solo();
        systems(&mut world, P1).inject(fault);
        listening(&mut world);
        listen(&mut world, 90.0)
    }

    #[test]
    fn where_a_fault_is_never_reaches_a_client_until_the_crew_finds_it() {
        // The same tug with the same fault in two places: whatever panels are
        // open, on either tug, the players are sent the same messages.
        for system in TugSystem::ALL {
            let listening = |world: &mut World| {
                let tug = tug_of(world, P1);
                world.open_system(P1, Some(system));
                world.open_system(P3, Some(system));
                world.patch_in(P3, Some(tug));
            };
            let sites = [
                (FaultKind::hole(1, 0, 0.004), FaultKind::hole(1, 5, 0.004)),
                (FaultKind::hole(0, 2, 0.004), FaultKind::hole(2, 2, 0.004)),
                (FaultKind::RadiatorLeak { panel: 0 }, FaultKind::RadiatorLeak { panel: 2 }),
            ];
            for (here, there) in sites {
                let same = told_with(here, listening) == told_with(there, listening);
                assert!(same, "with {system:?} open, the messages tell {here:?} from {there:?}");
            }
        }

        // A chafed wire shows on the breaker board's meters, so only someone
        // with the board open can tell which it is before the main trips.
        let shorts = [Circuit::Pumps, Circuit::Sensors].map(|circuit| FaultKind::Short { circuit, trips: 0 });
        for system in [None, Some(TugSystem::Thermal), Some(TugSystem::Hull)] {
            let listening = |world: &mut World| world.open_system(P1, system);
            let same = told_with(shorts[0], listening) == told_with(shorts[1], listening);
            assert!(same, "with {system:?} open, the messages tell which circuit is chafed");
        }
        let board = |world: &mut World| world.open_system(P1, Some(TugSystem::Power));
        assert!(told_with(shorts[0], board) != told_with(shorts[1], board));
    }

    #[test]
    fn gauges_go_to_whoever_has_the_panel_open_and_nothing_to_the_other_tug() {
        let mut world = pair_and_solo();
        let (tug, other) = (tug_of(&world, P1), tug_of(&world, P3));
        world.open_system(P2, Some(TugSystem::Hull));
        let heard = listen(&mut world, 1.0);

        assert!(last_state(&heard, P1, tug).unwrap().page.is_none(), "P1 has nothing open");
        assert!(matches!(last_state(&heard, P2, tug).unwrap().page, Some(SystemPage::Hull(_))));
        let open = last_state(&heard, P1, tug).unwrap().panels.clone();
        assert_eq!(open, [PanelUse { player: P2, system: TugSystem::Hull }], "P1 sees where P2 is working");
        assert!(last_state(&heard, P3, tug).is_none() && last_state(&heard, P1, other).is_none());

        // Patched in, P3 reads the other tug and still hears how their own stands.
        world.patch_in(P3, Some(tug));
        world.open_system(P3, Some(TugSystem::Power));
        let heard = listen(&mut world, 1.0);
        let state = last_state(&heard, P3, tug).unwrap();
        assert!(state.read_only && matches!(state.page, Some(SystemPage::Power(_))));
        assert!(!last_state(&heard, P3, other).unwrap().read_only);

        // Reading isn't working: a switch P3 throws is on their own tug.
        world.interact(P3, BREAKER);
        listen(&mut world, 0.2);
        assert!(ship(&world, P1).systems.switches().breakers[Circuit::Sensors as usize]);
        assert!(!ship(&world, P3).systems.switches().breakers[Circuit::Sensors as usize]);

        world.patch_in(P3, None);
        assert!(last_state(&listen(&mut world, 1.0), P3, tug).is_none());
        world.patch_in(P3, Some(EntityId(9_999)));
        world.patch_in(P3, Some(other));
        assert_eq!(world.players[&P3].desk.patched, None, "nobody patches into their own tug, or no tug");
    }

    #[test]
    fn a_probe_answers_only_whoever_probed_and_one_at_a_time() {
        let mut world = pair_and_solo();
        let tug = tug_of(&world, P1);
        world.patch_in(P3, Some(tug));
        systems(&mut world, P1).inject(FaultKind::hole(2, 4, 0.003));
        listen(&mut world, 0.5);

        let probe = |panel| SystemAction::Probe { zone: 2, panel };
        world.interact(P1, probe(4));
        world.interact(P1, probe(3));
        world.interact(P2, probe(0));
        let heard = listen(&mut world, 0.5);
        let readings: Vec<(PlayerId, u32, f64)> = heard
            .iter()
            .filter_map(|(to, msg)| match msg {
                ServerMsg::Probe { panel, signal, .. } => Some((*to, *panel, *signal)),
                _ => None,
            })
            .collect();
        let [(P1, 4, loud), (P2, 0, faint)] = readings[..] else { panic!("{readings:?}") };
        assert!(loud > 0.9 && faint < 0.1);
        let refused = ServerMsg::SystemRefused { action: probe(3), reason: SystemRefusal::Busy };
        assert!(heard.contains(&(P1, refused)), "P1's probe was still listening");
        assert!(
            !heard.iter().any(|(_, m)| matches!(m, ServerMsg::SystemEvent { event: SystemEvent::Acted { .. }, .. }))
        );

        listen(&mut world, PROBE_TIME);
        world.interact(P1, probe(3));
        assert!(matches!(world.take_private()[..], [(P1, ServerMsg::Probe { panel: 3, .. })]));
    }

    #[test]
    fn a_flood_of_switch_throws_reaches_the_crewmate_as_a_few_messages() {
        let mut world = pair_and_solo();
        listen(&mut world, 1.0);
        // Each player's throws that the crewmate hears of, and the states the crewmate is sent.
        let tick = |world: &mut World| {
            world.step(DT);
            let heard: Vec<ServerMsg> =
                world.take_private().into_iter().filter(|(to, _)| *to == P2).map(|(_, m)| m).collect();
            let acted = |by: PlayerId| {
                let theirs = |m: &&ServerMsg| match m {
                    ServerMsg::SystemEvent { event: SystemEvent::Acted { player, .. }, .. } => *player == by,
                    _ => false,
                };
                heard.iter().filter(theirs).count()
            };
            (acted(P1), acted(P2), heard.iter().filter(|m| matches!(m, ServerMsg::Systems(_))).count())
        };
        for turn in 0..3_000 {
            world.interact(P1, SystemAction::SetVent { open: turn % 2 == 0 });
        }
        world.interact(P2, SystemAction::SetHatch { hatch: 0, open: false });
        assert_eq!(tick(&mut world), (ACTIONS_PER_TICK as usize, 1, 1), "one state, however many throws");
        world.interact(P1, SystemAction::SetVent { open: true });
        assert_eq!(tick(&mut world), (1, 0, 1), "the next tick starts afresh");
    }

    #[test]
    fn a_hint_goes_only_to_a_crew_of_one_in_their_own_tug() {
        let mut world = pair_and_solo();
        let (pair, solo) = (tug_of(&world, P1), tug_of(&world, P3));
        for player in [P1, P3] {
            systems(&mut world, player).inject(FaultKind::RadiatorLeak { panel: 1 });
        }
        world.patch_in(P1, Some(solo));
        let heard = listen(&mut world, 70.0);
        assert_eq!(last_state(&heard, P3, solo).unwrap().hint, Some(SystemHint::RadiatorPanel { panel: 1 }));
        let hinted = |s: &SystemsState| s.hint.is_some();
        let leaked = heard.iter().any(|(to, m)| *to != P3 && matches!(m, ServerMsg::Systems(s) if hinted(s)));
        assert!(!leaked, "no hint for the pair, nor for P1 looking on");

        // P2 leaves, and P1 is alone with a fault that has been open a while.
        world.remove_player(P2);
        assert_eq!(
            last_state(&listen(&mut world, 1.0), P1, pair).unwrap().hint,
            Some(SystemHint::RadiatorPanel { panel: 1 })
        );
    }

    #[test]
    fn a_player_with_an_idle_crewmate_gets_a_lone_crews_hints_until_the_crewmate_is_back() {
        let mut world = pair_and_solo();
        let tug = tug_of(&world, P1);
        systems(&mut world, P1).inject(FaultKind::RadiatorLeak { panel: 1 });
        let hint = |heard: &[(PlayerId, ServerMsg)]| last_state(heard, P1, tug).unwrap().hint;
        assert_eq!(hint(&listen_without(&mut world, 110.0, &[P2])), None, "P2 may only be watching");
        let look = Some(SystemHint::RadiatorPanel { panel: 1 });
        assert_eq!(hint(&listen_without(&mut world, 12.0, &[P2])), look, "P2 has been away for two minutes");
        assert_eq!(hint(&listen(&mut world, 1.0)), None, "P2 is back");
    }

    #[test]
    fn a_player_can_clean_the_window_while_an_idle_crewmate_has_the_beam() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        fly_out(&mut world, P1);
        let away = &[P2];
        listen_without(&mut world, 121.0, away);
        let rock = nearest_rock(&world, Resource::Iron);
        hold_still(&mut world, rock);
        face_rock(&mut world, P1, rock, 30.0);
        world.cutter_job(P2, CutterJob::Auto { on: true });
        start_cut(&mut world, P2, rock);
        listen_without(&mut world, 2.0, away);
        assert!(world.players[&P2].is_idle());
        assert!(ship(&world, P1).beam_on, "blocked: {:?}", ship(&world, P1).blocked);

        // The slide can't change under the beam, and the beam isn't P1's to stop.
        let laser = |closed| SystemAction::SetBreaker { circuit: Circuit::Laser, closed };
        let refused = |heard: &[(PlayerId, ServerMsg)]| {
            heard.iter().any(|(_, m)| matches!(m, ServerMsg::SystemRefused { reason: SystemRefusal::LaserOn, .. }))
        };
        world.interact(P1, SystemAction::IndexSlide);
        assert!(refused(&listen_without(&mut world, 0.2, away)));

        // But anyone aboard can open the laser's breaker.
        world.interact(P1, laser(false));
        listen_without(&mut world, 0.2, away);
        world.interact(P1, SystemAction::IndexSlide);
        assert!(!refused(&listen_without(&mut world, 8.0, away)));
        let SystemPage::Optics(optics) = ship(&world, P1).systems.page(TugSystem::Optics) else { panic!() };
        assert_eq!((optics.deposits, optics.work), ([0.0; 3], None));
        world.interact(P1, laser(true));
        listen_without(&mut world, 1.0, away);
        assert!(ship(&world, P1).beam_on, "the auto-cutter takes up the cut again");
    }

    #[test]
    fn two_people_on_one_panel_share_the_work_without_undoing_each_other() {
        let mut world = pair_and_solo();
        let tug = tug_of(&world, P1);
        listen(&mut world, 0.5);
        // Both press the same breaker at once: it ends open, and says so once.
        world.interact(P1, BREAKER);
        world.interact(P2, BREAKER);
        // Both reach for the purge: one charge goes.
        world.interact(P1, SystemAction::Purge);
        world.interact(P2, SystemAction::Purge);
        // Both patch the same panel: one patch goes.
        let tape = SystemAction::Patch { zone: 0, panel: 0, patch: HullPatch::Kapton };
        world.interact(P1, tape);
        world.interact(P2, tape);
        let heard = listen(&mut world, 0.2);

        let state = last_state(&heard, P2, tug).unwrap();
        assert!(!state.switches.breakers[Circuit::Sensors as usize]);
        let refusals: Vec<_> = heard
            .iter()
            .filter_map(|(to, m)| match m {
                ServerMsg::SystemRefused { reason, .. } => Some((*to, *reason)),
                _ => None,
            })
            .collect();
        assert_eq!(refusals, [(P2, SystemRefusal::Busy), (P2, SystemRefusal::AlreadyPatched)]);
        let acted = |to: PlayerId| {
            let mine = heard.iter().filter(|(id, _)| *id == to);
            mine.filter(|(_, m)| {
                matches!(m, ServerMsg::SystemEvent { event: SystemEvent::Acted { player: P1, .. }, .. })
            })
            .count()
        };
        assert_eq!((acted(P1), acted(P2), acted(P3)), (3, 3, 0), "each hears what the other did");
    }

    #[test]
    fn repairs_outlast_a_crewmate_leaving_and_a_seat_swap() {
        let mut world = pair_and_solo();
        let tug = tug_of(&world, P1);
        systems(&mut world, P1).inject(FaultKind::hole(1, 3, 0.003));
        // P2 shuts the hatches, patches, and drops out while the epoxy cures.
        world.open_system(P2, Some(TugSystem::Hull));
        world.interact(P2, SystemAction::SetHatch { hatch: 0, open: false });
        world.interact(P2, SystemAction::Patch { zone: 1, panel: 3, patch: HullPatch::Epoxy });
        listen(&mut world, 1.0);
        world.remove_player(P2);
        world.open_system(P1, Some(TugSystem::Hull));
        let heard = listen(&mut world, 1.0);
        let state = last_state(&heard, P1, tug).unwrap();
        assert!(!state.switches.hatches[0], "the hatch stays as P2 left it");
        assert_eq!(state.panels, [PanelUse { player: P1, system: TugSystem::Hull }]);
        let Some(SystemPage::Hull(page)) = &state.page else { panic!() };
        assert!(page.patches[0].curing.is_some());
        listen(&mut world, 31.0);
        assert!(ship(&world, P1).systems.faults().is_empty(), "the patch cured without P2");

        // P2 comes back to the free seat, and they swap: the panel stays up.
        world.add_player(P2);
        assert!(world.take_seat(P1, tug, Seat::Cutter));
        let heard = listen(&mut world, 1.0);
        assert!(last_state(&heard, P1, tug).unwrap().page.is_some());
        world.interact(P1, SystemAction::SetHatch { hatch: 0, open: true });
        assert!(ship(&world, P1).systems.switches().hatches[0], "either seat works any switch");
    }

    #[test]
    fn docking_mid_repair_hands_the_job_to_the_bay_and_the_board_pays() {
        let mut world = pair_and_solo();
        let tug = tug_of(&world, P1);
        world.mission.delivered.iron = 20.0;
        let before = world.held().nickel_iron;
        for fault in [FaultKind::RadiatorLeak { panel: 1 }, FaultKind::BusFault, FaultKind::hole(2, 2, 0.004)] {
            systems(&mut world, P1).inject(fault);
        }
        listen(&mut world, 5.0);
        // Half way through a slide change, with the hatches shut and tape on the hole.
        world.interact(P2, SystemAction::SetHatch { hatch: 1, open: false });
        world.interact(P2, SystemAction::Patch { zone: 2, panel: 2, patch: HullPatch::Kapton });
        world.interact(P1, SystemAction::IndexSlide);
        world.interact(P1, SystemAction::SetBus { bus: PowerBus::B });
        listen(&mut world, 1.0);
        let working = |world: &World| match ship(world, P1).systems.page(TugSystem::Optics) {
            SystemPage::Optics(page) => page.work.map(|w| w.kind),
            _ => unreachable!(),
        };
        assert_eq!(working(&world), Some(OpticsWork::Indexing));
        park_at_dock(&mut world, P1);
        let heard = listen(&mut world, 3.0);
        assert_eq!(working(&world), None, "the slide change finishes alongside");
        let board = last_state(&heard, P1, tug).unwrap().bay.as_ref().expect("a job board alongside");
        assert!(board.job.is_some() && board.stock.nickel_iron == before, "{board:?}");
        assert!(board.held.iter().any(|h| h.heavy), "bus A waits for an overhaul: {board:?}");

        listen(&mut world, 90.0);
        let s = &ship(&world, P1).systems;
        assert!(s.faults().iter().all(|(kind, _)| *kind == FaultKind::BusFault), "{:?}", s.faults());
        assert_eq!(world.mission.repair_iron, 8.0 + 1.0, "a radiator panel and hull plate");
        assert_eq!(world.held().nickel_iron, before - 9.0, "the board pays");
        assert_eq!(s.switches().bus, PowerBus::B, "the bay leaves the workaround in place");
        assert!(world.repair_notes().iter().any(|note| note.value == "needs an overhaul"));
    }

    #[test]
    fn the_board_says_which_repairs_a_wait_would_leave_undone() {
        let mut world = pair_and_solo();
        for fault in [FaultKind::BusFault, FaultKind::RadiatorLeak { panel: 1 }, FaultKind::PumpWear] {
            systems(&mut world, P1).inject(fault);
        }
        listen(&mut world, 120.0);
        park_at_dock(&mut world, P1);
        listen(&mut world, 60.0);
        let row = |world: &World| {
            let label = format!("Tug {}", ship(world, P1).tug + 1);
            world.repair_notes().into_iter().find(|note| note.label == label).expect("a row for the damaged tug")
        };
        assert_eq!(world.held().nickel_iron, 0.0, "nothing for a radiator panel or a pump");
        let note = row(&world);
        assert_eq!(note.value, "needs an overhaul");
        assert!(note.detail.contains("2 other repairs are short of parts"), "{note:?}");

        // With no electronics left, an overhaul can't mend bus A either.
        while world.campaign.ledger().spares.electronics > 0 {
            world.campaign.use_spare(Spare::Electronics).unwrap();
        }
        assert_eq!(row(&world).value, "repairs on hold");
    }

    #[test]
    fn a_wait_overhauls_every_tug_for_what_the_board_promised() {
        let mut world = pair_and_solo();
        world.mission.delivered.iron = 20.0;
        let spares = world.campaign.ledger().spares;
        for fault in [FaultKind::BusFault, FaultKind::PumpWear, FaultKind::Jet { jet: 1, stuck_on: true }] {
            systems(&mut world, P1).inject(fault);
        }
        systems(&mut world, P3).inject(FaultKind::RadiatorLeak { panel: 0 });
        listen(&mut world, 120.0);
        // Straight into the berths, and the vote before the bay gets to work.
        for ship in world.ships.values_mut() {
            ship.dock = super::super::docking::Dock::Docked;
        }
        world.step(DT);
        assert_eq!(world.overhaul_bill().nickel_iron, 5.0 + 3.0 + 8.0);
        world.outlook_in = 0.0;
        let Some(ServerMsg::Outlook { waits, .. }) = world.outlook() else { panic!("docked crews see the outlook") };
        assert!(world.propose_wait(P1, 2.0).is_some());
        world.vote_wait(P2, true, 2.0);
        world.vote_wait(P3, true, 2.0);
        for _ in 0..300 {
            world.step(DT);
            if world.mission.last_wait.is_some() {
                break;
            }
        }
        assert!(world.mission.last_wait.is_some(), "the wait ran");

        for ship in world.ships.values() {
            assert!(ship.systems.faults().is_empty() && ship.systems.lights() == [SystemStatus::Nominal; 5]);
            assert_eq!(ship.effects.cutter_power, 1.0);
        }
        assert_eq!(world.campaign.ledger().spares.electronics, spares.electronics - 1, "bus A took a set");
        let promised = waits[1].lines.iter().find(|l| l.line == crate::protocol::Line::NickelIron).unwrap().held;
        assert!((world.held().nickel_iron - promised).abs() < 0.01, "{} t, not {promised}", world.held().nickel_iron);
        let done = |world: &World| world.repair_notes().iter().filter(|n| n.value == "overhaul done").count();
        assert_eq!(done(&world), 2);
        fly_out(&mut world, P1);
        world.step(DT);
        assert_eq!(done(&world), 1, "the note goes once the tug flies");
    }

    #[test]
    fn tugs_keep_their_wounds_until_the_leg_and_an_expedition_starts_with_new_ones() {
        let mut world = pair_and_solo();
        systems(&mut world, P1).inject(FaultKind::BusFault);
        listen(&mut world, 70.0);
        assert!(!ship(&world, P1).systems.switches().main);
        // Nothing to pay with but the ledger's electronics.
        world.ready_systems(1);
        assert!(ship(&world, P1).systems.switches().main && ship(&world, P1).systems.faults().is_empty());

        world.campaign.use_spare(Spare::Electronics).unwrap();
        world.campaign = super::super::window::new_expedition();
        world.start_stop();
        assert_eq!(world.campaign.ledger().spares.electronics, 6, "a new expedition has all its spares");
        assert!(world.repair_notes().is_empty());
    }

    #[test]
    fn a_restarted_server_draws_faults_from_the_belts_seed() {
        // Which faults an hour's work brings each tug, by when they came.
        let faults = |belt_seed: u64, stops: usize| {
            let mut world = world();
            world.add_player(P1);
            for _ in 1..stops {
                world.bring_in(Lines { water: 20.0, nickel_iron: 500.0, pgm_ore: 500.0, ..Lines::ZERO });
                world.step(DT);
                assert!(world.vote_leave(P1, true));
                fly_on(&mut world);
            }
            world.campaign_changed();
            let save = Save { belt_seed, ..world.take_save().unwrap() };
            let mut back = World::resume(WorldConfig { seed: 1, quota_scale: 1.0 }, save);
            let work = Inputs { crew: Crew::Pair, debris_flux: 0.3, jet_duty: 0.5, practice: 1e4, ..Inputs::IDLE };
            let mut seen = Vec::new();
            for ship in back.ships.values_mut() {
                for second in 0..3600 {
                    let before = ship.systems.faults().len();
                    ship.systems.step(&work, 1.0);
                    if ship.systems.faults().len() != before {
                        seen.push((ship.tug, second, ship.systems.faults()));
                    }
                }
            }
            assert!(!seen.is_empty(), "an hour without a fault proves nothing");
            seen
        };
        for stops in [1, 2] {
            assert_eq!(faults(7, stops), faults(7, stops), "a belt's seed replays them");
            assert_ne!(faults(7, stops), faults(8, stops), "stop {stops} brings the same faults after any restart");
        }
    }

    #[test]
    fn changing_tugs_shuts_the_panels_and_a_new_expedition_brings_fresh_tugs() {
        let mut world = world();
        world.add_player(P1);
        world.add_player(P2);
        let (first, second) = (tug_of(&world, P1), other_tug(&world, P1));
        world.open_system(P2, Some(TugSystem::Jets));
        world.patch_in(P2, Some(second));
        assert!(world.take_seat(P2, second, Seat::Pilot));
        let heard = listen(&mut world, 1.0);
        let state = last_state(&heard, P2, second).unwrap();
        assert!(!state.read_only && state.page.is_none());
        assert!(last_state(&heard, P2, first).is_none());

        go_far(&mut world, P1);
        systems(&mut world, P1).inject(FaultKind::BusFault);
        steps(&mut world, 70.0);
        assert!(!ship(&world, P1).systems.switches().main);
        world.campaign = super::super::window::new_expedition();
        world.start_stop();
        assert!(ship(&world, P1).systems.faults().is_empty() && ship(&world, P1).systems.switches().main);
        assert_eq!(ship(&world, P1).effects.cutter_power, 1.0);
    }

    #[test]
    fn a_tug_left_out_in_the_belt_waits_as_it_was() {
        let mut world = pair_and_solo();
        let tug = tug_of(&world, P3);
        systems(&mut world, P3).inject(FaultKind::Jet { jet: 0, stuck_on: true });
        systems(&mut world, P3).inject(FaultKind::hole(0, 0, 0.008));
        listen(&mut world, 60.0);
        world.remove_player(P3);
        let before = world.ships[&tug].systems.page(TugSystem::Hull);
        listen(&mut world, 120.0);
        let after = &world.ships[&tug];
        let (SystemPage::Hull(was), SystemPage::Hull(is)) = (before, after.systems.page(TugSystem::Hull)) else {
            panic!()
        };
        assert_eq!((was.pressures, was.makeup), (is.pressures, is.makeup));
        assert!(after.velocity.length() < 1e-6, "its stuck jet is shut down with nobody aboard");
        world.add_player(P4);
        let heard = listen(&mut world, 2.0);
        let state = last_state(&heard, P4, tug).unwrap();
        assert!(state.alerts.iter().any(|a| a.symptom == Symptom::JetStuck), "{:?}", state.alerts);
    }

    #[test]
    fn every_expedition_starts_calm_for_a_crew_new_to_the_tug() {
        for seed in 0..6 {
            let mut world = World::new(super::super::WorldConfig { seed, quota_scale: 1.0 });
            world.add_player(P1);
            world.add_player(P2);
            go_far(&mut world, P1);
            for _ in 0..(235.0 / DT) as usize {
                // The worst the belt can do.
                ship_mut(&mut world, P1).strain.strikes = 0.1;
                ship_mut(&mut world, P1).strain.spikes = 1.0;
                world.step(DT);
            }
            assert!(ship(&world, P1).systems.faults().is_empty());
        }
    }
}
