import { describe, expect, it } from "vite-plus/test";

import type { SystemsState } from "../net/protocol/SystemsState";
import { systemWarnings } from "../ui/systems/words";
import { Upkeep } from "./upkeep";

/** A healthy tug's state, with `part` of it changed. */
function tug(part: Partial<SystemsState> = {}): SystemsState {
  return {
    ship: 1,
    readOnly: false,
    lights: ["nominal", "nominal", "nominal", "nominal", "nominal"],
    alerts: [],
    switches: {
      main: true,
      breakers: [true, true, true, true, true],
      bus: "a",
      pump: "a",
      panels: [true, true, true],
      vent: false,
      hatches: [true, true],
      jets: [true, true, true, true, true, true],
    },
    limits: { cutterPower: 1, thrust: 1, sensorRange: 1, helmets: false },
    page: null,
    panels: [],
    hint: null,
    bay: null,
    ...part,
  };
}

describe("Upkeep", () => {
  it("keeps the other tug's pages only while patched in to that tug", () => {
    const upkeep = new Upkeep();
    upkeep.receive({ type: "systems", ...tug() }, 0);
    upkeep.receive({ type: "systems", ...tug({ ship: 2, readOnly: true }) }, 0);
    expect(upkeep.at(0).other).toBeNull();

    upkeep.patchIn(2);
    upkeep.receive({ type: "systems", ...tug({ ship: 2, readOnly: true }) }, 0);
    expect(upkeep.at(0).other?.ship).toBe(2);
    expect(upkeep.at(0).own?.ship).toBe(1);

    upkeep.patchIn(null);
    expect(upkeep.at(0).other).toBeNull();
  });

  it("starts over on a new tug, whose server side has shut every panel", () => {
    const upkeep = new Upkeep();
    upkeep.receive({ type: "systems", ...tug() }, 0);
    upkeep.open("hull");
    upkeep.receive({ type: "probe", ship: 1, zone: 0, panel: 2, signal: 0.4 }, 0);
    upkeep.receive({ type: "systems", ...tug({ ship: 2 }) }, 0);
    expect(upkeep.at(0)).toMatchObject({ open: null, probes: [], patched: null });
    expect(upkeep.at(0).own?.ship).toBe(2);
  });

  it("keeps one reading for each panel, until a patch changes what a probe hears", () => {
    const upkeep = new Upkeep();
    upkeep.receive({ type: "probe", ship: 1, zone: 0, panel: 2, signal: 0.4 }, 0);
    upkeep.receive({ type: "probe", ship: 1, zone: 0, panel: 2, signal: 0.5 }, 0);
    expect(upkeep.at(0).probes).toEqual([{ zone: 0, panel: 2, signal: 0.5 }]);
    const action = { kind: "patch", zone: 0, panel: 2, patch: "epoxy" } as const;
    upkeep.receive(
      { type: "systemEvent", ship: 1, event: { kind: "acted", player: 1, action } },
      0,
    );
    expect(upkeep.at(0).probes).toEqual([]);
  });

  it("drops a refusal after a few seconds", () => {
    const upkeep = new Upkeep();
    const action = { kind: "purge" } as const;
    upkeep.receive({ type: "systemRefused", action, reason: "busy" }, 1000);
    expect(upkeep.at(2000).refusal?.reason).toBe("busy");
    expect(upkeep.at(9000).refusal).toBeNull();
  });
});

describe("systemWarnings", () => {
  it("lists what needs a hand, worst first, and leaves out what doesn't", () => {
    const alerts: SystemsState["alerts"] = [
      { system: "power", status: "failed", symptom: "mainOpen" },
      { system: "thermal", status: "caution", symptom: "coolantLow" },
      { system: "jets", status: "advisory", symptom: "jetOut" },
    ];
    expect(systemWarnings(tug({ alerts }))).toEqual([
      { system: "power", severity: "warning", text: "Main breaker open" },
      { system: "thermal", severity: "caution", text: "Coolant leaking out" },
    ]);
    expect(systemWarnings(null)).toEqual([]);
  });
});
