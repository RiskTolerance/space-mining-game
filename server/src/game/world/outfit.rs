//! What the campaign's loadout makes of a tug: the numbers its flight, its
//! cutter and its systems run on. Both tugs carry the same outfit. It changes
//! between stops only, in the shop or as the next stop begins, so no upgrade
//! alters a tug in flight.
//!
//! [`effects`] words the difference between two loadouts for the shop's cards,
//! from the same numbers the tug flies on.

use super::World;
use super::flight::{EXHAUST_SPEED, MAIN_THRUST};
use super::ship::{CARGO_CAPACITY, DRY_MASS, PROPELLANT_CAPACITY, Ship};
use crate::game::burn_window::TONNES_PER_KILOTONNE;
use crate::game::campaign::{Loadout, StageId};
use crate::game::cutter::{self, CutLimits, Head, Laser, Material, Segment};
use crate::game::harvesters::HarvestConfig;
use crate::game::maintenance::{Director, Fit, ShipSystems};
use crate::game::mid_belt;
use crate::protocol::{EffectRow, TugFit};

/// The ice block the cards time a cut on, t: about the middle of what a scan offers.
const EXAMPLE_BLOCK: f64 = 25.0;
/// s between two cuts: to catch the block, line the tug up again, scan and
/// pick. The pilots in pacing.rs take about this long.
pub(super) const BETWEEN_BLOCKS: f64 = 45.0;
/// Radiator panels on each tug's coolant loop.
const RADIATOR_PANELS: f64 = 3.0;

/// The upgrades a tug carries, as the world's own code reads them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Outfit {
    /// The hull and everything bolted to it, t.
    pub(super) dry_mass: f64,
    /// Full tanks, t.
    pub(super) propellant_capacity: f64,
    /// m/s.
    pub(super) exhaust_speed: f64,
    /// The fastest a freed block can be caught, m/s.
    pub(super) catch_speed: f64,
    /// How far the cutter reads a face with the sensors on full, m.
    pub(super) scan_range: f64,
}

impl Outfit {
    pub(super) fn of(loadout: &Loadout) -> Self {
        Self {
            dry_mass: DRY_MASS + loadout.tug_extra_mass,
            propellant_capacity: PROPELLANT_CAPACITY * loadout.propellant_scale,
            exhaust_speed: EXHAUST_SPEED * loadout.exhaust_scale,
            catch_speed: loadout.catch_speed,
            scan_range: loadout.scan_range,
        }
    }

    /// Velocity change full tanks buy with an empty hold, m/s.
    fn delta_v(&self) -> f64 {
        self.exhaust_speed * ((self.dry_mass + self.propellant_capacity) / self.dry_mass).ln()
    }
}

/// The most the beam can carry, kW. The optics' shutters close on part of
/// every second, so everything that goes by the beam goes by this: the cut,
/// its reach, its heat, and the panels that show them.
fn beam_kw(loadout: &Loadout) -> f64 {
    loadout.cutter_power_kw * loadout.beam_duty
}

/// The stock head as `loadout` powers and steadies it.
pub(super) fn stock_head(loadout: &Loadout) -> Head {
    Head {
        power: beam_kw(loadout) / 1000.0,
        diodes: loadout.diodes,
        pulsed: loadout.pulsed,
        focus_tracking: if loadout.adaptive_focus { cutter::ADAPTIVE_FOCUS } else { 0.0 },
        ..Head::STOCK
    }
}

/// The lasers in the rack beside the stock one.
pub(super) fn rack(loadout: &Loadout) -> Vec<Laser> {
    let fitted = [(loadout.head_2um, Laser::Thulium), (loadout.head_3um, Laser::HydrogenFluoride)];
    fitted.into_iter().filter(|&(owned, _)| owned).map(|(_, laser)| laser).collect()
}

