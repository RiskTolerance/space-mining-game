import { Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import { iceRock, situation, type TugLike } from "../cab/testing";
import type { HarvestSite } from "../net/protocol/HarvestSite";
import { AsteroidField } from "./field";
import { wayRound } from "./way-round";

const RADIUS = 30;
const CENTRE = new Vector3(0, 0, -80);
const LEVEL = new Quaternion();

/**
 * The way round for a tug at the origin that looks along `view` at a round
 * ice rock ahead, cracked at the points of its surface that lie along `cracked`.
 */
function way(cracked: Vector3[], view = LEVEL, crazeCheck = "alreadyCracked", turn = LEVEL) {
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
  // Faces are given in the rock's own frame.
  const back = turn.clone().invert();
  const sites = cracked.map((out) => {
    const at = out.clone().setLength(RADIUS).applyQuaternion(back).toArray();
    return { rock: asteroid.id, at } as unknown as HarvestSite;
  });
  field.setFaces(sites);
  const surface = (_: number, from: Vector3) =>
    from.clone().sub(CENTRE).setLength(RADIUS).add(CENTRE);
  return wayRound({ ...s, rules, frame }, { ...target, asteroid }, field, view, 1 / 30, surface);
}

/** A direction out of the rock, `right` and `up` degrees round from the tug's side. */
const side = (right: number, up = 0) => {
  const [a, b] = [(right * Math.PI) / 180, (up * Math.PI) / 180];
  return new Vector3(Math.sin(a) * Math.cos(b), Math.sin(b), Math.cos(a) * Math.cos(b));
};

describe("the way round a rock to ice that isn't cracked", () => {
  it("is the shorter way, as far as two faces have to be apart", () => {
    // 27 m apart on a ball of 30 m is 53.5° round.
    expect(way([side(0)])).toEqual({ way: "right", degrees: 60 });
    expect(way([side(20)])).toEqual({ way: "left", degrees: 40 });
    expect(way([side(0, -20)])).toEqual({ way: "up", degrees: 40 });
    // A band of cracks right round the rock's middle leaves over and under.
    const band = [-150, -100, -50, 0, 50, 100, 150].map((right) => side(right, 5));
    expect(way(band)).toEqual({ way: "down", degrees: 50 });
  });

  it("is told in the pilot's own right and up, and turns with the rock", () => {
    const rolled = new Quaternion().setFromAxisAngle(new Vector3(0, 0, 1), Math.PI / 2);
    expect(way([side(20)], rolled)).toMatchObject({ degrees: 40, way: "up" });
    const turn = new Quaternion().setFromAxisAngle(new Vector3(1, 2, 3).normalize(), 2);
    expect(way([side(20)], LEVEL, "alreadyCracked", turn)).toEqual({ way: "left", degrees: 40 });
  });

  it("is nothing more once the tug is there, and left out where no side is whole", () => {
    expect(way([side(60)])).toEqual({ way: "right", degrees: 0 });
    expect(way([side(0)], LEVEL, "ready")).toBeNull();
    const all = [0, 60, 120, 180, 240, 300].flatMap((right) =>
      [-60, 0, 60].map((up) => side(right, up)),
    );
    expect(way(all)).toBeNull();
  });
});
