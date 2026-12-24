//! Stage 2, the mid belt, as the game plays it today: the one place to tune
//! the stop.
//!
//! Water, its loan and the window are the campaign's own: 19.6 kt of water to
//! leave on window day 0, which only the drones can gather, so a crew cracks
//! ice faces and then waits for the harvest. The numbers marked INTERIM
//! replace the campaign's, because the crew still hauls every tonne of metal
//! and ore by hand with a stock tug. The arithmetic is in
//! docs/design/systems/burn-window.md, "In the game".

use super::campaign::StagePlan;

/// Water in the tanks on arrival, kt: the abort reserve. The stage table
/// leaves it to the stop.
const WATER_ABOARD: f64 = 3.0;
/// INTERIM. Targets, standard t. The stage table's are 900 and 240. Their
/// floors are the campaign's share of them (0.6): 54 and 42 t.
const NICKEL_IRON: f64 = 90.0;
const PGM_ORE: f64 = 70.0;
/// INTERIM. The long way round is offered only while it leaves at least this
/// many days of the next window, which is the mid belt's again until the outer
/// belt is built. The campaign allows for the outer belt's longer one.
const DAYS_LEFT_BY_LONG_WAY: f64 = 20.0;

/// Puts the stop's numbers into the mid belt's `plan`. `scale` is the
/// server's `QUOTA_SCALE`: it multiplies every amount.
pub fn adjust(plan: &mut StagePlan, scale: f64) {
    plan.water_open *= scale;
    plan.shield_lendable *= scale;
    plan.carried.water += WATER_ABOARD * scale;
    plan.base_targets.nickel_iron = NICKEL_IRON * scale;
    plan.base_targets.pgm_ore = PGM_ORE * scale;
    // Leaving d days in arrives d(1 + d/2L) days late: solved for d.
    let (leg, late) = (plan.next_leg_days, plan.window_days - DAYS_LEFT_BY_LONG_WAY);
    plan.long_way_until = leg * ((1.0 + 2.0 * late / leg).sqrt() - 1.0);
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::game::campaign::{Campaign, Departure, Line, StageId};
    use crate::game::harvesters::{FaceCracked, FaceFrame, Harvest, HarvestConfig};
    use crate::protocol::EntityId;

    fn plan() -> StagePlan {
        let mut plan = StagePlan::on_time(StageId::MidBelt);
        adjust(&mut plan, 1.0);
        plan
    }

    #[test]
    fn the_floors_and_targets_on_arrival() {
        let plan = plan();
        for (line, floor, target) in
            [(Line::Water, 9.6, 19.6), (Line::NickelIron, 54.0, 90.0), (Line::PgmOre, 42.0, 70.0)]
        {
            assert!((plan.floor(line, 0.0) - floor).abs() < 1e-9, "{line:?}");
            assert!((plan.target(line, 0.0) - target).abs() < 1e-9, "{line:?}");
        }
    }

    /// kt of water over the target on each day of the window, for a crew that
    /// cracked `faces` faces to `loose` on arrival, 500 m to 1,000 m out, and
    /// then only waits.
    fn surplus(faces: u32, loose: f64) -> Vec<f64> {
        let plan = plan();
        let mut harvest = Harvest::new(HarvestConfig::for_plan(&plan, 1.0), DVec3::ZERO);
        for rock in 0..faces {
            let position = DVec3::X * (500.0 + 500.0 * f64::from(rock) / f64::from(faces));
            let frame = FaceFrame { at: DVec3::Z, right: DVec3::X, up: DVec3::Y };
            let rock = EntityId(rock);
            harvest.crack_face(FaceCracked { rock, position, frame, loose, cells: [255; 8], burst: 0 });
        }
        let projection = harvest.project(60.0, |day| plan.spread(day));
        projection.by_day.iter().map(|d| d.water - plan.target(Line::Water, d.day)).collect()
    }

    fn best_day(surplus: &[f64]) -> usize {
        (0..surplus.len()).max_by(|&a, &b| surplus[a].total_cmp(&surplus[b])).unwrap()
    }

    #[test]
    fn no_crew_leaves_on_target_without_waiting_and_none_should_wait_to_the_close() {
        for faces in 1..=9 {
            let surplus = surplus(faces, 0.875);
            assert!(surplus[0] < -16.0, "the tanks are nearly empty on arrival");
            let best = best_day(&surplus);
            assert!(best > 0 && best < 60, "{faces} faces: best on day {best}");
            assert!(surplus[60] < surplus[best] - 0.2, "{faces} faces: waiting on costs water");
        }
    }

    #[test]
    fn six_faces_meet_the_water_target_and_each_one_more_moves_the_best_day() {
        // The auto-crazer calls a face at 85% loose, which is 55 cells of 64.
        let auto = 55.0 / 64.0;
        let peak = |faces: u32| {
            let surplus = surplus(faces, auto);
            let day = best_day(&surplus);
            (day, surplus[day])
        };
        assert!(peak(5).1 < 0.0 && peak(6).1 > 0.0, "{:?} and {:?}", peak(5), peak(6));
        let days: Vec<_> = (2..=8).map(|faces| peak(faces).0).collect();
        assert!(days.windows(2).all(|d| d[0] < d[1]), "each face is worth more days: {days:?}");
        // A hand that cracks whole faces needs one fewer.
        assert!(best_day(&surplus(5, 1.0)) < 60 && surplus(5, 1.0).iter().any(|&kt| kt > 0.0));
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
    fn a_shield_loan_goes_onto_the_next_stops_target() {
        let mut campaign = Campaign::starting_at(StageId::MidBelt);
        let plan = campaign.begin_stage_with(|plan| adjust(plan, 1.0)).unwrap();
        assert_eq!(plan.shield_lendable, 10.0);
        let held = crate::game::campaign::Lines { water: plan.floor(Line::Water, 0.0), ..plan.base_targets };
        campaign.depart(Departure { day: 0.0, held }).unwrap();
        campaign.choose(crate::game::campaign::FailureChoice::ShieldLoan).unwrap();
        campaign.visit(StageId::MidBelt);
        let next = campaign.begin_stage_with(|plan| adjust(plan, 1.0)).unwrap();
        assert!((next.owed.water - 10.0).abs() < 1e-9, "the loan is on the next target");
        assert!((next.target(Line::Water, 0.0) - 29.6).abs() < 1e-9);
    }
}
