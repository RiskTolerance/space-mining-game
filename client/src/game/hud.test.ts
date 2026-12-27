import { Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { DockPhase } from "../net/protocol/DockPhase";
import { dockPoint } from "./hud";
import type { Situation } from "./session";

const BERTH = [-2.7, -41.2, 66.6] as const;
const ZONE = [4, -80, 55] as const;

/** Where the marker is for tug 1 at `at`, beside a Meridian that sits at the origin. */
function marker(dock: DockPhase, at: Vector3) {
  const point = dockPoint({
    mothership: { position: new Vector3(), orientation: new Quaternion() },
    rules: { dockOffset: ZONE, dockRange: 45, berths: [BERTH] },
    myShip: { tug: 0, dock },
    ownShip: { position: at },
  } as unknown as Situation);
  return point?.position.toArray();
}

describe("the marker that leads a tug home", () => {
  it("is on the delivery zone from afar", () => {
    expect(marker("out", new Vector3(300, -80, 55))).toEqual(ZONE);
  });

  it("moves to the tug's berth in front of the bay", () => {
    expect(marker("alongside", new Vector3(...ZONE))).toEqual(BERTH);
    expect(marker("alongside", new Vector3(-2.7, -65, 66.6))).toEqual(BERTH);
  });

  it("leads a tug beside or behind the bay's walls round to the front", () => {
    expect(marker("alongside", new Vector3(-24, -50, 66))).toEqual(ZONE);
    expect(marker("alongside", new Vector3(-17, -65, 66))).toEqual(ZONE);
    expect(marker("alongside", new Vector3(30, -45, 60))).toEqual(ZONE);
  });

  it("is on the berth while the berth holds the tug", () => {
    expect(marker("berthing", new Vector3(-24, -50, 66))).toEqual(BERTH);
    expect(marker("docked", new Vector3(...BERTH))).toEqual(BERTH);
  });
});
