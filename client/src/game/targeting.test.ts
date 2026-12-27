import { Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import { AsteroidField } from "./field";
import { situation, SCAN } from "../cab/testing";
import { findRocks, pickTarget } from "./targeting";

/** A 20 m rock `distance` metres from the cutting head to its surface, `angle` radians off -Z. */
function rock(id: number, distance: number, angle: number): AsteroidState {
  const d = distance + 20;
  return {
    id,
    position: [d * Math.sin(angle), 0, -d * Math.cos(angle)],
    radius: 20,
  } as unknown as AsteroidState;
}

/** What a cutter looking along -Z picks out with scanners that reach `range` and a 100 m beam. */
function pick(range: number, rocks: AsteroidState[]) {
  const field = new AsteroidField();
  field.replace(rocks, [], 0);
  const nose = new Vector3(0, 0, -1);
  const laser = { range, close: Math.min(range, 100), arc: 2, nose };
  return pickTarget(field, new Vector3(), nose, laser, null);
}

describe("the rock a cutter means", () => {
  it("is one within the beam's range, wherever the cutter looks", () => {
    expect(pick(100, [rock(1, 60, 1.2), rock(2, 900, 0)])?.asteroid.id).toBe(1);
  });

  it("is within reach of a lidar at the lidar's range", () => {
    expect(pick(100, [rock(1, 400, 0)])).toMatchObject({ inRange: false, reach: 100 });
    expect(pick(600, [rock(1, 400, 0)])).toMatchObject({ inRange: true, reach: 600 });
  });

  it("is the one a cutter with a lidar looks at, not every rock the lidar reaches", () => {
    expect(pick(600, [rock(1, 300, 1.2), rock(2, 900, 0)])?.asteroid.id).toBe(2);
    expect(pick(600, [rock(1, 300, 1.2)])).toBe(null);
  });
});

describe("the rocks the cab tells of", () => {
  const field = new AsteroidField();
  field.replace([rock(5, 48, 0), rock(6, 70, 1)], [], 0);
  const looking = (angle: number) => ({
    forward: () => new Vector3(Math.sin(angle), 0, -Math.cos(angle)),
  });
  const find = (angle: number, s: Parameters<typeof situation>[0] = {}) => {
    const { rules, ownShip, ...rest } = situation(s);
    ownShip!.position.set(0, 0, 0);
    const reach = { ...rules!, cuttingHead: [0, 0, 0], laserArc: 2 } as typeof rules;
    return findRocks({ ...rest, ownShip, rules: reach }, field, looking(angle), () => undefined);
  };

  it("have the rock in a pilot's sights too, whoever cuts", () => {
    for (const canCut of [true, false]) {
      expect(find(0, { s: { canCut } }).target?.asteroid.id).toBe(5);
      expect(find(1, { s: { canCut } }).target?.asteroid.id).toBe(6);
    }
    expect(find(0, { s: { flying: false } }).target).toBeNull();
  });

  it("have the scanned rock, measured from here, wherever the player looks", () => {
    expect(find(0).scanned).toBeNull();
    const { target, scanned } = find(1, { s: { scan: SCAN } });
    expect(target?.asteroid.id).toBe(6);
    expect(scanned).toMatchObject({ asteroid: { id: 5 }, inRange: true, inArc: true });
    expect(scanned!.distance).toBeCloseTo(48);
    const both = find(0, { s: { scan: SCAN } });
    expect(both.scanned).toBe(both.target);
  });
});
