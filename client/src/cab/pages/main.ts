import { Quaternion, Vector3 } from "three";

import { formatDays, formatNeeded, LINE_INFO } from "../../game/board";
import { formatTonnes, RESOURCE_INFO } from "../../game/resources";
import type { Seat } from "../../net/protocol/Seat";
import { formatKelvin, formatLineEnergy, logShare, mustMoveRound, REGIME } from "../../ui/cutting";
import type { CabData, Task } from "../cab-data";
import { type Drawing, INK, WEIGHT } from "../ink";
import { distance, holdBand, kerfOf, type KerfStretch, LINED_UP, timeToGo } from "../readouts";
import { SOFTKEYS } from "../softkeys";
import { statusOf } from "../status";
import { figure, type FigureText, gauge, kerfStrip, MAIN, MARGIN, rangeTape, TONES } from "./parts";

/**
 * A seat's Main screen: what to do next on top, a page for what the seat is
 * doing, and the softkeys' labels at the foot, `keys` millimetres from the
 * left edge.
 */
export function drawMain(d: Drawing, data: CabData, seat: Seat, keys: readonly number[]): void {
  const status = statusOf(data, seat);
  const mark = status.tone === "caution" ? 26 : 0;
  if (mark) d.diamond(MARGIN + 8, 27, 8, INK.caution);
  d.text(status.text, MARGIN + mark, 37, {
    cap: MAIN.text,
    color: TONES[status.tone],
    maxWidth: d.width - 2 * MARGIN - mark,
  });
  d.line([MARGIN, 50, d.width - MARGIN, 50], INK.line, WEIGHT.hair);
  PAGES[data.tasks[seat]](d, data);
  SOFTKEYS[seat].forEach((key, i) => {
    softkey(d, `${key.label(data)}  ${key.key(data)}`, key.state(data), keys[i] ?? 0);
  });
}

/** A softkey's label, right over the key: a lamp shows whether what the key works is on. */
function softkey(d: Drawing, label: string, state: "on" | "off" | "blocked", x: number): void {
  d.fill(x - 62, d.height - 7, 124, 4, state === "on" ? INK.accent : INK.cell);
  d.text(label, x, d.height - 15, {
    cap: MAIN.text,
    font: "title",
    spacing: 1.2,
    color: { on: INK.accent, off: INK.ink, blocked: INK.faint }[state],
    align: "center",
    maxWidth: 150,
  });
}

const PAGES: Record<Task, (d: Drawing, data: CabData) => void> = {
  berth,
  docking,
  flight,
  station,
  kerf,
  despin,
  blocks,
  catch: catching,
  search,
};

/** Where a page starts, under the line of what to do next. */
const TOP = 62;

/** In the berth: how long the window has, and what the Meridian still needs. */
function berth(d: Drawing, { s }: CabData): void {
  const board = s.mission?.board;
  if (!board) return;
  const closing = board.daysLeft < 5;
  figure(
    d,
    {
      label: "WINDOW LEFT",
      value: formatDays(board.daysLeft),
      unit: "days",
      foot: closing ? "CLOSING" : `DAY ${formatDays(board.day)}`,
      tone: closing ? "caution" : "dim",
    },
    MARGIN,
    TOP,
  );
  const [x, right] = [250, d.width - MARGIN];
  d.text("STILL NEEDED", right, TOP + 20, { cap: MAIN.text, color: INK.dim, align: "right" });
  const pitch = Math.min(70, 212 / Math.max(board.lines.length, 1));
  board.lines.forEach((line, i) => {
    const y = TOP + 28 + i * pitch;
    const { name, color } = LINE_INFO[line.line];
    d.text(name.toUpperCase(), x, y + 33, { cap: MAIN.text, color, maxWidth: 220 });
    const needed = line.target - line.held;
    if (needed > 0) {
      d.number(formatNeeded(needed), "t", right, y + 33, { cap: MAIN.number, align: "right" });
    } else {
      const style = { cap: MAIN.text, color: INK.nominal, align: "right" } as const;
      d.text("ENOUGH", right, y + 33, style);
    }
    const share = line.target > 0 ? line.held / line.target : 1;
    const floor = line.target > 0 ? [line.floor / line.target] : [];
    if (pitch >= 50) d.bar(x, y + 43, right - x, 9, share, color, floor);
  });
}

const RING = { x: 330, y: 178, r: 104 };
/** Metres from the docking cross's middle to its ring. */
const RING_METRES = 10;

