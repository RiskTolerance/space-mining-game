import { type Align, type Drawing, INK, WEIGHT } from "../ink";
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

export interface FigureText {
  label: string;
  value: string;
  unit?: string;
  foot?: string;
  tone?: Tone;
}

/** A number under its label, with a line of small print under the number. */
export function figure(
  d: Drawing,
  { label, value, unit = "", foot = "", tone = "ink" }: FigureText,
  x: number,
  y: number,
  { align = "left", cap = 34, width = 190 }: { align?: Align; cap?: number; width?: number } = {},
): void {
  d.text(label, x, y + 15, { cap: 15, color: INK.dim, align, maxWidth: width });
  d.number(value, unit, x, y + 27 + cap, { cap, align });
  if (!foot) return;
  const mark = tone === "caution" ? 18 : 0;
  const at = y + 27 + cap + 24;
  const style = { cap: 14, color: TONES[tone], align, maxWidth: width - mark } as const;
  const drawn = d.text(foot, align === "left" ? x + mark : x, at, style);
  if (mark) d.diamond(align === "left" ? x + 7 : x - drawn - 11, at - 7, 6, TONES.caution);
}

/** A side page's heading, with a word on the right. */
export function heading(d: Drawing, title: string, note = "", color: string = INK.dim): void {
  d.text(title, MARGIN - 4, 34, { cap: 19, font: "title", spacing: 1.6 });
  d.text(note, d.width - MARGIN + 4, 34, { cap: 14, color, align: "right", maxWidth: d.width / 2 });
  d.line([MARGIN - 4, 47, d.width - MARGIN + 4, 47], INK.line, WEIGHT.hair);
}

/** A bar on a log scale with the band to hold the value in, and the numbers in words. */
export function gauge(
  d: Drawing,
  g: { label: string; text: string; bandText: string; share: number; band: [number, number] },
  x: number,
  y: number,
  width: number,
): void {
  const inside = g.share >= g.band[0] && g.share <= g.band[1];
  d.text(g.label, x, y + 14, { cap: 14, color: INK.dim });
  d.text(g.text, x + width, y + 14, { cap: 17, font: "number", align: "right" });
  d.fill(x, y + 28, width, 12, INK.cell);
  const from = x + g.band[0] * width;
  const span = (g.band[1] - g.band[0]) * width;
  d.fill(from, y + 28, span, 12, INK.band);
  d.line([from, y + 22, from, y + 46], INK.nominal, WEIGHT.thin);
  d.line([from + span, y + 22, from + span, y + 46], INK.nominal, WEIGHT.thin);
  const at = x + Math.min(Math.max(g.share, 0), 1) * width;
  d.fill(at - 3, y + 20, 6, 28, inside ? INK.ink : INK.caution);
  d.text(g.bandText, x, y + 63, { cap: 13, color: INK.dim, maxWidth: width });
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
    d.text(m.toFixed(0), at(m), y + 38, { cap: 13, color: INK.dim, align });
  }
  const p = at(metres);
  const held = metres >= lo && metres <= hi;
  d.solid([p, y + 4, p + 9, y - 12, p - 9, y - 12], held ? INK.nominal : INK.ink);
}
