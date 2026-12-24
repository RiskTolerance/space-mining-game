import * as THREE from "three";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { CutMarkState } from "../net/protocol/CutMarkState";
import type { HarvestSite } from "../net/protocol/HarvestSite";
import { MAX_CUTS, type ScarUniforms } from "./rock-material";

/** A fresh kerf's glow falls by e in this long, s. */
const COOLING = 8;
/** Below this the glow is spent and the rock stops updating it. */
const COLD = 0.01;
/** Scars narrower or wider than this (radians) are clamped: a sliver, or half the rock. */
const MIN_REACH = 0.03;
const MAX_REACH = 1.2;
/** The bare patch a cracked ice face leaves is this far across from its middle, m. */
const FACE_REACH = 12;

const _ray = new THREE.Ray();
const _a = new THREE.Vector3();
const _b = new THREE.Vector3();
const _c = new THREE.Vector3();
const _hit = new THREE.Vector3();
const _dir = new THREE.Vector3();

/**
 * One rock's scars, from the server's cut marks: where each block came off,
 * how far the scar reaches, and how hot its kerf still is. Scars already
 * there when the rock is first seen start cold; new ones glow and cool. An
 * ice face the crew has cracked is a scar too: the fresh ice under the rubble.
 */
export class RockScars {
  private readonly uniforms: ScarUniforms | undefined;
  /** The rock's shape (object space, about a unit across), to size scars on. */
  private readonly shape: THREE.BufferGeometry;
  private state: AsteroidState | null = null;
  private faces: readonly HarvestSite[] | undefined;
  private marks: readonly CutMarkState[] = [];
  /** When each scar appeared (s, `now`'s clock), by its position. */
  private readonly born = new Map<string, number>();
  /** How far out the drawn surface is along each scar, in rock radii, by its position. */
  private readonly depth = new Map<string, number>();
  private hot = false;

  constructor(material: THREE.Material, shape: THREE.BufferGeometry) {
    this.uniforms = material.userData.scars as ScarUniforms | undefined;
    this.shape = shape;
  }

  /** Takes the rock's latest state and its cracked faces, and cools its scars to `now` (s). */
  update(state: AsteroidState, faces: readonly HarvestSite[] | undefined, now: number): void {
    const u = this.uniforms;
    if (!u) return;
    if (state !== this.state || faces !== this.faces) {
      const first = this.state === null;
      this.state = state;
      this.faces = faces;
      const cracked = (faces ?? []).map((face) => ({ at: face.at, radius: FACE_REACH }));
      const cuts = (this.marks = [...state.cuts, ...cracked].slice(-MAX_CUTS));
      const keep = new Set<string>();
      cuts.forEach((cut, i) => {
        const key = cut.at.join(",");
        keep.add(key);
        if (!this.born.has(key)) this.born.set(key, first ? -Infinity : now);
        const dir = u.uCuts.value[i]!.set(cut.at[0], cut.at[1], cut.at[2], 0).normalize();
        let depth = this.depth.get(key);
        if (depth === undefined) {
          depth = surfaceDepth(this.shape, _dir.set(dir.x, dir.y, dir.z));
          this.depth.set(key, depth);
        }
        // The server's mark is on its collision sphere; the scar is sized on
        // the rock as drawn, which on a shard's thin side is much nearer in.
        const reach = cut.radius / (state.radius * depth);
        dir.setW(Math.min(Math.max(reach, MIN_REACH), MAX_REACH));
      });
      for (const key of this.born.keys()) {
        if (keep.has(key)) continue;
        this.born.delete(key);
        this.depth.delete(key);
      }
      u.uCutCount.value = cuts.length;
      this.hot = true;
    }
    if (!this.hot) return;

    let hot = false;
    this.marks.forEach((cut, i) => {
      const age = now - (this.born.get(cut.at.join(",")) ?? -Infinity);
      const heat = Math.exp(-age / COOLING);
      u.uCutHeat.value[i] = heat > COLD ? heat : 0;
      hot ||= heat > COLD;
    });
    this.hot = hot;
  }
}

/**
 * How far out from the centre the shape's surface is along `dir` (unit,
 * object space): the outermost crossing, or 1 if the ray somehow misses.
 */
function surfaceDepth(shape: THREE.BufferGeometry, dir: THREE.Vector3): number {
  _ray.origin.copy(dir).multiplyScalar(4);
  _ray.direction.copy(dir).negate();
  const pos = shape.getAttribute("position") as THREE.BufferAttribute;
  const index = shape.getIndex();
  const count = index ? index.count : pos.count;
  let nearest = Infinity;
  for (let i = 0; i < count; i += 3) {
    const [ia, ib, ic] = index
      ? [index.getX(i), index.getX(i + 1), index.getX(i + 2)]
      : [i, i + 1, i + 2];
    _a.fromBufferAttribute(pos, ia);
    _b.fromBufferAttribute(pos, ib);
    _c.fromBufferAttribute(pos, ic);
    if (_ray.intersectTriangle(_a, _b, _c, false, _hit)) {
      nearest = Math.min(nearest, _hit.distanceTo(_ray.origin));
    }
  }
  return nearest === Infinity ? 1 : Math.max(4 - nearest, 0.05);
}
