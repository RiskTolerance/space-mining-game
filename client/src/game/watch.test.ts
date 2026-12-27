import { describe, expect, it } from "vite-plus/test";

import { iceRock, rock, situation, type TugLike } from "../cab/testing";
import { AsteroidField } from "./field";
import { workOf } from "./watch";

describe("what a tug's crew is at work on", () => {
  const field = new AsteroidField();
  field.replace([rock(45).asteroid, { ...iceRock(45).asteroid, id: 6 }], [], 0);
  const block = { id: 9, halfExtents: [2, 1, 2], resource: "iron", mass: 10 };
  const work = (like: TugLike, target: Parameters<typeof workOf>[2] = null) => {
    const s = situation(like);
    const frame = { blocks: [block], entities: [{ id: 9, position: s.ownShip!.position }] };
    return workOf({ ...s, frame: frame as unknown as typeof s.frame }, field, target).map(
      ({ id, radius }) => [id, radius],
    );
  };

  it("is the target within reach, on whichever side of the tug", () => {
    expect(work({}, rock(45))).toEqual([[5, rock(45).asteroid.radius]]);
    expect(work({}, rock(45, false))).toEqual([[5, rock(45).asteroid.radius]]);
    expect(work({}, rock(480))).toEqual([]);
    expect(work({ s: { flying: false } }, rock(45))).toEqual([]);
  });

  it("is the rock or block of the cutter's job, whatever the player looks at", () => {
    expect(work({ cutting: { mode: "kerf", target: 6 } })).toEqual([[6, 20]]);
    expect(work({ cutting: { mode: "despin", target: 9 } })).toEqual([[9, 3]]);
    expect(work({ cutting: { mode: "idle", target: 6 } })).toEqual([]);
  });

  it("is a block near enough to catch", () => {
    const near = {
      block: 9,
      distance: 30,
      relativeSpeed: 1,
      tipSpeed: 0,
      check: "outOfReach",
    } as const;
    expect(work({ ship: { catch: near } })).toEqual([[9, 3]]);
    expect(work({ ship: { catch: { ...near, distance: 60 } } })).toEqual([]);
  });
});
