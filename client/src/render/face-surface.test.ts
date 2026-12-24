import * as THREE from "three";
import { describe, expect, it } from "vite-plus/test";

import { faceHeights } from "./face-surface";

describe("the surface under a face", () => {
  it("is read off the rock as drawn, cell by cell", () => {
    // A ball 40 m in radius, with the face against its +X side.
    const ball = new THREE.IcosahedronGeometry(1, 24);
    const heights = faceHeights(ball, 40, { at: [40, 0, 0], right: [0, 0, -1], up: [0, 1, 0] });
    expect(heights).toHaveLength(64);
    heights.forEach((z, i) => {
      const [x, y] = [((i % 8) - 3.5) * 2.5, (3.5 - Math.floor(i / 8)) * 2.5];
      expect(z).toBeCloseTo(Math.sqrt(1600 - x * x - y * y) - 40, 1);
    });
  });

  it("gives rows from the top and columns from the left", () => {
    // A slope that rises to the right and, less, toward the top.
    const slope = new THREE.BufferGeometry();
    const z = (x: number, y: number) => 0.2 * x + 0.1 * y;
    const corner = (x: number, y: number) => [x, y, z(x, y)];
    slope.setAttribute(
      "position",
      new THREE.Float32BufferAttribute(
        [corner(-60, -60), corner(60, -60), corner(0, 90)].flat(),
        3,
      ),
    );
    const heights = faceHeights(slope, 1, { at: [0, 0, 0], right: [1, 0, 0], up: [0, 1, 0] });
    expect(heights[0]).toBeCloseTo(z(-8.75, 8.75), 4);
    expect(heights[7]).toBeCloseTo(z(8.75, 8.75), 4);
    expect(heights[56]).toBeCloseTo(z(-8.75, -8.75), 4);
  });

  it("is level past the rock's edge", () => {
    const small = new THREE.IcosahedronGeometry(1, 8);
    const heights = faceHeights(small, 5, { at: [5, 0, 0], right: [0, 0, -1], up: [0, 1, 0] });
    expect(heights[0]).toBe(0);
    expect(heights[27]).toBeLessThan(0);
  });
});
