import { mulberry32 } from "../render/noise";

/**
 * The arithmetic behind the short sounds in shots.ts: layers of ringing metal,
 * noise and plain tones added into a buffer of samples. No Web Audio here, so
 * the sounds can be made in a worker and tested in Node.
 */

export const SAMPLE_RATE = 48_000;

/** 0 up to 1, repeatable for a seed. */
export type Random = () => number;

export function seeded(name: string, variant: number): Random {
  let hash = 2166136261;
  for (const letter of name) hash = Math.imul(hash ^ letter.charCodeAt(0), 16777619);
  return mulberry32((hash ^ Math.imul(variant + 1, 2654435761)) >>> 0);
}

export function silence(seconds: number): Float32Array {
  return new Float32Array(Math.ceil(seconds * SAMPLE_RATE));
}

/** One way a struck body rings: a pitch (Hz), how loud, and seconds to fall by 60 dB. */
export type Mode = readonly [hz: number, gain: number, fall: number];

/** How much a layer has fallen after `t` seconds, if it takes `fall` seconds to lose 60 dB. */
const fallen = (t: number, fall: number) => Math.exp((-6.9078 * t) / fall);

/** Adds a struck body: every mode starts together at `at` seconds, `soft` seconds to come up. */
export function strike(
  out: Float32Array,
  modes: readonly Mode[],
  random: Random,
  { at = 0, gain = 1, soft = 0.0015, detune = 0.04, pitch = 1 } = {},
): void {
  const start = Math.floor(at * SAMPLE_RATE);
  for (const [hz, loud, fall] of modes) {
    const turn = 2 * Math.PI * hz * pitch * (1 + (random() * 2 - 1) * detune);
    const end = Math.min(out.length, start + Math.ceil(fall * 1.2 * SAMPLE_RATE));
    for (let i = start; i < end; i++) {
      const t = (i - start) / SAMPLE_RATE;
      out[i]! += gain * loud * Math.sin(turn * t) * fallen(t, fall) * (1 - Math.exp(-t / soft));
    }
  }
}

/** Adds a burst of noise between `low` and `high` Hz. */
export function burst(
  out: Float32Array,
  random: Random,
  { at = 0, gain = 1, low = 20, high = 8000, soft = 0.002, fall = 0.1 },
): void {
  const start = Math.floor(at * SAMPLE_RATE);
  const end = Math.min(out.length, start + Math.ceil((soft * 6 + fall * 1.2) * SAMPLE_RATE));
  const under = lowPass(high);
  const under2 = lowPass(high);
  const over = lowPass(low);
  const over2 = lowPass(low);
  // White noise through a band keeps the band's share of its power: undo that,
  // so `gain` means about the same loudness for any band.
  const makeUp = Math.sqrt(SAMPLE_RATE / 2 / Math.max(high - low, 50)) * 0.7;
  for (let i = start; i < end; i++) {
    const t = (i - start) / SAMPLE_RATE;
    let v = under2(under(random() * 2 - 1));
    v -= over(v);
    v -= over2(v);
    out[i]! += gain * makeUp * v * (1 - Math.exp(-t / soft)) * fallen(t, fall);
  }
}

/** Adds a console tone: a sine with a little of its octave, gliding from `hz` to `to`. */
export function tone(
  out: Float32Array,
  {
    at = 0,
    hz,
    to = hz,
    length = 0.1,
    gain = 1,
    soft = 0.006,
    fall = 0.25,
  }: {
    hz: number;
    at?: number;
    to?: number;
    length?: number;
    gain?: number;
    soft?: number;
    fall?: number;
  },
): void {
  const start = Math.floor(at * SAMPLE_RATE);
  const end = Math.min(out.length, start + Math.ceil((length + fall) * SAMPLE_RATE));
  let phase = 0;
  for (let i = start; i < end; i++) {
    const t = (i - start) / SAMPLE_RATE;
    const pitch = hz * (to / hz) ** Math.min(t / length, 1);
    phase += (2 * Math.PI * pitch) / SAMPLE_RATE;
    const loud = (1 - Math.exp(-t / soft)) * (t > length ? fallen(t - length, fall) : 1);
    out[i]! += gain * loud * (Math.sin(phase) + 0.12 * Math.sin(2 * phase));
  }
}

/** A one-pole low-pass filter, as a function from each sample to the next. */
export function lowPass(hz: number): (v: number) => number {
  const share = 1 - Math.exp((-2 * Math.PI * Math.min(hz, SAMPLE_RATE * 0.45)) / SAMPLE_RATE);
  let held = 0;
  return (v) => (held += (v - held) * share);
}

/**
 * Finishes a sound: takes out what the ear can't hear but a speaker's cone
 * feels (under 25 Hz), brings both ends to zero so neither clicks, and scales
 * the loudest sample to 1.
 */
export function finish(out: Float32Array, endFade = 0.03): Float32Array {
  const slow = lowPass(25);
  const start = Math.floor(0.0008 * SAMPLE_RATE);
  const end = Math.min(Math.floor(endFade * SAMPLE_RATE), out.length);
  let peak = 0;
  for (let i = 0; i < out.length; i++) {
    let v = out[i]! - slow(out[i]!);
    if (i < start) v *= i / start;
    const left = out.length - 1 - i;
    if (left < end) v *= left / end;
    out[i] = v;
    peak = Math.max(peak, Math.abs(v));
  }
  if (peak > 0) for (let i = 0; i < out.length; i++) out[i]! /= peak;
  return out;
}

export type NoiseKind = "white" | "brown";

/**
 * Noise to loop under the lasting sounds (loops.ts), with no seam: the end is
 * faded over the start. Brown noise is white noise with 6 dB less an octave,
 * for rumbles. Both are scaled to the same loudness (RMS 0.25).
 */
export function loopNoise(kind: NoiseKind, seconds = 5): Float32Array {
  const random = seeded(kind, 0);
  const length = Math.floor(seconds * SAMPLE_RATE);
  const overlap = Math.floor(0.25 * SAMPLE_RATE);
  const raw = new Float32Array(length + overlap);
  const soft = lowPass(kind === "brown" ? 40 : 20_000);
  const slow = lowPass(18);
  let held = 0;
  for (let i = 0; i < raw.length; i++) {
    held = soft(random() * 2 - 1);
    raw[i] = held - slow(held);
  }
  const out = raw.slice(0, length);
  for (let i = 0; i < overlap; i++) {
    const t = ((i / overlap) * Math.PI) / 2;
    out[i] = raw[i]! * Math.sin(t) + raw[length + i]! * Math.cos(t);
  }
  let power = 0;
  for (const v of out) power += v * v;
  const scale = 0.25 / Math.sqrt(power / out.length);
  for (let i = 0; i < out.length; i++) out[i]! *= scale;
  return out;
}
