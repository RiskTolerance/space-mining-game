import { keyLabel } from "../input/key-map";
import type { Blocked, CrazeCheck, CutterState, Regime } from "./state.svelte";

/** The catch readouts, and the bracket on a free block, show once a block is this close to the deck, m. */
export const CATCH_NEAR = 40;

/** How a readout should look: fine, needs a hand soon, or nothing to say. */
export type Tone = "ok" | "caution" | "idle";

/**
 * Why the beam is off its spot, as the seat that can fix it should hear it. `alone` is for a player in
 * the cutter's seat with nobody in the pilot's, where the cutter's words don't fit.
 */
export const BLOCKED: Record<Blocked, { pilot: string; cutter: string; alone?: string }> = {
  faceTurnedAway: {
    pilot: "The face has turned away · follow it round",
    cutter: "The face has turned away · it comes round again",
  },
  outOfRange: {
    pilot: "Spot out of reach · close in",
    cutter: "Spot out of reach · your pilot closes in",
    alone: `Spot out of reach · ${keyLabel("switchSeat")} to fly closer`,
  },
  outOfArc: {
    pilot: `The face is behind the beam director · look at it and hold ${keyLabel("turn")}`,
    cutter: "The face is behind the beam director · your pilot turns the nose",
    alone: `The face is behind the beam director · ${keyLabel("switchSeat")} to fly`,
  },
  rockSpent: { pilot: "Nothing left to cut here", cutter: "Nothing left to cut here" },
  faceCracked: {
    pilot: "The other tug cracked this face · find another",
    cutter: "The other tug cracked this face · scan another",
  },
  unsteady: {
    pilot: "Boosting · the beam is paused",
    cutter: "Your pilot is boosting · the beam is paused",
    alone: "Boosting · the beam is paused",
  },
  cooling: {
    pilot: "Heat sink hot · the auto-cutter waits",
    cutter: "Heat sink hot · the auto-cutter waits",
  },
  offTarget: {
    pilot: "Aim off the block · no pulse fired",
    cutter: "Aim off the block · no pulse fired",
  },
};

/** Whether an ice face can be crazed for the drones, and why not. */
export const CRAZE_CHECK: Record<CrazeCheck, string> = {
  ready: "Craze the whole face · loose ice for the drones",
  noDrones: "The Meridian has no ice drones at this stop",
  noFacesLeft: "Every face of this rock is cracked",
  alreadyCracked: `This face is cracked · ${keyLabel("scan")} scans another side`,
  taken: "The other tug is crazing this face",
};

/** The same in a word or two, for the windscreen. */
export const CRAZE_SHORT: Record<CrazeCheck, string> = {
  ready: `${keyLabel("craze")} CRAZES`,
  noDrones: "NO DRONES",
  noFacesLeft: "ALL CRACKED",
  alreadyCracked: "CRACKED",
  taken: "TAKEN",
};

/** What the beam is doing to the face: a word, and what to do about it. */
export const REGIME: Record<Regime, { word: string; cue: string; tone: Tone }> = {
  off: { word: "Beam off", cue: `Hold ${keyLabel("fire")} to fire`, tone: "idle" },
  outOfRange: { word: "Out of range", cue: "The spot is past the beam's reach", tone: "caution" },
  soak: {
    word: "Soak",
    cue: "▲ Too cold · more power, slower sweep or a tighter spot",
    tone: "caution",
  },
  dross: {
    word: "Dross",
    cue: "▲ The melt refreezes · tighten the spot or close in",
    tone: "caution",
  },
  window: { word: "In the window", cue: "Hold it here", tone: "ok" },
  glaze: { word: "Glaze", cue: "▼ Too hot · less power or a faster sweep", tone: "caution" },
  spatter: { word: "Spatter", cue: "▼ Too hot · less power or a faster sweep", tone: "caution" },
  steam: { word: "Boiling", cue: "▼ Too hot · less power or a faster sweep", tone: "caution" },
};

/** Despin: past this share of the spin along the line of sight, pulses hardly help. */
const ALONG_BEAM = 0.8;

/**
 * Despin: the block's spin lies (mostly) along the line of sight, where
 * pulses can't reach it, so the tug has to move round it. The aim comes
 * and goes as the block tumbles; this holds steady.
 */
export function mustMoveRound(c: CutterState): boolean {
  return c.mode === "despin" && (c.aim === null || c.axialSpin > ALONG_BEAM * c.spin);
}

const whole = new Intl.NumberFormat("en", { maximumFractionDigits: 0 });

/** Beam power, given in MW. */
export function formatPower(mw: number): string {
  return mw < 1 ? `${whole.format(mw * 1000)} kW` : `${mw.toFixed(2)} MW`;
}

/** A small length, given in m: a spot from millimetres to a metre. */
export function formatSize(m: number): string {
  if (m < 0.01) return `${(m * 1000).toFixed(1)} mm`;
  if (m < 1) return `${(m * 100).toFixed(m < 0.1 ? 1 : 0)} cm`;
  return `${m.toFixed(1)} m`;
}

/** How fast the beam sweeps along the cut, given in m/s. */
export function formatSweep(mps: number): string {
  return `${mps < 10 ? mps.toPrecision(2) : whole.format(mps)} m/s`;
}

/** Line energy, given in J/m. */
export function formatLineEnergy(jPerM: number): string {
  if (jPerM < 1e3) return `${whole.format(jPerM)} J/m`;
  if (jPerM < 1e6) return `${(jPerM / 1e3).toFixed(jPerM < 1e4 ? 1 : 0)} kJ/m`;
  return `${(jPerM / 1e6).toFixed(1)} MJ/m`;
}

export function formatKelvin(k: number): string {
  return `${whole.format(k)} K`;
}

export function formatWhole(n: number): string {
  return whole.format(n);
}

/** Where `value` sits between `lo` and `hi` on a log scale, 0–1. */
export function logShare(value: number, lo: number, hi: number): number {
  if (!(value > 0) || !(lo > 0) || !(hi > lo)) return 0;
  return Math.min(Math.max(Math.log(value / lo) / Math.log(hi / lo), 0), 1);
}
