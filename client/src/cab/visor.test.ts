import { describe, expect, it } from "vite-plus/test";

import { Ink } from "./ink";
import { type Readout, readoutsOf } from "./readouts";
import { BLOCK, cab, CRAZE, inbound, rock, SCAN, situation, type TugLike } from "./testing";
import { draw } from "./visor";
import { type Box, NUMBERS, VISOR_HALF } from "./visor-layout";

/** A place on the canvas that text was written, in the visor's units round the crosshair. */
interface Written {
  text: string;
  left: number;
  right: number;
}

/**
 * A canvas that remembers where text goes. A character is 0.88 of its
 * capitals' height wide, about what the cab's typefaces come to.
 */
function paper() {
  const written: Written[] = [];
  let at = { x: 0, wide: 1 };
  const kept: (typeof at)[] = [];
  const ctx = {
    font: "",
    letterSpacing: "0px",
    // Capitals are 0.7 of the size of the type.
    size: () => Number(/([\d.]+)px/.exec(ctx.font)?.[1] ?? 0),
    measureText: (body: string) => ({
      width: body.length * (0.88 * 0.7 * ctx.size() + parseFloat(ctx.letterSpacing)),
      actualBoundingBoxAscent: 0.7 * ctx.size(),
    }),
    setTransform: () => (at = { x: 0, wide: 1 }),
    save: () => kept.push({ ...at }),
    restore: () => (at = kept.pop()!),
    translate: (x: number) => (at = { ...at, x: at.x + x * at.wide }),
    scale: (x: number) => (at = { ...at, wide: at.wide * x }),
    fillText: (text: string, x: number) => {
      const left = at.x + x * at.wide - VISOR_HALF;
      const right = left + ctx.measureText(text).width * at.wide;
      written.push({ text, left, right });
    },
  };
  const canvas = new Proxy(ctx, {
    get: (known, name) => (name in known ? known[name as keyof typeof known] : () => undefined),
    set: (known, name, value) => Object.assign(known, { [name]: value }) === known,
  });
  return { ctx: canvas as unknown as CanvasRenderingContext2D, written };
}

/** What the windscreen writes about `like`, with the readouts by the crosshair. */
function writtenFor(like: TugLike) {
  const { ctx, written } = paper();
  const readouts = readoutsOf(cab(like));
  const side = 2 * VISOR_HALF;
  draw(new Ink(ctx, side, side, 1), readouts, { left: false, right: false, under: false });
  return { written, readouts };
}

const flying = (speed: number): TugLike["s"] => {
  const { ownShip } = situation();
  ownShip!.velocity.set(0, 0, -speed);
  return { ownShip };
};

/** Each readout by the crosshair with as wide a figure as the game gives it. */
const WIDEST: Record<string, TugLike> = {
  "a fast spin": { cutting: { mode: "despin", spin: 1.54, spinAfterPulse: 1.42 } },
  "the fastest spin": { cutting: { mode: "despin", spin: 12.34, standoff: 88 } },
  "full power": { cutting: { mode: "kerf", firing: true, power: 10, standoff: 100 } },
  "a kilowatt beam": { cutting: { mode: "kerf", firing: true, power: 0.999, standoff: 9.9 } },
  "a loose face": { cutting: { mode: "crazing", progress: 1, craze: CRAZE, standoff: 100 } },
  "a fast drift": { ship: { catch: { ...BLOCK, relativeSpeed: 9.99, distance: 39.9 } } },
  "a rush out of the belt": { s: flying(120), target: rock(12_300) },
  "a rock over a kilometre off": { s: flying(9.9), target: rock(1240) },
  "a rush into the bay": { s: { load: 40, ...inbound(0, 290, 19.9) } },
  "the scan's rock far off": { seat: "cutter", s: { scan: SCAN }, scanned: rock(1240) },
};

describe("the windscreen's numbers", () => {
  for (const [scene, like] of Object.entries(WIDEST)) {
    it(`fit beside the crosshair whole, with ${scene}`, () => {
      const { written, readouts } = writtenFor(like);
      const both: [Readout | null, Box][] = [
        [readouts.left, NUMBERS.left],
        [readouts.right, NUMBERS.right],
      ];
      expect(both.some(([readout]) => readout !== null)).toBe(true);
      for (const [readout, box] of both) {
        if (!readout) continue;
        for (const part of [readout.value, readout.unit].filter((text) => text !== "")) {
          const inBox = written.filter(({ text, left }) => text === part && left < 0 === box.x < 0);
          expect(inBox, part).toHaveLength(1);
          const [{ left, right }] = inBox as [Written];
          expect(left, part).toBeGreaterThanOrEqual(box.x - 0.01);
          expect(right, part).toBeLessThanOrEqual(box.x + box.width + 0.01);
        }
      }
    });
  }
});
