import * as THREE from "three";

import type { EntityFrame } from "../game/snapshots";
import type { BlockState } from "../net/protocol/BlockState";
import type { EntityId } from "../net/protocol/EntityId";
import type { AsteroidRenderer } from "./asteroids";

/**
 * A freed block's chunk is a rock shape stretched to its box, slightly
 * fuller, since an ellipsoid inside the box holds only half its volume.
 */
const CHUNK_FILL = 1.15;

/**
 * Blocks cut free from the rocks: chunks of their parent's stone, drifting
 * and tumbling as the snapshots say until a tug catches them.
 */
export class BlockRenderer {
  readonly group = new THREE.Group();

  private readonly chunks = new Map<EntityId, THREE.Mesh>();
  private readonly rocks: AsteroidRenderer;

  constructor(rocks: AsteroidRenderer) {
    this.rocks = rocks;
  }

  /** Where block `id` is drawn, if it is. */
  object(id: EntityId): THREE.Object3D | undefined {
    return this.chunks.get(id);
  }

  sync(entities: readonly EntityFrame[], blocks: readonly BlockState[]): void {
    const seen = new Set<EntityId>();
    for (const entity of entities) {
      if (entity.kind !== "block") continue;
      let chunk = this.chunks.get(entity.id);
      if (!chunk) {
        const block = blocks.find((b) => b.id === entity.id);
        chunk = block ? (this.rocks.chunk(block.resource, entity.id) ?? undefined) : undefined;
        if (!chunk || !block) continue;
        chunk.scale.fromArray(block.halfExtents).multiplyScalar(CHUNK_FILL);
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
