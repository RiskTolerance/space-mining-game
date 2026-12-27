import * as THREE from "three";

import { FACE_CELL, FACE_GRID } from "../game/drone-path";
import type { FacePlace, FaceSurface } from "./face-surface";
import { mulberry32 } from "./noise";
import { rockGeometry } from "./rock-geometry";

/** Lumps of ice lying on each loose cell. */
const PER_CELL = 3;
const LUMPS = FACE_GRID ** 2 * PER_CELL;
/** How big a lump is, m across. */
const LUMP = [1.3, 3.1] as const;
/** Lumps are drawn with fewer faces from further than this, m, and cast no shadows. */
const FAR = 220;

/** The near and far shape of a lump, shared by every face. */
let shapes: { near: THREE.BufferGeometry; far: THREE.BufferGeometry } | null = null;

/**
 * Broken ice: far brighter and glossier than a rock's weathered crust, so a
 * cracked face stands out from an untouched one. Every face shares it.
 */
const material = new THREE.MeshStandardMaterial({
  name: "loose-ice",
  roughness: 0.32,
  flatShading: true,
});
const CLEAN = new THREE.Color(0.36, 0.45, 0.53);
const DIRTY = new THREE.Color(0.1, 0.11, 0.125);

/** A lump as laid out for one face, before the face loses any ice. */
export interface Lump {
  cell: number;
  matrix: THREE.Matrix4;
  color: THREE.Color;
  /** Lumps go in this order, lowest first, as the drones take the ice. */
  order: number;
}

/**
 * The broken ice lying on one face, in the rock's own frame. While the cutter
 * crazes the face, ice shows on each cell that has come loose; once the face
 * is cracked, the heap shrinks as the drones carry it off.
 */
export class LooseIce {
  /** Takes the rock's position and turn. */
  readonly root = new THREE.Group();

  private readonly mesh: THREE.InstancedMesh;
  private readonly lumps: Lump[];
  /** What the mesh shows: these cells, and the lumps on them but for the first `gone`. */
  private cells: readonly number[] = [];
  private loose: readonly Lump[] = [];
  private gone = 0;

  /** Lays the lumps on `surface`, the rock under the face; `seed` picks the lumps. */
  constructor(face: FacePlace, surface: FaceSurface, seed: number) {
    shapes ??= { near: rockGeometry(4021, 2), far: rockGeometry(4021, 0) };
    this.mesh = new THREE.InstancedMesh(shapes.near, material, LUMPS);
    this.mesh.count = 0;
    this.mesh.receiveShadow = true;
    this.root.add(this.mesh);
    this.lumps = layOut(face, surface, mulberry32(seed * 2654435761));
  }

  /**
   * Shows ice on the loose `cells` (a byte a row, the lowest bit leftmost),
   * down to the `share` of it (0–1) that is still there.
   */
  show(cells: readonly number[], share: number): void {
    // This runs every frame, and nearly always with nothing new to show.
    const fresh = cells.length !== this.cells.length || cells.some((c, i) => c !== this.cells[i]);
    if (fresh) {
      this.cells = cells;
      this.loose = this.lumps.filter(
        ({ cell }) => ((cells[Math.floor(cell / FACE_GRID)] ?? 0) >> (cell % FACE_GRID)) & 1,
      );
    }
    const gone = Math.round(this.loose.length * (1 - Math.min(Math.max(share, 0), 1)));
    if (!fresh && gone === this.gone) return;
    this.gone = gone;
    const left = this.loose.slice(gone);
    left.forEach((lump, i) => {
      this.mesh.setMatrixAt(i, lump.matrix);
      this.mesh.setColorAt(i, lump.color);
    });
    this.mesh.count = left.length;
    this.mesh.visible = left.length > 0;
    this.mesh.instanceMatrix.needsUpdate = true;
    if (this.mesh.instanceColor) this.mesh.instanceColor.needsUpdate = true;
    this.mesh.computeBoundingSphere();
  }

  /** Stands the ice on its rock, drawn for a viewer `range` metres away. */
  place(position: THREE.Vector3, turn: THREE.Quaternion, range: number): void {
    this.root.position.copy(position);
    this.root.quaternion.copy(turn);
    this.mesh.geometry = range < FAR ? shapes!.near : shapes!.far;
    this.mesh.castShadow = range < FAR;
  }

  dispose(): void {
    this.mesh.dispose();
  }
}

/**
 * Every lump a wholly loose face would have, in the order the ice goes. A lump
 * lies on the rock itself, so none lies where the grid reaches past its edge.
 */
export function layOut(face: FacePlace, surface: FaceSurface, random: () => number): Lump[] {
  const right = new THREE.Vector3().fromArray(face.right);
  const up = new THREE.Vector3().fromArray(face.up);
  const out = new THREE.Vector3().crossVectors(right, up);
  const middle = (FACE_GRID - 1) / 2;
  const at = new THREE.Vector3();
  const size = new THREE.Vector3();
  const turn = new THREE.Quaternion();
  const lumps: Lump[] = [];
  for (let cell = 0; cell < FACE_GRID ** 2; cell++) {
    const [row, column] = [Math.floor(cell / FACE_GRID), cell % FACE_GRID];
    for (let n = 0; n < PER_CELL; n++) {
      const x = (column - middle + (random() - 0.5) * 1.1) * FACE_CELL;
      const y = (middle - row + (random() - 0.5) * 1.1) * FACE_CELL;
      const across = LUMP[0] + (LUMP[1] - LUMP[0]) * random() ** 2;
      size.set(across, across * (0.6 + 0.4 * random()), across * (0.5 + 0.4 * random()));
      size.multiplyScalar(0.5);
      const height = surface.under(x, y);
      at.fromArray(face.at)
        .addScaledVector(right, x)
        .addScaledVector(up, y)
        .addScaledVector(out, (height ?? 0) + across * (0.05 + 0.1 * random()));
      turn.setFromEuler(
        new THREE.Euler(random() * Math.PI, random() * Math.PI, random() * Math.PI),
      );
      const clean = random() > 0.22;
      const tone = 0.75 + 0.5 * random();
      // Roughly from the edges in, so the heap draws together as it shrinks.
      const order = random() - 0.6 * (Math.hypot(x, y) / (FACE_GRID * FACE_CELL * 0.7));
      if (height === null) continue;
      lumps.push({
        cell,
        matrix: new THREE.Matrix4().compose(at, turn, size),
        color: (clean ? CLEAN : DIRTY).clone().multiplyScalar(tone),
        order,
      });
    }
  }
  return lumps.sort((a, b) => a.order - b.order);
}
