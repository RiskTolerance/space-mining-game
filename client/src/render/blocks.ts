import * as THREE from "three";

import type { EntityFrame } from "../game/snapshots";
import type { BlockState } from "../net/protocol/BlockState";
import type { EntityId } from "../net/protocol/EntityId";
import type { Vec3 } from "../net/protocol/Vec3";
import type { Resource } from "../net/protocol/Resource";
import type { AsteroidRenderer } from "./asteroids";
import type { BayLights } from "./bay-lights";

/**
 * A freed block's chunk is a rock shape stretched to its box, slightly
 * fuller, since an ellipsoid inside the box holds only half its volume.
 */
const CHUNK_FILL = 1.15;

/** Stretches a chunk (`AsteroidRenderer.chunk`) to a block of these half-extents. */
export function sizeChunk(chunk: THREE.Mesh, halfExtents: Vec3): void {
  chunk.scale.fromArray(halfExtents).multiplyScalar(CHUNK_FILL);
}

/**
 * Blocks cut free from the rocks: chunks of their parent's stone, drifting
 * and tumbling as the snapshots say until a tug catches them.
 */
export class BlockRenderer {
  readonly group = new THREE.Group();

  private readonly chunks = new Map<EntityId, THREE.Mesh>();

  constructor(
    private readonly rocks: AsteroidRenderer,
    private readonly bay: BayLights,
  ) {}

  /**
   * A chunk for block `id` as the world draws one: at the block's size, and
   * lit by the Meridian's bay when the block is in there. Null while the
   * rocks' shapes are still loading; the caller disposes the chunk's material.
   */
  chunk(resource: Resource, id: EntityId, halfExtents: Vec3): THREE.Mesh | null {
    const chunk = this.rocks.chunk(resource, id);
    if (!chunk) return null;
    sizeChunk(chunk, halfExtents);
    this.bay.lightMaterial(chunk.material as THREE.MeshStandardMaterial);
    return chunk;
  }

  /** Where block `id` is drawn, if it is. */
  object(id: EntityId): THREE.Object3D | undefined {
    return this.chunks.get(id);
  }

  /** Hands over block `id`'s chunk as last drawn, for a tug's deck; the caller disposes its material. */
  take(id: EntityId): THREE.Mesh | undefined {
    const chunk = this.chunks.get(id);
    if (!chunk) return undefined;
    this.group.remove(chunk);
    this.chunks.delete(id);
    return chunk;
  }

  sync(entities: readonly EntityFrame[], blocks: readonly BlockState[]): void {
    const seen = new Set<EntityId>();
    for (const entity of entities) {
      if (entity.kind !== "block") continue;
      let chunk = this.chunks.get(entity.id);
      if (!chunk) {
        const block = blocks.find((b) => b.id === entity.id);
        if (!block) continue;
        chunk = this.chunk(block.resource, block.id, block.halfExtents) ?? undefined;
        if (!chunk) continue;
        this.chunks.set(entity.id, chunk);
        this.group.add(chunk);
      }
      seen.add(entity.id);
      chunk.position.copy(entity.position);
      chunk.quaternion.copy(entity.orientation);
    }
    for (const [id, chunk] of this.chunks) {
      if (seen.has(id)) continue;
      this.group.remove(chunk);
      (chunk.material as THREE.Material).dispose();
      this.chunks.delete(id);
    }
  }
}
