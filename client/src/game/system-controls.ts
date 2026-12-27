import type { Circuit } from "../net/protocol/Circuit";
import type { CoolantPump } from "../net/protocol/CoolantPump";
import type { PowerBus } from "../net/protocol/PowerBus";
import type { SwitchStates } from "../net/protocol/SwitchStates";
import type { TugSystem } from "../net/protocol/TugSystem";
import { CIRCUIT_NAMES, CIRCUITS, HATCH_NAMES, SYSTEM_NAMES } from "../ui/systems/words";
import type { ControlRegistry } from "./cab-controls";
import type { Situation } from "./session";

const BUSES: readonly PowerBus[] = ["a", "b"];
export const PUMP_NAMES: Readonly<Record<string, CoolantPump>> = {
  "Control · Coolant · Pump 1": "a",
  "Control · Coolant · Pump 2": "b",
};
/** The levers on the Pressure panel, in the order of `SwitchStates.hatches`. */
const HATCH_LEVERS = ["Control · Pressure · Valve 1", "Control · Pressure · Valve 2"] as const;
/** The screens that bring up a system's panel, for whoever reaches them from either seat. */
const PANEL_SCREENS: Readonly<Record<string, TugSystem>> = {
  "Screen · Pilot · Jets": "jets",
  "Screen · Pilot · Pressure": "hull",
  "Screen · Pilot · Bus": "power",
  "Screen · Cutter · Optics": "optics",
  "Screen · Cutter · Coolant": "thermal",
  "Screen · Cutter · Bus": "power",
};

/**
 * Says what the cab's breakers, pumps, hatch levers and repair screens do
 * (docs/design/sidecar-tug.md names them). Each bus has its own five
 * breakers, and those of the bus that feeds the tug are the live ones.
 */
export function registerSystemControls(controls: ControlRegistry): void {
  for (const bus of BUSES) {
    CIRCUITS.forEach((circuit, i) => {
      controls.register(breakerName(bus, i), {
        label: (s) =>
          `${CIRCUIT_NAMES[circuit]} breaker · ${breakerClosed(s, circuit) ? "closed" : "open"}`,
        blocked: (s) => {
          if (!s.systems) return "No power data";
          return s.systems.switches.bus === bus ? null : `Bus ${bus.toUpperCase()} is off line`;
        },
        press: (s) => ({
          kind: "interact",
          action: { kind: "setBreaker", circuit, closed: !breakerClosed(s, circuit) },
        }),
      });
    });
  }
  for (const [name, pump] of Object.entries(PUMP_NAMES)) {
    controls.register(name, {
      label: ({ systems }) =>
        `Coolant pump ${pump.toUpperCase()} · ${systems?.switches.pump === pump ? "running" : "standby"}`,
      blocked: ({ systems }) => (systems ? null : "No coolant data"),
      press: () => ({ kind: "interact", action: { kind: "setPump", pump } }),
    });
  }
  HATCH_LEVERS.forEach((name, hatch) => {
    const open = ({ systems }: Situation) => systems?.switches.hatches[hatch] ?? true;
    controls.register(name, {
      label: (s) => `${HATCH_NAMES[hatch]} hatch · ${open(s) ? "open" : "shut"}`,
      blocked: ({ systems }) => (systems ? null : "No pressure data"),
      press: (s) => ({ kind: "interact", action: { kind: "setHatch", hatch, open: !open(s) } }),
    });
  });
  for (const [name, system] of Object.entries(PANEL_SCREENS)) {
    controls.register(name, {
      label: `${SYSTEM_NAMES[system]} panel`,
      press: () => ({ kind: "openSystem", system }),
    });
  }
}

function breakerName(bus: PowerBus, i: number): string {
  return `Control · Bus · Breaker ${bus.toUpperCase()}${i + 1}`;
}

/** The system whose panel the screen named `name` belongs to, if it's a repair panel's. */
export function screenSystem(name: string): TugSystem | null {
  return PANEL_SCREENS[name] ?? null;
}

/**
 * How the cab's breakers, pumps and hatch levers stand, by name: `true` for
 * tripped, off or shut, which is away from how the model has them. The bus off line keeps its
 * breakers closed, ready for the crew to change over.
 */
export function thrownSwitches(switches: SwitchStates): Map<string, boolean> {
  const over = new Map<string, boolean>();
  for (const bus of BUSES) {
    switches.breakers.forEach((closed, i) => {
      over.set(breakerName(bus, i), bus === switches.bus && !closed);
    });
  }
  for (const [name, pump] of Object.entries(PUMP_NAMES)) over.set(name, switches.pump !== pump);
  HATCH_LEVERS.forEach((name, i) => over.set(name, switches.hatches[i] === false));
  return over;
}

function breakerClosed({ systems }: Situation, circuit: Circuit): boolean {
  return systems?.switches.breakers[CIRCUITS.indexOf(circuit)] ?? false;
}
