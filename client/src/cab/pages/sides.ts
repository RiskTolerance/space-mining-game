import { formatNeeded } from "../../game/board";
import { crewLabel, holder, SEAT_NAMES, SEATS, tugName } from "../../game/crew";
import { held } from "../../game/dock";
import { formatTonnes, RESOURCE_INFO, RESOURCES } from "../../game/resources";
import type { Line } from "../../net/protocol/Line";
import type { Resource } from "../../net/protocol/Resource";
import { formatPower, formatSize, formatSweep, formatWhole, logShare } from "../../ui/cutting";
import type { CabData } from "../cab-data";
import { type Drawing, INK, WEIGHT } from "../ink";
import { heading } from "./parts";

const LEFT = 20;

/** The pilot's left screen: propellant, what it still buys, and what getting home takes. */
export function drawTanks(d: Drawing, { ship, s, warnings }: CabData): void {
  const full = s.rules?.propellantCapacity ?? 1;
  const right = d.width - LEFT;
  const low = warnings.some(({ id }) => id === "tanks");
  heading(d, "TANKS", low ? "LOW" : "", INK.caution);
  d.text("PROP", LEFT, 90, { cap: 15, color: INK.dim });
  d.number(formatTonnes(ship.propellant), "t", right, 92, { cap: 32, align: "right" });
  const home = ship.propellantHome;
  const marks = home > 0 ? [home / full] : [];
  const color = low ? INK.caution : INK.ink;
  d.bar(LEFT, 106, right - LEFT, 14, ship.propellant / full, color, marks);
  const share = `${Math.round((ship.propellant / full) * 100)} % FULL`;
  d.text(share, LEFT, 144, { cap: 14, color: INK.dim });
  const rows = [
    ["HOME TAKES", formatTonnes(home), "t"],
    ["TO SPARE", formatTonnes(Math.max(ship.propellant - home, 0)), "t"],
    ["DELTA-V", ship.deltaV.toFixed(0), "m/s"],
  ] as const;
  rows.forEach(([label, value, unit], i) => {
    const y = 196 + i * 56;
    d.line([LEFT, y - 36, right, y - 36], INK.cell, WEIGHT.hair);
    d.text(label, LEFT, y, { cap: 15, color: INK.dim });
    d.number(value, unit, right, y + 2, { cap: 24, align: "right" });
  });
}

/** The board's line each resource counts towards. */
const LINE_OF: Record<Resource, Line> = { ice: "water", iron: "nickelIron", platinum: "pgmOre" };

/** What's in the hold against the room there is, and what the Meridian still needs of each. */
function hold(d: Drawing, { ship, s }: CabData): void {
  const room = s.rules?.cargoCapacity ?? 1;
  const right = d.width - LEFT;
  heading(d, "HOLD", `${formatTonnes(s.load)} / ${room} t`, s.hauling ? INK.caution : INK.ink);
  d.fill(LEFT, 60, right - LEFT, 14, INK.cell);
  let x = LEFT;
  for (const r of RESOURCES) {
    const width = (ship.cargo[r] / room) * (right - LEFT);
    if (width > 0) d.fill(x, 60, width, 14, RESOURCE_INFO[r].color);
    x += width;
  }
  d.text("ABOARD", 262, 95, { cap: 12, color: INK.dim, align: "right" });
  d.text("NEEDED", right, 95, { cap: 12, color: INK.dim, align: "right" });
  RESOURCES.forEach((r, i) => {
    const y = 122 + i * 28;
    const { name, color } = RESOURCE_INFO[r];
    d.text(name.toUpperCase(), LEFT, y, { cap: 14, color, maxWidth: 150 });
    d.number(formatTonnes(ship.cargo[r]), "t", 262, y, { cap: 16, align: "right" });
    const line = s.mission?.board.lines.find((l) => l.line === LINE_OF[r]);
    if (!line) return;
    const short = line.target - line.held;
    if (short > 0) d.number(formatNeeded(short), "t", right, y, { cap: 16, align: "right" });
    else d.text("ENOUGH", right, y, { cap: 14, color: INK.nominal, align: "right" });
  });
}

