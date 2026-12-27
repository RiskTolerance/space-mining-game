import { Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { CabData } from "./cab-data";
import { cab, inbound } from "./testing";

/** An empty tug alongside, 45 m under its berth, moving into the bay at `closing` m/s. */
function alongside(closing: number, noseIn = true, was: CabData | null = null): CabData {
  const s = inbound(20, 45, closing);
  const turned = new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI);
  if (!noseIn) s.ownShip!.orientation.multiply(turned);
  return cab({ ship: { dock: "alongside" }, target: null, s, was });
}

describe("the pilot's task near the bay", () => {
  it("is docking for a tug that stops in front of the bay to turn and roll", () => {
    expect(alongside(0).tasks.pilot).toBe("docking");
  });

  it("is flying for a tug that has just been launched, nose out", () => {
    for (const closing of [-4, 0]) expect(alongside(closing, false).tasks.pilot).toBe("flight");
  });

  it("stays docking while the flight computer overshoots a stop, until the tug backs away", () => {
    const coming = alongside(8);
    expect(alongside(-1.5, true, coming).tasks.pilot).toBe("docking");
    expect(alongside(-4, true, coming).tasks.pilot).toBe("flight");
  });
});