/// The fit of the tug's running systems.
pub(super) fn systems_fit(loadout: &Loadout) -> Fit {
    let panels = (RADIATOR_PANELS - f64::from(loadout.radiator_panels_down)).max(0.0) / RADIATOR_PANELS;
    Fit {
        fouling_scale: loadout.fouling_scale,
        rated_beam: beam_kw(loadout) * 1000.0,
        laser_efficiency: stock_head(loadout).wall_plug(),
        ..Fit::STOCK.scaled(loadout.sink_scale, loadout.radiator_scale * panels)
    }
}

pub(super) fn tug_fit(loadout: &Loadout) -> TugFit {
    let outfit = Outfit::of(loadout);
    TugFit {
        cutter_power: beam_kw(loadout) / 1000.0,
        propellant_capacity: outfit.propellant_capacity,
        catch_speed: outfit.catch_speed,
        scan_range: outfit.scan_range,
    }
}

impl World {
    /// Gives both tugs the campaign's loadout as it stands. A tug in its berth
    /// has its tanks filled at the next chance, whatever their size.
    pub(super) fn fit_out(&mut self) {
        self.fit(&self.campaign.loadout());
    }

    /// Gives both tugs `loadout`.
    pub(super) fn fit(&mut self, loadout: &Loadout) {
        let fit = systems_fit(loadout);
        for ship in self.ships.values_mut() {
            ship.outfit = Outfit::of(loadout);
            ship.laser.fit_out(stock_head(loadout), rack(loadout));
            ship.systems.set_fit(fit);
            ship.propellant = ship.propellant.min(ship.outfit.propellant_capacity);
        }
    }
}

impl Ship {
    /// Fills the tanks. Returns the propellant it took, t.
    pub(super) fn fill_tanks(&mut self) -> f64 {
        let taken = (self.outfit.propellant_capacity - self.propellant).max(0.0);
        self.propellant += taken;
        taken
    }
}

/// One number of a loadout a crew would notice, for the shop's cards.
struct Fact {
    label: &'static str,
    value: f64,
    unit: &'static str,
    decimals: usize,
    /// A lower number is the better one.
    lower: bool,
}

/// Seconds of cutting a skilled hand takes to fill the hold with nickel-iron
/// with `laser` on a tug fitted out with `fit`: two typical blocks from a cold
/// heat sink, with the sink cooling and a fresh cover slide going in while the
/// crew catches the first.
pub(super) fn hold_time(laser: &cutter::Cutter, fit: Fit) -> f64 {
    let fresh = ShipSystems::new(0, fit, Director::Scripted(Vec::new())).cut_limits();
    let material = Material::NickelIron;
    let cracks = material.typical_cracks();
    let line = [(cracks, true), (1.0 - cracks, false)];
    let line = line.map(|(length, crack)| Segment { length, crack, grain: false, pocket: false, work: 0.0 });
    let block = laser.plan(material, CARGO_CAPACITY / 2.0, material.typical_grade(), line.to_vec());
    let mut limits = fresh;
    let mut cut = || {
        let time = laser.time_through(&block, &mut limits).unwrap_or(f64::INFINITY);
        let cooled = limits.drain * BETWEEN_BLOCKS / limits.sink;
        limits = CutLimits { heat: (limits.heat - cooled).max(0.0), ..fresh };
        time
    };
    cut() + cut()
}

