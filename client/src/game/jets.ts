import type { EntityId } from "../net/protocol/EntityId";
import type { JetState } from "../net/protocol/JetState";
import type { ShipState } from "../net/protocol/ShipState";
import type { Vec3 } from "../net/protocol/Vec3";

/** One outlet of a vernier bank, in the tug's frame (metres, nose -Z, up +Y). */
export interface Jet {
  bank: "port fore" | "port aft" | "starboard fore" | "starboard aft";
  /** The outlet's middle, on the hull's skin. */
  at: Vec3;
  /** Unit vector the gas leaves along; the tug is pushed the other way. */
  exhaust: Vec3;
}

/**
 * The tug's four skin-mounted vernier banks, measured from `flush_control_bank`
 * in assets/tug/build.py: each bank's middle, the unit vector along its row of
 * three outlets (towards the nose) and the one out of the skin. tug.glb has no
 * anchors for the outlets.
 */
const BANKS: readonly { bank: Jet["bank"]; middle: Vec3; along: Vec3; out: Vec3 }[] = [
  { bank: "port fore", middle: [-6.89, -0.93, -3.88], along: [0, 0, -1], out: [-1, 0, 0] },
  { bank: "port aft", middle: [-7.057, -0.93, 6.6], along: [0, 0, -1], out: [-1, 0, 0] },
  {
    bank: "starboard fore",
    middle: [3.739, -0.69, -5.445],
    along: [-0.319, 0, -0.948],
    out: [0.948, 0, -0.319],
  },
  { bank: "starboard aft", middle: [5.797, -1.03, 7.1], along: [0, 0, -1], out: [1, 0, 0] },
];
/** Metres between a bank's outlets. */
const OUTLET_PITCH = 0.3;
/** How far off the skin the outlets are cut to blow: 40°, clear of the hull. */
const OFF_SKIN = (40 * Math.PI) / 180;

/**
 * Every outlet of both sides' banks. Flush outlets are cut at a slant, so a
 * row of three on one flank can still push along any axis: the bank's end
 * outlet blows fore (from the fore banks, to brake and reverse) or aft, the
 * middle one up and the other down. The model doesn't say which outlet blows
 * which way, so that choice is this table's.
 */
export const JETS: readonly Jet[] = BANKS.flatMap(({ bank, middle, along, out }) => {
  const fore = bank.endsWith("fore");
  const outlet = (row: number, slant: Vec3): Jet => ({
    bank,
    at: add(middle, along, row * OUTLET_PITCH),
    exhaust: add(scale(out, Math.sin(OFF_SKIN)), slant, Math.cos(OFF_SKIN)),
  });
  return [
    outlet(fore ? 1 : -1, fore ? along : scale(along, -1)),
    outlet(0, [0, 1, 0]),
    outlet(fore ? -1 : 1, [0, -1, 0]),
  ];
});

/** The tug's centre of mass: on the drives' axis, a little aft of the deck's middle. */
const CENTRE: Vec3 = [-0.6, 0.14, 1.2];
/** The push that has every jet that helps wide open, kN: full thrust sideways. */
const FULL_PUSH = 1350;
/**
 * The turn that has them wide open, rad/s². A nose swinging smoothly onto the
 * line of sight takes 2–6; a flick of the head asks for far more, and gets
 * full jets.
 */
const FULL_TURN = 12;

/**
 * What each jet adds to the tug's push (x, y, z) and turn (x, y, z), scaled
 * so that all the jets that help along an axis together give 1.
 */
const EFFECT: readonly (readonly number[])[] = (() => {
  const raw = JETS.map(({ at, exhaust }) => {
    const push = scale(exhaust, -1);
    return [...push, ...cross(add(at, CENTRE, -1), push)];
  });
  const most = Array.from({ length: 6 }, (_, axis) => {
    const sum = (sign: number) =>
      raw.reduce((total, jet) => total + Math.max(jet[axis]! * sign, 0), 0);
    return Math.min(sum(1), sum(-1));
  });
  return raw.map((jet) => jet.map((v, axis) => v / most[axis]!));
})();
/** Keeps the shares small and even where several mixes of jets would do. */
const EVENNESS = 0.02;
/** `EFFECT`'s products of every pair of jets, for `shareOut`. */
const PAIRS: readonly (readonly number[])[] = EFFECT.map((a, i) =>
  EFFECT.map((b, j) => a.reduce((sum, v, axis) => sum + v * b[axis]!, i === j ? EVENNESS : 0)),
);
const SWEEPS = 24;
/** Below this share of full, a push or turn is rounding, not flying. */
const NOTHING = 0.002;
/** Jets open less than this much of the widest only trim the mix, and stay shut. */
const TRIM = 0.25;

/**
 * Shares a tug's push and turn out among its jets: how far open each has to
 * be, 0–1, in `JETS` order, written to `out`. A jet only blows, so this is
 * the least-squares mix with every share from 0 to 1, by coordinate descent.
 */
