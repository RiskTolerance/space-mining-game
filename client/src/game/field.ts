import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { EntityId } from "../net/protocol/EntityId";
import type { LandmarkState } from "../net/protocol/LandmarkState";

/**
 * The client's copy of the asteroid belt. The server sends the whole field
 * on join (and whenever the client might have fallen out of step), then only
 * the asteroids that change, inside snapshots.
 */
export class AsteroidField {
  readonly asteroids = new Map<EntityId, AsteroidState>();
  /** Rubble-pile landmarks: fixed for the level. */
  landmarks: readonly LandmarkState[] = [];
  /** Bumped whenever the whole field is replaced (new level, resync). */
  generation = 0;

  replace(asteroids: readonly AsteroidState[], landmarks: readonly LandmarkState[]): void {
    this.asteroids.clear();
    for (const a of asteroids) this.asteroids.set(a.id, a);
    this.landmarks = landmarks;
    this.generation++;
  }

  /** Applies per-tick changes. A rock with nothing left is gone. */
  update(changed: readonly AsteroidState[]): void {
    for (const a of changed) {
      if (a.remaining <= 0) this.asteroids.delete(a.id);
      else if (this.asteroids.has(a.id)) this.asteroids.set(a.id, a);
    }
  }

  clear(): void {
    this.replace([], []);
  }
}