/// Every number a card may show, in the order it shows them. `scale` is the
/// expedition's `QUOTA_SCALE`.
fn facts(loadout: &Loadout, scale: f64) -> Vec<Fact> {
    let outfit = Outfit::of(loadout);
    let mut laser = cutter::Cutter::new(Head::STOCK);
    laser.fit_out(stock_head(loadout), rack(loadout));
    let (metal, ice) = (laser.head_for(Material::NickelIron), laser.head_for(Material::Ice));
    let fit = systems_fit(loadout);
    let line = HarvestConfig::fitted(loadout, scale);
    let watts = beam_kw(loadout);
    let fact = |label, value, unit, decimals| Fact { label, value, unit, decimals, lower: false };
    let cost = |label, value, unit, decimals| Fact { label, value, unit, decimals, lower: true };
    vec![
        fact("Beam power", watts, "kW", 0),
        cost("60 t of nickel-iron cut by hand, heat waits included", hold_time(&laser, fit) / 60.0, "min", 1),
        cost("25 t of ice cut by hand", ice.cut_time(Material::Ice, EXAMPLE_BLOCK), "s", 0),
        fact("Ice kept from each block", ice.ice_yield() * 100.0, "%", 0),
        fact("Nickel-iron cut from up to", metal.band(Material::NickelIron).1, "m", 0),
        cost("Waste heat, cutting ice", watts * ice.waste_per_watt(), "kW", 0),
        cost("Waste heat, cutting metal", watts * metal.waste_per_watt(), "kW", 0),
        cost("Waste heat for each tonne of metal", metal.waste_per_tonne(Material::NickelIron), "MJ", 0),
        fact("Heat sink holds", fit.sink_capacity / Fit::STOCK.sink_capacity, "× stock", 0),
        fact("Radiators cool", fit.radiator_rejection / Fit::STOCK.radiator_rejection, "× stock", 1),
        fact("Optics stay clean", Fit::STOCK.fouling_scale / fit.fouling_scale, "× as long", 1),
        fact("Charge window", metal.window_scale(), "× stock", 1),
        cost("Beam's push on metal", metal.metal_push(), "× stock", 0),
        fact("Focus holds over", metal.focal_scale(), "× stock", 0),
        fact("Fastest catch", outfit.catch_speed, "m/s", 1),
        fact("Scans a rock from", outfit.scan_range, "m", 0),
        fact("Tug propellant", outfit.propellant_capacity, "t", 0),
        fact("Tug Δv, tanks full", outfit.delta_v(), "m/s", 0),
        cost("Tug, tanks empty", outfit.dry_mass, "t", 1),
        fact("Acceleration, tanks full", MAIN_THRUST / (outfit.dry_mass + outfit.propellant_capacity), "m/s²", 1),
        fact("Refinery makes", line.refinery_rate * TONNES_PER_KILOTONNE, "t of water a day", 0),
        fact("Ice drones", f64::from(line.drones), "", 0),
        fact("Drones feed the refinery from up to", line.keeps_up_to(), "m", 0),
        cost("Platinum ore to leave on target", mid_belt::pgm_ore_target(loadout, scale), "t", 0),
        cost("Water for each leg", loadout.water_per_leg_scale * 100.0, "% of stock", 0),
        fact("Burn window", StageId::MidBelt.info().window_days * loadout.window_scale, "days", 0),
    ]
}

