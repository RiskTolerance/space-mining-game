import { PUMP_NAMES } from "../../game/system-controls";
import type { PowerBus } from "../../net/protocol/PowerBus";
import type { SwitchStates } from "../../net/protocol/SwitchStates";
import type { SystemPage } from "../../net/protocol/SystemPage";
import type { SystemStatus } from "../../net/protocol/SystemStatus";
import type { TugSystem } from "../../net/protocol/TugSystem";
import { formatPower } from "../../ui/cutting";
import { alertShort, JET_NAMES, ratePerMinute, SYSTEMS } from "../../ui/systems/words";
import type { CabData } from "../cab-data";
import { type Drawing, INK, WEIGHT } from "../ink";
import type { Tone } from "../readouts";
import { TONES } from "./parts";

/** One line of a repair panel's screen. */
export interface RepairRow {
  label: string;
  value: string;
  tone?: Tone;
}

type Gauges<S extends TugSystem> = Extract<SystemPage, { system: S }>;

/**
 * A repair panel's screen. `rows` come in order of worth: the Jets and Optics
 * screens have room for six lines, the others for two, and an alert takes the
 * first. `page` holds the system's gauges, which the server sends only while
 * this player has the system open.
 */
interface RepairPage<S extends TugSystem = TugSystem> {
  system: S;
  title: string;
  rows: (data: CabData, page: Gauges<S> | null) => readonly RepairRow[];
}

/** Lets each page's `rows` take its own system's gauges. */
function repair<S extends TugSystem>(
  system: S,
  title: string,
  rows: RepairPage<S>["rows"],
): RepairPage {
  return {
    system,
    title,
    rows: (data, page) => rows(data, page?.system === system ? (page as Gauges<S>) : null),
  };
}

/** The repair panels, by their screens' names in the tug model. */
export const REPAIR_PAGES: Record<string, RepairPage> = {
  "Screen · Pilot · Jets": repair("jets", "JETS", ({ s, ship }, page) => {
    const jets = s.systems?.switches.jets ?? [];
    const off = JET_NAMES.filter((_, i) => jets[i] === false);
    const hottest = page ? page.temps.indexOf(Math.max(...page.temps)) : 0;
    return [
      row("JETS", off.length === 0 ? "ALL ON" : `${names(off)} OFF`, off.length > 0),
      ...(page
        ? [
            row(
              "HOTTEST",
              `${names([JET_NAMES[hottest]!])} ${page.temps[hottest]!.toFixed(0)} K`,
              page.temps[hottest]! > page.safeTemp,
            ),
            row("FIRING", percent(page.duty)),
          ]
        : []),
      row("THRUST", percent(s.ownShip?.throttle ?? 0)),
      row("ASSIST", ship.assist ? "ON" : "OFF", !ship.assist),
    ];
  }),
  "Screen · Pilot · Pressure": repair("hull", "PRESSURE", ({ s }, page) => {
    const [cockpit = true, cabin = true] = s.systems?.switches.hatches ?? [];
    const shut = [!cockpit && "COCKPIT", !cabin && "TUNNEL"].filter(Boolean);
    const hatches = row(
      "HATCHES",
      shut.length === 0 ? "BOTH OPEN" : `${shut.length === 2 ? "BOTH" : shut[0]} SHUT`,
      shut.length > 0,
    );
    if (!page) return [hatches];
    return [
      row("kPa", page.pressures.map((p) => p.toFixed(1)).join("  ")),
      row("AIR FLOW", `${page.makeupFlow.toFixed(1)} g/s`, page.makeupFlow > 0.05),
    ];
  }),
  "Screen · Pilot · Bus": repair("power", "BUS A", (data, page) => bus("a", data, page)),
  "Screen · Cutter · Optics": repair("optics", "OPTICS", ({ s, ship: { cutting: c } }, page) => {
    const limit = s.systems?.limits.cutterPower ?? 1;
    const beam = row("BEAM", c.firing ? formatPower(c.power) : "OFF");
    return [
      ...(page
        ? [
            row("GETS THROUGH", percent(page.transmission), page.transmission < 0.85),
            row(
              "WINDOW",
              `${page.windowTemp.toFixed(0)} K`,
              page.windowTemp > page.windowLimits[0],
            ),
            row("FROST FILM GRIT", page.deposits.map((v) => (v * 100).toFixed(0)).join(" ") + " %"),
          ]
        : []),
      beam,
      row("POWER LIMIT", percent(limit), limit < 1),
      row("FOCUS", `${c.focus.toFixed(0)} m`),
    ];
  }),
  "Screen · Cutter · Coolant": repair("thermal", "COOLANT", ({ s }, page) => {
    const switches = s.systems?.switches;
    const running = Object.values(PUMP_NAMES).indexOf(switches?.pump ?? "a") + 1;
    const pumps = row("PUMPS", `${running} ON · ${3 - running} OFF`);
    if (page) {
      const change = ratePerMinute(page.coolantTrend) ?? 0;
      const falling = change < -0.05;
      const rate = falling ? ` ${change.toFixed(1)}/min` : "";
      return [row("COOLANT", `${page.coolant.toFixed(1)} kg${rate}`, falling), pumps];
    }
    const shut = [1, 2, 3].filter((n) => switches?.panels[n - 1] === false);
    return [
      pumps,
      row("RADIATORS", shut.length === 0 ? "ALL OPEN" : `${shut.join(" ")} SHUT`, shut.length > 0),
    ];
  }),
  "Screen · Cutter · Bus": repair("power", "BUS B", (data, page) => bus("b", data, page)),
};

