import { describe, expect, it } from "vite-plus/test";

import type { Blocked } from "../net/protocol/Blocked";
import type { CatchCheck } from "../net/protocol/CatchCheck";
import type { Seat } from "../net/protocol/Seat";
import { BLOCKED } from "../ui/cutting";
import { statusOf } from "./status";
import { readoutsOf } from "./readouts";
import { BLOCK, cab, ICE, iceRock, inbound, rock, SCAN, situation, type TugLike } from "./testing";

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

  it("tells the news of the crew before what to do next, wherever the tug is", () => {
    const news = { about: "P2's seat", text: "P2 left · tug 1 has no cutter" };
    for (const dock of ["out", "berthing", "docked"] as const) {
      const line = statusOf(cab({ ship: { dock }, s: { news } }), "pilot");
      expect(line).toEqual({ text: news.text, tone: "accent" });
    }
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

  it("sends the pilot after a freed block from the moment it is cut", () => {
    const adrift = (distance: number, check: CatchCheck = "outOfReach") => ({
      ship: { catch: { ...BLOCK, distance, check } },
      target: rock(48),
    });
    const line = (like: TugLike, seat: Seat = "pilot") =>
      statusOf(cab({ ...like, seat }), seat).text;
    const s = { scan: SCAN };
    expect(line({ ...adrift(64), s })).toBe("Freed block 64 m off · bring the deck to it");
    expect(line({ ...adrift(64), s }, "cutter")).toBe("Freed block 64 m off · Tab to fly there");
    const crew = { canPilot: false };
    expect(line({ ...adrift(64), s: crew }, "cutter")).toMatch(/off · your pilot flies there$/);
    expect(line({ ...adrift(64), s: { ...s, ...crew } }, "cutter")).toMatch(/cuts a block$/);
    expect(line({ ...adrift(64, "noRoom"), s })).toMatch(/1, 2 or 3 cuts a block$/);
    expect(line({ ...adrift(20, "noRoom"), s })).toMatch(/doesn't fit · take the load home$/);
  });

  it("sends a part-full hold home once no more fits or nothing near is worth a cut", () => {
    const line = (like: TugLike) => statusOf(cab(like), "pilot").text;
    const spent = { ...rock(30), asteroid: { ...rock(30).asteroid, remaining: 0 } };
    const load = { load: 31 };
    expect(line({ s: load, target: spent })).toBe("Nothing near to cut · take the 31.0 t home");
    expect(line({ s: load, target: spent, prospect: rock(240) })).toBe(
      "Worked out · the next rock is 240 m off",
    );
    expect(line({ s: { load: 50, scan: SCAN }, target: rock(48) })).toBe(
      "No block here fits · take the load home",
    );
    expect(line({ s: { load: 50 }, target: rock(48) })).toBe(
      "No more blocks fit · take the 50.0 t home",
    );
    // What is left of a small rock still fits.
    const small = { ...rock(240), asteroid: { ...rock(240).asteroid, remaining: 6 } };
    expect(line({ s: { load: 50 }, target: rock(48), prospect: small })).toBe(
      "No block here fits · the next rock is 240 m off",
    );
    expect(line({ s: load, target: rock(48) })).toMatch(/V scans the face$/);
  });

  it("names the nearest rock to a crew with none in sight, from the bay on", () => {
    const like = { prospect: rock(640), ship: { dock: "alongside" } } as const;
    const line = (seat: Seat, s: TugLike["s"] = {}) =>
      statusOf(cab({ ...like, seat, s }), seat).text;
    expect(line("pilot")).toBe("Nearest rock 640 m · look to its mark, hold W");
    expect(line("cutter")).toBe("Nearest rock 640 m · Tab to fly there");
    expect(line("cutter", { canPilot: false })).toMatch(/your pilot flies there$/);
  });

  it("says which way round a cracked rock to fly", () => {
    const like: TugLike = {
      s: { scan: { ...ICE, blocks: [] } },
      target: iceRock(48),
      cutting: { crazeCheck: "alreadyCracked" },
    };
    const line = (round: TugLike["round"], seat: Seat = "pilot", s: TugLike["s"] = {}) => {
      const data = cab({ ...like, seat, round, s: { ...like.s, ...s } });
      return [statusOf(data, seat).text, readoutsOf(data).left?.foot];
    };
    const right = { way: "right", degrees: 80 } as const;
    expect(line(right)[0]).toBe("Too near a cracked face · fly 80° right");
    expect(line(right, "cutter")).toEqual([
      "Too near a cracked face · Tab, fly 80° right",
      "80° RIGHT",
    ]);
    expect(line(right, "cutter", { canPilot: false })[0]).toMatch(/· pilot flies 80° right$/);
    expect(line({ way: "right", degrees: 0 }, "cutter")).toEqual([
      "Clear of the cracked face · V scans this side",
      "V SCANS",
    ]);
    expect(line(null)[0]).toBe("Too near a cracked face · try another rock");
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
