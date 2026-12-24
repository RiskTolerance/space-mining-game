import type { Vec3 } from "../net/protocol/Vec3";

/**
 * Where a caught block rides on a tug's cargo deck, in the tug's frame (nose
 * -Z, up +Y, starboard +X).
 *
 * The deck has two landing pads, so the first two blocks lie on those. The
 * hold is counted in tonnes, not places, and a heavy metal block is small:
 * a full hold can be four or more blocks. The others go wherever they lie
 * lowest, beside the first two or on top of them.
 */

/** How long a caught block takes to settle in its place, s. */
export const SETTLE_TIME = 1.3;

/** A block as it lies: its middle and half its size, m. */
export interface DeckBox {
  centre: Vec3;
  half: Vec3;
}

/** The landing pads' middles, first to be used first: the model's `StowAft` and `StowForward`. */
export const PADS = [
  { x: 0, z: 1.7 },
  { x: 0, z: -1.89 },
] as const;
/** The pads' upper face. */
export const DECK_TOP = -1.174;
/** The deck between the crew module, the forward frame and the aft housing; a block can overhang to starboard. */
const PORT = -2.15;
const STARBOARD = 2.9;
const FORWARD = -3.8;
const AFT = 3.6;
/** Blocks are rounded: their boxes can overlap by this much before their stone does, m. */
const NESTLE = 0.12;
/** How far a block settles into the hollows of those it lies on, as a share of its height. */
const SINK = 0.12;
/** Places are tried this far apart, m. */
const STEP = 0.2;
/** A place this far from a pad's middle is as bad as one 1 m higher. */
const FAR = 12;

const clamp = (v: number, low: number, high: number) =>
  low > high ? (low + high) / 2 : Math.min(Math.max(v, low), high);

/** Where the next block, `half` its size, lies among those already aboard. */
export function restingPlace(half: Vec3, aboard: readonly DeckBox[]): Vec3 {
  const [hx, , hz] = half;
  const place = (x: number, z: number): { at: Vec3; onPad: boolean } | null => {
    const under = aboard.filter(
      ({ centre, half: h }) =>
        Math.abs(centre[0] - x) < h[0] + hx - NESTLE &&
        Math.abs(centre[2] - z) < h[2] + hz - NESTLE,
    );
    if (under.length === 0) return { at: [x, DECK_TOP + half[1], z], onPad: true };
    const top = under.reduce((a, b) => (b.centre[1] + b.half[1] > a.centre[1] + a.half[1] ? b : a));
    // A block lies on another only with its middle well over the other's.
    const { centre, half: h } = top;
    if (Math.abs(centre[0] - x) > h[0] * 0.6 || Math.abs(centre[2] - z) > h[2] * 0.6) return null;
    return { at: [x, centre[1] + h[1] + half[1] * (1 - 2 * SINK), z], onPad: false };
  };

  const [port, starboard] = [PORT + hx, STARBOARD - hx];
  const [forward, aft] = [FORWARD + hz, AFT - hz];
  for (const pad of PADS) {
    const found = place(clamp(pad.x, port, starboard), clamp(pad.z, forward, aft));
    if (found?.onPad) return found.at;
  }

  let best: Vec3 | null = null;
  let least = Infinity;
  const consider = (x: number, z: number) => {
    const found = place(x, z);
    if (!found) return;
    const off = Math.min(...PADS.map((pad) => Math.hypot(pad.x - x, pad.z - z)));
    const cost = found.at[1] - half[1] + off / FAR;
    if (cost < least) [best, least] = [found.at, cost];
  };
  for (let x = port; x <= starboard; x += STEP) {
    for (let z = forward; z <= aft; z += STEP) consider(x, z);
  }
  for (const { centre } of aboard) consider(centre[0], centre[2]);
  // Only a block wider than the deck finds nothing: on top of everything, then.
  const height = Math.max(DECK_TOP, ...aboard.map((b) => b.centre[1] + b.half[1]));
  return best ?? [PADS[0].x, height + half[1], PADS[0].z];
}

/** Where the lashings are made fast: the tie-down sockets either side of each pad. */
export const LASHING_AT = PADS.flatMap(({ z }) => [z - 0.7, z + 0.7]);
const SOCKET_X = 2.16;
const SOCKET_Y = -1.15;

export type Point = readonly [x: number, y: number];

/**
 * The line a taut strap takes from the port socket over `points` (across, up)
 * to the starboard one: their convex hull's upper side. Null if there's
 * nothing under the strap.
 */
export function strapOver(points: readonly Point[]): Point[] | null {
  const over = points.filter(([, y]) => y > SOCKET_Y);
  if (over.length === 0) return null;
  const from: Point = [-SOCKET_X, SOCKET_Y];
  const to: Point = [SOCKET_X, SOCKET_Y];
  // Gift wrapping, clockwise from the port socket.
  const line: Point[] = [from];
  let at = from;
  for (let n = 0; n < 200; n++) {
    let next: Point = to;
    for (const p of over) {
      const turn = (next[0] - at[0]) * (p[1] - at[1]) - (next[1] - at[1]) * (p[0] - at[0]);
      const farther =
        Math.hypot(p[0] - at[0], p[1] - at[1]) > Math.hypot(next[0] - at[0], next[1] - at[1]);
      if (p !== at && (turn > 1e-9 || (turn > -1e-9 && farther))) next = p;
    }
    line.push(next);
    if (next === to) return line;
    at = next;
  }
  return null;
}
