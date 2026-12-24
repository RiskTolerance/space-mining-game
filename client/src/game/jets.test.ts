import { describe, expect, it } from "vite-plus/test";

import type { JetState } from "../net/protocol/JetState";
import type { Vec3 } from "../net/protocol/Vec3";
import { type Jet, JETS, shareOut, TugJets } from "./jets";

const NONE: Vec3 = [0, 0, 0];
const work = (push: Vec3, turn: Vec3 = NONE): JetState => ({ push, turn });
const shares = (state: JetState) => shareOut(state, new Float32Array(JETS.length));
/** The banks (and which way they blow) of the jets that do real work. */
const firing = (state: JetState): Jet[] => {
  const open = shares(state);
  return JETS.filter((_, i) => open[i]! > 0.1);
};

/** The push (first three) and turn the open jets give, up to scale. */
function given(state: JetState): number[] {
  const open = shares(state);
  const total = [0, 0, 0, 0, 0, 0];
  JETS.forEach(({ at, exhaust: [x, y, z] }, i) => {
    const [rx, ry, rz] = [at[0] + 0.6, at[1] - 0.14, at[2] - 1.2];
    const effect = [-x, -y, -z, ry * -z - rz * -y, rz * -x - rx * -z, rx * -y - ry * -x];
    effect.forEach((v, axis) => (total[axis]! += v * open[i]!));
  });
  return total;
}

describe("shareOut", () => {
  it("fires nothing for a tug at rest", () => {
    expect([...shares(work(NONE))].every((s) => s === 0)).toBe(true);
  });

  it("brakes on the fore banks, blowing towards the nose from both sides", () => {
    const jets = firing(work([0, 0, 1350]));
    expect(jets.map((j) => j.bank).sort()).toEqual(["port fore", "starboard fore"]);
    expect(jets.every((j) => j.exhaust[2] < -0.6)).toBe(true);
  });

  it("strafes to starboard on the port banks", () => {
    const jets = firing(work([1350, 0, 0]));
    expect(new Set(jets.map((j) => j.bank))).toEqual(new Set(["port fore", "port aft"]));
  });

  it("climbs on the jets that blow down", () => {
    const jets = firing(work([0, 1350, 0]));
    expect(jets).toHaveLength(4);
    expect(jets.every((j) => j.exhaust[1] < 0)).toBe(true);
  });

  it("turns the nose to port by pushing the stern to starboard and the bow to port", () => {
    const sideways = firing(work(NONE, [0, 8, 0])).filter((j) => Math.abs(j.exhaust[1]) > 0.5);
    expect(new Set(sideways.map((j) => j.bank))).toEqual(new Set(["starboard fore", "port aft"]));
  });

  it("gives the push or turn asked for, about every axis both ways", () => {
    for (let axis = 0; axis < 6; axis++) {
      for (const sign of [1, -1]) {
        const v: Vec3 = [0, 0, 0];
        v[axis % 3] = sign * (axis < 3 ? 900 : 8);
        const got = given(axis < 3 ? work(v) : work(NONE, v));
        expect(got[axis]! * sign, `axis ${axis} ${sign}`).toBeGreaterThan(0.5);
        // The rest nearly cancels: no push astern while turning, say.
        for (let other = 0; other < 3; other++) {
          if (other !== axis) expect(Math.abs(got[other]!)).toBeLessThan(0.35);
        }
      }
    }
  });

  it("keeps every share from 0 to 1 however hard the turn", () => {
    for (const s of shares(work([4000, -900, 2500], [150, -90, 60]))) {
      expect(s).toBeGreaterThanOrEqual(0);
      expect(s).toBeLessThanOrEqual(1);
    }
  });
});

describe("TugJets", () => {
  const run = (state: JetState | null, seconds: number, jets = new TugJets()) => {
    let opened = 0;
    let on = 0;
    const frames = Math.round(seconds * 60);
    for (let i = 0; i < frames; i++) {
      jets.update(state, 1 / 60);
      opened += jets.opened.reduce((a, b) => a + b, 0);
      on += jets.gas.some((g) => g > 0.05) ? 1 : 0;
    }
    return { jets, opened, onShare: on / frames };
  };

  it("holds a hard push open: the valves open once", () => {
    const { opened, onShare } = run(work([1350, 0, 0]), 1);
    expect(opened).toBeLessThanOrEqual(6);
    expect(onShare).toBeGreaterThan(0.95);
  });

  it("pulses a gentle push, with gaps between the pulses", () => {
    const { opened, onShare } = run(work([60, 0, 0]), 4);
    expect(opened).toBeGreaterThan(4);
    expect(onShare).toBeGreaterThan(0.02);
    expect(onShare).toBeLessThan(0.7);
  });

  it("gives a one-tick push a whole pulse, then clears", () => {
    const { jets } = run(work([1350, 0, 0]), 1 / 30);
    expect(jets.gas.some((g) => g > 0.2)).toBe(true);
    run(null, 1, jets);
    expect(jets.gas.every((g) => g === 0)).toBe(true);
  });
});
