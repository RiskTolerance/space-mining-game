import { MathUtils, Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import layout from "../../../server/src/game/meridian.json";
import type { Situation } from "../game/session";
import { approachOf, BAY_OUT, BERTH_ROOF } from "./approach";

const DEG = MathUtils.DEG2RAD;
const NOSE = new Vector3(0, 0, -1);
const berth = layout.berths[0]!;
const IN_BERTH = new Quaternion().fromArray(berth.orientation);
const about = (axis: Vector3, degrees: number) =>
  new Quaternion().setFromAxisAngle(axis, degrees * DEG);

/** The roll in degrees that a tug at `orientation` is told, below a Meridian turned by `meridian`. */
function rollOf(orientation: Quaternion, meridian = new Quaternion()): number | null {
  const position = new Vector3().fromArray(berth.position).add(new Vector3(0, -60, 0));
  const approach = approachOf(
    {
      rules: { berths: [berth.position] },
      myShip: { tug: 0 },
      mothership: { position: new Vector3(), velocity: new Vector3(), orientation: meridian },
      ownShip: {
        position: position.applyQuaternion(meridian),
        velocity: new Vector3(),
        orientation: meridian.clone().multiply(orientation),
      },
    } as unknown as Situation,
    new Quaternion(),
  );
  const roll = approach!.roll;
  return roll === null ? null : roll / DEG;
}

describe("the roll that lines a tug up with its berth", () => {
  it("is measured against the berths of the Meridian's model", () => {
    for (const { orientation } of layout.berths) {
      const held = new Quaternion().fromArray(orientation);
      expect(NOSE.clone().applyQuaternion(held).distanceTo(BAY_OUT)).toBeLessThan(1e-6);
      const roof = new Vector3(0, 1, 0).applyQuaternion(held);
      expect(roof.distanceTo(BERTH_ROOF)).toBeLessThan(1e-6);
    }
  });

  it("is nothing for a tug that lies as its berth holds it, nose out or nose in", () => {
    expect(rollOf(IN_BERTH)).toBeCloseTo(0, 6);
    expect(rollOf(IN_BERTH.clone().multiply(about(new Vector3(0, 1, 0), 180)))).toBeCloseTo(0, 6);
  });

  it("says how far to roll, right above 0, whichever end is ahead and however the Meridian lies", () => {
    const meridian = about(new Vector3(1, 2, -3).normalize(), 73);
    for (const turned of [0, 180]) {
      const straight = IN_BERTH.clone().multiply(about(new Vector3(0, 1, 0), turned));
      for (const degrees of [-170, -90, -20, 35, 90, 160]) {
        // The server and the client both roll a tug right by turning it about its nose.
        const short = straight.clone().multiply(about(NOSE, -degrees));
        expect(rollOf(short, meridian)).toBeCloseTo(degrees, 4);
      }
    }
  });

  it("stays put while the nose swings about the way in", () => {
    for (const [axis, by] of [
      [new Vector3(1, 0, 0), 40],
      [new Vector3(0, 1, 0), -40],
    ] as const) {
      expect(rollOf(IN_BERTH.clone().multiply(about(axis, by)))).toBeCloseTo(0, 4);
    }
  });

  it("is left out for a tug that lies across the way in", () => {
    expect(rollOf(IN_BERTH.clone().multiply(about(new Vector3(0, 1, 0), 80)))).toBeNull();
    expect(rollOf(IN_BERTH.clone().multiply(about(new Vector3(1, 0, 0), 100)))).toBeNull();
  });
});