/** Into the bay: the way in against the tug, seen from the seat, and the speed the berth takes. */
function docking(d: Drawing, { approach: a, s }: CabData): void {
  if (!a) return;
  const limit = s.rules?.berthSpeed ?? 5;
  const { x, y, r } = RING;
  d.circle(x, y, r, INK.line, WEIGHT.mid);
  d.circle(x, y, (r * LINED_UP) / RING_METRES + 17, INK.line, WEIGHT.hair);
  for (const [dx, dy] of [
    [1, 0],
    [-1, 0],
    [0, 1],
    [0, -1],
  ] as const) {
    d.line([x + dx * 14, y + dy * 14, x + dx * (r + 10), y + dy * (r + 10)], INK.line, WEIGHT.hair);
  }
  const place = (right: number, up: number): [number, number] => {
    const out = Math.max(Math.hypot(right, up) / RING_METRES, 1) * RING_METRES;
    return [x + (right / out) * r, y - (up / out) * r];
  };
  const [bx, by] = place(a.right, a.up);
  // Where the way in will be in four seconds if the tug keeps drifting.
  const [cx, cy] = place(a.right - a.driftRight * 4, a.up - a.driftUp * 4);
  if (Math.hypot(cx - bx, cy - by) > 4) {
    d.line([bx, by, cx, cy], INK.dim, WEIGHT.thin, [8, 6]);
  }
  const lined = Math.hypot(a.right, a.up) <= LINED_UP;
  const color = lined ? INK.nominal : INK.accent;
  d.shape([bx, by - 17, bx + 17, by, bx, by + 17, bx - 17, by], color, WEIGHT.bold);

  const fast = a.closing > limit;
  figure(
    d,
    {
      label: a.closing < -0.05 ? "OPENING" : "CLOSING",
      value: Math.abs(a.closing).toFixed(1),
      unit: "m/s",
      foot: `MAX ${limit.toFixed(1)}`,
      tone: fast ? "caution" : "dim",
    },
    MARGIN,
    TOP,
    { width: 180 },
  );
  d.bar(MARGIN, TOP + 112, 150, 9, a.closing / (2 * limit), fast ? INK.caution : INK.ink, [0.5]);
  figure(
    d,
    { label: "TO THE BERTH", ...distance(a.distance), foot: timeToGo(a.seconds), tone: "dim" },
    d.width - MARGIN,
    TOP,
    { align: "right", width: 180 },
  );
  // How far the way in lies to each side; the ring shows it too.
  const sides = [
    [a.right, "RIGHT", "LEFT"],
    [a.up, "UP", "DOWN"],
  ] as const;
  sides.forEach(([metres, more, less], i) => {
    const y = 243 + i * 45;
    const off = Math.abs(metres);
    if (off < 0.5) {
      d.text("IN LINE", MARGIN, y, { cap: MAIN.text, color: INK.nominal });
      return;
    }
    const drawn = d.number(off.toFixed(off < 100 ? 1 : 0), "m", MARGIN, y, { cap: MAIN.number });
    const color = INK.dim;
    d.text(metres > 0 ? more : less, MARGIN + drawn + 10, y, { cap: MAIN.text, color });
  });
}

/** Under way: speed against the limit, and which way the tug drifts from its nose. */
function flight(d: Drawing, { s, ship, target, approach }: CabData): void {
  const own = s.ownShip;
  if (!own) return;
  const speed = own.velocity.length();
  const limit = ship.speedLimit;
  figure(
    d,
    {
      label: "SPEED",
      value: speed.toFixed(speed < 10 ? 1 : 0),
      unit: "m/s",
      foot: limit === null ? "ASSIST OFF" : `MAX ${limit.toFixed(0)}`,
      tone: limit === null ? "caution" : "dim",
    },
    MARGIN,
    TOP,
    { width: 180 },
  );
  const left = { label: "DELTA-V LEFT", value: ship.deltaV.toFixed(0), unit: "m/s" };
  figure(d, left, MARGIN, TOP + 132, { width: 180 });
  const right = d.width - MARGIN;
  const rock: FigureText = target
    ? {
        label: RESOURCE_INFO[target.asteroid.resource].name.toUpperCase(),
        ...distance(target.distance),
        foot: `${formatTonnes(target.asteroid.remaining)} t LEFT`,
        tone: "dim",
      }
    : { label: "ROCK", value: "–", foot: "NONE IN SIGHT", tone: "dim" };
  figure(d, rock, right, TOP, { align: "right", width: 180 });
  if (approach) {
    const berth = { label: "TO THE BERTH", ...distance(approach.distance) };
    figure(d, berth, right, TOP + 132, { align: "right", width: 180 });
  }

  const { x, y, r } = RING;
  d.circle(x, y, r, INK.line, WEIGHT.mid);
  d.circle(x, y, r / 3, INK.line, WEIGHT.hair);
  d.line([x - 14, y, x + 14, y], INK.ink, WEIGHT.mid);
  d.line([x, y - 14, x, y + 14], INK.ink, WEIGHT.mid);
  d.text("DRIFT", x, y + r - 16, { cap: MAIN.text, color: INK.dim, align: "center" });
  if (speed < 0.2) return;
  // The ring is 90° off the nose; a hollow mark means the tug drifts backwards.
  const way = _way.copy(own.velocity).applyQuaternion(_turn.copy(own.orientation).invert());
  const off = Math.acos(Math.min(Math.max(-way.z / speed, -1), 1));
  const ahead = off <= Math.PI / 2;
  const out = ((ahead ? off : Math.PI - off) / (Math.PI / 2)) * r;
  const across = Math.hypot(way.x, way.y) || 1;
  const mx = Math.round(x + (way.x / across) * out);
  const my = Math.round(y - (way.y / across) * out);
  const mark = [mx, my - 13, mx + 13, my, mx, my + 13, mx - 13, my];
  if (ahead) d.solid(mark, INK.accent);
  else d.shape(mark, INK.accent, WEIGHT.mid);
}

