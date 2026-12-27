import { describe, expect, it } from "vite-plus/test";

import { INK } from "./ink";
import {
  type Box,
  CLEAR_RADIUS,
  clearOfReadouts,
  CRAZE_TEXT,
  KERF_HALF,
  KERF_TEXT,
  NUMBERS,
  SCALE,
  SCALE_TEXT,
  VISOR_RADIUS,
  visorAngle,
  visorScale,
  warningRise,
  WARNINGS,
} from "./visor-layout";

const BOXES: Box[] = [
  NUMBERS.left,
  NUMBERS.right,
  ...WARNINGS,
  SCALE,
  SCALE_TEXT,
  CRAZE_TEXT,
  KERF_TEXT,
  { x: -KERF_HALF, y: -KERF_HALF, width: 2 * KERF_HALF, height: 2 * KERF_HALF },
];
/** Vertical field of view of a window with the game's 100° across, in degrees. */
const fov = (width: number, height: number) =>
  (2 * Math.atan((Math.tan((50 * Math.PI) / 180) * height) / width) * 180) / Math.PI;
const WINDOWS = [
  [3840, 2160],
  [2560, 1080],
  [1920, 1080],
  [1600, 900],
  [1280, 720],
] as const;

describe("the windscreen's layout", () => {
  it("keeps every readout within 12° of the line of sight in every window", () => {
    for (const box of BOXES) {
      for (const x of [box.x, box.x + box.width]) {
        for (const y of [box.y, box.y + box.height]) {
          expect(Math.hypot(x, y), JSON.stringify(box)).toBeLessThanOrEqual(VISOR_RADIUS);
        }
      }
    }
    for (const [w, h] of WINDOWS) {
      expect(visorAngle(VISOR_RADIUS, h, fov(w, h)), `${w}×${h}`).toBeLessThanOrEqual(12);
    }
  });

  it("lifts the warnings clear of a screen in the middle of the view", () => {
    // Main's and the Camera screen's top edges are at most 6.6° above their middles.
    for (const [w, h] of WINDOWS) {
      const rise = warningRise(h, fov(w, h));
      const lowest = -WARNINGS[0]!.y - WARNINGS[0]!.height + rise;
      expect(visorAngle(lowest, h, fov(w, h)), `${w}×${h}`).toBeGreaterThan(6.6);
      expect(visorAngle(rise - WARNINGS.at(-1)!.y, h, fov(w, h))).toBeCloseTo(12);
    }
  });

  it("leaves the middle of the view clear", () => {
    for (const { x, y, width, height } of BOXES.slice(0, -1)) {
      const nearest = Math.hypot(Math.max(x, -(x + width), 0), Math.max(y, -(y + height), 0));
      expect(nearest).toBeGreaterThanOrEqual(CLEAR_RADIUS);
    }
    expect(KERF_HALF).toBeGreaterThanOrEqual(CLEAR_RADIUS);
  });

  it("keeps the readouts apart", () => {
    const apart = (a: Box, b: Box) =>
      a.x + a.width <= b.x ||
      b.x + b.width <= a.x ||
      a.y + a.height <= b.y ||
      b.y + b.height <= a.y;
    // The docking scale, the kerf and the line about an ice face never show together.
    for (const set of [
      [NUMBERS.left, NUMBERS.right, ...WARNINGS, SCALE, SCALE_TEXT],
      [NUMBERS.left, NUMBERS.right, ...WARNINGS, KERF_TEXT, BOXES.at(-1)!],
      [NUMBERS.left, NUMBERS.right, ...WARNINGS, CRAZE_TEXT],
    ]) {
      set.forEach((a, i) => set.slice(i + 1).forEach((b) => expect(apart(a, b)).toBe(true)));
    }
  });

  it("keeps the numbers, and what an ice face gives, at eleven pixels or more", () => {
    for (const [w, h] of WINDOWS) {
      const scale = visorScale(h, fov(w, h));
      expect(20 * scale).toBeGreaterThan(11);
      expect(CRAZE_TEXT.height * scale).toBeGreaterThan(11);
    }
  });

  it("moves a mark's words from behind the numbers to under them", () => {
    const { right } = NUMBERS;
    // Right under the crosshair, and out to one side, words stay where they are.
    expect(clearOfReadouts(0, 20, 100, 16)).toBe(20);
    expect(clearOfReadouts(400, 0, 100, 16)).toBe(0);
    const under = clearOfReadouts(100, -10, 100, 16);
    expect(under).toBeGreaterThan(right.y + right.height);
    expect(under + 16).toBeLessThan(SCALE.y);
    // Words behind the docking scale clear its own words too.
    expect(clearOfReadouts(20, 90, 100, 16)).toBeGreaterThan(SCALE_TEXT.y + SCALE_TEXT.height);
    // Words over the kerf's outline, or its own words, go under both.
    for (const top of [35, 45, 65]) {
      const below = clearOfReadouts(37, top, 100, 16, true);
      expect(below, `from ${top}`).toBeGreaterThan(KERF_TEXT.y + KERF_TEXT.height);
    }
  });

  it("keeps small letters at eight pixels or more", () => {
    for (const [w, h] of WINDOWS) expect(10 * visorScale(h, fov(w, h))).toBeGreaterThan(7.5);
  });
});

/** WCAG relative luminance of a colour in 0–255 components. */
function luminance(rgb: readonly number[]): number {
  const [r, g, b] = rgb.map((v) => {
    const s = v / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}
const hex = (color: string) => [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));

describe("the readouts' dark edge", () => {
  // As drawn at the belt: the sky, a sunlit rock's brightest side and the ringed giant's brightest ring.
  const BEHIND = { sky: [1, 2, 7], rock: [150, 146, 138], ring: [236, 222, 198] };
  it("gives every colour 4.5:1 against whatever is behind", () => {
    for (const [name, behind] of Object.entries(BEHIND)) {
      const edge = behind.map((v, i) => v * (1 - 0.78) + [4, 7, 10][i]! * 0.78);
      for (const color of [INK.ink, INK.nominal, INK.caution, INK.accent]) {
        const [a, b] = [luminance(hex(color)), luminance(edge)];
        expect((a + 0.05) / (b + 0.05), `${color} over ${name}`).toBeGreaterThan(4.5);
      }
    }
  });
});
