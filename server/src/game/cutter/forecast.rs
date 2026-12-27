//! How long a cut will take from now, for the scan's TIME column, the cut's
//! own readout and the shop's cards: the beam's time at the pace of whoever
//! works it, and the waits while the heat sink cools.
//!
//! The forecast plays the rest of the cut with the cutter's own numbers. The
//! auto-cutter cuts at [`AUTO_SPEED`] and rests the beam from [`AUTO_HOLD_HEAT`]
//! down to [`AUTO_RESUME_HEAT`]. A hand on the beam is taken to hold the charge
//! in its window, and to rest by the same rule: the laser slows at the first
//! mark, and the heat light goes out at the second.

use super::*;

/// The longest stretch of a cut taken in one step, s: the window fouls a little in each.
const STEP: f64 = 0.5;
/// The shortest one, so that rounding can't stall a forecast, s.
const LEAST_STEP: f64 = 1e-3;
/// A cut longer than this has no forecast, s.
const LONGEST: f64 = 3_600.0;

/// What the tug's systems do to a cut, as they stand now
/// (`maintenance::ShipSystems::cut_limits`). Heat is on the cut-rate bend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutLimits {
    /// Share of rated power that the bus and the coolant pump leave the laser.
    pub power_cap: f64,
    /// How full the heat sink is, 0–1, and what it holds, MJ.
    pub heat: f64,
    pub sink: f64,
    /// Heat the radiators take out, less the cabin's own, MW.
    pub drain: f64,
    /// Heat the open vent takes out, MW, and the seconds its water lasts.
    pub vent: f64,
    pub vent_left: f64,
    /// Share of the beam the window passes, and share of the window still clean.
    pub transmission: f64,
    pub clean: f64,
    /// Multiplies what the plume lays on the window.
    pub fouling_scale: f64,
}

/// Whoever works the beam, and the beam they work.
struct Pace {
    head: Head,
    /// MW.
    power: f64,
    /// Share of a skilled hand's cutting speed.
    speed: f64,
    standoff: f64,
    /// The beam is resting while the sink cools.
    resting: bool,
}

impl Cutter {
    /// Seconds to cut `plan` free from now, held in the middle of its band by
    /// whoever has the beam. `None` when the beam can't finish it.
    pub fn time_for(&self, plan: &BlockPlan, limits: &CutLimits) -> Option<f64> {
        self.time_through(plan, &mut limits.clone())
    }

    /// As [`Cutter::time_for`], and leaves `limits` as the cut would.
    pub fn time_through(&self, plan: &BlockPlan, limits: &mut CutLimits) -> Option<f64> {
        let head = self.head_for(plan.material);
        let standoff = (plan.band.0 + plan.band.1.max(plan.band.0)) / 2.0;
        let pace = Pace { head, power: head.power, speed: self.speed(), standoff, resting: false };
        pace.time(plan.segments.iter().map(|s| (plan.under(s), s.work)), limits)
    }

    /// Seconds until the kerf under way frees its block. `None` when no kerf
    /// is under way, or the beam can't finish it.
    pub fn time_left(&self, limits: &CutLimits) -> Option<f64> {
        let Job::Kerf(kerf) = &self.job else { return None };
        // A hand that hasn't set a power yet will cut at full power.
        let set = if self.auto || self.controls.power <= 0.0 { self.head.power } else { self.controls.power };
        let pace = Pace {
            head: self.head,
            power: set,
            speed: self.speed(),
            standoff: self.readout.standoff.max(MIN_STANDOFF),
            resting: self.resting,
        };
        let work = kerf.plan.segments[kerf.segment..].iter().enumerate().map(|(i, s)| {
            let left = if i == 0 { (s.work + kerf.bypass - kerf.done).max(0.0) } else { s.work };
            (kerf.plan.under(s), left)
        });
        pace.time(work, &mut limits.clone())
    }

    fn speed(&self) -> f64 {
        if self.auto { AUTO_SPEED } else { 1.0 }
    }
}

impl Pace {
    /// Plays `cuts`, each a material and the MJ of absorbed beam it takes, on
    /// the tug's `now`.
    fn time(mut self, cuts: impl Iterator<Item = (Material, f64)>, now: &mut CutLimits) -> Option<f64> {
        let beam = self.power.min(self.head.power * now.power_cap.clamp(0.0, 1.0));
        let mut time = 0.0;
        for (material, mut work) in cuts {
            let spec = material.spec();
            let absorbed = spec.absorptance[self.head.laser.index()] * CUT_RATE_BEND * self.speed;
            while work > 1e-9 {
                if time > LONGEST {
                    return None;
                }
                self.resting = now.heat >= if self.resting { AUTO_RESUME_HEAT } else { AUTO_HOLD_HEAT };
                let out = now.drain + if now.vent_left > 0.0 { now.vent } else { 0.0 };
                // MW into the sink, MJ a second into the cut, and the sink's
                // fill at which the beam stops or starts again.
                let (heating, cutting, limit) = if self.resting {
                    (-out, 0.0, AUTO_RESUME_HEAT)
                } else {
                    let waste = beam * (self.head.waste_per_watt() + 1.0 - now.transmission) * CUT_RATE_BEND;
                    (waste - out, beam * now.transmission * absorbed, AUTO_HOLD_HEAT)
                };
                if (self.resting && heating >= 0.0) || (!self.resting && cutting <= 0.0) {
                    return None;
                }
                let mut dt = if self.resting { LONGEST } else { STEP.min(work / cutting) };
                // A sink that cools while the beam fires never reaches the limit.
                if self.resting || heating > 0.0 {
                    dt = dt.min((limit - now.heat) * now.sink / heating);
                }
                if now.vent_left > 0.0 {
                    dt = dt.min(now.vent_left);
                }
                dt = dt.max(LEAST_STEP);
                time += dt;
                now.vent_left -= dt;
                work -= cutting * dt;
                now.heat = (now.heat + heating * dt / now.sink).clamp(0.0, 1.0);
                if !self.resting {
                    let laid =
                        fouling(material, beam * now.transmission * dt, self.standoff) * now.fouling_scale * now.clean;
                    now.clean -= laid;
                    now.transmission = (now.transmission - laid * spec.contaminant.deposit().loss()).max(0.0);
                }
            }
        }
        Some(time)
    }
}

/// Seconds as a readout shows them: whole seconds under half a minute, fives
/// above. The number on show stays until the forecast is a whole step from it,
/// so a forecast that wavers doesn't flicker.
pub fn steady(shown: Option<f64>, forecast: Option<f64>) -> Option<f64> {
    let forecast = forecast?;
    let step = if forecast < 30.0 { 1.0 } else { 5.0 };
    match shown {
        Some(shown) if (shown - forecast).abs() < step => Some(shown),
        _ => Some((forecast / step).round().max(1.0) * step),
    }
}
