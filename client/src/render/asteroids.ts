import * as THREE from "three";

import type { AsteroidField } from "../game/field";
import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { EntityId } from "../net/protocol/EntityId";
import type { Resource } from "../net/protocol/Resource";
import { mulberry32, Noise3 } from "./noise";

/** Distinct rock shapes, shared by every asteroid. Each is built once per resource. */
const SHAPES = 14;
/** How quickly a mined rock's drawn size follows the server's radius (1/s). */
const SHRINK_RATE = 4;

interface RockLook {
  roughness: number;
  metalness: number;
  emissive?: number;
  /** Vertex colour from the surface position (unit-ish sphere) and noise. */
  paint(p: THREE.Vector3, noise: Noise3, out: THREE.Color): void;
}

const LOOKS: Record<Resource, RockLook> = {
  ice: {
    roughness: 0.6,
    metalness: 0,
    emissive: 0x0b1620,
    paint(p, noise, out) {
      const dirt = noise.fbm(p.x * 2.2 + 11, p.y * 2.2, p.z * 2.2, 4);
      const frost = noise.fbm(p.x * 7, p.y * 7 + 3, p.z * 7, 2);
      out.setRGB(0.5 + frost * 0.08, 0.56 + frost * 0.07, 0.62);
      if (dirt > 0.12)
        out.lerp(new THREE.Color(0.36, 0.38, 0.42), Math.min((dirt - 0.12) * 3, 0.85));
    },
  },
  iron: {
    roughness: 0.55,
    metalness: 0.55,
    paint(p, noise, out) {
      const rust = noise.fbm(p.x * 2.5 - 4, p.y * 2.5, p.z * 2.5 + 9, 4);
      const grain = noise.fbm(p.x * 9, p.y * 9, p.z * 9, 2) * 0.08;
      out.setRGB(0.4 + grain, 0.38 + grain, 0.36 + grain);
      if (rust > 0.05)
        out.lerp(new THREE.Color(0.48, 0.27, 0.15), Math.min((rust - 0.05) * 2.5, 0.8));
    },
  },
  platinum: {
    roughness: 0.42,
    metalness: 0.7,
    emissive: 0x0d0b14,
    paint(p, noise, out) {
      const vein = Math.abs(noise.fbm(p.x * 3 + 5, p.y * 3, p.z * 3 - 2, 3));
      const grain = noise.fbm(p.x * 8, p.y * 8, p.z * 8, 2) * 0.06;
      out.setRGB(0.2 + grain, 0.19 + grain, 0.2 + grain);
      if (vein < 0.07) out.lerp(new THREE.Color(0.95, 0.93, 0.88), 1 - vein / 0.07);
    },
  },
};

interface RockVisual {
  mesh: THREE.Mesh;
  drawnRadius: number;
  targetRadius: number;
  spinAxis: THREE.Vector3;
  spinRate: number;
  baseRotation: THREE.Quaternion;
}

/** Pulled out so effects (debris bursts) can react to rocks being mined out. */
export interface AsteroidEvents {
  onDepleted?(asteroid: { position: THREE.Vector3; radius: number; resource: Resource }): void;
}

/**
 * Procedural asteroids. Shapes are noise-displaced icospheres with craters,
 * painted per resource: bright ice, rusty nickel-iron, dark rock threaded
 * with platinum veins. Rocks tumble slowly and shrink as they're mined.
 */
export class AsteroidRenderer {
  readonly group = new THREE.Group();

  private readonly shapes: Record<Resource, THREE.BufferGeometry[]>;
  private readonly materials: Record<Resource, THREE.MeshStandardMaterial>;
  private readonly rocks = new Map<EntityId, RockVisual>();
  private generation = -1;
  private readonly events: AsteroidEvents;

  constructor(events: AsteroidEvents = {}) {
    this.events = events;
    const resources = Object.keys(LOOKS) as Resource[];
    this.materials = Object.fromEntries(
      resources.map((r) => [
        r,
        new THREE.MeshStandardMaterial({
          vertexColors: true,
          flatShading: true,
          roughness: LOOKS[r].roughness,
          metalness: LOOKS[r].metalness,
          emissive: LOOKS[r].emissive ?? 0,
        }),
      ]),
    ) as Record<Resource, THREE.MeshStandardMaterial>;
    this.shapes = Object.fromEntries(
      resources.map((r, i) => [
        r,
        Array.from({ length: SHAPES }, (_, s) =>
          rockGeometry(s * 7919 + i * 104_729 + 17, LOOKS[r]),
        ),
      ]),
    ) as Record<Resource, THREE.BufferGeometry[]>;
  }

  /** The rock's mesh, for picking and markers. */
  mesh(id: EntityId): THREE.Mesh | undefined {
    return this.rocks.get(id)?.mesh;
  }

