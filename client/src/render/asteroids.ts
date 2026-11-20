import * as THREE from "three";

import type { AsteroidField } from "../game/field";
import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { EntityId } from "../net/protocol/EntityId";
import type { Resource } from "../net/protocol/Resource";
import { mulberry32 } from "./noise";
import { rockMaterial, varyRock } from "./rock-material";
import { loadRockShapes } from "./rock-shapes";
import type { RockTextures } from "./rock-textures";

/** Distinct rock shapes, shared by every asteroid whatever its resource. */
const SHAPES = 18;
/** Icosphere subdivisions: close up, and from further than LOD_RADII radii away. */
const NEAR_DETAIL = 22;
const FAR_DETAIL = 7;
const LOD_RADII = 10;
/** How quickly a mined rock's drawn size follows the server's radius (1/s). */
const SHRINK_RATE = 4;

interface Shape {
  near: THREE.BufferGeometry;
  far: THREE.BufferGeometry;
}

interface RockVisual {
  object: THREE.LOD;
  /** The coarse level, used for ray tests. */
  far: THREE.Mesh;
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

const _inverse = new THREE.Matrix4();
const _ray = new THREE.Ray();
const _a = new THREE.Vector3();
const _b = new THREE.Vector3();
const _c = new THREE.Vector3();
const _hit = new THREE.Vector3();

/**
 * Procedural asteroids: fractured, gritty boulders (see rock-geometry.ts)
 * with a generated PBR surface per resource (see rock-material.ts). They
 * cast and receive the sun's shadows, tumble slowly and shrink as they're
 * mined.
 */
export class AsteroidRenderer {
  readonly group = new THREE.Group();

  /** Built in workers; rocks appear once they arrive. */
  private shapes: Shape[] | null = null;
  private readonly textures: RockTextures;
  private readonly rocks = new Map<EntityId, RockVisual>();
  private generation = -1;
  private readonly events: AsteroidEvents;

  constructor(textures: RockTextures, events: AsteroidEvents = {}) {
    this.events = events;
    this.textures = textures;
    const seeds = Array.from({ length: SHAPES }, (_, s) => s * 7919 + 17);
    void loadRockShapes(seeds, [NEAR_DETAIL, FAR_DETAIL]).then((levels) => {
      this.shapes = levels.map(([near, far]) => ({ near: near!, far: far! }));
    });
  }

  /** The rock's scene object, for picking and markers. */
  object(id: EntityId): THREE.Object3D | undefined {
    return this.rocks.get(id)?.object;
  }

  /**
   * Where a line from `from` toward the rock's centre meets its surface, in
   * world coordinates. Undefined if there's no such rock (or no hit).
   */
  surfacePoint(
    id: EntityId,
    from: THREE.Vector3,
    out = new THREE.Vector3(),
  ): THREE.Vector3 | undefined {
    const rock = this.rocks.get(id);
    if (!rock) return undefined;
    const object = rock.object;
    object.updateMatrix();
    _inverse.copy(object.matrix).invert();
    _ray.origin.copy(from).applyMatrix4(_inverse);
    _ray.direction.copy(_ray.origin).negate().normalize();

    const geometry = rock.far.geometry;
    const pos = geometry.getAttribute("position") as THREE.BufferAttribute;
    const index = geometry.getIndex()!;
    let best = Infinity;
    for (let i = 0; i < index.count; i += 3) {
      _a.fromBufferAttribute(pos, index.getX(i));
      _b.fromBufferAttribute(pos, index.getX(i + 1));
      _c.fromBufferAttribute(pos, index.getX(i + 2));
      if (_ray.intersectTriangle(_a, _b, _c, true, _hit)) {
        const d = _hit.distanceToSquared(_ray.origin);
        if (d < best) {
          best = d;
          out.copy(_hit);
        }
      }
    }
    return best === Infinity ? undefined : out.applyMatrix4(object.matrix);
  }

  sync(field: AsteroidField, dt: number, timeSeconds: number): void {
    if (!this.shapes) return;
    const fresh = field.generation !== this.generation;
    if (fresh) {
      for (const rock of this.rocks.values()) this.remove(rock);
      this.rocks.clear();
      this.generation = field.generation;
    }

    for (const asteroid of field.asteroids.values()) {
      let rock = this.rocks.get(asteroid.id);
      if (!rock) {
        rock = this.createRock(asteroid, this.shapes);
        this.rocks.set(asteroid.id, rock);
        this.group.add(rock.object);
      }
      rock.targetRadius = asteroid.radius;
    }

    const shrink = 1 - Math.exp(-SHRINK_RATE * dt);
    const spin = new THREE.Quaternion();
    for (const [id, rock] of this.rocks) {
      const asteroid = field.asteroids.get(id);
      if (!asteroid) {
        this.remove(rock);
        this.rocks.delete(id);
        this.events.onDepleted?.({
          position: rock.object.position.clone(),
          radius: rock.drawnRadius,
          resource: rock.object.userData.resource as Resource,
        });
        continue;
      }
      rock.drawnRadius += (rock.targetRadius - rock.drawnRadius) * shrink;
      rock.object.scale.setScalar(rock.drawnRadius);
      spin.setFromAxisAngle(rock.spinAxis, rock.spinRate * timeSeconds);
      rock.object.quaternion.multiplyQuaternions(spin, rock.baseRotation);
    }
  }

  private remove(rock: RockVisual): void {
    this.group.remove(rock.object);
    (rock.far.material as THREE.Material).dispose(); // its own; both levels share it
  }

  private createRock(asteroid: AsteroidState, shapes: Shape[]): RockVisual {
    const random = mulberry32(asteroid.id * 2654435761);
    const shape = shapes[Math.floor(random() * shapes.length)]!;
    // A material per rock (one shader program per resource) for its own tone.
    const material = rockMaterial(asteroid.resource, this.textures);
    varyRock(material, random);
    const near = new THREE.Mesh(shape.near, material);
    const far = new THREE.Mesh(shape.far, material);
    for (const mesh of [near, far]) mesh.castShadow = mesh.receiveShadow = true;

    const object = new THREE.LOD();
    object.addLevel(near, 0);
    object.addLevel(far, asteroid.radius * LOD_RADII, 0.1);
    object.position.fromArray(asteroid.position);
    object.scale.setScalar(asteroid.radius);
    object.userData.resource = asteroid.resource;
    return {
      object,
      far,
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
