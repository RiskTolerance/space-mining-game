import { Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import { AsteroidField } from "./field";
import { pickTarget } from "./targeting";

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
