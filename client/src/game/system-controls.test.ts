import { describe, expect, it } from "vite-plus/test";

import { ControlRegistry } from "./cab-controls";
import { registerCabControls } from "./cab-features";
import type { Situation } from "./session";

/** A situation in `seat`, with the laser's breaker open and the tug on bus A. */
function sitting(seat: "pilot" | "cutter"): Situation {
  const switches = { breakers: [false, true, true, true, true], bus: "a", pump: "a" };
  return { me: { id: 1, slot: 0, ship: 1, seat }, systems: { switches } } as unknown as Situation;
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

  it("start the pump that is pressed", () => {
    expect(controls.press("Control · Coolant · Pump 2", sitting("cutter"))).toEqual({
      kind: "interact",
      action: { kind: "setPump", pump: "b" },
    });
  });
});
