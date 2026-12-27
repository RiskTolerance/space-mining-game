import { describe, expect, it } from "vite-plus/test";

import type { SwitchStates } from "../net/protocol/SwitchStates";
import { ControlRegistry } from "./cab-controls";
import { registerCabControls } from "./cab-features";
import type { Situation } from "./session";
import { thrownSwitches } from "./system-controls";

/** A situation in `seat`, with the laser's breaker open and the tug on bus A. */
function sitting(seat: "pilot" | "cutter"): Situation {
  const switches = {
    breakers: [false, true, true, true, true],
    bus: "a",
    pump: "a",
    hatches: [true, false],
  };
  return {
    me: { id: 1, slot: 0, ship: 1, seat },
    myShip: { id: 1 },
    mission: { phase: "onStation" },
    systems: { switches },
  } as unknown as Situation;
}

const controls = new ControlRegistry();
registerCabControls(controls);

describe("the cab's system controls", () => {
  it("open each system's panel from its screen, in either seat", () => {
    const screens = {
      "Screen · Pilot · Jets": "jets",
      "Screen · Pilot · Pressure": "hull",
      "Screen · Pilot · Bus": "power",
      "Screen · Cutter · Optics": "optics",
      "Screen · Cutter · Coolant": "thermal",
      "Screen · Cutter · Bus": "power",
    };
    for (const [name, system] of Object.entries(screens)) {
      for (const seat of ["pilot", "cutter"] as const) {
        expect(controls.press(name, sitting(seat))).toEqual({ kind: "openSystem", system });
      }
    }
  });

  it("throw a breaker on the bus that feeds the tug, and leave the idle bus alone", () => {
    expect(controls.press("Control · Bus · Breaker A1", sitting("pilot"))).toEqual({
      kind: "interact",
      action: { kind: "setBreaker", circuit: "laser", closed: true },
    });
    expect(controls.press("Control · Bus · Breaker B1", sitting("cutter"))).toBeNull();
    expect(controls.describe("Control · Bus · Breaker B1", sitting("cutter"))?.blocked).toBe(
      "Bus B is off line",
    );
  });

  it("ask for the same position however fast they are pressed, until the server answers", () => {
    // So a press that the server drops for coming too fast loses nothing.
    const s = sitting("pilot");
    const presses = Array.from({ length: 30 }, () =>
      controls.press("Control · Bus · Breaker A1", s),
    );
    expect(new Set(presses.map((asked) => JSON.stringify(asked))).size).toBe(1);
  });

  it("start the pump that is pressed", () => {
    expect(controls.press("Control · Coolant · Pump 2", sitting("cutter"))).toEqual({
      kind: "interact",
      action: { kind: "setPump", pump: "b" },
    });
  });

  it("work the hatch each lever on the Pressure panel stands for", () => {
    const [first, second] = ["Control · Pressure · Valve 1", "Control · Pressure · Valve 2"];
    const s = sitting("pilot");
    expect(controls.describe(first!, s)?.label).toBe("Cockpit – cabin hatch · open");
    expect(controls.press(first!, s)).toEqual({
      kind: "interact",
      action: { kind: "setHatch", hatch: 0, open: false },
    });
    expect(controls.press(second!, s)).toEqual({
      kind: "interact",
      action: { kind: "setHatch", hatch: 1, open: true },
    });
  });

  it("stand where the server has them, whoever worked them", () => {
    const over = (switches: Partial<SwitchStates>) =>
      [...thrownSwitches({ ...sitting("pilot").systems!.switches, ...switches })]
        .filter(([, thrown]) => thrown)
        .map(([name]) => name);
    const others = ["Control · Coolant · Pump 2", "Control · Pressure · Valve 2"];
    expect(over({})).toEqual(["Control · Bus · Breaker A1", ...others]);
    // The bus off line has nothing tripped, only waiting.
    expect(over({ bus: "b" })).toEqual(["Control · Bus · Breaker B1", ...others]);
    expect(
      over({ pump: "b", hatches: [true, true], breakers: [true, true, true, true, true] }),
    ).toEqual(["Control · Coolant · Pump 1"]);
  });
});