/** The pilot's part of a cut: to hold the tug in the band the cut needs. */
function station(d: Drawing, data: CabData): void {
  const { s, ship, target } = data;
  const c = ship.cutting;
  const cutting = c.mode === "kerf";
  const metres = cutting ? c.standoff : (target?.distance ?? 0);
  const band = cutting ? holdBand(c) : (s.scan?.band ?? [0, 0]);
  const held = metres >= band[0] && metres <= band[1];
  const move =
    metres < band[0]
      ? `BACK OFF ${(band[0] - metres).toFixed(0)} m`
      : `CLOSE IN ${(metres - band[1]).toFixed(0)} m`;
  figure(
    d,
    {
      label: cutting ? "TO THE SPOT" : "TO THE FACE",
      ...distance(metres),
      foot: held ? "HOLD IT HERE" : move,
      tone: held ? "nominal" : "caution",
    },
    MARGIN,
    TOP,
    { width: 300 },
  );
  const speed = s.ownShip?.velocity.length() ?? 0;
  figure(d, { label: "SPEED", value: speed.toFixed(1), unit: "m/s" }, d.width - MARGIN, TOP, {
    align: "right",
  });
  const width = d.width - 2 * MARGIN;
  rangeTape(d, metres, band, s.rules?.beamRange ?? 100, MARGIN, TOP + 128, width);
  const line = cutting ? kerfOf(data) : null;
  if (line) {
    kerfStrip(d, line.stretches, line.at, MARGIN, TOP + 188, width, 16);
    d.text(line.text, MARGIN, TOP + 233, { cap: MAIN.text });
  } else {
    amount(d, "HOLD", [span(band), "m"], MARGIN, TOP + 224);
  }
}

/** A number on Main after its label, on one line. */
function amount(
  d: Drawing,
  label: string,
  [value, unit]: readonly [value: string, unit: string],
  x: number,
  y: number,
  color: string = INK.ink,
): void {
  const drawn = d.text(label, x, y, { cap: MAIN.text, color: INK.dim });
  d.number(value, unit, x + drawn + 14, y, { cap: MAIN.number, color });
}

/** A band to hold, such as 35–60. */
function span([lo, hi]: readonly [number, number]): string {
  return `${lo.toFixed(0)}–${hi.toFixed(0)}`;
}

