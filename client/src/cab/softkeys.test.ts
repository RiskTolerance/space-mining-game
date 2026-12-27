import { describe, expect, it } from "vite-plus/test";

import type { ShipState } from "../net/protocol/ShipState";
import { SOFTKEYS, softkeyName, switchesPressed } from "./softkeys";
import { BLOCK, cab, CRAZE, ICE, iceRock, rock, situation, type TugLike } from "./testing";

const [auto, job, face] = SOFTKEYS.cutter;

describe("the softkeys", () => {
  it("offer to scan, then to stop, with the key that does the same", () => {
    const looking = cab({ seat: "cutter", target: rock(50) });
    expect([job!.key(looking), job!.label(looking), job!.state(looking)]).toEqual([
      "scan",
      "SCAN",
      "off",
    ]);
    expect(job!.control.press(looking.s)).toEqual({ kind: "scan" });
    const cutting = cab({ seat: "cutter", cutting: { mode: "kerf" } });
    expect([job!.key(cutting), job!.label(cutting), job!.state(cutting)]).toEqual([
      "stopCut",
      "STOP",
      "on",
    ]);
    expect(job!.control.press(cutting.s)).toEqual({ kind: "stopCut" });
  });

  it("show a key that would do nothing as blocked", () => {
    expect(job!.state(cab({ seat: "cutter", target: rock(900) }))).toBe("blocked");
    expect(SOFTKEYS.pilot[0]!.state(cab())).toBe("blocked");
    expect(SOFTKEYS.pilot[0]!.state(cab({ ship: { dock: "docked" } }))).toBe("on");
    expect(auto!.control.blocked!(situation({ s: { flying: false } }))).toBeTruthy();
  });

  it("craze a scanned ice face, call the face done, and stop a block's spin otherwise", () => {
    const shows = (like: TugLike) => {
      const data = cab({ seat: "cutter", ...like });
      const { control } = face!;
      return [
        face!.key(data),
        face!.label(data),
        face!.state(data),
        control.blocked!(data.s) === null ? control.press(data.s)?.kind : null,
      ];
    };
    const ready: TugLike = {
      s: { scan: ICE },
      target: iceRock(48),
      cutting: { crazeCheck: "ready" },
    };
    expect(shows(ready)).toEqual(["craze", "CRAZE", "off", "craze"]);
    // A freed block near the deck comes first.
    expect(shows({ ...ready, ship: { catch: BLOCK } })).toEqual([
      "despin",
      "DESPIN",
      "off",
      "despin",
    ]);
    expect(shows({ cutting: { crazeCheck: "taken" } })).toEqual([
      "despin",
      "DESPIN",
      "blocked",
      null,
    ]);
    const crazing = (water: number): TugLike => ({
      cutting: { mode: "crazing", craze: { ...CRAZE, water } },
    });
    expect(shows(crazing(0))).toEqual(["craze", "DONE", "blocked", null]);
    expect(shows(crazing(3500))).toEqual(["craze", "DONE", "on", "craze"]);
  });

  it("move for whoever works them, on either tug", () => {
    const at = (like: Parameters<typeof situation>[0]) => situation(like).myShip as ShipState;
    const docked = at({ ship: { dock: "docked" } });
    const out = at({});
    expect(switchesPressed(undefined, out)).toEqual([]);
    expect(switchesPressed(docked, out)).toEqual([softkeyName("pilot", 0)]);
    expect(switchesPressed(out, at({ ship: { assist: false } }))).toEqual([
      softkeyName("pilot", 1),
    ]);
    const cutting = at({ cutting: { mode: "kerf", progress: 0.4 } });
    expect(switchesPressed(cutting, out)).toEqual([softkeyName("cutter", 1)]);
    // A finished job stops the beam by itself.
    expect(switchesPressed(at({ cutting: { mode: "kerf", progress: 1 } }), out)).toEqual([]);
    const crazing = (water: number, auto = false) =>
      at({ cutting: { mode: "crazing", auto, progress: 0.8, craze: { ...CRAZE, water } } });
    const byHand = at({ cutting: { auto: false } });
    expect(switchesPressed(byHand, crazing(0))).toEqual([softkeyName("cutter", 2)]);
    expect(switchesPressed(crazing(0), byHand)).toEqual([softkeyName("cutter", 1)]);
    expect(switchesPressed(crazing(3500), byHand)).toEqual([softkeyName("cutter", 2)]);
    expect(switchesPressed(crazing(3500, true), out)).toEqual([]);
  });
});