  sync(field: AsteroidField, dt: number, timeSeconds: number): void {
    const fresh = field.generation !== this.generation;
    if (fresh) {
      for (const rock of this.rocks.values()) this.group.remove(rock.mesh);
      this.rocks.clear();
      this.generation = field.generation;
    }

    for (const asteroid of field.asteroids.values()) {
      let rock = this.rocks.get(asteroid.id);
      if (!rock) {
        rock = this.createRock(asteroid);
        this.rocks.set(asteroid.id, rock);
        this.group.add(rock.mesh);
      }
      rock.targetRadius = asteroid.radius;
    }

    const shrink = 1 - Math.exp(-SHRINK_RATE * dt);
    const spin = new THREE.Quaternion();
    for (const [id, rock] of this.rocks) {
      const asteroid = field.asteroids.get(id);
      if (!asteroid) {
        this.group.remove(rock.mesh);
        this.rocks.delete(id);
        this.events.onDepleted?.({
          position: rock.mesh.position.clone(),
          radius: rock.drawnRadius,
          resource: resourceOf(rock.mesh),
        });
        continue;
      }
      rock.drawnRadius += (rock.targetRadius - rock.drawnRadius) * shrink;
      rock.mesh.scale.setScalar(rock.drawnRadius);
      spin.setFromAxisAngle(rock.spinAxis, rock.spinRate * timeSeconds);
      rock.mesh.quaternion.multiplyQuaternions(spin, rock.baseRotation);
    }
  }

  private createRock(asteroid: AsteroidState): RockVisual {
    const random = mulberry32(asteroid.id * 2654435761);
    const shapes = this.shapes[asteroid.resource];
    const mesh = new THREE.Mesh(
      shapes[Math.floor(random() * shapes.length)],
      this.materials[asteroid.resource],
    );
    mesh.position.fromArray(asteroid.position);
    mesh.scale.setScalar(asteroid.radius);
    mesh.userData.resource = asteroid.resource;
    mesh.userData.asteroidId = asteroid.id;
    return {
      mesh,
      drawnRadius: asteroid.radius,
      targetRadius: asteroid.radius,
      spinAxis: new THREE.Vector3(random() - 0.5, random() - 0.5, random() - 0.5).normalize(),
      spinRate: (0.01 + random() * 0.06) * (random() < 0.5 ? -1 : 1),
      baseRotation: new THREE.Quaternion().setFromEuler(
        new THREE.Euler(random() * Math.PI * 2, random() * Math.PI * 2, random() * Math.PI * 2),
      ),
    };
  }
}

function resourceOf(mesh: THREE.Mesh): Resource {
  return mesh.userData.resource as Resource;
}

/**
 * A lumpy, cratered rock about 1 m in radius (its furthest point is ~1.05),
 * flat-shaded with per-face colours.
 */
export function rockGeometry(seed: number, look: RockLook, detail = 3): THREE.BufferGeometry {
  const random = mulberry32(seed);
  const noise = new Noise3(seed);
  const stretch = new THREE.Vector3(1, 0.65 + random() * 0.35, 0.6 + random() * 0.3);
  const craters = Array.from({ length: 3 + Math.floor(random() * 5) }, () => ({
    centre: new THREE.Vector3(random() - 0.5, random() - 0.5, random() - 0.5).normalize(),
    size: 0.18 + random() * 0.35,
    depth: 0.05 + random() * 0.08,
  }));

  const geometry = new THREE.IcosahedronGeometry(1, detail);
  const pos = geometry.getAttribute("position") as THREE.BufferAttribute;
  const v = new THREE.Vector3();
  let maxLength = 0;
  for (let i = 0; i < pos.count; i++) {
    v.fromBufferAttribute(pos, i).normalize();
    let r =
      1 +
      0.28 * noise.fbm(v.x * 1.4, v.y * 1.4, v.z * 1.4, 4) +
      0.05 * noise.fbm(v.x * 6, v.y * 6, v.z * 6, 2);
    for (const c of craters) {
      const d = v.angleTo(c.centre) / c.size;
      if (d < 1) r -= c.depth * (1 - d * d);
      else if (d < 1.35) r += c.depth * 0.35 * Math.sin(((d - 1) / 0.35) * Math.PI);
    }
    v.multiplyScalar(r).multiply(stretch);
    maxLength = Math.max(maxLength, v.length());
    pos.setXYZ(i, v.x, v.y, v.z);
  }
  // Normalise so the rock's furthest point sits just outside the collision sphere.
  geometry.scale(1.05 / maxLength, 1.05 / maxLength, 1.05 / maxLength);

  // Polyhedron geometries are already non-indexed (three vertices per face),
  // so per-vertex normals come out flat.
  const flat = geometry.index ? geometry.toNonIndexed() : geometry;
  flat.computeVertexNormals();

  // One colour per face, sampled at its centroid, so facets read clearly.
  const fp = flat.getAttribute("position") as THREE.BufferAttribute;
  const colors = new Float32Array(fp.count * 3);
  const centroid = new THREE.Vector3();
  const a = new THREE.Vector3();
  const color = new THREE.Color();
  for (let f = 0; f < fp.count; f += 3) {
    centroid.set(0, 0, 0);
    for (let k = 0; k < 3; k++) centroid.add(a.fromBufferAttribute(fp, f + k));
    centroid.divideScalar(3);
    look.paint(centroid, noise, color);
    const shade = 0.9 + random() * 0.1;
    for (let k = 0; k < 3; k++) {
      colors[(f + k) * 3] = color.r * shade;
      colors[(f + k) * 3 + 1] = color.g * shade;
      colors[(f + k) * 3 + 2] = color.b * shade;
    }
  }
  flat.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  return flat;
}

/** Plain grey rubble for the distant belt. */
export const RUBBLE_LOOK: RockLook = {
  roughness: 0.9,
  metalness: 0,
  paint(p, noise, out) {
    const g = 0.3 + noise.fbm(p.x * 3, p.y * 3, p.z * 3, 2) * 0.12;
    out.setRGB(g, g * 0.97, g * 0.94);
  },
};