/** The cut under the beam: the line, how far along, and what the beam does to the face. */
function kerf(d: Drawing, data: CabData): void {
  const { s, ship } = data;
  const c = ship.cutting;
  const line = kerfOf(data);
  if (!line) return;
  kerfStrip(d, line.stretches, line.at, MARGIN, TOP + 4, d.width - 2 * MARGIN, 18);
  d.number((c.progress * 100).toFixed(0), "%", MARGIN, 145, { cap: 44, color: INK.accent });
  const regime = REGIME[c.regime];
  const caution = c.blocked !== null || regime.tone === "caution";
  if (caution) d.diamond(MARGIN + 8, 169, 8, INK.caution);
  d.text((c.blocked ? "Paused" : regime.word).toUpperCase(), MARGIN + (caution ? 24 : 0), 179, {
    cap: MAIN.text,
    color: caution ? INK.caution : regime.tone === "ok" ? INK.nominal : INK.dim,
    maxWidth: 190,
  });
  const plan = c.block !== null && s.scan?.rock === c.target ? s.scan.blocks[c.block] : null;
  const small = { cap: MAIN.text, maxWidth: 214 };
  if (plan) {
    const left = Math.max(Math.ceil(plan.estimate * (1 - c.progress)), 0);
    d.text(`ABOUT ${left} s`, MARGIN, 210, { ...small, color: INK.dim });
  }
  const quality = `CLEAN ${Math.round(c.quality * 100)} %`;
  d.text(quality, MARGIN, 241, { ...small, color: c.quality < 0.7 ? INK.caution : INK.dim });

  const x = 260;
  const width = d.width - MARGIN - x;
  // Each scale runs from a quarter of the window's foot to four times its top.
  const place = (v: number, [lo, hi]: readonly [number, number]) => logShare(v, lo / 4, hi * 4);
  const scale = (value: number, band: [number, number]) => ({
    share: place(value, band),
    band: [place(band[0], band), place(band[1], band)] as [number, number],
  });
  const charge = { label: "CHARGE", text: formatKelvin(c.charge), ...scale(c.charge, c.window) };
  gauge(d, charge, x, 96, width);
  const energy = scale(c.lineEnergy, c.lineBand);
  gauge(
    d,
    { label: "LINE ENERGY", text: formatLineEnergy(c.lineEnergy), ...energy },
    x,
    172,
    width,
  );
  const band = holdBand(c);
  const held = c.standoff >= band[0] && c.standoff <= band[1];
  amount(d, "SPOT", [c.standoff.toFixed(0), "m"], MARGIN, 287, held ? INK.ink : INK.caution);
  amount(d, "HOLD", [span(band), "m"], x, 287);
}

/** Stopping a freed block's spin. */
function despin(d: Drawing, { ship, s }: CabData): void {
  const c = ship.cutting;
  const slows = c.spinAfterPulse < c.spin - 1e-3;
  figure(d, { label: "SPIN", value: c.spin.toFixed(2), unit: "rad/s" }, MARGIN, TOP, { cap: 40 });
  figure(
    d,
    {
      label: "AFTER A PULSE",
      value: c.spinAfterPulse.toFixed(2),
      unit: "rad/s",
      foot: slows ? "ON THE MARK" : "OFF THE MARK",
      tone: slows ? "nominal" : "caution",
    },
    d.width - MARGIN,
    TOP,
    { align: "right", width: 260 },
  );
  const along = c.spin > 0 ? c.axialSpin / c.spin : 0;
  const width = d.width - 2 * MARGIN;
  // Pulses can't stop the part of the spin that lies along the beam.
  const words = { cap: MAIN.text, color: INK.dim };
  d.text("SPIN ALONG THE BEAM", MARGIN, 212, words);
  d.bar(MARGIN, 222, width, 11, along, mustMoveRound(c) ? INK.caution : INK.ink, [0.8]);
  const near = ship.catch;
  if (near && s.rules) {
    const most = s.rules.catchTipSpeed;
    const fast = near.tipSpeed > most;
    const color = fast ? INK.caution : INK.ink;
    amount(d, "CORNERS", [near.tipSpeed.toFixed(2), "m/s"], MARGIN, 283, color);
    d.text(`DECK TAKES ${most} m/s`, d.width - MARGIN, 283, { ...words, align: "right" });
  }
}

/** The blocks a scan offers, to be picked with 1, 2 and 3. */
function blocks(d: Drawing, { s }: CabData): void {
  const { scan } = s;
  if (!scan) return;
  const right = d.width - MARGIN;
  // Each block's tonnes, grade, band to hold and seconds, under the columns' names.
  const columns = [176, 316, 502, right] as const;
  if (scan.ready) {
    const style = { cap: MAIN.text, color: INK.dim, align: "right" } as const;
    ["BLOCK", "GRADE", "HOLD", "TIME"].forEach((name, i) => {
      d.text(name, columns[i]!, TOP + 20, style);
    });
  } else {
    d.diamond(MARGIN + 8, TOP + 10, 8, INK.caution);
    const style = { cap: MAIN.text, color: INK.caution };
    d.text("TOO HARD FOR THIS HEAD TO CUT WELL", MARGIN + 26, TOP + 20, style);
  }
  scan.blocks.slice(0, 3).forEach((block, i) => {
    const y = TOP + 30 + i * 70;
    const box = [MARGIN, y, MARGIN + 36, y, MARGIN + 36, y + 54, MARGIN, y + 54];
    d.shape(box, INK.dim, WEIGHT.thin);
    const digit = { cap: MAIN.number, font: "number", align: "center" } as const;
    d.text(String(i + 1), MARGIN + 18, y + 43, digit);
    const amounts = [
      [formatTonnes(block.tonnes), "t"],
      [`×${block.grade.toFixed(2)}`, ""],
      [span(block.band), "m"],
      [block.estimate.toFixed(0), "s"],
    ] as const;
    amounts.forEach(([value, unit], k) => {
      d.number(value, unit, columns[k]!, y + 33, { cap: MAIN.number, align: "right" });
    });
    const x = MARGIN + 50;
    kerfStrip(d, planned(block.segments), null, x, y + 42, right - x, 12);
  });
}

