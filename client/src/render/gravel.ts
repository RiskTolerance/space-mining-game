import * as THREE from "three";

import type { AsteroidField } from "../game/field";
import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { Vec3 } from "../net/protocol/Vec3";
import { mulberry32 } from "./noise";
import { landmarkExtent, rockGeometry } from "./rock-geometry";
import { rockMaterial, rockTint } from "./rock-material";
import type { RockTextures } from "./rock-textures";

// Sizes follow the gravel in docs/design/systems/rocks.md (power-law
// diameters, 0.5–5 m). Until the server sends a gravel seed, each client
// lays it out from the field it's sent, so clients that receive the same
// field (everyone at the start of a level) see the same gravel.
const COUNT = 2500;
const DIAMETER: [number, number] = [0.5, 5];
const SLOPE = 2.7;
/** Pieces at least this big (radius, m) cast shadows; the rest only receive them. */
const SHADOW_RADIUS = 1;
/** Share of pieces scattered through the whole belt rather than around a rock. */
const LOOSE_SHARE = 0.25;
/** Nothing closer to the mothership than this, along X (as the server's field). */
const MIN_DEPTH = 420;
const SHAPES = 4;

/**
 * Decorative gravel: thousands of small rocks around the minable ones, for
 * scale and for more shadows through the dust. No collisions; ships fly
 * through it. Two instanced draws per shape: small pieces (coarse, no
 * shadow casting) and larger ones (finer, casting).
 */
export class GravelRenderer {
  readonly group = new THREE.Group();
  private readonly small: THREE.InstancedMesh[];
  private readonly large: THREE.InstancedMesh[];
  private generation = -1;

  constructor(textures: RockTextures) {
    const material = rockMaterial("rubble", textures);
    const make = (detail: number, castShadow: boolean) =>
      Array.from({ length: SHAPES }, (_, i) => {
        const mesh = new THREE.InstancedMesh(rockGeometry(9001 + i * 131, detail), material, COUNT);
        mesh.count = 0;
        mesh.castShadow = castShadow;
        mesh.receiveShadow = true;
        mesh.frustumCulled = false; // spread through the whole field
        this.group.add(mesh);
        return mesh;
      });
    this.small = make(1, false);
    this.large = make(3, true);
  }

  /** Lays the gravel out again whenever the field is replaced. */
  sync(field: AsteroidField): void {
    if (field.generation === this.generation || field.asteroids.size === 0) return;
    this.generation = field.generation;
    // Landmarks as spheres that hold all of them.
    const landmarks = field.landmarks.map((l) => ({
      position: l.position,
      radius: l.radius * landmarkExtent(l.shape),
    }));
    this.layOut(
      [...field.asteroids.values()].map((r) => r.state),
      landmarks,
    );
  }

  private layOut(
    rocks: AsteroidState[],
    landmarks: readonly { position: Vec3; radius: number }[],
  ): void {
    const random = mulberry32(fieldSeed(rocks));
    const gauss = () => Math.sqrt(-2 * Math.log(1 - random())) * Math.cos(2 * Math.PI * random());

    // Where the field is, for the loose gravel.
    const centre = new THREE.Vector3();
    for (const r of rocks) centre.add(new THREE.Vector3().fromArray(r.position));
    centre.divideScalar(rocks.length);
    const spread = new THREE.Vector3();
    for (const r of rocks) {
      const d = new THREE.Vector3().fromArray(r.position).sub(centre);
      spread.add(d.multiply(d));
    }
    spread
      .divideScalar(rocks.length)
      .set(Math.sqrt(spread.x), Math.sqrt(spread.y), Math.sqrt(spread.z));

    // Big rocks shed more.
    const weights = rocks.map((r) => r.radius);
    const total = weights.reduce((a, b) => a + b, 0);
    const pickRock = () => {
      let u = random() * total;
      for (let i = 0; i < rocks.length; i++) {
        u -= weights[i]!;
        if (u <= 0) return rocks[i]!;
      }
      return rocks[rocks.length - 1]!;
    };

    for (const mesh of [...this.small, ...this.large]) mesh.count = 0;
    const matrix = new THREE.Matrix4();
    const position = new THREE.Vector3();
    const rotation = new THREE.Quaternion();
    const scale = new THREE.Vector3();
    const axis = new THREE.Vector3();
    const tint = new THREE.Color();
    const [dMin, dMax] = DIAMETER;

    for (let placed = 0, tries = 0; placed < COUNT && tries < COUNT * 4; tries++) {
      const radius = (dMin * (1 - random() * (1 - (dMin / dMax) ** SLOPE)) ** (-1 / SLOPE)) / 2;
      if (random() < LOOSE_SHARE) {
        position
          .set(gauss() * spread.x, gauss() * spread.y, gauss() * spread.z)
          .multiplyScalar(1.15)
          .add(centre);
      } else {
        const rock = pickRock();
        randomUnit(random, axis);
        const distance = rock.radius * 1.2 + Math.abs(gauss()) * (rock.radius * 1.5 + 45);
        position.fromArray(rock.position).addScaledVector(axis, distance);
      }
      if (
        position.x - radius < MIN_DEPTH ||
        insideRock(position, radius, rocks) ||
        insideRock(position, radius, landmarks)
      ) {
        continue;
      }

      rotation.setFromAxisAngle(randomUnit(random, axis), random() * Math.PI * 2);
      scale.set(radius, radius * (0.7 + random() * 0.3), radius * (0.65 + random() * 0.35));
      matrix.compose(position, rotation, scale);
      const set = radius >= SHADOW_RADIUS ? this.large : this.small;
      const mesh = set[Math.floor(random() * SHAPES)]!;
      mesh.setColorAt(mesh.count, rockTint(random, tint));
      mesh.setMatrixAt(mesh.count++, matrix);
      placed++;
    }
    for (const mesh of [...this.small, ...this.large]) {
      mesh.instanceMatrix.needsUpdate = true;
      if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
      mesh.computeBoundingSphere();
    }
  }
}

/** A seed every client derives the same way from the same field. */
function fieldSeed(rocks: AsteroidState[]): number {
  let h = 2166136261;
  for (const r of rocks) {
    for (const v of [
      r.id,
      Math.round(r.position[0]),
      Math.round(r.position[1]),
      Math.round(r.position[2]),
    ]) {
      h = Math.imul(h ^ (v | 0), 16777619);
    }
  }
  return h >>> 0;
}

function insideRock(
  p: THREE.Vector3,
  radius: number,
  rocks: readonly { position: Vec3; radius: number }[],
): boolean {
  return rocks.some((r) => {
    const dx = p.x - r.position[0];
    const dy = p.y - r.position[1];
    const dz = p.z - r.position[2];
    const clear = r.radius * 1.1 + radius;
    return dx * dx + dy * dy + dz * dz < clear * clear;
  });
}

function randomUnit(random: () => number, out: THREE.Vector3): THREE.Vector3 {
  const z = random() * 2 - 1;
  const a = random() * Math.PI * 2;
  const s = Math.sqrt(1 - z * z);
  return out.set(s * Math.cos(a), s * Math.sin(a), z);
}