export function shareOut({ push, turn }: JetState, out: Float32Array): Float32Array {
  out.fill(0);
  const wanted = [...push.map((v) => v / FULL_PUSH), ...turn.map((v) => v / FULL_TURN)];
  // Past full the mix would bend towards whatever is still growing.
  const most = Math.max(1, ...wanted.map(Math.abs));
  if (wanted.every((v) => Math.abs(v) < NOTHING)) return out;
  const pull = EFFECT.map((jet) =>
    jet.reduce((sum, v, axis) => sum + (v * wanted[axis]!) / most, 0),
  );
  for (let sweep = 0; sweep < SWEEPS; sweep++) {
    for (let i = 0; i < out.length; i++) {
      const row = PAIRS[i]!;
      let rest = pull[i]!;
      for (let j = 0; j < out.length; j++) if (j !== i) rest -= row[j]! * out[j]!;
      out[i] = Math.min(Math.max(rest / row[i]!, 0), 1);
    }
  }
  const widest = Math.max(...out);
  for (let i = 0; i < out.length; i++) if (out[i]! < widest * TRIM) out[i] = 0;
  return out;
}

/** Shares under this leave a jet shut. */
const SHUT = 0.004;
/** From this share up a jet stays open; below, it pulses, as real verniers do. */
const STEADY = 0.45;
/** A pulse's length, s, and the longest wait between two. */
const PULSE = 0.07;
const LONGEST_GAP = 1.4;
/** How quickly a jet's gas comes up and clears, 1/s. */
const OPENING = 45;
const CLEARING = 14;

/** One tug's jets as they fire: open, pulsing or shut. */
export class TugJets {
  /** Each jet's gas right now, 0–1, in `JETS` order. */
  readonly gas = new Float32Array(JETS.length);
  /** Jets whose valve opened this frame, 1 for each. */
  readonly opened = new Uint8Array(JETS.length);

  private readonly share = new Float32Array(JETS.length);
  private readonly open = new Uint8Array(JETS.length);
  /** Seconds each jet has left of its pulse (above 0) or its gap (below). */
  private readonly clock = new Float32Array(JETS.length);

  /** Moves the jets on by `dt` seconds of the work in `state`; null shuts them. */
  update(state: JetState | null, dt: number): void {
    if (state) shareOut(state, this.share);
    else this.share.fill(0);
    for (let i = 0; i < JETS.length; i++) {
      const was = this.open[i];
      this.open[i] = this.valve(i, this.share[i]!, dt) ? 1 : 0;
      this.opened[i] = this.open[i] && !was ? 1 : 0;
      const target = this.open[i] ? Math.max(this.share[i]!, 0.35) : 0;
      const rate = target > this.gas[i]! ? OPENING : CLEARING;
      this.gas[i]! += (target - this.gas[i]!) * (1 - Math.exp(-rate * dt));
      if (!this.open[i] && this.gas[i]! < 0.004) this.gas[i] = 0;
    }
  }

  /** Whether jet `i` is open, for a share that pulses it or holds it open. */
  private valve(i: number, share: number, dt: number): boolean {
    const clock = this.clock[i]!;
    if (share >= STEADY) {
      this.clock[i] = PULSE;
      return true;
    }
    if (clock > 0) {
      // A pulse runs its length even if the work is done sooner.
      this.clock[i] = clock - dt;
      if (clock - dt > 0) return true;
      this.clock[i] = -Math.min(PULSE / Math.max(share, 1e-3) - PULSE, LONGEST_GAP);
      return false;
    }
    if (clock < 0) {
      this.clock[i] = Math.min(clock + dt, 0);
      return false;
    }
    if (share < SHUT) return false;
    this.clock[i] = PULSE;
    return true;
  }
}

/** Every tug's jets, updated once a frame for the gas puffs and the sounds. */
export class JetWorks {
  private readonly tugs = new Map<EntityId, TugJets>();

  update(ships: readonly ShipState[], dt: number): void {
    for (const id of this.tugs.keys()) {
      if (!ships.some((ship) => ship.id === id)) this.tugs.delete(id);
    }
    for (const ship of ships) {
      let jets = this.tugs.get(ship.id);
      if (!jets) this.tugs.set(ship.id, (jets = new TugJets()));
      jets.update(ship.jets, dt);
    }
  }

  of(id: EntityId): TugJets | undefined {
    return this.tugs.get(id);
  }
}

function add(a: Vec3, b: Vec3, times: number): Vec3 {
  return [a[0] + b[0] * times, a[1] + b[1] * times, a[2] + b[2] * times];
}

function scale(a: Vec3, by: number): Vec3 {
  return [a[0] * by, a[1] * by, a[2] * by];
}

function cross(a: Vec3, b: Vec3): Vec3 {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}
