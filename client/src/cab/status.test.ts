import { describe, expect, it } from "vite-plus/test";

import type { Blocked } from "../net/protocol/Blocked";
import { BLOCKED } from "../ui/cutting";
import { statusOf } from "./status";
import { readoutsOf } from "./readouts";
import { cab, inbound, rock, SCAN, situation, type TugLike } from "./testing";

const REASONS = Object.keys(BLOCKED) as Blocked[];

const SCENES: Record<string, TugLike> = {
  "a rock out of the scanners' reach": { target: rock(480) },
  "a rock behind the beam's arc": { target: rock(60, false) },
  "a face scanned from beyond the beam": { s: { scan: SCAN }, target: rock(480, true, 600) },
  ...Object.fromEntries(
    REASONS.map((blocked) => [
      `a kerf paused: ${blocked}`,
      { cutting: { mode: "kerf", blocked }, target: rock(60) } satisfies TugLike,
    ]),
  ),
};

describe("the line on Main", () => {
  for (const [scene, like] of Object.entries(SCENES)) {
    it(`names no pilot to a player alone in the cutter's seat, with ${scene}`, () => {
      expect(statusOf(cab({ ...like, seat: "cutter" }), "cutter").text).not.toMatch(/pilot/i);
    });
  }

  it("guides the pilot's roll on the way in, after their speed", () => {
    const line = (roll: number, closing?: number) =>
      statusOf(cab({ s: { load: 40, ...inbound(roll, 60, closing) } }), "pilot");
    for (const roll of [38, -120]) {
      expect(line(roll).text).toMatch(/Q or E brings the roof in line$/);
      expect(line(roll).tone).toBe("ink");
      expect(line(roll, 9).text).toMatch(/the berth catches under 5 m\/s$/);
    }
    expect(line(2).text).toMatch(/the berth catches under 5 m\/s$/);
  });

  it("has a pilot under the bay point the nose up it before anything else", () => {
    const { ownShip } = situation();
    ownShip!.position.set(4.4, -57, 0);
    const level = statusOf(cab({ s: { load: 40, ownShip } }), "pilot");
    expect(level.text).toBe("Point the nose up the bay · look up it, hold Z");
  });

  it("moves a spot out of focus the way the windscreen says, by as much", () => {
    const at = (standoff: number, seat: "pilot" | "cutter", regime: "dross" | "soak" = "dross") => {
      const cutting = { mode: "kerf", auto: false, firing: true, regime, standoff } as const;
      const data = cab({
        seat,
        target: rock(standoff),
        cutting: { ...cutting, focalBand: [33, 37], band: [20, 43] },
      });
      return [statusOf(data, seat).text, readoutsOf(data).right?.foot];
    };
    expect(at(32, "cutter")).toEqual(["Melt refreezes · focus nearer or back off 1 m", "BACK 1 m"]);
    expect(at(32, "pilot")).toEqual(["Melt refreezes · back off 1 m", "BACK 1 m"]);
    expect(at(41, "cutter", "soak")).toEqual([
      "Too cold · focus further or close in 4 m",
      "CLOSE 4 m",
    ]);
    // No focus is tight enough from past the metal's own band.
    expect(at(55, "cutter")).toEqual(["Melt refreezes · close in 18 m", "CLOSE 18 m"]);
    expect(at(35, "cutter")).toEqual(["▲ The melt refreezes · tighten the spot", "HOLD 33–37"]);
  });

  it("says why a launch was refused", () => {
    const docked = (launchHeld: boolean) =>
      statusOf(cab({ ship: { dock: "docked" }, s: { launchHeld } }), "pilot");
    expect(docked(true).text).toMatch(/^Can't launch · the other tug is crossing/);
    expect(docked(true).tone).toBe("caution");
    expect(docked(false).text).toMatch(/L to launch/);
  });

  it("says how close to come to cut a face that a lidar scanned from far off", () => {
    const far: TugLike = { s: { scan: SCAN }, target: rock(480, true, 600) };
    expect(statusOf(cab(far), "pilot").text).toMatch(/close to 100 m to cut$/);
    const crew = cab({ ...far, seat: "cutter", s: { scan: SCAN, canPilot: false } });
    expect(statusOf(crew, "cutter").text).toMatch(/your pilot closes to 100 m$/);
  });

  it("tells a pilot whose cutter is aboard what the rock in sight wants", () => {
    const line = (like: TugLike) => statusOf(cab({ s: { canCut: false }, ...like }), "pilot").text;
    expect(line({ target: rock(45) })).toMatch(/in reach · hold here for the scan$/);
    expect(line({ target: rock(45, false) })).toMatch(/look at the rock, hold Z$/);
    expect(line({ target: rock(240) })).toMatch(/close to 100 m to scan$/);
    const s = { canCut: false, scan: SCAN };
    expect(line({ s, target: rock(40) })).toMatch(/scanned · your cutter picks a block$/);
    expect(cab({ s, target: rock(40) }).tasks.pilot).toBe("station");
  });

  it("says whose blocks the page lists while the cutter looks at another", () => {
    const other = { ...rock(45), asteroid: { ...rock(45).asteroid, id: 6 } };
    const line = (target: TugLike["target"]) => {
      const like = { seat: "cutter", s: { scan: SCAN }, scanned: rock(72), target } as const;
      return statusOf(cab(like), "cutter").text;
    };
    expect(line(other)).toBe("The last scan's list · V scans this rock");
    expect(line(null)).toBe("The last scan's list · that rock is 72 m away");
    expect(line(rock(48))).toMatch(/face scanned · 1, 2 or 3 cuts a block$/);
  });
});
