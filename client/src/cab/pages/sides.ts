import { crewLabel, holder, SEAT_NAMES, SEATS, tugName } from "../../game/crew";
import { held } from "../../game/dock";
import { dronesIdle, formatIce, type HarvestView, looseIce } from "../../game/harvest";
import { formatTonnes, RESOURCE_INFO, RESOURCES } from "../../game/resources";
import type { DronePhase } from "../../net/protocol/DronePhase";
import type { Line } from "../../net/protocol/Line";
import type { Resource } from "../../net/protocol/Resource";
import { keyLabels } from "../../input/key-map";
import type { ScanState } from "../../net/protocol/ScanState";
import { formatPower, formatSize, formatSweep, formatWhole, logShare } from "../../ui/cutting";
import type { CabData } from "../cab-data";
import { type Drawing, INK, WEIGHT } from "../ink";
import { heading, ROW, row, SIDE, SIDE_MARGIN, split, stillNeeded } from "./parts";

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

/** What's in the hold against the room there is, what the Meridian still needs of each, and the drones' ice. */
function drawHold(d: Drawing, { ship, s, harvest }: CabData): void {
  const room = s.rules?.cargoCapacity ?? 1;
  const right = d.width - SIDE_MARGIN;
  const loose = harvest && `LOOSE ICE ${formatIce(looseIce(harvest).total)}`;
  if (s.hauling || !loose) heading(d, "HOLD", s.hauling ? "FULL" : "", INK.caution);
  else heading(d, "HOLD", loose, RESOURCE_INFO.ice.color);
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
    if (needed > 0) {
      const [value, unit] = stillNeeded(needed);
      // The page is in tonnes, so only kilotonnes say so.
      d.number(value, unit === "t" ? "" : unit, right, at, style);
    } else d.text("ENOUGH", right, at, { cap: SIDE.text, color: INK.nominal, align: "right" });
  });
}

/** What the drones are at, in the words of the page and by the phases that count for each. */
const AT_WORK: readonly [string, readonly DronePhase[]][] = [
  ["OUTBOUND", ["outbound"]],
  ["LOADING", ["loading"]],
  ["INBOUND", ["inbound"]],
  ["AT INTAKE", ["holding", "unloading"]],
];

/**
 * The drones' ice: the faces with the most ice left on them, how many drones
 * work each, and what the drones are at. A face's mark over the world and the
 * departure board also say how loose the face is.
 */
function drawIce(d: Drawing, harvest: HarvestView): void {
  const { faces, total } = looseIce(harvest);
  const right = d.width - SIDE_MARGIN;
  const { color } = RESOURCE_INFO.ice;
  const small = { cap: SIDE.text, color: INK.dim } as const;
  heading(
    d,
    "LOOSE ICE",
    faces.length > 0 ? `${formatIce(total)} ON ${faces.length}` : "NONE",
    color,
  );
  if (faces.length === 0) {
    d.text("NO FACE HAS ICE", SIDE_MARGIN, ROW.first, small);
    d.text("LEFT TO FETCH", SIDE_MARGIN, ROW.first + 34, small);
  } else {
    const left = 236;
    d.text("LEFT", left, 88, { ...small, align: "right" });
    d.text("DRONES", right, 88, { ...small, align: "right" });
    const most = [...faces].sort((a, b) => b.left - a.left).slice(0, 3);
    most.forEach((face, i) => {
      const y = 139 + i * 53;
      const style = { cap: SIDE.number, align: "right" } as const;
      d.text(`F${face.number}`, SIDE_MARGIN, y, { cap: SIDE.text, color });
      d.number(...split(formatIce(face.left)), left, y, style);
      d.number(String(face.drones.length), "", right, y, style);
    });
  }
  if (dronesIdle(harvest)) {
    d.text("THE DRONES ARE IDLE", SIDE_MARGIN, 322, { ...small, maxWidth: right - SIDE_MARGIN });
    return;
  }
  AT_WORK.forEach(([words, phases], i) => {
    const count = harvest.drones.filter(({ phase }) => phases.includes(phase)).length;
    const x = i % 2 === 0 ? SIDE_MARGIN : 210;
    const y = i < 2 ? 292 : 327;
    const ink = count > 0 ? INK.ink : INK.faint;
    d.text(`${count} ${words}`, x, y, { ...small, color: ink, maxWidth: 176 });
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
    ["POWER", keyLabels("powerUp", "powerDown"), formatPower(c.power), c.power / limits.power],
    [
      "SWEEP",
      keyLabels("sweepSlower", "sweepFaster"),
      formatSweep(c.sweep),
      log(c.sweep, limits.sweep),
    ],
    ["SPOT", keyLabels("spotTighter", "spotWider"), formatSize(c.spot), log(c.spot, limits.spot)],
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

/**
 * The cutter's right screen: the scanned face while choosing a job on the face
 * or working it. Otherwise the hold, or while the hold is empty and no block is
 * on its way, the drones' ice.
 */
export function drawCuttersRight(d: Drawing, data: CabData): void {
  const { s, harvest } = data;
  const { cutter } = data.tasks;
  const onFace = cutter === "blocks" || cutter === "kerf" || cutter === "craze";
  if (s.scan && onFace) drawFace(d, s.scan);
  else if (harvest && s.load <= 0 && cutter !== "catch" && cutter !== "despin") drawIce(d, harvest);
  else drawHold(d, data);
}