/** The pilot's right screen: the hold, and who's in which tug. */
export function drawHoldAndCrew(d: Drawing, data: CabData): void {
  hold(d, data);
  const { s, ship } = data;
  const right = d.width - LEFT;
  d.line([LEFT, 192, right, 192], INK.line, WEIGHT.hair);
  const tugs = [...s.ships].sort((a, b) => a.tug - b.tug);
  tugs.forEach((tug, i) => {
    const y = 218 + i * 64;
    const color = tug.id === ship.id ? INK.accent : INK.crew;
    d.fill(LEFT, y - 14, 6, 44, color);
    d.text(tugName(tug.tug).toUpperCase(), LEFT + 16, y, { cap: 14, color });
    const where = held(tug.dock) ? "IN BAY" : tug.dock === "alongside" ? "ALONGSIDE" : "OUT";
    d.text(where, LEFT + 16, y + 27, { cap: 12, color: INK.dim, maxWidth: 108 });
    SEATS.forEach((seat, k) => {
      const at = 154 + k * 122;
      d.text(SEAT_NAMES[seat].toUpperCase(), at, y, { cap: 12, color: INK.dim });
      const id = holder(tug, seat);
      if (id === null) {
        d.text("–", at, y + 27, { cap: 15, color: INK.faint });
        return;
      }
      const name = id === s.me?.id ? "YOU" : crewLabel(id, s.players, null);
      const width = d.text(name, at, y + 27, { cap: 15 });
      // Votes at the departure board pass without an idle player.
      const idle = s.players.find((p) => p.id === id)?.idle;
      if (idle) d.text("IDLE", at + width + 10, y + 27, { cap: 12, color: INK.caution });
    });
  });
}

/** The cutter's left screen: the beam's four settings, each with the keys that turn it. */
export function drawBeam(d: Drawing, { ship, s, seat }: CabData): void {
  const c = ship.cutting;
  const limits = s.rules?.cutter;
  const right = d.width - LEFT;
  heading(d, "BEAM", c.auto ? "AUTO-CUTTER" : "BY HAND", c.auto ? INK.accent : INK.dim);
  if (!limits) return;
  const hands = !c.auto && seat === "cutter";
  const log = (value: number, [lo, hi]: readonly [number, number]) => logShare(value, lo, hi);
  const rows = [
    { label: "POWER", keys: "W S", value: formatPower(c.power), share: c.power / limits.power },
    {
      label: "SWEEP",
      keys: "A D",
      value: formatSweep(c.sweep),
      share: log(c.sweep, limits.sweep),
    },
    { label: "SPOT", keys: "Q E", value: formatSize(c.spot), share: log(c.spot, limits.spot) },
    {
      label: "FOCUS",
      keys: "WHEEL",
      value: `${c.focus.toFixed(0)} m`,
      share: log(c.focus, limits.focus),
    },
  ];
  rows.forEach(({ label, keys, value, share }, i) => {
    const y = 82 + i * 70;
    d.text(label, LEFT, y, { cap: 15, color: INK.dim });
    if (hands) d.text(keys, 124, y, { cap: 13, color: INK.dim });
    d.text(value, right, y + 2, { cap: 21, font: "number", align: "right" });
    d.bar(LEFT, y + 16, right - LEFT, 9, share, c.firing ? INK.accent : INK.ink);
  });
}

/** The cutter's right screen: the hold, and what the last scan read off its face. */
export function drawHoldAndScan(d: Drawing, data: CabData): void {
  hold(d, data);
  const { scan } = data.s;
  const right = d.width - LEFT;
  d.line([LEFT, 192, right, 192], INK.line, WEIGHT.hair);
  if (!scan) {
    d.text("NO FACE SCANNED", LEFT, 224, { cap: 15, color: INK.dim });
    return;
  }
  const { name, color } = RESOURCE_INFO[scan.resource];
  d.text(`${name.toUpperCase()} FACE`, LEFT, 217, { cap: 15, color });
  const rows: [string, string, boolean][] = [
    ["GRADE", `×${scan.grade.toFixed(2)}`, false],
    ["HOLD AT", `${scan.band[0].toFixed(0)}–${scan.band[1].toFixed(0)} m`, false],
    ["RESISTANCE", formatWhole(scan.resistance), !scan.ready],
    ["CRACKS", `${Math.round(scan.crackDensity * 100)} %`, false],
    ["UNSTABLE", scan.instability.toFixed(2), scan.instability > 0.5],
  ];
  rows.forEach(([label, value, caution], i) => {
    const y = 241 + i * 21.5;
    d.text(label, LEFT, y, { cap: 13, color: INK.dim });
    if (caution) d.diamond(right - 120, y - 6, 6, INK.caution);
    const ink = caution ? INK.caution : INK.ink;
    d.text(value, right, y, { cap: 14, font: "number", align: "right", color: ink });
  });
}
