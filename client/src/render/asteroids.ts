import * as THREE from "three";

import { type AsteroidField, rockTurn } from "../game/field";
import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { EntityId } from "../net/protocol/EntityId";
import type { Resource } from "../net/protocol/Resource";
import { type FacePlace, type FaceSurface, faceSurface } from "./face-surface";
import { mulberry32 } from "./noise";
import { ASTEROID_DETAILS, ASTEROID_SHAPE_SEEDS } from "./rock-geometry";
import { rockMaterial, varyRock } from "./rock-material";
import { loadRockShapes } from "./rock-shapes";
import type { RockTextures } from "./rock-textures";
import { RockScars } from "./scars";

/** Rocks switch to their far detail (ASTEROID_DETAILS) from further than this many radii away. */
const LOD_RADII = 10;
/**
 * Metres per unit of a freed block's chunk mesh, for its surface pattern: a
 * block is a few metres across, so its grain matches its parent's at about
 * this (see rock-material.ts's PATTERN_SCALE). One value keeps one program.
 */
const CHUNK_PATTERN_SCALE = 2;

interface Shape {
  near: THREE.BufferGeometry;
  far: THREE.BufferGeometry;
}

interface RockVisual {
  object: THREE.LOD;
  near: THREE.Mesh;
  /** The coarse level, used for ray tests. */
  far: THREE.Mesh;
  scars: RockScars;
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
 * cast and receive the sun's shadows, and turn as the server says, so every
 * client sees the same face towards a tug. Cutting scars them; they never
 * shrink or go away.
 */
export class AsteroidRenderer {
  readonly group = new THREE.Group();

  /** Built in workers; rocks appear once they arrive. */
  private shapes: Shape[] | null = null;
  private readonly textures: RockTextures;
  private readonly rocks = new Map<EntityId, RockVisual>();
  private generation = -1;

  constructor(textures: RockTextures) {
    this.textures = textures;
    void loadRockShapes([...ASTEROID_SHAPE_SEEDS], [...ASTEROID_DETAILS]).then((levels) => {
      this.shapes = levels.map(([near, far]) => ({ near: near!, far: far! }));
    });
  }

  /**
   * A chunk of rock to draw a freed block with: one of the shared shapes in
   * `resource`'s surface, for the caller to scale to the block. Null until the
   * shapes have loaded.
   */
  chunk(resource: Resource, seed: number): THREE.Mesh | null {
    if (!this.shapes) return null;
    const random = mulberry32(seed * 2654435761);
    const shape = this.shapes[Math.floor(random() * this.shapes.length)]!;
    const material = rockMaterial(resource, this.textures, CHUNK_PATTERN_SCALE);
    varyRock(material, random);
    const mesh = new THREE.Mesh(shape.near, material);
    mesh.castShadow = mesh.receiveShadow = true;
    mesh.userData.shape = shape;
    return mesh;
  }

  /** Draws a `chunk` in the detail its distance from the eye calls for, as rocks are. */
  detailChunk(chunk: THREE.Mesh, distance: number): void {
    const { near, far } = chunk.userData.shape as Shape;
    const radius = Math.max(chunk.scale.x, chunk.scale.y, chunk.scale.z);
    // A tenth nearer to come back than to leave, so a chunk at the edge doesn't flicker.
    const reach = LOD_RADII * radius * (chunk.geometry === far ? 0.9 : 1);
    chunk.geometry = distance > reach ? far : near;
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

  /** Calls `visit` with each corner of the rock's surface, in world coordinates; `visit` must not keep it. */
  eachCorner(id: EntityId, visit: (at: THREE.Vector3) => void): void {
    const rock = this.rocks.get(id);
    if (!rock) return;
    rock.object.updateMatrix();
    const pos = rock.far.geometry.getAttribute("position") as THREE.BufferAttribute;
    for (let i = 0; i < pos.count; i++) {
      visit(_a.fromBufferAttribute(pos, i).applyMatrix4(rock.object.matrix));
    }
  }

  /** How far the rock's surface stands out of `face`'s plane. Null until the rock is drawn. */
  surfaceUnder(id: EntityId, face: FacePlace): FaceSurface | null {
    const rock = this.rocks.get(id);
    return rock ? faceSurface(rock.near.geometry, rock.object.scale.x, face) : null;
  }

  /**
   * Draws the field as at server tick `tick` (fractional), `tickSeconds`
   * apart: each rock turned from the angle it was last given at by its spin.
   */
  sync(field: AsteroidField, tick: number, tickSeconds: number): void {
    if (!this.shapes) return;
    if (field.generation !== this.generation) {
      for (const rock of this.rocks.values()) this.remove(rock);
      this.rocks.clear();
      this.generation = field.generation;
    }

    const now = performance.now() / 1000;
    for (const [id, entry] of field.asteroids) {
      let rock = this.rocks.get(id);
      if (!rock) {
        rock = this.createRock(entry.state, this.shapes);
        this.rocks.set(id, rock);
        this.group.add(rock.object);
      }
      rockTurn(entry, tick, tickSeconds, rock.object.quaternion);
      rock.object.updateMatrix();
      rock.scars.update(entry.state, field.faces.get(id), now);
    }
  }

  private remove(rock: RockVisual): void {
    this.group.remove(rock.object);
    (rock.far.material as THREE.Material).dispose(); // its own; both levels share it
  }

  private createRock(asteroid: AsteroidState, shapes: Shape[]): RockVisual {
    const random = mulberry32(asteroid.id * 2654435761);
    // The server picks the shape (it collides against it); this draw picked
    // it once, and stays so each rock keeps its tone.
    random();
    const shape = shapes[asteroid.shape % shapes.length]!;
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
      near,
      far,
      scars: new RockScars(material, shape.far),
    };
  }
}
