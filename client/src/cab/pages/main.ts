import { Quaternion, Vector3 } from "three";

import { formatDays, LINE_INFO } from "../../game/board";
import { dronesIdle, formatIce, looseIce } from "../../game/harvest";
import { formatTonnes, RESOURCE_INFO } from "../../game/resources";
import { atWork } from "../../game/session";
import { keyLabel } from "../../input/key-map";
import type { BoardLine } from "../../net/protocol/BoardLine";
import type { Seat } from "../../net/protocol/Seat";
import type { CrazeCheck } from "../../net/protocol/CrazeCheck";
import {
  CRAZE_CHECK,
  formatKelvin,
  formatLineEnergy,
  logShare,
  mustMoveRound,
  REGIME,
} from "../../ui/cutting";
import type { Approach } from "../approach";
import type { CabData, Task } from "../cab-data";
import { type Drawing, INK, WEIGHT } from "../ink";
import {
  cellIn,
  distance,
  holdBand,
  inBeam,
  kerfOf,
  type KerfStretch,
  LINED_UP,
  moveInto,
  pausedWord,
  POCKET_HOT,
  ROOF_LINED_UP,
  timeToGo,
  TURN_IN,
} from "../readouts";
import { SOFTKEYS } from "../softkeys";
import { statusOf } from "../status";
import {
  figure,
  type FigureText,
  gauge,
  kerfStrip,
  MAIN,
  MARGIN,
  rangeTape,
  split,
  stillNeeded,
  TONES,
} from "./parts";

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
  const working = atWork(data.s);
  SOFTKEYS[seat].forEach((key, i) => {
    const state = working ? key.state(data) : "blocked";
    const printed = keyLabel(key.key(data)).toUpperCase();
    softkey(d, `${key.label(data)}  ${printed}`, state, keys[i] ?? 0);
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
  craze,
  despin,
  blocks,
  catch: catching,
  search,
};

/** Where a page starts, under the line of what to do next. */
const TOP = 62;

/** In the berth: how long the window has, what the Meridian still needs, and the drones' ice. */
function berth(d: Drawing, data: CabData): void {
  const { s, harvest } = data;
  if (s.mission?.phase === "shop") {
    betweenStops(d, data);
    return;
  }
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
  if (harvest) {
    const [value, unit] = split(formatIce(looseIce(harvest).total));
    const out = harvest.drones.filter(({ phase }) => phase !== "idle" && phase !== "stowing");
    const drones = `${out.length} ${out.length === 1 ? "DRONE" : "DRONES"} OUT`;
    const foot = dronesIdle(harvest) ? "DRONES IDLE" : drones;
    figure(d, { label: "LOOSE ICE", value, unit, foot, tone: "dim" }, MARGIN, TOP + 126, {
      width: 214,
    });
  }
  needs(d, "STILL NEEDED", board.lines);
}

/** In the berth between two stops: where the Meridian goes next, and who has voted to go. */
function betweenStops(d: Drawing, { s }: CabData): void {
  const briefing = s.campaign?.briefing;
  if (!s.mission || !briefing) return;
  const late = briefing.lateDays > 0;
  const stop = `STOP ${s.campaign!.stop} · ${briefing.name.toUpperCase()}`;
  d.text(stop, MARGIN, TOP + 20, { cap: MAIN.text, maxWidth: 420 });
  figure(
    d,
    {
      label: "",
      value: formatDays(briefing.daysLeft),
      unit: "days",
      foot: late ? `${formatDays(briefing.lateDays)} DAYS LATE` : "WINDOW THERE",
      tone: late ? "caution" : "dim",
    },
    MARGIN,
    TOP,
    { width: 214 },
  );
  // The vote passes without an idle player.
  const { start } = s.mission.votes;
  const crew = s.players.filter((p) => !p.idle || start.includes(p.id)).length;
  const votes = { label: "VOTES TO START", value: String(start.length), unit: `of ${crew}` };
  figure(d, votes, MARGIN, TOP + 126, { width: 214 });
  needs(d, "NEEDED THERE", briefing.lines);
}

/** What the Meridian still needs of each line, down the page's right side. */
function needs(
  d: Drawing,
  title: string,
  lines: readonly Pick<BoardLine, "line" | "floor" | "target" | "held">[],
): void {
  const [x, right] = [250, d.width - MARGIN];
  d.text(title, right, TOP + 20, { cap: MAIN.text, color: INK.dim, align: "right" });
  const pitch = Math.min(70, 212 / Math.max(lines.length, 1));
  lines.forEach((line, i) => {
    const y = TOP + 28 + i * pitch;
    const { name, color } = LINE_INFO[line.line];
    d.text(name.toUpperCase(), x, y + 33, { cap: MAIN.text, color, maxWidth: 220 });
    const needed = line.target - line.held;
    if (needed > 0) {
      d.number(...stillNeeded(needed), right, y + 33, { cap: MAIN.number, align: "right" });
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
  if (a.across) {
    const words = { cap: MAIN.text, align: "center", maxWidth: 2 * r - 24 } as const;
    TURN_IN[a.across].forEach((line, i) => d.text(line, x, y - 7 + i * 34, words));
  } else {
    wayIn(d, a);
  }
  if (a.roll !== null) roofs(d, a.roll);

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
}

/** Where the way in lies to each side of the tug, in the docking ring and in numbers beside it. */
function wayIn(d: Drawing, a: Approach): void {
  const { x, y, r } = RING;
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

/**
 * The roofs of the tug and of its berth on the docking ring: the tug's is the
 * arrowhead inside the ring, always at the top, and the berth's goes round the
 * outside. Their points meet when the tug lies as its berth holds it.
 */
function roofs(d: Drawing, roll: number): void {
  const { x, y, r } = RING;
  const lined = Math.abs(roll) <= ROOF_LINED_UP;
  const color = lined ? INK.nominal : INK.accent;
  const round = (angle: number, out: number, aside = 0): [number, number] => [
    x + Math.sin(angle) * out + Math.cos(angle) * aside,
    y - Math.cos(angle) * out + Math.sin(angle) * aside,
  ];
  if (!lined) {
    const steps = Math.ceil(Math.abs(roll) / 0.12);
    const way = Array.from({ length: steps + 1 }, (_, i) => round((roll * i) / steps, r));
    d.line(way.flat(), color, WEIGHT.bold);
  }
  const head = (angle: number, tip: number, base: number) =>
    [round(angle, tip), round(angle, base, 12), round(angle, base, -12)].flat();
  d.solid(head(0, r - 3, r - 22), lined ? color : INK.ink);
  d.solid(head(roll, r + 3, r + 20), color);

  const right = d.width - MARGIN;
  const words = { cap: MAIN.text, align: "right", maxWidth: 190 } as const;
  if (lined) {
    d.text("ROOF IN LINE", right, 243, { ...words, color });
    return;
  }
  const degrees = String(Math.round((Math.abs(roll) * 180) / Math.PI));
  d.number(`${degrees}°`, "", right, 243, { cap: MAIN.number, align: "right" });
  const way = roll > 0 ? "ROLL RIGHT" : "ROLL LEFT";
  const key = keyLabel(roll > 0 ? "rollRight" : "rollLeft");
  d.text(`${way} · ${key}`, right, 275, { ...words, color: INK.dim });
}

/** Under way: speed against the limit, and which way the tug drifts from its nose. */
function flight(d: Drawing, data: CabData): void {
  const { s, ship, target, approach } = data;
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
    : nearestRock(data);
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

/** The nearest rock worth cutting, for a crew with none in sight. */
function nearestRock({ prospect }: CabData): FigureText {
  if (!prospect) return { label: "ROCK", value: "–", foot: "NONE IN SIGHT", tone: "dim" };
  const foot = RESOURCE_INFO[prospect.asteroid.resource].name.toUpperCase();
  return { label: "NEAREST ROCK", ...distance(prospect.distance), foot, tone: "dim" };
}

/** The pilot's part of a cut: to hold the tug in the band the cut needs. */
function station(d: Drawing, data: CabData): void {
  const { s, ship, target } = data;
  const c = ship.cutting;
  const cutting = c.mode === "kerf" || c.mode === "crazing";
  const metres = cutting ? c.standoff : (target?.distance ?? 0);
  const band = cutting ? holdBand(c) : (s.scan?.band ?? [0, 0]);
  const move = moveInto(band, metres);
  const way = move?.way === "back" ? "BACK OFF" : "CLOSE IN";
  figure(
    d,
    {
      label: cutting ? "TO THE SPOT" : "TO THE FACE",
      ...distance(metres),
      foot: move ? `${way} ${move.metres} m` : "HOLD IT HERE",
      tone: move ? "caution" : "nominal",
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
  const line = c.mode === "kerf" ? kerfOf(data) : null;
  if (c.mode === "crazing") {
    amount(d, "LOOSE", [String(Math.floor(c.progress * 100)), "%"], MARGIN, TOP + 224);
    looseBar(d, data, MARGIN + WORK, TOP + 208, width - WORK);
  } else if (line) {
    d.text(line.text, MARGIN, TOP + 224, { cap: MAIN.text, maxWidth: WORK - 16 });
    kerfStrip(d, line.stretches, line.at, MARGIN + WORK, TOP + 206, width - WORK, 16);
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
  d.number(String(Math.floor(c.progress * 100)), "%", MARGIN, 145, { cap: 44, color: INK.accent });
  const regime = REGIME[c.regime];
  const caution = c.blocked !== null || regime.tone === "caution";
  if (caution) d.diamond(MARGIN + 8, 169, 8, INK.caution);
  d.text(
    (c.blocked ? pausedWord(c) : regime.word).toUpperCase(),
    MARGIN + (caution ? 24 : 0),
    179,
    {
      cap: MAIN.text,
      color: caution ? INK.caution : regime.tone === "ok" ? INK.nominal : INK.dim,
      maxWidth: 190,
    },
  );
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

/** Room on the pilot's station page for how far the cutter's work has come, left of the bar that shows the same. */
const WORK = 210;

/** How much of the face being crazed is loose, with a mark where the face counts as cracked. */
function looseBar(d: Drawing, { ship, s }: CabData, x: number, y: number, width: number): void {
  const least = s.rules?.minLoose ?? 1;
  const { progress } = ship.cutting;
  d.bar(x, y, width, 11, progress, progress >= least ? INK.nominal : INK.accent, [least]);
}

/** The side of the crazing page's square grid. */
const GRID = 224;

/**
 * An ice face being crazed for the drones: its 8 × 8 cells as the crew sees
 * them, warm, loose or with a pocket of gas, and what the face would give.
 */
function craze(d: Drawing, data: CabData): void {
  const c = data.ship.cutting;
  const face = c.craze;
  if (!face) return;
  const size = GRID / 8;
  const top = TOP + 4;
  for (let i = 0; i < 64; i++) {
    const [x, y] = [MARGIN + (i % 8) * size, top + Math.floor(i / 8) * size];
    const loose = cellIn(face.loose, i);
    const heat = Math.min((face.heat[i] ?? 0) / face.burstHeat, 1);
    d.fill(x + 1, y + 1, size - 2, size - 2, loose ? "#4d87a0" : INK.cell);
    // In eighths, so the screen isn't drawn again for every degree.
    const warm = loose ? 0 : Math.ceil(heat * 8) / 8;
    if (warm > 0) d.fill(x + 1, y + 1, size - 2, size - 2, `rgb(255 122 46 / ${warm * 0.85})`);
    if (!cellIn(face.pockets, i)) continue;
    // Gas under a loose cell bursts too.
    const color = heat > POCKET_HOT ? "#ffffff" : INK.caution;
    d.diamond(x + size / 2, y + size / 2, 8, color);
  }
  const [row, column] = face.cell;
  const [x, y] = [MARGIN + column * size, top + row * size];
  d.shape([x, y, x + size, y, x + size, y + size, x, y + size], INK.ink, WEIGHT.mid);

  const least = data.s.rules?.minLoose ?? 1;
  const enough = c.progress >= least;
  const [left, right] = [MARGIN + GRID + 26, d.width - MARGIN];
  figure(
    d,
    {
      label: "LOOSE",
      value: String(Math.floor(c.progress * 100)),
      unit: "%",
      foot: c.blocked ? pausedWord(c) : enough ? "ENOUGH" : `NEEDS ${Math.round(least * 100)} %`,
      tone: c.blocked ? "caution" : enough ? "nominal" : "dim",
    },
    left,
    TOP,
    { width: 175 },
  );
  const [value, unit] = face.water > 0 ? split(formatIce(face.water)) : ["–", ""];
  const bursts = `${face.bursts} ${face.bursts === 1 ? "BURST" : "BURSTS"}`;
  figure(
    d,
    {
      label: "GIVES",
      value: value!,
      unit,
      foot: face.bursts > 0 ? bursts : "NO BURSTS",
      tone: face.bursts > 0 ? "caution" : "dim",
    },
    right,
    TOP,
    { align: "right", width: 175 },
  );
  looseBar(d, data, left, TOP + 116, right - left);
  const band = holdBand(c);
  const held = c.standoff >= band[0] && c.standoff <= band[1];
  amount(d, "SPOT", [c.standoff.toFixed(0), "m"], left, 232, held ? INK.ink : INK.caution);
  amount(d, "HOLD", [span(band), "m"], left, 280);
}

/** Stopping a freed block's spin. */
function despin(d: Drawing, { ship, s }: CabData): void {
  const c = ship.cutting;
  const slows = c.spinAfterPulse < c.spin - 1e-3;
  const spin = { label: "SPIN", value: c.spin.toFixed(2), unit: "rad/s" };
  figure(d, spin, MARGIN, TOP, { cap: 40, width: 260 });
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

/** The blocks a scan offers, each with the key that picks it, and under them an ice face, with its own. */
function blocks(d: Drawing, data: CabData): void {
  const { scan } = data.s;
  if (!scan) return;
  const right = d.width - MARGIN;
  const check = data.ship.cutting.crazeCheck;
  const left = data.scanned?.asteroid.facesLeft ?? null;
  if (scan.blocks.length === 0) {
    const words = { cap: MAIN.text, color: INK.dim };
    d.text("THE FACE IS SHATTERED: NO CLEAN BLOCKS", MARGIN, TOP + 24, {
      ...words,
      maxWidth: right - MARGIN,
    });
    // The status line above says why a face can't be crazed.
    if (check === "ready") crazeRow(d, check, left, TOP + 56);
    else if (left !== null) amount(d, "FACES LEFT", [String(left), ""], MARGIN, TOP + 89);
    amount(d, "HOLD", [span(scan.band), "m"], MARGIN, TOP + 160);
    return;
  }
  // Ice has a fourth row, so its rows stand closer.
  const [pitch, tall, strip] = check ? [53, 46, 8] : [70, 54, 12];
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
    const y = TOP + 30 + i * pitch;
    keyBox(d, keyLabel(BLOCK_KEYS[i]!), y, tall, INK.dim);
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
    kerfStrip(d, planned(block.segments), null, x, y + tall - strip, right - x, strip);
  });
  if (check) crazeRow(d, check, left, TOP + 30 + 3 * pitch);
}

/** The keys that pick each of the three blocks. */
const BLOCK_KEYS = ["block1", "block2", "block3"] as const;

/** The key that picks a row of the blocks' page, in a box `tall` high. */
function keyBox(d: Drawing, key: string, y: number, tall: number, color: string): void {
  const box = [MARGIN, y, MARGIN + 36, y, MARGIN + 36, y + tall, MARGIN, y + tall];
  d.shape(box, color, WEIGHT.thin);
  const digit = { cap: MAIN.number, font: "number", align: "center" } as const;
  d.text(key, MARGIN + 18, y + (tall + MAIN.number) / 2, digit);
}

/** The whole ice face, to be crazed for the drones, or why that can't be done. */
function crazeRow(d: Drawing, check: CrazeCheck, left: number | null, y: number): void {
  const ready = check === "ready";
  const right = d.width - MARGIN;
  const { color } = RESOURCE_INFO.ice;
  if (ready) keyBox(d, keyLabel("craze"), y, 44, color);
  const text = ready ? "CRAZE FOR THE DRONES" : CRAZE_CHECK[check].toUpperCase();
  const base = y + 33;
  const drawn = left === null ? 0 : d.number(String(left), "left", right, base, FACES_LEFT);
  d.text(text, ready ? MARGIN + 50 : MARGIN, base, {
    cap: MAIN.text,
    color: ready ? color : INK.dim,
    maxWidth: right - MARGIN - (ready ? 50 : 0) - drawn - 20,
  });
}

const FACES_LEFT = { cap: MAIN.number, align: "right" } as const;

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

/** Nothing on the beam: the rock in sight, against the reach of the scanners. */
function search(d: Drawing, data: CabData): void {
  const { target, s, prospect } = data;
  const reach = target?.reach ?? s.rules?.beamRange ?? 100;
  if (!target) {
    d.text("NO ROCK IN SIGHT", MARGIN, TOP + 40, { cap: 24, color: INK.dim });
    const style = { cap: MAIN.text, color: INK.dim };
    d.text("LOOK AT A ROCK WITHIN 3.5 km", MARGIN, TOP + 80, style);
    if (prospect) figure(d, nearestRock(data), MARGIN, TOP + 126, { width: 260 });
    return;
  }
  const ready = target.inRange && target.inArc;
  const near = inBeam(target, s) ? "IN REACH" : "NEAR ENOUGH TO SCAN";
  figure(
    d,
    {
      label: RESOURCE_INFO[target.asteroid.resource].name.toUpperCase(),
      ...distance(target.distance),
      foot: ready ? near : target.inRange ? "OUT OF THE BEAM'S ARC" : "TOO FAR TO SCAN",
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
