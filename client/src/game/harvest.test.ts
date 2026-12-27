import { describe, expect, it } from "vite-plus/test";

import type { HarvestDrone } from "../net/protocol/HarvestDrone";
import type { HarvestSite } from "../net/protocol/HarvestSite";
import type { HarvestState } from "../net/protocol/HarvestState";
import { fleetSummary, formatIce, harvestView, iceLeft, phaseProgress } from "./harvest";
import { faceMarks } from "./hud";
import type { Session, Situation } from "./session";

const TICK = 1 / 30;
const IDLE: HarvestDrone = { phase: "idle", site: null, saddle: null, load: 0, takes: 0, left: 0 };
const face = (water: number, unclaimed: number) =>
  ({ rock: 7, loose: 0.85, cells: [], water, unclaimed, delivered: 30, distance: 900 }) as unknown;

/** Two faces and five drones, their clocks read at tick 300. */
const STATE = {
  tick: 300,
  limit: "drones",
  refineryRate: 700,
  sites: [face(3900, 1000), face(4100, 4100)] as HarvestSite[],
  drones: [
    { ...IDLE, phase: "outbound", site: 0, load: 15, takes: 3600, left: 1800 },
    { ...IDLE, phase: "loading", site: 0, load: 15, takes: 1800, left: 900 },
    { ...IDLE, phase: "inbound", site: 0, load: 15, takes: 3600, left: 60 },
    { ...IDLE, phase: "unloading", site: 0, saddle: 1, takes: 900, left: 900 },
    IDLE,
  ],
} satisfies HarvestState;

describe("the harvest the crew reads", () => {
  it("counts ice as lying on the face until a drone has scooped it up", () => {
    // One bag still on its way out, half a bag being scooped, one gone.
    expect(iceLeft(STATE, 300, TICK)).toEqual([1000 + 15 + 7.5, 4100]);
    // The rest of the second bag goes over the next 15 minutes.
    expect(iceLeft(STATE, 300 + 900 / TICK, TICK)[0]).toBeCloseTo(1015);
  });

  it("runs the drones' clocks on from when they were read, and never past the end", () => {
    const out = STATE.drones[0]!;
    expect(phaseProgress(out, 300, 300, TICK)).toBe(0.5);
    expect(phaseProgress(out, 300, 300 + 900 / TICK, TICK)).toBeCloseTo(0.75);
    expect(phaseProgress(out, 300, 1e9, TICK)).toBe(1);
    expect(phaseProgress(IDLE, 300, 400, TICK)).toBe(0);
  });

  it("numbers faces and drones from one, and says who works where", () => {
    const view = harvestView(STATE, { dry: 12, facesDry: [2.5, 12] }, 300, TICK);
    expect(view.faces.map((f) => [f.number, f.drones, f.dry])).toEqual([
      [1, [1, 2, 3], 2.5],
      [2, [], 12],
    ]);
    expect(view.drones.map((d) => [d.number, d.face, d.load])).toEqual([
      [1, 1, 0],
      [2, 1, 7.5],
      [3, 1, 15],
      [4, 1, 0],
      [5, null, 0],
    ]);
    expect(view.dry).toBe(12);
    // A forecast from before the second face was cracked no longer holds.
    const old = harvestView(STATE, { dry: 3, facesDry: [3] }, 300, TICK);
    expect([old.dry, old.faces[0]!.dry]).toEqual([null, null]);
    expect(fleetSummary(view)).toBe("1 flying out · 1 loading · 1 flying home · 1 at the intake");
    expect(fleetSummary({ ...view, drones: view.drones.slice(4) })).toBe("all in their cells");
  });

  it("marks the faces only for a player who is flying", () => {
    const turn = { spinAxis: [0, 1, 0], spinAngle: 0, spinRate: 0, baseOrientation: [0, 0, 0, 1] };
    const rock = { state: { position: [0, 0, 0], ...turn }, tick: 300 };
    const site = { ...STATE.sites[0]!, at: [40, 0, 0], right: [0, 0, -1], up: [0, 1, 0] };
    const session = {
      harvest: { ...STATE, sites: [site] },
      field: { asteroids: new Map([[7, rock]]) },
      tickSeconds: TICK,
    } as unknown as Session;
    const marks = (flying: boolean) =>
      faceMarks({ frame: { tick: 300 }, flying } as Situation, session).length;
    expect([marks(true), marks(false)]).toEqual([1, 0]);
  });

  it("gives ice in tonnes, or kilotonnes for a faceful", () => {
    expect([0, 640.4, 999.6, 3966].map(formatIce)).toEqual(["0 t", "640 t", "1.0 kt", "4.0 kt"]);
  });
});
