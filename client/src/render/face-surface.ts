import * as THREE from "three";

import { FACE_CELL, FACE_GRID } from "../game/drone-path";
import type { HarvestSite } from "../net/protocol/HarvestSite";

/** Where a face is on its rock, in the rock's own (unturned) frame. */
export type FacePlace = Pick<HarvestSite, "at" | "right" | "up">;

/** Surface further than this from the face's plane is another part of the rock, m. */
const DEPTH = 14;

/**
 * How far a rock's surface, as drawn, stands out of a face's plane under each
 * cell of its grid, m, row by row (row 0 at the top). `geometry` is the rock's
 * shape and `scale` its metres per unit. A cell past the rock's edge gets 0.
 */
export function faceHeights(
  geometry: THREE.BufferGeometry,
  scale: number,
  face: FacePlace,
): Float32Array {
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

  const heights = new Float32Array(FACE_GRID ** 2).fill(-Infinity);
  const middle = (FACE_GRID - 1) / 2;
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
    // Which cells' middles the triangle could cover.
    const left = Math.max(Math.ceil(Math.min(ax, bx, cx) / FACE_CELL + middle), 0);
    const far = Math.min(Math.floor(Math.max(ax, bx, cx) / FACE_CELL + middle), FACE_GRID - 1);
    const low = Math.max(Math.ceil(Math.min(ay, by, cy) / FACE_CELL + middle), 0);
    const high = Math.min(Math.floor(Math.max(ay, by, cy) / FACE_CELL + middle), FACE_GRID - 1);
    if (left > far || low > high) continue;
    const area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
    if (Math.abs(area) < 1e-9) continue;
    for (let j = low; j <= high; j++) {
      for (let i = left; i <= far; i++) {
        const [x, y] = [(i - middle) * FACE_CELL, (j - middle) * FACE_CELL];
        const wb = ((x - ax) * (cy - ay) - (cx - ax) * (y - ay)) / area;
        const wc = ((bx - ax) * (y - ay) - (x - ax) * (by - ay)) / area;
        if (wb < -1e-6 || wc < -1e-6 || wb + wc > 1 + 1e-6) continue;
        const z = flat[a + 2]! * (1 - wb - wc) + flat[b + 2]! * wb + flat[c + 2]! * wc;
        const cell = (FACE_GRID - 1 - j) * FACE_GRID + i;
        if (Math.abs(z) < DEPTH && z > heights[cell]!) heights[cell] = z;
      }
    }
  }
  return heights.map((z) => (Number.isFinite(z) ? z : 0));
}
