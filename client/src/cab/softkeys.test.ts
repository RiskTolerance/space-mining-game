import { describe, expect, it } from "vite-plus/test";

import type { ShipState } from "../net/protocol/ShipState";
import { SOFTKEYS, softkeyName, switchesPressed } from "./softkeys";
import { cab, rock, situation } from "./testing";

const [auto, job] = SOFTKEYS.cutter;

describe("the softkeys", () => {
  it("offer to scan, then to stop, with the key that does the same", () => {
    const looking = cab({ seat: "cutter", target: rock(50) });
    expect([job!.key(looking), job!.label(looking), job!.state(looking)]).toEqual([
      "F",
      "SCAN",
      "off",
    ]);
    expect(job!.control.press(looking.s)).toEqual({ kind: "scan" });
    const cutting = cab({ seat: "cutter", cutting: { mode: "kerf" } });
    expect([job!.key(cutting), job!.label(cutting), job!.state(cutting)]).toEqual([
      "BKSP",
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
  });
});
