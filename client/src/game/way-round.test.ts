import { IcosahedronGeometry, Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import { iceRock, situation, type TugLike } from "../cab/testing";
import type { HarvestSite } from "../net/protocol/HarvestSite";
import { AsteroidField } from "./field";
import { wayRound } from "./way-round";

const RADIUS = 30;
const CENTRE = new Vector3(0, 0, -80);
const LEVEL = new Quaternion();
const UP = new Vector3(0, 1, 0);
/** Directions spread over a ball, as the corners of a drawn rock are. */
const CORNERS = (() => {
  const at = new IcosahedronGeometry(1, 12).getAttribute("position");
  return Array.from({ length: at.count }, (_, i) => new Vector3().fromBufferAttribute(at, i));
})();

interface Case {
  /** The middles of the cracked faces, as directions out of the rock. */
  cracked: Vector3[];
  /** Which way the pilot looks. */
  view?: Quaternion;
  crazeCheck?: string;
  /** How the rock lies in the world. */
  turn?: Quaternion;
  /** The rock's radius toward a direction out of it. */
  radius?: (out: Vector3) => number;
}

/** The way round for a tug at the origin, level, with an ice rock ahead. */
function way(like: Case) {
  const { cracked, view = LEVEL, crazeCheck = "alreadyCracked", turn = LEVEL } = like;
  const radius = like.radius ?? (() => RADIUS);
  const s = situation({ cutting: { crazeCheck } as TugLike["cutting"] });
  s.ownShip!.position.set(0, 0, 0);
  const rules = { ...s.rules!, cuttingHead: [0, 0, 0] } as typeof s.rules;
  const frame = { ...s.frame!, tick: 0 };
  const target = iceRock(50);
  const still = {
    position: CENTRE.toArray(),
    radius: RADIUS,
    spinAxis: [0, 1, 0],
    spinRate: 0,
    spinAngle: 0,
    baseOrientation: turn.toArray(),
  } as const;
  const asteroid = { ...target.asteroid, ...still } as typeof target.asteroid;
  const field = new AsteroidField();
  field.replace([asteroid], [], 0);
  const at = (out: Vector3) => out.clone().setLength(radius(out));
  // Faces are given in the rock's own frame.
  const back = turn.clone().invert();
  const sites = cracked.map((out) => {
    const place = at(out).applyQuaternion(back).toArray();
    return { rock: asteroid.id, at: place } as unknown as HarvestSite;
  });
  field.setFaces(sites);
  const drawn = {
    surface: (from: Vector3) => at(from.clone().sub(CENTRE).normalize()).add(CENTRE),
    eachCorner: (visit: (at: Vector3) => void) => {
      for (const out of CORNERS) visit(at(out).add(CENTRE));
    },
  };
  return wayRound({ ...s, rules, frame }, { ...target, asteroid }, field, view, 1 / 30, drawn);
}

/** A direction out of the rock, `right` and `up` degrees round from the tug's side. */
const side = (right: number, up = 0) => {
  const [a, b] = [(right * Math.PI) / 180, (up * Math.PI) / 180];
  return new Vector3(Math.sin(a) * Math.cos(b), Math.sin(b), Math.cos(a) * Math.cos(b));
};

describe("the way round a rock to ice that isn't cracked", () => {
  // Two faces 25.5 m apart on a ball of 30 m are 50.3° round from each other.
  it("is the shortest there is, away from the crack", () => {
    expect(way({ cracked: [side(20)] })).toEqual({ way: "left", degrees: 40 });
    expect(way({ cracked: [side(-15)] })).toEqual({ way: "right", degrees: 40 });
    expect(way({ cracked: [side(0, -20)] })).toEqual({ way: "up", degrees: 40 });
    expect(way({ cracked: [side(0, 12)] })).toEqual({ way: "down", degrees: 40 });
  });

  it("goes to the side first and then over, where the nearest whole side lies between", () => {
    // Cracks all round leave one place free, up to the right.
    const free = side(70, 40);
    const cracked = CORNERS.filter((out) => out.angleTo(free) > 0.93);
    const first = way({ cracked })!;
    expect(first.way).toBe("right");
    // The corners of the rock are up to 8° apart.
    expect(Math.abs(first.degrees - 70)).toBeLessThanOrEqual(10);
    // From where the tug has flown 70° to the right, the place lies straight up.
    const flown = cracked.map((out) => out.clone().applyAxisAngle(UP, (-70 * Math.PI) / 180));
    expect(way({ cracked: flown })!.way).toBe("up");
  });

  it("is told in the pilot's own right and up, and turns with the rock", () => {
    const rolled = new Quaternion().setFromAxisAngle(new Vector3(0, 0, 1), Math.PI / 2);
    expect(way({ cracked: [side(20)], view: rolled })).toEqual({ way: "up", degrees: 40 });
    const turn = new Quaternion().setFromAxisAngle(new Vector3(1, 2, 3).normalize(), 2);
    expect(way({ cracked: [side(20)], turn })).toEqual({ way: "left", degrees: 40 });
  });

  it("is measured on the rock's own surface, however long and narrow the rock", () => {
    // 18 m to either tip and 7 m thick: only a tip is 25 m from a crack near the other.
    const narrow = (out: Vector3) => 7 + 11 * Math.abs(out.x) ** 6;
    const long = { cracked: [side(80)], radius: narrow };
    expect(way(long)).toMatchObject({ way: "left" });
    // On a ball as wide as the rock at its tips, no two sides are this near.
    expect(way(long)!.degrees).toBeGreaterThanOrEqual(60);
    expect(way({ cracked: [side(0)], radius: narrow })).toBeNull();
  });

  it("is nothing more once the tug is there, and left out where no side is whole", () => {
    expect(way({ cracked: [side(60)] })).toEqual({ way: "right", degrees: 0 });
    expect(way({ cracked: [side(0)], crazeCheck: "ready" })).toBeNull();
    const all = [0, 60, 120, 180, 240, 300].flatMap((right) =>
      [-60, 0, 60].map((up) => side(right, up)),
    );
    expect(way({ cracked: all })).toBeNull();
  });
});
