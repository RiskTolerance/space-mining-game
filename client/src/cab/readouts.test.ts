import { Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import { type Readout, readoutsOf, timeToGo } from "./readouts";
import { BLOCK, cab, CRAZE, ICE, iceRock, rock, SCAN, situation, type TugLike } from "./testing";

const sides = (like: TugLike) => {
  const { left, right } = readoutsOf(cab(like));
  return [left, right];
};
const words = (r: Readout | null | undefined) => r && [r.label, r.value, r.unit, r.foot, r.tone];

const UP_THE_BAY = new Quaternion().setFromAxisAngle(new Vector3(1, 0, 0), Math.PI / 2);

/**
 * On the way in, `metres` below the berth and `aside` metres off the line, at
 * `speed`. The nose and the pilot's view point up the bay.
 */
function homeward(metres: number, speed: number, aside = 0): TugLike {
  const { ownShip } = situation();
  ownShip!.position.copy(new Vector3(aside, -metres, 0));
  ownShip!.velocity.set(0, speed, 0);
  ownShip!.orientation.copy(UP_THE_BAY);
  return { s: { ownShip }, view: UP_THE_BAY };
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

  it("hold the offsets back until the nose and then the view point up the bay", () => {
    const like = homeward(57, 0.4, 4.4);
    const level = new Quaternion();
    like.s!.ownShip!.orientation.copy(level);
    const seen = (view: Quaternion) => {
      const { alignment } = readoutsOf(cab({ ...like, view, s: { ...like.s, load: 40 } }));
      return [alignment!.off === null, alignment!.lined, alignment!.text];
    };
    expect(seen(level)).toEqual([true, false, "POINT THE NOSE UP THE BAY"]);
    expect(seen(UP_THE_BAY)).toEqual([true, false, "POINT THE NOSE UP THE BAY"]);
    // The nose still points down out of the bay, as a launch leaves it.
    const down = UP_THE_BAY.clone().invert();
    like.s!.ownShip!.orientation.copy(down);
    expect(seen(down)).toEqual([true, false, "POINT THE NOSE UP THE BAY"]);
    like.s!.ownShip!.orientation.copy(UP_THE_BAY);
    expect(seen(level)).toEqual([true, false, "LOOK UP THE BAY"]);
    expect(seen(UP_THE_BAY)).toEqual([false, false, "4.4 m LEFT"]);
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

  it("give a cutter how much of an ice face is loose, and what the face gives", () => {
    const at = (cutting: TugLike["cutting"], like: TugLike = {}) =>
      readoutsOf(
        cab({
          seat: "cutter",
          s: { scan: ICE },
          target: iceRock(48),
          cutting: { mode: "crazing", auto: false, standoff: 48, focalBand: [0, 0], ...cutting },
          ...like,
        }),
      );
    const calm = { ...CRAZE, bursts: 0, pockets: [] };
    const early = at({ progress: 0.43, craze: calm });
    expect(words(early.left)).toEqual(["LOOSE", "43", "%", "NEEDS 75 %", "ink"]);
    expect(early.right).toMatchObject({ label: "SPOT", foot: "HOLD 30–70", tone: "nominal" });
    expect(early.craze).toBeNull();
    const enough = at({ progress: 0.8, craze: { ...calm, water: 3734, bursts: 1 } });
    expect(enough.left).toMatchObject({ foot: "4 · DONE", tone: "nominal" });
    expect(enough.craze).toEqual({ text: "GIVES 3.7 kt · 1 BURST", tone: "nominal" });
    const rest = at({ progress: 0.43, blocked: "cooling", craze: calm });
    expect(rest.left).toMatchObject({ foot: "COOLING", tone: "caution" });
    // Cell 42 is the aimed one: a pocket, and hot.
    expect(at({ craze: CRAZE }).craze).toMatchObject({ tone: "caution" });
    const allLoose = Array.from({ length: 8 }, () => 255);
    expect(at({ craze: { ...CRAZE, loose: allLoose } }).craze!.text).toContain("GAS POCKET");
    expect(at({ craze: CRAZE, auto: true }).craze!.text).toBe("1 BURST");
    // The pilot of a crew of two holds the tug, and sees the face come loose.
    const pilot = at({ progress: 0.43, craze: calm }, { seat: "pilot", s: { canCut: false } });
    expect(pilot.right).toMatchObject({ label: "SPOT" });
    expect(pilot.craze!.text).toBe("LOOSE 43 %");
  });

  it("offer a scanned ice face to craze, or say why not", () => {
    const over = (blocks: typeof ICE.blocks, crazeCheck: "ready" | "alreadyCracked") =>
      readoutsOf(
        cab({
          seat: "cutter",
          s: { scan: { ...ICE, blocks } },
          target: iceRock(48),
          cutting: { crazeCheck },
        }),
      );
    expect(over(ICE.blocks, "ready").left).toMatchObject({ label: "BLOCKS", value: "3" });
    expect(over(ICE.blocks, "ready").craze!.text).toBe("4 CRAZES THE WHOLE FACE");
    expect(words(over([], "ready").left)).toEqual(["ICE FACES", "3", "", "4 CRAZES", "nominal"]);
    expect(over([], "alreadyCracked").left).toMatchObject({ foot: "CRACKED", tone: "ink" });
    expect(over(ICE.blocks, "alreadyCracked").craze).toBeNull();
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
      craze: null,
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

  it("tell the scanned rock from the one the cutter looks at", () => {
    const other = { ...rock(45), asteroid: { ...rock(45).asteroid, id: 6 } };
    const like = { seat: "cutter", s: { scan: SCAN }, target: other } as const;
    const [left, right] = sides({ ...like, scanned: rock(72) });
    expect(words(left)).toEqual(["SCANNED", "72", "m", "KEYS 1 TO 3", "ink"]);
    expect(words(right)).toEqual(["ROCK", "45", "m", "IN REACH", "nominal"]);
    expect(sides({ ...like, scanned: rock(340) })[0]).toMatchObject({ foot: "OUT OF REACH" });
    const ice = { ...like, s: { scan: ICE }, scanned: iceRock(72) };
    const crazeable = { ...ice, cutting: { crazeCheck: "ready" } } as const;
    expect(readoutsOf(cab(crazeable)).craze).toBeNull();
    expect(sides({ ...like, target: rock(48) })[0]).toMatchObject({ label: "BLOCKS", value: "3" });
  });
});