function planned(
  segments: readonly { length: number; crack: boolean; grain: boolean; pocket: boolean }[],
): KerfStretch[] {
  const total = segments.reduce((sum, { length }) => sum + length, 0) || 1;
  let from = 0;
  return segments.map(({ length, grain, crack, pocket }) => {
    const to = from + length / total;
    const kind = grain ? "vein" : crack ? "crack" : "stone";
    const stretch: KerfStretch = { from, to, state: "left", kind, pocket };
    from = to;
    return stretch;
  });
}

/** A free block near the deck: the three things a catch takes, each against its limit. */
function catching(d: Drawing, { ship, s }: CabData): void {
  const near = ship.catch;
  const rules = s.rules;
  if (!near || !rules) return;
  const rows = [
    { label: "TO THE DECK", value: near.distance, max: rules.catchReach, unit: "m", digits: 1 },
    { label: "DRIFT", value: near.relativeSpeed, max: rules.catchSpeed, unit: "m/s", digits: 2 },
    { label: "CORNERS", value: near.tipSpeed, max: rules.catchTipSpeed, unit: "m/s", digits: 2 },
  ];
  const width = d.width - 2 * MARGIN;
  rows.forEach(({ label, value, max, unit, digits }, i) => {
    const y = TOP + 4 + i * 78;
    const ok = value <= max;
    d.text(label, MARGIN, y + 31, { cap: MAIN.text, color: INK.dim });
    d.number(value.toFixed(digits), unit, 396, y + 31, { cap: MAIN.number, align: "right" });
    if (!ok) d.diamond(420, y + 21, 8, INK.caution);
    d.text(ok ? "GOOD" : `UNDER ${max} ${unit}`, 438, y + 31, {
      cap: MAIN.text,
      color: ok ? INK.nominal : INK.caution,
      maxWidth: d.width - MARGIN - 438,
    });
    d.bar(MARGIN, y + 44, width, 9, value / (3 * max), ok ? INK.nominal : INK.ink, [1 / 3]);
  });
}

/** Nothing on the beam: the rock in sight, against the beam's reach. */
function search(d: Drawing, { target, s }: CabData): void {
  const reach = target?.reach ?? s.rules?.beamRange ?? 100;
  if (!target) {
    d.text("NO ROCK IN SIGHT", MARGIN, TOP + 40, { cap: 24, color: INK.dim });
    const style = { cap: MAIN.text, color: INK.dim };
    d.text("LOOK AT A ROCK WITHIN 3.5 km", MARGIN, TOP + 80, style);
    return;
  }
  const ready = target.inRange && target.inArc;
  figure(
    d,
    {
      label: RESOURCE_INFO[target.asteroid.resource].name.toUpperCase(),
      ...distance(target.distance),
      foot: ready ? "IN REACH" : target.inRange ? "OUT OF THE BEAM'S ARC" : "TOO FAR TO SCAN",
      tone: ready ? "nominal" : "dim",
    },
    MARGIN,
    TOP,
    { width: 320 },
  );
  const left = formatTonnes(target.asteroid.remaining);
  const right = d.width - MARGIN;
  figure(d, { label: "LEFT IN THE ROCK", value: left, unit: "t" }, right, TOP, {
    align: "right",
    width: 240,
  });
  rangeTape(d, target.distance, [0, reach], reach, MARGIN, TOP + 134, d.width - 2 * MARGIN);
  const speed = s.ownShip?.velocity.length() ?? 0;
  amount(d, "TUG'S SPEED", [speed.toFixed(speed < 10 ? 1 : 0), "m/s"], MARGIN, TOP + 226);
}

const _way = new Vector3();
const _turn = new Quaternion();
