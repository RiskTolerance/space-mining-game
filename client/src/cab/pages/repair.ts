import { formatPower } from "../../ui/cutting";
import type { CabData } from "../cab-data";
import { type Drawing, INK, WEIGHT } from "../ink";
import type { Tone } from "../readouts";
import type { Level, SystemName } from "../warnings";
import { TONES } from "./parts";

/** One line of a repair panel's screen. */
export interface RepairRow {
  label: string;
  value: string;
  tone?: Tone;
}

/** A repair panel's screen: which system the panel is for, and what it reads. */
export interface RepairPage {
  system: SystemName;
  title: string;
  /** The Jets and Optics screens have room for six lines, the others for two. */
  rows: (data: CabData) => readonly RepairRow[];
}

/**
 * The repair panels, by their screens' names in the tug model. A feature that
 * simulates a system replaces the system's `rows` here; the word at the top
 * comes from the system's lamp (`LAMP_SOURCES` in cab/warnings.ts).
 */
export const REPAIR_PAGES: Record<string, RepairPage> = {
  "Screen · Pilot · Jets": {
    system: "jets",
    title: "JETS",
    rows: ({ ship, s }) => [
      { label: "THRUST", value: `${Math.round((s.ownShip?.throttle ?? 0) * 100)} %` },
      { label: "ASSIST", value: ship.assist ? "ON" : "OFF", tone: ship.assist ? "ink" : "caution" },
    ],
  },
  "Screen · Pilot · Pressure": { system: "hull", title: "PRESSURE", rows: () => [] },
  "Screen · Pilot · Bus": { system: "power", title: "BUS A", rows: () => [] },
  "Screen · Cutter · Optics": {
    system: "optics",
    title: "OPTICS",
    rows: ({ ship: { cutting: c } }) => [
      { label: "FOCUS", value: `${c.focus.toFixed(0)} m` },
      { label: "BEAM", value: c.firing ? "FIRING" : "OFF", tone: c.firing ? "accent" : "dim" },
    ],
  },
  "Screen · Cutter · Coolant": { system: "thermal", title: "COOLANT", rows: () => [] },
  "Screen · Cutter · Bus": {
    system: "power",
    title: "BUS B",
    rows: ({ ship: { cutting: c } }) => [
      { label: "BEAM", value: formatPower(c.firing ? c.power : 0) },
    ],
  },
};

const STATES: Record<Level | "none", { word: string; color: string }> = {
  none: { word: "NOMINAL", color: INK.nominal },
  caution: { word: "CAUTION", color: INK.caution },
  warning: { word: "WARNING", color: "#ff6a73" }, // the warning red is too dark for letters
};

const ROW = 27;
const FIRST_ROW = 62;

export function drawRepair(d: Drawing, page: RepairPage, data: CabData): void {
  const { word, color } = STATES[data.lamps[page.system] ?? "none"];
  const right = d.width - 14;
  d.text(page.title, 14, 27, { cap: 16, font: "title", spacing: 1.4 });
  d.text(word, right, 26, { cap: 13, color, align: "right" });
  d.line([14, 37, right, 37], INK.line, WEIGHT.hair);
  const room = Math.floor((d.height - FIRST_ROW) / ROW) + 1;
  page
    .rows(data)
    .slice(0, room)
    .forEach(({ label, value, tone = "ink" }, i) => {
      const y = FIRST_ROW + i * ROW;
      d.text(label, 14, y, { cap: 12, color: INK.dim });
      d.text(value, right, y, { cap: 14, font: "number", align: "right", color: TONES[tone] });
    });
}
