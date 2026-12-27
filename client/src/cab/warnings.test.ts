import { Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { SystemAlert } from "../net/protocol/SystemAlert";
import { readoutsOf } from "./readouts";
import { cab, situation } from "./testing";
import { lampsOf, type Warning, warningsOf } from "./warnings";

const texts = (warnings: readonly Warning[]) => warnings.map(({ text }) => text);
const LEAK: SystemAlert = { system: "hull", status: "caution", symptom: "makeupFlowing" };
const NO_FLOW: SystemAlert = { system: "thermal", status: "warning", symptom: "noFlow" };
const ON_PUMP_B: SystemAlert = { system: "thermal", status: "advisory", symptom: "onPumpB" };

describe("the cab's warnings", () => {
  it("say nothing on a healthy tug", () => {
    expect(warningsOf(situation())).toEqual([]);
    expect(Object.values(cab().lamps)).toEqual([null, null, null, null, null, null]);
  });

  it("put the worst first, whichever source raised it", () => {
    const { warnings } = cab({
      ship: { propellant: 1.1, propellantHome: 1 },
      systems: { alerts: [LEAK, NO_FLOW] },
    });
    expect(warnings.map(({ level }) => level)).toEqual(["warning", "caution", "caution"]);
    expect(warnings[0]!.system).toBe("thermal");
  });

  it("tell a crew short of propellant how short", () => {
    const tanks = (propellant: number) =>
      texts(warningsOf(situation({ ship: { propellant, propellantHome: 1 } })));
    expect(tanks(1.3)).toEqual([]);
    expect(tanks(1.2)[0]).toMatch(/^BINGO PROP/);
    expect(tanks(0.9)).toEqual(["TOO LITTLE PROP TO GET HOME"]);
    expect(tanks(0)).toEqual(["TANKS DRY · COLD GAS ONLY"]);
  });

  it("call a tug that comes at its berth too fast, but not one that flies past far off", () => {
    const at = (y: number, speed: number) => {
      const s = situation();
      s.ownShip!.position.copy(new Vector3(0, y, 0));
      s.ownShip!.velocity.set(0, speed, 0);
      return texts(warningsOf(s));
    };
    expect(at(-40, 7)).toEqual(["TOO FAST · BERTH TAKES 5 m/s"]);
    expect(at(-40, 4)).toEqual([]);
    expect(at(-40, -7)).toEqual([]);
    expect(at(-200, 7)).toEqual([]);
  });

  it("light the failing system's lamp and MASTER, and leave MASTER dark for a note", () => {
    const { lamps } = cab({
      systems: {
        alerts: [LEAK, ON_PUMP_B],
        lights: ["nominal", "advisory", "nominal", "caution", "nominal"],
      },
    });
    expect(lamps).toMatchObject({ hull: "caution", master: "caution", thermal: "note" });
    const noted = cab({
      systems: {
        alerts: [ON_PUMP_B],
        lights: ["nominal", "advisory", "nominal", "nominal", "nominal"],
      },
    });
    expect(noted.warnings).toEqual([]);
    expect(noted.lamps).toMatchObject({ thermal: "note", master: null });
  });

  it("never let a note hide a caution on the same lamp", () => {
    const warnings: Warning[] = [{ id: "a", level: "caution", text: "A", system: "jets" }];
    expect(lampsOf(situation(), warnings, [() => ({ jets: "note" })]).jets).toBe("caution");
  });

  it("leave what a repair panel says itself to the panel while it fills the view", () => {
    const data = cab({ systems: { alerts: [LEAK, NO_FLOW] } });
    expect(readoutsOf(data).warnings).toHaveLength(2);
    expect(texts(readoutsOf(data, "hull").warnings as Warning[])).toEqual([
      data.warnings.find(({ system }) => system === "thermal")!.text,
    ]);
  });
});
