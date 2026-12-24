import * as THREE from "three";
import { describe, expect, it } from "vite-plus/test";

import { type FacePlace, faceSurface } from "./face-surface";
import { layOut } from "./loose-ice";
import { mulberry32 } from "./noise";

describe("the surface under a face", () => {
  it("is read off the rock as drawn, cell by cell", () => {
    // A ball 40 m in radius, with the face against its +X side.
    const ball = new THREE.IcosahedronGeometry(1, 24);
    const face = { at: [40, 0, 0], right: [0, 0, -1], up: [0, 1, 0] } satisfies FacePlace;
    const heights = faceSurface(ball, 40, face).cells;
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
    const surface = faceSurface(slope, 1, {
      at: [0, 0, 0],
      right: [1, 0, 0],
      up: [0, 1, 0],
    });
    expect(surface.under(3.3, -7.1)).toBeCloseTo(z(3.3, -7.1), 4);
    expect(surface.cells[0]).toBeCloseTo(z(-8.75, 8.75), 4);
    expect(surface.cells[7]).toBeCloseTo(z(8.75, 8.75), 4);
    expect(surface.cells[56]).toBeCloseTo(z(-8.75, -8.75), 4);
  });

  it("folds the grid back past the rock's edge, and lays no ice there", () => {
    // A ball far smaller than the 20 m face.
    const small = new THREE.IcosahedronGeometry(1, 8);
    const face = { at: [7, 0, 0], right: [0, 0, -1], up: [0, 1, 0] } satisfies FacePlace;
    const surface = faceSurface(small, 7, face);
    expect(surface.under(8, 8)).toBeNull();
    expect(surface.cells[0]).toBe(Math.min(...surface.cells));
    expect(surface.cells[0]).toBeLessThan(-1);

    const lumps = layOut(face, surface, mulberry32(3));
    expect(lumps.length).toBeGreaterThan(40);
    for (const { matrix } of lumps) {
      const fromMiddle = new THREE.Vector3().setFromMatrixPosition(matrix).length();
      // Out of the ball by no more than part of a lump, even where it falls away.
      expect(fromMiddle).toBeLessThan(7.6);
      expect(fromMiddle).toBeGreaterThan(6.6);
    }
  });
});