/// What changes from loadout `without` to loadout `with`, for a card: each
/// number that reads differently.
pub(super) fn effects(without: &Loadout, with: &Loadout, scale: f64) -> Vec<EffectRow> {
    let shown = |fact: &Fact| format!("{:.*}", fact.decimals, fact.value);
    facts(without, scale)
        .iter()
        .zip(facts(with, scale))
        .filter(|(before, after)| shown(before) != shown(after))
        .map(|(before, after)| EffectRow {
            label: after.label.into(),
            from: shown(before),
            to: format!("{} {}", shown(&after), after.unit).replace(" %", "%").trim_end().into(),
            cost: (after.value > before.value) == after.lower,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::campaign::{Campaign, ResearchId, UpgradeId};

    /// What `id`'s card says for a stock expedition: label, before, after, and
    /// whether it is a price paid.
    fn rows(id: UpgradeId) -> Vec<(String, String, String, bool)> {
        let (without, with) = Campaign::new().compare_upgrade(id);
        effects(&without, &with, 1.0).into_iter().map(|r| (r.label, r.from, r.to, r.cost)).collect()
    }

    fn row(id: UpgradeId, label: &str) -> (String, String, bool) {
        let row = rows(id).into_iter().find(|r| r.0 == label);
        let (_, from, to, cost) = row.unwrap_or_else(|| panic!("{id:?} says nothing of {label:?}: {:?}", rows(id)));
        (from, to, cost)
    }

    #[test]
    fn a_card_shows_the_numbers_the_tug_flies_on() {
        let shown = |from: &str, to: &str, cost| (from.to_string(), to.to_string(), cost);
        assert_eq!(row(UpgradeId::Cutter400, "Beam power"), shown("150", "400 kW", false));
        assert_eq!(row(UpgradeId::Cutter400, "Tug, tanks empty"), shown("27.0", "28.5 t", true));
        assert_eq!(row(UpgradeId::Cutter1000, "Beam power"), shown("400", "1000 kW", false));
        assert_eq!(row(UpgradeId::Head2um, "Ice kept from each block"), shown("85", "100%", false));
        assert_eq!(row(UpgradeId::Floodlights, "Scans a rock from"), shown("100", "600 m", false));
        assert_eq!(row(UpgradeId::TugTankage, "Tug propellant"), shown("18", "26 t", false));
        assert!(row(UpgradeId::TugTankage, "Acceleration, tanks full").2, "a heavier tug is slower");
        assert!(!rows(UpgradeId::Head2um).iter().any(|r| r.0.contains("nickel-iron")), "the stock head cuts metal");
    }

    #[test]
    fn the_optics_shutters_cost_beam_power_and_so_every_cut_takes_longer() {
        let shown = |from: &str, to: &str, cost| (from.to_string(), to.to_string(), cost);
        assert_eq!(row(UpgradeId::Optics, "Optics stay clean"), shown("1.0", "2.5 × as long", false));
        assert_eq!(row(UpgradeId::Optics, "Beam power"), shown("150", "135 kW", true));
        assert_eq!(row(UpgradeId::Optics, "25 t of ice cut by hand"), shown("28", "31 s", true));
        assert_eq!(row(UpgradeId::Optics, "Waste heat, cutting metal"), shown("183", "165 kW", false));
    }

    #[test]
    fn the_cards_count_the_waits_for_the_heat_sink_in_a_hold_of_metal() {
        let hold = "60 t of nickel-iron cut by hand, heat waits included";
        let minutes = |id: UpgradeId| {
            let (from, to, cost) = row(id, hold);
            assert!(!cost, "{id:?} cuts metal sooner: {from} to {to}");
            (from.parse::<f64>().unwrap(), to.trim_end_matches(" min").parse::<f64>().unwrap())
        };
        let (stock, laser) = minutes(UpgradeId::Cutter400);
        let beam = Head::STOCK.cut_time(Material::NickelIron, CARGO_CAPACITY) / 60.0;
        assert!(stock > beam + 1.0, "{stock} min has {beam:.1} min of beam in it, and waits");
        assert!(
            (0.5..0.667).contains(&(laser / stock)),
            "at least a third less, as the summary says: {stock} to {laser} min"
        );
        let (_, sink) = minutes(UpgradeId::HeatSink);
        assert!(sink < 0.8 * stock, "the heat sink takes waits away: {stock} to {sink} min");
        let shown = |from: &str, to: &str, cost| (from.to_string(), to.to_string(), cost);
        assert_eq!(row(UpgradeId::Cutter400, "Waste heat for each tonne of metal"), shown("437", "330 MJ", false));
        assert_eq!(row(UpgradeId::Cutter400, "Waste heat, cutting metal"), shown("183", "369 kW", true));
    }

    #[test]
    fn know_how_that_only_unlocks_parts_shows_no_numbers() {
        let campaign = Campaign::new();
        for (id, does_something) in
            [(ResearchId::Machining, false), (ResearchId::PulsedMode, true), (ResearchId::DriveTuning, true)]
        {
            let (without, with) = campaign.compare_research(id);
            assert_eq!(!effects(&without, &with, 1.0).is_empty(), does_something, "{id:?}");
        }
    }

    #[test]
    fn an_open_metal_gap_takes_a_third_of_the_radiators() {
        let mut loadout = Loadout::stock();
        let whole = systems_fit(&loadout).radiator_rejection;
        loadout.radiator_panels_down = 1;
        assert!((systems_fit(&loadout).radiator_rejection / whole - 2.0 / 3.0).abs() < 1e-9);
    }
}
