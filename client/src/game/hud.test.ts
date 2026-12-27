import { Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { DockPhase } from "../net/protocol/DockPhase";
import { dockPoint, markerInput } from "./hud";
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

describe("the other tug's tag", () => {
  const ships = [
    { id: 1, tug: 0, dock: "out", pilot: 11, cutter: null },
    { id: 2, tug: 1, dock: "alongside", pilot: 12, cutter: 13 },
  ];
  const entities = [
    { id: 1, position: new Vector3(-3, -87, 67), orientation: new Quaternion() },
    { id: 2, position: new Vector3(-3, -87, 45), orientation: new Quaternion() },
  ];
  const seenFrom = (own: number, crew = ships) => {
    const s = {
      frame: { entities, blocks: [] },
      flying: false,
      myShip: null,
      ownShip: entities[own],
      ownShipId: own + 1,
      players: [11, 12, 13].map((id, slot) => ({ id, slot })),
      ships: crew,
    } as unknown as Situation;
    return markerInput(s, { target: null, prospect: null }, null, []).tugs;
  };

  it("tells both crews the same distance, and who flies the tug", () => {
    expect(seenFrom(0)).toMatchObject([{ tug: 1, pilot: "P2", distance: 22 }]);
    expect(seenFrom(1)).toMatchObject([{ tug: 0, pilot: "P1", distance: 22 }]);
  });

  it("names a lone cutter, and nobody in an empty tug", () => {
    const crewed = (pilot: number | null, cutter: number | null) =>
      seenFrom(0, [ships[0]!, { ...ships[1]!, pilot, cutter } as (typeof ships)[0]])[0]!.pilot;
    expect(crewed(null, 13)).toBe("P3");
    expect(crewed(null, null)).toBeNull();
  });
});
