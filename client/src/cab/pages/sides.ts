import { formatNeeded } from "../../game/board";
import { crewLabel, holder, SEAT_NAMES, SEATS, tugName } from "../../game/crew";
import { held } from "../../game/dock";
import { formatTonnes, RESOURCE_INFO, RESOURCES } from "../../game/resources";
import type { Line } from "../../net/protocol/Line";
import type { Resource } from "../../net/protocol/Resource";
import type { ScanState } from "../../net/protocol/ScanState";
import { formatPower, formatSize, formatSweep, formatWhole, logShare } from "../../ui/cutting";
import type { CabData } from "../cab-data";
import { type Drawing, INK, WEIGHT } from "../ink";
import { heading, ROW, row, SIDE, SIDE_MARGIN, split } from "./parts";

/**
 * The side screens' pages. A page holds four numbers at most, large enough to
 * read in a small window (`LEAST` in cab/ink.ts); what the seat has less use
 * for right now waits for its own page.
 */

/** The pilot's left screen: propellant, what it still buys, and what getting home takes. */
export function drawTanks(d: Drawing, { ship, s, warnings }: CabData): void {
  const full = s.rules?.propellantCapacity ?? 1;
  const low = warnings.some(({ id }) => id === "tanks");
  const color = low ? INK.caution : INK.ink;
  heading(d, "TANKS", low ? "LOW" : "", INK.caution);
  const home = ship.propellantHome;
  const spare = Math.max(ship.propellant - home, 0);
  const rows = [
    ["PROPELLANT", formatTonnes(ship.propellant), "t", color],
    ["HOME TAKES", formatTonnes(home), "t", INK.ink],
    ["TO SPARE", formatTonnes(spare), "t", color],
    ["DELTA-V", ship.deltaV.toFixed(0), "m/s", INK.ink],
  ] as const;
  rows.forEach(([label, value, unit, ink], i) => {
    const y = ROW.first + i * ROW.pitch + (i > 0 ? 8 : 0);
    row(d, y, label, [value, unit], ink);
    if (i > 1) d.line([SIDE_MARGIN, y - 48, d.width - SIDE_MARGIN, y - 48], INK.cell, WEIGHT.hair);
  });
  const marks = home > 0 ? [home / full] : [];
  const width = d.width - 2 * SIDE_MARGIN;
  d.bar(SIDE_MARGIN, ROW.first + 11, width, 14, ship.propellant / full, color, marks);
}

/** The board's line each resource counts towards. */
const LINE_OF: Record<Resource, Line> = { ice: "water", iron: "nickelIron", platinum: "pgmOre" };

/** What's in the hold against the room there is, and what the Meridian still needs of each. */
function drawHold(d: Drawing, { ship, s }: CabData): void {
  const room = s.rules?.cargoCapacity ?? 1;
  const right = d.width - SIDE_MARGIN;
  heading(d, "HOLD", s.hauling ? "FULL" : "", INK.caution);
  row(
    d,
    ROW.first,
    `MAX ${room} t`,
    [formatTonnes(s.load), "t"],
    s.hauling ? INK.caution : INK.ink,
  );
  const y = ROW.first + 11;
  d.fill(SIDE_MARGIN, y, right - SIDE_MARGIN, 14, INK.cell);
  let x = SIDE_MARGIN;
  for (const r of RESOURCES) {
    const width = (ship.cargo[r] / room) * (right - SIDE_MARGIN);
    if (width > 0) d.fill(x, y, width, 14, RESOURCE_INFO[r].color);
    x += width;
  }
  const aboard = 226;
  d.text("ABOARD", aboard, 157, { cap: SIDE.text, color: INK.dim, align: "right" });
  d.text("NEEDED", right, 157, { cap: SIDE.text, color: INK.dim, align: "right" });
  RESOURCES.forEach((r, i) => {
    const at = 208 + i * 56;
    const { short, color } = RESOURCE_INFO[r];
    d.text(short, SIDE_MARGIN, at, { cap: SIDE.text, color });
    const style = { cap: SIDE.number, align: "right" } as const;
    d.number(formatTonnes(ship.cargo[r]), "", aboard, at, style);
    const line = s.mission?.board.lines.find((l) => l.line === LINE_OF[r]);
    if (!line) return;
    const needed = line.target - line.held;
    if (needed > 0) d.number(formatNeeded(needed), "", right, at, style);
    else d.text("ENOUGH", right, at, { cap: SIDE.text, color: INK.nominal, align: "right" });
  });
}

