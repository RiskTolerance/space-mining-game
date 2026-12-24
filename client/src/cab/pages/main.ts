import { Quaternion, Vector3 } from "three";

import { formatAboard, formatDays, formatNeeded, LINE_INFO, STANDING_TEXT } from "../../game/board";
import { formatTonnes, RESOURCE_INFO } from "../../game/resources";
import type { Seat } from "../../net/protocol/Seat";
import { formatKelvin, formatLineEnergy, logShare, mustMoveRound, REGIME } from "../../ui/cutting";
import type { CabData, Task } from "../cab-data";
import { type Drawing, INK, WEIGHT } from "../ink";
import { distance, holdBand, kerfOf, type KerfStretch, LINED_UP, timeToGo } from "../readouts";
import { SOFTKEYS } from "../softkeys";
import { statusOf } from "../status";
import { figure, type FigureText, gauge, kerfStrip, MARGIN, rangeTape, TONES } from "./parts";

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
    cap: 20,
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
    cap: 15,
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
  const pitch = Math.min(78, 236 / Math.max(board.lines.length, 1));
  board.lines.forEach((line, i) => {
    const y = TOP + i * pitch;
    const [x, right] = [250, d.width - MARGIN];
    const { name, color } = LINE_INFO[line.line];
    d.text(name.toUpperCase(), x, y + 16, { cap: 15, color, maxWidth: 170 });
    const amount = `${formatAboard(line.held)} / ${formatNeeded(line.target)}`;
    d.number(amount, "t", right, y + 16, { cap: 17, align: "right" });
    const share = line.target > 0 ? line.held / line.target : 1;
    const floor = line.target > 0 ? [line.floor / line.target] : [];
    d.bar(x, y + 27, right - x, 9, share, color, floor);
    if (pitch < 60) return;
    d.text(STANDING_TEXT[line.standing].toUpperCase(), x, y + 53, {
      cap: 12,
      color: line.standing === "metTarget" ? INK.nominal : INK.dim,
    });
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
  d.bar(MARGIN, TOP + 98, 150, 9, a.closing / (2 * limit), fast ? INK.caution : INK.ink, [0.5]);
  figure(
    d,
    { label: "TO THE BERTH", ...distance(a.distance), foot: timeToGo(a.seconds), tone: "dim" },
    d.width - MARGIN,
    TOP,
    { align: "right", width: 180 },
  );
  const side = (m: number, more: string, less: string) =>
    Math.abs(m) < 0.5 ? "IN LINE" : `${Math.abs(m).toFixed(1)} m ${m > 0 ? more : less}`;
  d.text("WAY IN", MARGIN, 236, { cap: 15, color: INK.dim });
  [side(a.right, "RIGHT", "LEFT"), side(a.up, "UP", "DOWN")].forEach((text, i) => {
    const inLine = text === "IN LINE";
    d.text(text, MARGIN, 262 + i * 26, { cap: 17, color: inLine ? INK.nominal : INK.ink });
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
  figure(d, left, MARGIN, TOP + 126, { cap: 26, width: 180 });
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
    figure(d, berth, right, TOP + 126, { align: "right", cap: 26, width: 180 });
  }

  const { x, y, r } = RING;
  d.circle(x, y, r, INK.line, WEIGHT.mid);
  d.circle(x, y, r / 3, INK.line, WEIGHT.hair);
  d.line([x - 14, y, x + 14, y], INK.ink, WEIGHT.mid);
  d.line([x, y - 14, x, y + 14], INK.ink, WEIGHT.mid);
  d.text("DRIFT", x, y + r - 14, { cap: 13, color: INK.dim, align: "center" });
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
    { width: 280 },
  );
  const speed = s.ownShip?.velocity.length() ?? 0;
  figure(d, { label: "SPEED", value: speed.toFixed(1), unit: "m/s" }, d.width - MARGIN, TOP, {
    align: "right",
  });
  const width = d.width - 2 * MARGIN;
  rangeTape(d, metres, band, s.rules?.beamRange ?? 100, MARGIN, TOP + 128, width);
  const line = cutting ? kerfOf(data) : null;
  if (line) {
    kerfStrip(d, line.stretches, line.at, MARGIN, TOP + 186, width, 18);
    d.text(line.text, MARGIN, TOP + 230, { cap: 15 });
  } else {
    const text = `HOLD ${band[0].toFixed(0)}–${band[1].toFixed(0)} m FOR THE CUT`;
    d.text(text, MARGIN, TOP + 214, { cap: 17 });
  }
}

/** The cut under the beam: the line, how far along, and what the beam does to the face. */
function kerf(d: Drawing, data: CabData): void {
  const { s, ship } = data;
  const c = ship.cutting;
  const line = kerfOf(data);
  if (!line) return;
  kerfStrip(d, line.stretches, line.at, MARGIN, TOP + 4, d.width - 2 * MARGIN, 22);
  d.number((c.progress * 100).toFixed(0), "%", MARGIN, 154, { cap: 44, color: INK.accent });
  const regime = REGIME[c.regime];
  const caution = c.blocked !== null || regime.tone === "caution";
  if (caution) d.diamond(MARGIN + 7, 180, 7, INK.caution);
  d.text((c.blocked ? "Paused" : regime.word).toUpperCase(), MARGIN + (caution ? 22 : 0), 188, {
    cap: 17,
    color: caution ? INK.caution : regime.tone === "ok" ? INK.nominal : INK.dim,
    maxWidth: 180,
  });
  const plan = c.block !== null && s.scan?.rock === c.target ? s.scan.blocks[c.block] : null;
  if (plan) {
    const left = Math.max(Math.ceil(plan.estimate * (1 - c.progress)), 0);
    d.text(`ABOUT ${left} s LEFT`, MARGIN, 216, { cap: 14, color: INK.dim });
  }
  const quality = `CLEAN ${Math.round(c.quality * 100)} %`;
  d.text(quality, MARGIN, 240, { cap: 14, color: c.quality < 0.7 ? INK.caution : INK.dim });

  const x = 250;
  const width = d.width - MARGIN - x;
  // Each scale runs from a quarter of the window's foot to four times its top.
  const place = (v: number, [lo, hi]: readonly [number, number]) => logShare(v, lo / 4, hi * 4);
  const scale = (value: number, band: [number, number]) => ({
    share: place(value, band),
    band: [place(band[0], band), place(band[1], band)] as [number, number],
  });
  gauge(
    d,
    {
      label: "CHARGE",
      text: formatKelvin(c.charge),
      bandText: `WINDOW ${formatKelvin(c.window[0])} TO ${formatKelvin(c.window[1])}`,
      ...scale(c.charge, c.window),
    },
    x,
    104,
    width,
  );
  gauge(
    d,
    {
      label: "LINE ENERGY",
      text: formatLineEnergy(c.lineEnergy),
      bandText: `BAND ${formatLineEnergy(c.lineBand[0])} TO ${formatLineEnergy(c.lineBand[1])}`,
      ...scale(c.lineEnergy, c.lineBand),
    },
    x,
    182,
    width,
  );
  const [lo, hi] = holdBand(c);
  const held = c.standoff >= lo && c.standoff <= hi;
  const spot = `SPOT ${c.standoff.toFixed(0)} m · HOLD ${lo.toFixed(0)}–${hi.toFixed(0)} m`;
  d.text(spot, MARGIN, 284, { cap: 15, color: held ? INK.ink : INK.caution });
}

/** Stopping a freed block's spin. */
function despin(d: Drawing, { ship, s }: CabData): void {
  const c = ship.cutting;
  const slows = c.spinAfterPulse < c.spin - 1e-3;
  figure(d, { label: "SPIN", value: c.spin.toFixed(2), unit: "rad/s" }, MARGIN, TOP, { cap: 40 });
  figure(
    d,
    {
      label: "AFTER THE NEXT PULSE",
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
  d.text("SPIN ALONG THE BEAM, WHERE PULSES DON'T HELP", MARGIN, 204, {
    cap: 14,
    color: INK.dim,
    maxWidth: width,
  });
  d.bar(MARGIN, 216, width, 11, along, mustMoveRound(c) ? INK.caution : INK.ink, [0.8]);
  const near = ship.catch;
  if (near && s.rules) {
    const most = s.rules.catchTipSpeed;
    const text = `CORNERS ${near.tipSpeed.toFixed(2)} m/s · THE DECK TAKES ${most} m/s`;
    d.text(text, MARGIN, 266, { cap: 15, maxWidth: width });
  }
}

/** The blocks a scan offers, to be picked with 1, 2 and 3. */
function blocks(d: Drawing, { s }: CabData): void {
  const { scan } = s;
  if (!scan) return;
  let top = TOP;
  if (!scan.ready) {
    d.diamond(MARGIN + 7, TOP + 7, 7, INK.caution);
    d.text("THIS HEAD CAN'T BRING THE FACE INTO ITS WINDOW", MARGIN + 24, TOP + 14, {
      cap: 14,
      color: INK.caution,
      maxWidth: 580,
    });
    top += 24;
  }
  const right = d.width - MARGIN;
  scan.blocks.slice(0, 3).forEach((block, i) => {
    const y = top + i * 74;
    const x = MARGIN + 52;
    d.shape([MARGIN, y, MARGIN + 34, y, MARGIN + 34, y + 34, MARGIN, y + 34], INK.dim, WEIGHT.thin);
    d.text(String(i + 1), MARGIN + 17, y + 26, { cap: 18, font: "number", align: "center" });
    d.number(formatTonnes(block.tonnes), "t", x, y + 27, { cap: 22 });
    d.text(`GRADE ×${block.grade.toFixed(2)}`, 232, y + 25, { cap: 15, color: INK.dim });
    const [lo, hi] = block.band;
    const how = `HOLD ${lo.toFixed(0)}–${hi.toFixed(0)} m · ${Math.round(block.estimate)} s`;
    d.text(how, right, y + 25, { cap: 15, align: "right", maxWidth: 220 });
    kerfStrip(d, planned(block.segments), null, x, y + 40, right - x, 16);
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
    { label: "BLOCK TO DECK", value: near.distance, max: rules.catchReach, unit: "m", digits: 1 },
    { label: "DRIFT", value: near.relativeSpeed, max: rules.catchSpeed, unit: "m/s", digits: 2 },
    { label: "CORNERS", value: near.tipSpeed, max: rules.catchTipSpeed, unit: "m/s", digits: 2 },
  ];
  const width = d.width - 2 * MARGIN;
  rows.forEach(({ label, value, max, unit, digits }, i) => {
    const y = TOP + 4 + i * 78;
    const ok = value <= max;
    d.text(label, MARGIN, y + 24, { cap: 15, color: INK.dim });
    d.number(value.toFixed(digits), unit, 340, y + 26, { cap: 26, align: "right" });
    if (!ok) d.diamond(368, y + 16, 7, INK.caution);
    d.text(ok ? "GOOD" : `UNDER ${max} ${unit}`, 384, y + 24, {
      cap: 15,
      color: ok ? INK.nominal : INK.caution,
      maxWidth: d.width - MARGIN - 384,
    });
    d.bar(MARGIN, y + 40, width, 9, value / (3 * max), ok ? INK.nominal : INK.ink, [1 / 3]);
  });
}

/** Nothing on the beam: the rock in sight, against the beam's reach. */
function search(d: Drawing, { target, s }: CabData): void {
  const reach = target?.reach ?? s.rules?.beamRange ?? 100;
  if (!target) {
    d.text("NO ROCK IN SIGHT", MARGIN, TOP + 40, { cap: 24, color: INK.dim });
    d.text("LOOK AT A ROCK WITHIN 3.5 km", MARGIN, TOP + 76, { cap: 15, color: INK.dim });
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
  d.text(`TUG'S SPEED ${speed.toFixed(speed < 10 ? 1 : 0)} m/s`, MARGIN, TOP + 222, {
    cap: 15,
    color: INK.dim,
  });
}

const _way = new Vector3();
const _turn = new Quaternion();
