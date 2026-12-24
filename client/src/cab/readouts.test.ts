import { Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import { type Readout, readoutsOf, timeToGo } from "./readouts";
import { BLOCK, cab, rock, SCAN, situation, type TugLike } from "./testing";

const sides = (like: TugLike) => {
  const { left, right } = readoutsOf(cab(like));
  return [left, right];
};
const words = (r: Readout | null | undefined) => r && [r.label, r.value, r.unit, r.foot, r.tone];

/** On the way in, `metres` below the berth and `aside` metres off the line, at `speed`. */
function homeward(metres: number, speed: number, aside = 0): TugLike {
  const { ownShip } = situation();
  ownShip!.position.copy(new Vector3(aside, -metres, 0));
  ownShip!.velocity.set(0, speed, 0);
  return { s: { ownShip } };
}

describe("the windscreen's readouts", () => {
  it("give a pilot near the bay the closing speed against its limit, the distance and the time", () => {
    const [left, right] = sides(homeward(80, 4));
    expect(words(left)).toEqual(["CLOSING", "4.0", "m/s", "MAX 5.0", "ink"]);
    expect(words(right)).toEqual(["BERTH", "80", "m", "IN 20 s", "ink"]);
    expect(sides(homeward(80, 6))[0]!.tone).toBe("caution");
  });

  it("say how far the tug is off the way in, and when it's lined up", () => {
    const { alignment } = readoutsOf(cab(homeward(80, 4, -6)));
    expect(alignment).toMatchObject({ lined: false });
    expect(alignment!.text).toContain("6.0 m RIGHT");
    expect(readoutsOf(cab(homeward(80, 4))).alignment).toMatchObject({
      lined: true,
      text: "LINED UP",
    });
  });

  it("give a pilot elsewhere the speed and the rock's distance", () => {
    const [left, right] = sides({ target: rock(1240) });
    expect(words(left)).toEqual(["SPEED", "0.0", "m/s", "MAX 50", "ink"]);
    expect(words(right)).toEqual(["ROCK", "1.24", "km", "", "ink"]);
    expect(sides({ ship: { speedLimit: null } })[0]).toMatchObject({
      foot: "ASSIST OFF",
      tone: "caution",
    });
  });

  it("give a cutter the beam, the distance to hold and the cut line", () => {
    const like: TugLike = {
      seat: "cutter",
      s: { scan: SCAN },
      target: rock(48),
      cutting: {
        mode: "kerf",
        firing: true,
        target: 5,
        block: 0,
        progress: 0.4,
        segment: [1, 4],
        glazed: [0],
        regime: "window",
        standoff: 48.2,
        power: 9.8,
      },
    };
    const { left, right, kerf } = readoutsOf(cab(like));
    expect(words(left)).toEqual(["BEAM", "9.8", "MW", "IN WINDOW", "nominal"]);
    expect(right).toMatchObject({ label: "SPOT", value: "48", tone: "nominal" });
    expect(kerf!.text).toBe("KERF 40 %");
    expect(kerf!.stretches.map(({ state }) => state)).toEqual(["glazed", "left", "left", "left"]);
    expect(kerf!.stretches.map(({ kind }) => kind)).toEqual(["stone", "crack", "vein", "stone"]);
    // The spot stays in the segment under the beam.
    expect(kerf!.at).toBeCloseTo(0.4);
  });

  it("tell a pilot which way to move while a cutter works", () => {
    const hold = (metres: number) =>
      readoutsOf(
        cab({
          s: { canCut: false, scan: SCAN },
          target: rock(metres),
          cutting: { mode: "kerf", standoff: metres },
        }),
      ).right!;
    expect(hold(25)).toMatchObject({ foot: "BACK 15 m", tone: "caution" });
    expect(hold(75)).toMatchObject({ foot: "CLOSE 15 m", tone: "caution" });
    expect(hold(50).tone).toBe("nominal");
  });

  it("show a loose block's drift against what the deck catches", () => {
    const [left] = sides({ ship: { catch: BLOCK } });
    expect(words(left)).toEqual(["DRIFT", "1.20", "m/s", "MAX 1.5", "nominal"]);
    expect(sides({ ship: { catch: { ...BLOCK, relativeSpeed: 3 } } })[0]!.tone).toBe("caution");
  });

  it("clear the glass in the berth", () => {
    expect(readoutsOf(cab({ ship: { dock: "docked" } }))).toMatchObject({
      left: null,
      right: null,
      alignment: null,
      kerf: null,
      warnings: [],
    });
  });

  it("show two warnings and count the rest", () => {
    const { warnings, more } = readoutsOf(
      cab({
        ship: { propellant: 0 },
        cutting: { mode: "kerf", blocked: "outOfArc" },
        systems: { alerts: [{ system: "hull", status: "caution", symptom: "makeupFlowing" }] },
      }),
    );
    expect(warnings).toHaveLength(2);
    expect(warnings[0]!.text).toBe("TANKS DRY · COLD GAS ONLY");
    expect(more).toBe(1);
  });

  it("only give a time to go that helps", () => {
    expect([null, 0.3, 42, 200, 5000].map(timeToGo)).toEqual([
      "",
      "IN 0 s",
      "IN 42 s",
      "IN 3 min",
      "",
    ]);
  });
});
