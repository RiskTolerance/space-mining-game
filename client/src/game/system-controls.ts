import type { Circuit } from "../net/protocol/Circuit";
import type { CoolantPump } from "../net/protocol/CoolantPump";
import type { PowerBus } from "../net/protocol/PowerBus";
import type { SwitchStates } from "../net/protocol/SwitchStates";
import type { TugSystem } from "../net/protocol/TugSystem";
import { CIRCUIT_NAMES, CIRCUITS, SYSTEM_NAMES } from "../ui/systems/words";
import type { ControlRegistry } from "./cab-controls";
import type { Situation } from "./session";

const BUSES: readonly PowerBus[] = ["a", "b"];
export const PUMP_NAMES: Readonly<Record<string, CoolantPump>> = {
  "Control · Coolant · Pump 1": "a",
  "Control · Coolant · Pump 2": "b",
};
/** Parts that bring up a system's panel. A screen does so for whoever reaches it, from either seat. */
const PANEL_PARTS: Readonly<Record<string, TugSystem>> = {
  "Screen · Pilot · Jets": "jets",
  "Screen · Pilot · Pressure": "hull",
  "Screen · Pilot · Bus": "power",
  "Screen · Cutter · Optics": "optics",
  "Screen · Cutter · Coolant": "thermal",
  "Screen · Cutter · Bus": "power",
  "Screen · Aft · Pressure": "hull",
  "Control · Pressure · Valve 1": "hull",
  "Control · Pressure · Valve 2": "hull",
  "Control · Pressure · Valve 3": "hull",
};

/**
 * Says what the cab's breakers, pumps, valves and repair screens do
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
  for (const [name, system] of Object.entries(PANEL_PARTS)) {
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
  return name.startsWith("Screen") ? (PANEL_PARTS[name] ?? null) : null;
}

/**
 * How the cab's breakers and pumps stand, by name: `true` for tripped or off,
 * which is away from how the model has them. The bus off line keeps its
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
  return over;
}

function breakerClosed({ systems }: Situation, circuit: Circuit): boolean {
  return systems?.switches.breakers[CIRCUITS.indexOf(circuit)] ?? false;
}
