import * as THREE from "three";

import { FACE_GRID } from "../game/drone-path";
import type { CrazeState } from "../net/protocol/CrazeState";
import type { FacePlace } from "./face-surface";

/** The grid hangs this far off the ice, m, over the smaller bumps. */
const LIFT = 0.5;

const vertex = /* glsl */ `
  attribute vec4 aCell; // heat (1 is where a pocket bursts), loose, pocket, under the beam
  varying vec2 vUv;
  varying vec4 vCell;
  void main() {
    vUv = uv;
    vCell = aCell;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

const fragment = /* glsl */ `
  varying vec2 vUv;
  varying vec4 vCell;
  void main() {
    vec2 edge = min(vUv, 1.0 - vUv);
    float width = fwidth(vUv.x) * 1.5;
    float line = 1.0 - smoothstep(0.03, 0.03 + width, min(edge.x, edge.y));
    float frame = 1.0 - smoothstep(0.1, 0.1 + width, min(edge.x, edge.y));
    float heat = clamp(vCell.x, 0.0, 1.0);
    vec3 warm = mix(vec3(0.55, 0.14, 0.03), vec3(1.0, 0.62, 0.3), heat);
    vec3 color = warm * heat * 0.4 * (1.0 - vCell.y);
    color += vec3(0.3, 0.55, 0.7) * line * mix(0.35, 0.08, vCell.y);
    // A diamond marks a pocket of gas, which brightens as it nears bursting.
    float diamond = 1.0 - smoothstep(0.13, 0.13 + width, abs(vUv.x - 0.5) + abs(vUv.y - 0.5));
    color += vec3(1.0, 0.65, 0.1) * diamond * vCell.z * (0.45 + heat) * (1.0 - vCell.y);
    color += vec3(1.0, 0.75, 0.5) * frame * vCell.w * 0.8;
    gl_FragColor = vec4(color, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

/**
 * The cutter's grid over the ice face being crazed: how warm each cell is,
 * where the gas pockets are, and the cell under the beam. Cells that have come
 * loose fade out and leave the broken ice to show.
 */
export class CrazeGrid {
  /** Takes the rock's position and turn. */
  readonly mesh: THREE.Mesh;
  private readonly cells: THREE.BufferAttribute;

  constructor() {
    const count = FACE_GRID ** 2 * 4;
    const geometry = new THREE.BufferGeometry();
    const uv = new Float32Array(count * 2);
    const index: number[] = [];
    for (let cell = 0; cell < FACE_GRID ** 2; cell++) {
      uv.set([0, 1, 1, 1, 0, 0, 1, 0], cell * 8);
      const v = cell * 4;
      index.push(v, v + 2, v + 1, v + 1, v + 2, v + 3);
    }
    this.cells = new THREE.BufferAttribute(new Float32Array(count * 4), 4);
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(count * 3), 3));
    geometry.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
    geometry.setAttribute("aCell", this.cells.setUsage(THREE.DynamicDrawUsage));
    geometry.setIndex(index);
    const material = new THREE.ShaderMaterial({
      vertexShader: vertex,
      fragmentShader: fragment,
      blending: THREE.AdditiveBlending,
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
    });
    this.mesh = new THREE.Mesh(geometry, material);
    this.mesh.frustumCulled = false;
    this.mesh.visible = false;
  }

  /** Drapes the grid over `face`, whose surface stands `heights` out of its plane under each cell. */
  drape(face: FacePlace, heights: ArrayLike<number>, cellSize: number): void {
    const right = new THREE.Vector3().fromArray(face.right);
    const up = new THREE.Vector3().fromArray(face.up);
    const out = new THREE.Vector3().crossVectors(right, up);
    const at = this.mesh.geometry.getAttribute("position") as THREE.BufferAttribute;
    const p = new THREE.Vector3();
    /** The surface at a corner of the grid: the mean of the cells that meet there. */
    const corner = (row: number, column: number) => {
      const near = [
        [row - 1, column - 1],
        [row - 1, column],
        [row, column - 1],
        [row, column],
      ].filter(([r, c]) => r! >= 0 && c! >= 0 && r! < FACE_GRID && c! < FACE_GRID);
      return near.reduce((sum, [r, c]) => sum + heights[r! * FACE_GRID + c!]!, 0) / near.length;
    };
    for (let cell = 0; cell < FACE_GRID ** 2; cell++) {
      const [row, column] = [Math.floor(cell / FACE_GRID), cell % FACE_GRID];
      for (let n = 0; n < 4; n++) {
        const [r, c] = [row + (n >> 1), column + (n & 1)];
        p.fromArray(face.at)
          .addScaledVector(right, (c - FACE_GRID / 2) * cellSize)
          .addScaledVector(up, (FACE_GRID / 2 - r) * cellSize)
          .addScaledVector(out, corner(r, c) + LIFT);
        at.setXYZ(cell * 4 + n, p.x, p.y, p.z);
      }
    }
    at.needsUpdate = true;
  }

  /** Shows the crazing as it stands. */
  show(craze: CrazeState): void {
    const bit = (rows: readonly number[], cell: number) =>
      ((rows[Math.floor(cell / FACE_GRID)] ?? 0) >> (cell % FACE_GRID)) & 1;
    const aimed = craze.cell[0] * FACE_GRID + craze.cell[1];
    for (let cell = 0; cell < FACE_GRID ** 2; cell++) {
      const heat = (craze.heat[cell] ?? 0) / craze.burstHeat;
      for (let n = 0; n < 4; n++) {
        this.cells.setXYZW(
          cell * 4 + n,
          heat,
          bit(craze.loose, cell),
          bit(craze.pockets, cell),
          cell === aimed ? 1 : 0,
        );
      }
    }
    this.cells.needsUpdate = true;
  }
}
