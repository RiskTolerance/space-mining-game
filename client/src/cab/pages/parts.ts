import { formatNeeded } from "../../game/board";
import { type Align, type Drawing, INK, LEAST, WEIGHT } from "../ink";
import type { KerfStretch, Tone } from "../readouts";

/** The pieces the cab's pages share. Pages are in millimetres on the screen's face. */

export const TONES: Record<Tone, string> = {
  ink: INK.ink,
  dim: INK.dim,
  accent: INK.accent,
  nominal: INK.nominal,
  caution: INK.caution,
};

/** Space between a page's edge and what's on it. */
export const MARGIN = 24;

/** The heights of capitals on the Main screens' pages, and on the side screens'. */
export const MAIN = LEAST.main;
export const SIDE = LEAST.side;

export interface FigureText {
  label: string;
  value: string;
  unit?: string;
  foot?: string;
  tone?: Tone;
}

/** On a Main page, a number under its label, with a line of words under the number. */
export function figure(
  d: Drawing,
  { label, value, unit = "", foot = "", tone = "ink" }: FigureText,
  x: number,
  y: number,
  { align = "left", cap = 36, width = 190 }: { align?: Align; cap?: number; width?: number } = {},
): void {
  d.text(label, x, y + 20, { cap: MAIN.text, color: INK.dim, align, maxWidth: width });
  d.number(value, unit, x, y + 32 + cap, { cap, align, maxWidth: width });
  if (!foot) return;
  const mark = tone === "caution" ? 22 : 0;
  const at = y + 32 + cap + 31;
  const style = { cap: MAIN.text, color: TONES[tone], align, maxWidth: width - mark } as const;
  const drawn = d.text(foot, align === "left" ? x + mark : x, at, style);
  if (mark) d.diamond(align === "left" ? x + 8 : x - drawn - 13, at - 10, 8, TONES.caution);
}

/** The formatters write a value and its unit as one text; `d.number` sets them apart. */
export function split(amount: string): [value: string, unit: string] {
  const [value = "", unit = ""] = amount.split(" ");
  return [value, unit];
}

/**
 * What the Meridian still needs, in kilotonnes from ten thousand tonnes up,
 * where five digits would run into the number beside them. The amount is
 * rounded up, so that bringing the figure shown is always enough.
 */
export function stillNeeded(t: number): [value: string, unit: string] {
  return t > 9999 ? [(Math.ceil(t / 100) / 10).toFixed(1), "kt"] : [formatNeeded(t), "t"];
}

/** A side page's heading, with a word on the right. */
export function heading(d: Drawing, title: string, note = "", color: string = INK.dim): void {
  const right = d.width - SIDE_MARGIN;
  const drawn = d.text(title, SIDE_MARGIN, 37, { cap: 25, font: "title", spacing: 1.6 });
  const room = right - SIDE_MARGIN - drawn - 14;
  d.text(note, right, 37, { cap: SIDE.text, color, align: "right", maxWidth: room });
  d.line([SIDE_MARGIN, 49, right, 49], INK.line, WEIGHT.hair);
}

/** Space between a side page's edge and what's on it. */
export const SIDE_MARGIN = 20;
/** The rows of a side page with four numbers: the first one's baseline, and from one to the next. */
export const ROW = { first: 98, pitch: 70 } as const;

/**
 * One number of a side page, right across the page on the baseline `y`, with
 * its label on the left. A number in the caution colour gets the caution sign.
 */
export function row(
  d: Drawing,
  y: number,
  label: string,
  [value, unit]: readonly [value: string, unit: string],
  color: string = INK.ink,
): void {
  const right = d.width - SIDE_MARGIN;
  const drawn = d.number(value, unit, right, y, { cap: SIDE.number, align: "right", color });
  const mark = color === INK.caution ? 24 : 0;
  if (mark) d.diamond(right - drawn - 18, y - SIDE.number / 2, 9, INK.caution);
  const room = right - drawn - mark - 12 - SIDE_MARGIN;
  d.text(label, SIDE_MARGIN, y, { cap: SIDE.text, color: INK.dim, maxWidth: room });
}

/** On a Main page, a number over a bar on a log scale, with the band to hold the number in. */
export function gauge(
  d: Drawing,
  g: { label: string; text: string; share: number; band: [number, number] },
  x: number,
  y: number,
  width: number,
): void {
  const inside = g.share >= g.band[0] && g.share <= g.band[1];
  d.text(g.label, x, y + 29, { cap: MAIN.text, color: INK.dim });
  d.number(...split(g.text), x + width, y + 31, { cap: MAIN.number, align: "right" });
  d.fill(x, y + 46, width, 12, INK.cell);
  const from = x + g.band[0] * width;
  const span = (g.band[1] - g.band[0]) * width;
  d.fill(from, y + 46, span, 12, INK.band);
  d.line([from, y + 40, from, y + 64], INK.nominal, WEIGHT.thin);
  d.line([from + span, y + 40, from + span, y + 64], INK.nominal, WEIGHT.thin);
  const at = x + Math.min(Math.max(g.share, 0), 1) * width;
  d.fill(at - 3, y + 38, 6, 28, inside ? INK.ink : INK.caution);
}

/** A cut line laid out straight: what's cut, glazed, cracked, veined and gassy. */
export function kerfStrip(
  d: Drawing,
  stretches: readonly KerfStretch[],
  at: number | null,
  x: number,
  y: number,
  width: number,
  height: number,
): void {
  const middle = y + height / 2;
  for (const s of stretches) {
    const [from, to] = [x + s.from * width + 1.5, x + s.to * width - 1.5];
    const span = Math.max(to - from, 1);
    const cutTo = at === null ? from : Math.min(Math.max(x + at * width, from), to);
    if (s.state === "glazed") d.fill(from, y, span, height, INK.caution);
    else {
      if (s.kind === "crack") {
        d.fill(from, y, span, height, INK.panel);
        d.line([from, middle, to, middle], INK.dim, height / 3, [6, 8]);
      } else d.fill(from, y, span, height, s.kind === "vein" ? "#8d7a5a" : "#35424b");
      if (cutTo > from) d.fill(from, y, cutTo - from, height, INK.accent);
    }
    const ahead = s.pocket && s.state === "left";
    if (ahead) d.diamond((from + to) / 2, middle, height * 0.34, INK.caution);
  }
  if (at !== null) d.fill(x + at * width - 2, y - 5, 4, height + 10, INK.ink);
}

/** A tape of distances from 0 to past `reach`, with the band to hold and a pointer at `metres`. */
export function rangeTape(
  d: Drawing,
  metres: number,
  [lo, hi]: readonly [number, number],
  reach: number,
  x: number,
  y: number,
  width: number,
): void {
  const end = reach * 1.2;
  const at = (m: number) => x + (Math.min(Math.max(m, 0), end) / end) * width;
  d.fill(x, y, width, 12, INK.cell);
  if (hi > lo) d.fill(at(lo), y, at(hi) - at(lo), 12, INK.band);
  for (let i = 0; i <= 6; i++) {
    const m = (i * reach) / 5;
    d.line([at(m), y + 12, at(m), y + 20], INK.line, WEIGHT.hair);
    const align = i === 0 ? "left" : i === 6 ? "right" : "center";
    d.text(m.toFixed(0), at(m), y + 45, { cap: MAIN.text, color: INK.dim, align });
  }
  const p = at(metres);
  const held = metres >= lo && metres <= hi;
  d.solid([p, y + 4, p + 9, y - 12, p - 9, y - 12], held ? INK.nominal : INK.ink);
}
