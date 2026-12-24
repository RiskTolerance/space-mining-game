import { describe, expect, it } from "vite-plus/test";

import type { Vec3 } from "../net/protocol/Vec3";
import { DECK_TOP, type DeckBox, PADS, type Point, restingPlace, strapOver } from "./deck";

/** Half the size of a block as it lies: longest across the tug, shortest up (rocks.rs `block_half_extents`). */
function lying(tonnes: number, density: number): Vec3 {
  const k = Math.cbrt(tonnes / density / (8 * 0.75 * 0.55));
  return [k, 0.55 * k, 0.75 * k];
}
const ICE = 0.92;
const IRON = 7.9;

function load(sizes: Vec3[]): DeckBox[] {
  const aboard: DeckBox[] = [];
  for (const half of sizes) aboard.push({ half, centre: restingPlace(half, aboard) });
  return aboard;
}

/** How deep two boxes overlap, m; 0 or less if they're apart. */
const overlap = (a: DeckBox, b: DeckBox) =>
  Math.min(
    ...[0, 1, 2].map((k) => a.half[k]! + b.half[k]! - Math.abs(a.centre[k]! - b.centre[k]!)),
  );

describe("restingPlace", () => {
  it("lays the first two blocks on the pads, aft first", () => {
    const [first, second] = load([lying(20, ICE), lying(20, IRON)]);
    expect([first!.centre[0], first!.centre[2]]).toEqual([PADS[0].x, PADS[0].z]);
    expect([second!.centre[0], second!.centre[2]]).toEqual([PADS[1].x, PADS[1].z]);
    expect(first!.centre[1] - first!.half[1]).toBeCloseTo(DECK_TOP);
  });

  it("keeps two of the biggest blocks a face yields on the deck, apart", () => {
    const [a, b] = load([lying(35, ICE), lying(25, ICE)]);
    expect(overlap(a!, b!)).toBeLessThan(0.15);
    for (const { centre, half } of [a!, b!]) {
      expect(centre[0] - half[0]).toBeGreaterThanOrEqual(-2.16);
      expect(centre[1] - half[1]).toBeCloseTo(DECK_TOP);
    }
  });

  it("stacks what doesn't fit on the deck, never one block inside another", () => {
    const holds = [
      Array.from({ length: 4 }, () => lying(15, ICE)),
      Array.from({ length: 4 }, () => lying(15, IRON)),
      [lying(25, ICE), lying(15, IRON), lying(18, ICE), lying(2, IRON)],
      Array.from({ length: 12 }, () => lying(5, ICE)),
    ];
    for (const hold of holds) {
      const aboard = load(hold);
      for (const [i, a] of aboard.entries()) {
        expect(a.centre[1] - a.half[1]).toBeGreaterThanOrEqual(DECK_TOP - 1e-9);
        for (const b of aboard.slice(0, i)) {
          expect(overlap(a, b)).toBeLessThan(0.13 + 0.24 * Math.min(a.half[1], b.half[1]));
        }
      }
      // No higher than the tug's own radiators, or thereabouts.
      expect(Math.max(...aboard.map((b) => b.centre[1] + b.half[1]))).toBeLessThan(4.2);
    }
  });

  it("puts small metal blocks beside each other before stacking them", () => {
    const aboard = load(Array.from({ length: 4 }, () => lying(15, IRON)));
    for (const { centre, half } of aboard) expect(centre[1] - half[1]).toBeCloseTo(DECK_TOP);
  });
});

describe("strapOver", () => {
  it("runs over the block from socket to socket, touching only its outside", () => {
    const block: Point[] = [];
    for (let i = 0; i < 40; i++) {
      const angle = (i / 40) * 2 * Math.PI;
      block.push([1.5 * Math.cos(angle), 0.1 + 1.2 * Math.sin(angle)]);
    }
    const line = strapOver([...block, [0, 0]])!;
    expect(line[0]).toEqual([-2.16, -1.15]);
    expect(line.at(-1)).toEqual([2.16, -1.15]);
    expect(Math.max(...line.map(([, y]) => y))).toBeCloseTo(1.3);
    expect(line).not.toContainEqual([0, 0]);
    for (const [i, [x]] of line.entries()) if (i > 0) expect(x).toBeGreaterThan(line[i - 1]![0]);
  });

  it("wraps a block wider than the sockets, and needs a block at all", () => {
    const line = strapOver([
      [-2.5, -0.5],
      [2.5, -0.5],
      [0, 1],
    ])!;
    expect(line.map(([x]) => x)).toEqual([-2.16, -2.5, 0, 2.5, 2.16]);
    expect(strapOver([])).toBeNull();
  });
});
