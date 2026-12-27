import { describe, expect, it } from "vite-plus/test";

import { BLOCK, iceRock, rock, situation, type TugLike } from "../cab/testing";
import { errandOf } from "./errand";
import type { Target } from "./targeting";

/** Rock 5, `distance` metres off, with `remaining` tonnes left. */
const left = (remaining: number, distance = 400): Target => {
  const target = rock(distance);
  return { ...target, asteroid: { ...target.asteroid, remaining, facesLeft: 0 } };
};

/** The errand of a tug with `load` tonnes aboard, 1000 m from its berth. */
function errand(load: number, target: Target | null, prospect: Target | null, like: TugLike = {}) {
  const s = situation({ ...like, s: { load, hauling: load >= 60, ...like.s } });
  return errandOf(s, { target, prospect }, 1000);
}

describe("where a crew with nothing at hand flies next", () => {
  it("is the nearest rock worth cutting, straight out of the bay and past a worked-out rock", () => {
    expect(errand(0, null, left(144))).toBe("rock");
    expect(errand(0, left(0, 30), left(144))).toBe("rock");
    expect(errand(0, null, left(144, 2400))).toBe("rock");
    expect(errand(0, null, null)).toBeNull();
  });

  it("is home with a load, once home is nearer than another rock", () => {
    expect(errand(31, null, left(144))).toBe("rock");
    expect(errand(31, left(0, 30), left(144, 1200))).toBe("home");
    expect(errand(31, null, null)).toBe("home");
  });

  it("is home once the hold takes no more, except at ice for the drones", () => {
    expect(errand(60, left(144), left(144))).toBe("home");
    // The lightest block of a rock with plenty left weighs 15 t.
    expect(errand(44, left(144), left(144))).toBeNull();
    expect(errand(46, left(144), left(144))).toBe("home");
    expect(errand(46, left(12), left(12))).toBeNull();
    expect(errand(46, iceRock(400), iceRock(400))).toBeNull();
    expect(errand(46, left(144), iceRock(400))).toBe("home");
    expect(errand(46, null, iceRock(400))).toBe("home");
  });

  it("waits while a rock, a job or a freed block is at hand", () => {
    expect(errand(0, left(144), left(144))).toBeNull();
    expect(errand(31, null, null, { cutting: { mode: "despin" } })).toBeNull();
    const adrift = { ...BLOCK, distance: 64 };
    expect(errand(31, null, null, { ship: { catch: adrift } })).toBeNull();
    expect(errand(31, null, null, { ship: { catch: { ...adrift, check: "noRoom" } } })).toBe(
      "home",
    );
    expect(errand(31, null, null, { s: { flying: false } })).toBeNull();
  });
});
