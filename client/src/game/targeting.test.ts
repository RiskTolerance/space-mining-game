import { Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import { AsteroidField } from "./field";
import { situation, SCAN, type TugLike } from "../cab/testing";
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
  const find = (angle: number, s: TugLike = {}, was: number | null = null) => {
    const { rules, ownShip, ...rest } = situation(s);
    ownShip!.position.set(0, 0, 0);
    const reach = { ...rules!, cuttingHead: [0, 0, 0], laserArc: 2 } as typeof rules;
    const all = { ...rest, ownShip, rules: reach };
    return findRocks(all, field, looking(angle), () => undefined, was);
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

  it("have the nearest rock worth cutting, wherever the player looks", () => {
    const board = {
      lines: [
        { line: "nickelIron", held: 40, target: 40 },
        { line: "water", held: 0, target: 900 },
      ],
    };
    const like = (id: number, distance: number, resource: string, remaining: number) =>
      ({ ...rock(id, distance, 3), resource, remaining, facesLeft: 0 }) as unknown as AsteroidState;
    const belt = [
      like(5, 200, "ice", 0),
      like(6, 240, "iron", 120),
      like(7, 500, "ice", 90),
      like(8, 540, "ice", 90),
      like(9, 380, "ice", 90),
    ];
    const near = (rocks: AsteroidState[], was: number | null, s: TugLike["s"] = {}) => {
      field.replace(rocks, [], 0);
      return find(0, { s }, was).prospect?.asteroid.id;
    };
    const mission = { phase: "onStation", board } as unknown as NonNullable<
      TugLike["s"]
    >["mission"];
    // Rock 5 is worked out, and the Meridian has all the nickel-iron it wants.
    expect(near(belt, null, { mission })).toBe(9);
    expect(near(belt, null)).toBe(6);
    // Of two rocks about as near, the one that was nearest stays.
    expect(near(belt.slice(2, 4), 8, { mission })).toBe(8);
    expect(near(belt, 8, { mission })).toBe(9);
  });
});
