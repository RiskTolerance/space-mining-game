//! Stage 2, the mid belt, on interim numbers: the one place to tune the stop
//! the game plays today.
//!
//! The campaign's stage table asks for 19.6 kt of water here, which only the
//! harvester drones can gather, and the drones aren't connected yet. Until
//! they are, the numbers below replace the table's, small enough for a crew of
//! one to four to meet by hand. The arithmetic is in
//! docs/design/systems/burn-window.md, "In the game".
//!
//! When the harvesters are connected, everything marked INTERIM goes, and the
//! stop runs on the campaign's own plan. Every other number (the window's
//! length, the swarm's drift, how water's target rises) is already the
//! campaign's.

use super::burn_window::TONNES_PER_KILOTONNE;
use super::campaign::StagePlan;

/// INTERIM. Water to leave on window day 0, t. The stage table's is 19,600 t.
const WATER: f64 = 300.0;
/// INTERIM. The most water one shield loan lends, t, which puts the water
/// floor at 180 t. The campaign's is 10,000 t.
const LOAN: f64 = 120.0;
/// INTERIM. The shield lends no more than this many loans before the crew
/// refills some, t: after three, the floor is the whole of `WATER`.
const LOANS_IN_ALL: f64 = 3.0;
/// INTERIM. Water in the tanks on arrival, t: about what the tugs burn while a
/// crew fills the lines by hand. The stage table has none.
const WATER_ABOARD: f64 = 60.0;
/// INTERIM. Targets, standard t. The stage table's are 900 and 240. Their
/// floors are the campaign's share of them (0.6): 72 and 54 t.
const NICKEL_IRON: f64 = 120.0;
const PGM_ORE: f64 = 90.0;
/// INTERIM. Loose ice the Meridian's drones gather for each day waited, t,
/// while the swarm is as dense as on window day 0. It stands in for the
/// harvest of cracked ice faces, and thins with the swarm the same way.
const LOOSE_ICE_PER_DAY: f64 = 15.0;
/// INTERIM. The long way round is offered only while it leaves at least this
/// many days of the next window, which is the mid belt's again until the outer
/// belt is built. The campaign allows for the outer belt's longer one.
const DAYS_LEFT_BY_LONG_WAY: f64 = 20.0;

/// Puts the interim numbers into the mid belt's `plan`. `scale` is the
/// server's `QUOTA_SCALE`: it multiplies every amount.
pub fn adjust(plan: &mut StagePlan, scale: f64) {
    let kt = scale / TONNES_PER_KILOTONNE;
    plan.water_open = WATER * kt;
    plan.shield_lendable = (LOAN * kt).min(LOANS_IN_ALL * LOAN * kt - plan.owed.water).max(0.0);
    plan.carried.water += WATER_ABOARD * kt;
    plan.base_targets.nickel_iron = NICKEL_IRON * scale;
    plan.base_targets.pgm_ore = PGM_ORE * scale;
    // Leaving d days in arrives d(1 + d/2L) days late: solved for d.
    let (leg, late) = (plan.next_leg_days, plan.window_days - DAYS_LEFT_BY_LONG_WAY);
    plan.long_way_until = leg * ((1.0 + 2.0 * late / leg).sqrt() - 1.0);
}

/// kt of loose ice the drones bring in over `days` from window day `from`:
/// the day rate times the swarm's density, spread⁻³, summed over the wait.
pub fn loose_ice(plan: &StagePlan, scale: f64, from: f64, days: f64) -> f64 {
    let gathered_by = |day: f64| -plan.spread(day).powi(-2) / (2.0 * plan.spread_per_day);
    let full_days = gathered_by(from + days) - gathered_by(from);
    loose_ice_per_day(scale) * full_days.max(0.0)
}

/// kt a day while the swarm is as dense as on window day 0.
pub fn loose_ice_per_day(scale: f64) -> f64 {
    LOOSE_ICE_PER_DAY * scale / TONNES_PER_KILOTONNE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::campaign::{Campaign, Departure, Line, StageId};

    fn plan() -> StagePlan {
        let mut plan = StagePlan::on_time(StageId::MidBelt);
        adjust(&mut plan, 1.0);
        plan
    }

    #[test]
    fn the_floors_are_six_tenths_of_the_targets_on_arrival() {
        let plan = plan();
        for (line, floor, target) in
            [(Line::Water, 0.18, 0.3), (Line::NickelIron, 72.0, 120.0), (Line::PgmOre, 54.0, 90.0)]
        {
            assert!((plan.floor(line, 0.0) - floor).abs() < 1e-9, "{line:?}");
            assert!((plan.target(line, 0.0) - target).abs() < 1e-9, "{line:?}");
        }
    }

    #[test]
    fn waiting_pays_for_about_four_weeks_then_costs() {
        let plan = plan();
        let gain = |day: f64| loose_ice(&plan, 1.0, 0.0, day) - (plan.target(Line::Water, day) - plan.water_open);
        let best = (1..=60).max_by(|&a, &b| gain(f64::from(a)).total_cmp(&gain(f64::from(b)))).unwrap();
        assert!((24..=30).contains(&best), "the surplus peaks on day {best}");
        assert!((0.11..0.14).contains(&gain(f64::from(best))), "at {} kt", gain(f64::from(best)));
        assert!(gain(60.0) < 0.5 * gain(f64::from(best)), "and most of it is gone by the close");
    }

    #[test]
    fn two_waits_gather_what_one_long_one_does() {
        let plan = plan();
        let split = loose_ice(&plan, 1.0, 0.0, 10.0) + loose_ice(&plan, 1.0, 10.0, 12.0);
        assert!((split - loose_ice(&plan, 1.0, 0.0, 22.0)).abs() < 1e-12);
        assert_eq!(loose_ice(&plan, 1.0, 5.0, 0.0), 0.0);
    }

    #[test]
    fn any_departure_at_the_floors_can_be_covered_and_leaves_a_window_to_arrive_in() {
        for day in 0..=60 {
            let day = f64::from(day);
            let mut campaign = Campaign::starting_at(StageId::MidBelt);
            let plan = campaign.begin_stage_with(|plan| adjust(plan, 1.0)).unwrap();
            let mut held = plan.carried;
            for &line in plan.lines() {
                held[line] = plan.floor(line, day);
            }
            let report = campaign.depart(Departure { day, held }).unwrap();
            assert_eq!(report.ended, None, "day {day}");
            let late = report.long_way_round.map_or(0.0, |offer| offer.late_days);
            assert!(report.shield_loan.is_some() || late <= plan.window_days - DAYS_LEFT_BY_LONG_WAY + 1e-6);
        }
    }

    #[test]
    fn the_shield_stops_lending_after_three_loans() {
        let mut plan = StagePlan::on_time(StageId::MidBelt);
        plan.owed.water = 0.3;
        adjust(&mut plan, 1.0);
        assert!((plan.shield_lendable - 0.06).abs() < 1e-12, "half a loan left");
        plan.owed.water = 0.4;
        adjust(&mut plan, 1.0);
        assert_eq!(plan.floor(Line::Water, 0.0), plan.water_open, "none left: the floor is the whole leg");
    }
}
