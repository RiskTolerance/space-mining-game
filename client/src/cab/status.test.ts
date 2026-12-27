import { describe, expect, it } from "vite-plus/test";

import type { Blocked } from "../net/protocol/Blocked";
import { BLOCKED } from "../ui/cutting";
import { statusOf } from "./status";
import { cab, inbound, rock, SCAN, type TugLike } from "./testing";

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
});