/** Who sits where in which tug. */
function drawCrew(d: Drawing, { s, ship }: CabData): void {
  heading(d, "CREW");
  const tugs = [...s.ships].sort((a, b) => a.tug - b.tug);
  tugs.forEach((tug, i) => {
    const y = 86 + i * 142;
    const color = tug.id === ship.id ? INK.accent : INK.crew;
    const right = d.width - SIDE_MARGIN;
    d.fill(SIDE_MARGIN, y - 23, 7, 109, color);
    d.text(tugName(tug.tug).toUpperCase(), SIDE_MARGIN + 20, y, { cap: SIDE.text, color });
    const where = held(tug.dock) ? "IN BAY" : tug.dock === "alongside" ? "ALONGSIDE" : "OUT";
    d.text(where, right, y, { cap: SIDE.text, color: INK.dim, align: "right", maxWidth: 170 });
    SEATS.forEach((seat, k) => {
      const at = y + 43 * (k + 1);
      const style = { cap: SIDE.text, color: INK.dim };
      d.text(SEAT_NAMES[seat].toUpperCase(), SIDE_MARGIN + 20, at, style);
      const id = holder(tug, seat);
      if (id === null) {
        d.text("–", 190, at, { cap: SIDE.text, color: INK.faint });
        return;
      }
      const name = id === s.me?.id ? "YOU" : crewLabel(id, s.players, null);
      d.text(name, 190, at, { cap: SIDE.text });
      // Votes at the departure board pass without an idle player.
      const idle = s.players.find((p) => p.id === id)?.idle;
      if (idle) d.text("IDLE", right, at, { ...style, color: INK.caution, align: "right" });
    });
  });
}

/**
 * The pilot's right screen: the hold, or in the berth, once the hold is empty,
 * who sits where: that's when crews change seats and tugs, and vote.
 */
export function drawHoldOrCrew(d: Drawing, data: CabData): void {
  if (data.tasks.pilot === "berth" && data.s.load <= 0) drawCrew(d, data);
  else drawHold(d, data);
}

/** The cutter's left screen: the beam's four settings, each with the keys that turn it. */
export function drawBeam(d: Drawing, { ship, s, seat }: CabData): void {
  const c = ship.cutting;
  const limits = s.rules?.cutter;
  const width = d.width - 2 * SIDE_MARGIN;
  heading(d, "BEAM", c.auto ? "AUTO-CUTTER" : "BY HAND", c.auto ? INK.accent : INK.dim);
  if (!limits) return;
  const hands = !c.auto && seat === "cutter";
  const log = (value: number, [lo, hi]: readonly [number, number]) => logShare(value, lo, hi);
  const rows = [
    ["POWER", "W S", formatPower(c.power), c.power / limits.power],
    ["SWEEP", "A D", formatSweep(c.sweep), log(c.sweep, limits.sweep)],
    ["SPOT", "Q E", formatSize(c.spot), log(c.spot, limits.spot)],
    ["FOCUS", "WHEEL", `${c.focus.toFixed(0)} m`, log(c.focus, limits.focus)],
  ] as const;
  rows.forEach(([label, keys, value, share], i) => {
    const y = ROW.first + i * ROW.pitch;
    row(d, y, label, split(value));
    if (hands) d.text(keys, 138, y, { cap: SIDE.text, color: INK.faint, maxWidth: 100 });
    d.bar(SIDE_MARGIN, y + 11, width, 9, share, c.firing ? INK.accent : INK.ink);
  });
}

/** What the last scan read off its face. */
function drawFace(d: Drawing, scan: ScanState): void {
  const { name, color } = RESOURCE_INFO[scan.resource];
  heading(d, `${name.toUpperCase()} FACE`);
  d.fill(SIDE_MARGIN, 49, d.width - 2 * SIDE_MARGIN, 4, color);
  const [lo, hi] = scan.band;
  const cracks = `${Math.round(scan.crackDensity * 100)}`;
  const rows: [string, [string, string], boolean][] = [
    ["HOLD AT", [`${lo.toFixed(0)}–${hi.toFixed(0)}`, "m"], false],
    ["GRADE", [`×${scan.grade.toFixed(2)}`, ""], false],
    ["UNSTABLE", [scan.instability.toFixed(2), ""], scan.instability > 0.5],
    // How hard the face is matters once the face is too hard for the head.
    scan.ready
      ? ["CRACKS", [cracks, "%"], false]
      : ["TOO HARD", [formatWhole(scan.resistance), ""], true],
  ];
  rows.forEach(([label, value, caution], i) => {
    const y = ROW.first + 6 + i * ROW.pitch;
    row(d, y, label, value, caution ? INK.caution : INK.ink);
    if (i > 0) d.line([SIDE_MARGIN, y - 52, d.width - SIDE_MARGIN, y - 52], INK.cell, WEIGHT.hair);
  });
}

/** The cutter's right screen: the scanned face while choosing a block or cutting one, or the hold. */
export function drawHoldOrFace(d: Drawing, data: CabData): void {
  const { scan } = data.s;
  const { cutter } = data.tasks;
  if (scan && (cutter === "blocks" || cutter === "kerf")) drawFace(d, scan);
  else drawHold(d, data);
}
