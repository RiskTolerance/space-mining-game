import { describe, expect, it } from "vite-plus/test";

import type { MissionPhase } from "../net/protocol/MissionPhase";
import type { Seat } from "../net/protocol/Seat";
import { ControlRegistry } from "./cab-controls";
import type { Situation } from "./session";

/** A situation with the player in `seat`, at a stop in `phase`; the registry looks at nothing else. */
function sitting(seat: Seat | null, load = 0, phase: MissionPhase = "onStation"): Situation {
  return {
    me: seat && { id: 1, slot: 0, ship: 1, seat },
    myShip: seat && { id: 1 },
    mission: { phase },
    load,
  } as unknown as Situation;
}

const VENT = "Control · Coolant · Vent";

describe("ControlRegistry", () => {
  it("knows nothing about a part nobody registered", () => {
    const controls = new ControlRegistry();
    expect(controls.describe(VENT, sitting("pilot"))).toBeNull();
    expect(controls.press(VENT, sitting("pilot"))).toBeNull();
  });

  it("turns a click into the registered action", () => {
    const controls = new ControlRegistry();
    controls.register(VENT, { label: "Vent", press: () => ({ kind: "despin" }) });
    expect(controls.describe(VENT, sitting("pilot"))).toEqual({
      name: VENT,
      label: "Vent",
      blocked: null,
    });
    expect(controls.press(VENT, sitting("cutter"))).toEqual({ kind: "despin" });
  });

  it("works only from the seats it's registered for", () => {
    const controls = new ControlRegistry();
    controls.register(VENT, {
      label: "Vent",
      seats: ["cutter"],
      press: () => ({ kind: "despin" }),
    });
    expect(controls.describe(VENT, sitting("pilot"))?.blocked).toBe("Cutter seat only");
    expect(controls.press(VENT, sitting("pilot"))).toBeNull();
    expect(controls.press(VENT, sitting("cutter"))).not.toBeNull();
    expect(controls.press(VENT, sitting(null))).toBeNull();
  });

  it("works nothing once the Meridian is leaving", () => {
    const controls = new ControlRegistry();
    controls.register(VENT, { label: "Vent", press: () => ({ kind: "despin" }) });
    controls.registerScreen("Screen · Pilot · Nav", { label: "Navigation" });
    for (const phase of ["departing", "complete"] as const) {
      const s = sitting("pilot", 0, phase);
      expect(controls.describe(VENT, s)?.blocked).toBe("The stop is over");
      expect(controls.press(VENT, s)).toBeNull();
      expect(controls.press("Screen · Pilot · Nav", s)).toBeNull();
    }
  });

  it("says why a control is blocked, and follows the situation", () => {
    const controls = new ControlRegistry();
    controls.register(VENT, {
      label: ({ load }) => `Vent · ${load} t`,
      blocked: ({ load }) => (load > 0 ? null : "Hold empty"),
      press: () => ({ kind: "despin" }),
    });
    expect(controls.describe(VENT, sitting("pilot"))).toEqual({
      name: VENT,
      label: "Vent · 0 t",
      blocked: "Hold empty",
    });
    expect(controls.press(VENT, sitting("pilot"))).toBeNull();
    expect(controls.describe(VENT, sitting("pilot", 5))).toEqual({
      name: VENT,
      label: "Vent · 5 t",
      blocked: null,
    });
  });

  it("has a registered screen put the view on itself", () => {
    const controls = new ControlRegistry();
    controls.registerScreen("Screen · Pilot · Nav", { label: "Navigation" });
    expect(controls.press("Screen · Pilot · Nav", sitting("pilot"))).toEqual({
      kind: "focusScreen",
      name: "Screen · Pilot · Nav",
    });
  });

  it("refuses to register a part twice", () => {
    const controls = new ControlRegistry();
    const vent = { label: "Vent", press: () => ({ kind: "despin" }) as const };
    controls.register(VENT, vent);
    expect(() => controls.register(VENT, vent)).toThrow(/registered twice/);
  });
});
