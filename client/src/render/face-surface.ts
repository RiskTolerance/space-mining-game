import * as THREE from "three";

import { FACE_CELL, FACE_GRID } from "../game/drone-path";
import type { HarvestSite } from "../net/protocol/HarvestSite";

/** Where a face is on its rock, in the rock's own (unturned) frame. */
export type FacePlace = Pick<HarvestSite, "at" | "right" | "up">;

/** Surface further than this from the face's plane is another part of the rock, m. */
const DEPTH = 14;

/** The surface is read at this many points across each cell, and the grid reaches a cell past its edge. */
const FINE = 4;
const POINTS = (FACE_GRID + 2) * FINE;
const STEP = FACE_CELL / FINE;

/** How far a rock's surface, as drawn, stands out of a face's plane, m. */
export interface FaceSurface {
  /**
   * Under the middle of each cell of the grid, row by row (row 0 at the top).
   * A cell past the rock's edge gets the lowest height found under the face,
   * so that whatever lies on the grid folds back over the edge.
   */
  cells: Float32Array;
  /** Under the point `x` along the face's rows and `y` up its columns from its middle, m. Null past the rock's edge. */
  under(x: number, y: number): number | null;
}

/** Reads the surface under `face`. `geometry` is the rock's shape and `scale` its metres per unit. */
export function faceSurface(
  geometry: THREE.BufferGeometry,
  scale: number,
  face: FacePlace,
): FaceSurface {
  const right = new THREE.Vector3().fromArray(face.right);
  const up = new THREE.Vector3().fromArray(face.up);
  const toFace = new THREE.Matrix4()
    .makeBasis(right, up, new THREE.Vector3().crossVectors(right, up))
    .setPosition(...face.at)
    .invert()
    .scale(new THREE.Vector3(scale, scale, scale));

  const at = geometry.getAttribute("position") as THREE.BufferAttribute;
  const flat = new Float32Array(at.count * 3);
  const v = new THREE.Vector3();
  for (let i = 0; i < at.count; i++)
    v.fromBufferAttribute(at, i)
      .applyMatrix4(toFace)
      .toArray(flat, i * 3);

  // Row 0 is the lowest here, as y runs up.
  const heights = new Float32Array(POINTS ** 2).fill(-Infinity);
  const middle = (POINTS - 1) / 2;
  const index = geometry.getIndex();
  const corners = index ? index.count : at.count;
  for (let t = 0; t < corners; t += 3) {
    const [a, b, c] = [t, t + 1, t + 2].map((i) => (index ? index.getX(i) : i) * 3) as [
      number,
      number,
      number,
    ];
    const [ax, ay, bx, by, cx, cy] = [
      flat[a]!,
      flat[a + 1]!,
      flat[b]!,
      flat[b + 1]!,
      flat[c]!,
      flat[c + 1]!,
    ];
    // Which points the triangle could cover.
    const left = Math.max(Math.ceil(Math.min(ax, bx, cx) / STEP + middle), 0);
    const far = Math.min(Math.floor(Math.max(ax, bx, cx) / STEP + middle), POINTS - 1);
    const low = Math.max(Math.ceil(Math.min(ay, by, cy) / STEP + middle), 0);
    const high = Math.min(Math.floor(Math.max(ay, by, cy) / STEP + middle), POINTS - 1);
    if (left > far || low > high) continue;
    const area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
    if (Math.abs(area) < 1e-9) continue;
    for (let j = low; j <= high; j++) {
      for (let i = left; i <= far; i++) {
        const [x, y] = [(i - middle) * STEP, (j - middle) * STEP];
        const wb = ((x - ax) * (cy - ay) - (cx - ax) * (y - ay)) / area;
        const wc = ((bx - ax) * (y - ay) - (x - ax) * (by - ay)) / area;
        if (wb < -1e-6 || wc < -1e-6 || wb + wc > 1 + 1e-6) continue;
        const z = flat[a + 2]! * (1 - wb - wc) + flat[b + 2]! * wb + flat[c + 2]! * wc;
        const point = j * POINTS + i;
        if (Math.abs(z) < DEPTH && z > heights[point]!) heights[point] = z;
      }
    }
  }

  const under = (x: number, y: number): number | null => {
    const [i, j] = [x / STEP + middle, y / STEP + middle];
    if (i < 0 || j < 0 || i > POINTS - 1 || j > POINTS - 1) return null;
    const [i0, j0] = [Math.min(Math.floor(i), POINTS - 2), Math.min(Math.floor(j), POINTS - 2)];
    const [u, v] = [i - i0, j - j0];
    const at = (di: number, dj: number) => heights[(j0 + dj) * POINTS + i0 + di]!;
    const z =
      (at(0, 0) * (1 - u) + at(1, 0) * u) * (1 - v) + (at(0, 1) * (1 - u) + at(1, 1) * u) * v;
    return Number.isFinite(z) ? z : null;
  };
  const half = (FACE_GRID - 1) / 2;
  const cells = Array.from({ length: FACE_GRID ** 2 }, (_, cell) =>
    under(
      ((cell % FACE_GRID) - half) * FACE_CELL,
      (half - Math.floor(cell / FACE_GRID)) * FACE_CELL,
    ),
  );
  const lowest = cells.reduce<number>((low, z) => Math.min(low, z ?? 0), 0);
  return { cells: Float32Array.from(cells, (z) => z ?? lowest), under };
}