/** A bus panel: how its breakers stand, in words the levers' lettering is too small for. */
function bus(name: PowerBus, { s }: CabData, page: Gauges<"power"> | null): RepairRow[] {
  const switches = s.systems?.switches;
  if (!switches) return [];
  const volts = page ? ` ${page.busVoltage.toFixed(0)} V` : "";
  const main = row("MAIN", `${switches.main ? "CLOSED" : "OPEN"}${volts}`, !switches.main);
  if (switches.bus !== name) {
    return [row("STANDBY", `BUS ${switches.bus.toUpperCase()} FEEDS`), main];
  }
  return [row("BREAKERS", breakers(name, switches), switches.breakers.includes(false)), main];
}

function breakers(name: PowerBus, { breakers: closed }: SwitchStates): string {
  const open = closed.flatMap((on, i) => (on ? [] : [i + 1]));
  if (open.length === 0) return "ALL ON";
  return open.length === closed.length ? "ALL OFF" : `${name.toUpperCase()}${open.join(" ")} OFF`;
}

const row = (label: string, value: string, off = false): RepairRow => ({
  label,
  value,
  tone: off ? "caution" : "ink",
});
const percent = (share: number) => `${Math.round(share * 100)} %`;
const names = (jets: readonly string[]) => jets.join(" ").toUpperCase();

const STATES: Record<SystemStatus, { word: string; color: string }> = {
  nominal: { word: "NOMINAL", color: INK.nominal },
  advisory: { word: "NOTE", color: INK.ink },
  caution: { word: "CAUTION", color: INK.caution },
  // The warning red is too dark for letters.
  warning: { word: "WARNING", color: "#ff6a73" },
  failed: { word: "FAILED", color: "#ff6a73" },
};

const ROW = 27;
const FIRST_ROW = 62;

export function drawRepair(d: Drawing, page: RepairPage, data: CabData): void {
  const { systems } = data.s;
  const status = systems?.lights[SYSTEMS.indexOf(page.system)] ?? "nominal";
  const { word, color } = STATES[status];
  const right = d.width - 14;
  d.text(page.title, 14, 27, { cap: 16, font: "title", spacing: 1.4 });
  d.text(word, right, 26, { cap: 13, color, align: "right" });
  d.line([14, 37, right, 37], INK.line, WEIGHT.hair);
  let room = Math.floor((d.height - FIRST_ROW) / ROW) + 1;
  let y = FIRST_ROW;
  const alert = systems?.alerts.find((a) => a.system === page.system);
  if (alert) {
    const text = alertShort(alert).toUpperCase();
    d.text(text, 14, y, { cap: 12, color: STATES[alert.status].color, maxWidth: right - 14 });
    y += ROW;
    room--;
  }
  for (const { label, value, tone = "ink" } of page.rows(data, systems?.page ?? null)) {
    if (room-- <= 0) break;
    d.text(label, 14, y, { cap: 12, color: INK.dim });
    d.text(value, right, y, { cap: 14, font: "number", align: "right", color: TONES[tone] });
    y += ROW;
  }
}
