import type { MiningEvent } from "../net/protocol/MiningEvent";

/** A tug's hull striking something (see `MiningEvent.impact` in protocol.rs). */
export type Impact = Extract<MiningEvent, { kind: "impact" }>;

/** The mass a jolt is reckoned for, t: a tug with some propellant and a light load. */
const TUG_MASS = 60;
/** The jolt, m/s, at which a blow begins to feel like more than a nudge. */
const NUDGE = 0.6;
/** The jolt that is as bad as it gets, m/s: full speed into a rock. */
const WORST = 60;

/**
 * How hard a blow feels, 0–1, from the momentum the tug took. Equal steps are
 * about equal ratios: a 1 m/s bump reads 0.2, 5 m/s 0.5 and 20 m/s 0.8, so
 * docking nudges and crashes both have room.
 */
export function impactStrength({ impulse }: Pick<Impact, "impulse">): number {
  const jolt = Math.max(impulse, 0) / TUG_MASS;
  return Math.min(Math.log1p(jolt / NUDGE) / Math.log1p(WORST / NUDGE), 1);
}
