import { Quaternion, Vector3 } from "three";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { EntityId } from "../net/protocol/EntityId";
import type { HarvestSite } from "../net/protocol/HarvestSite";
import type { LandmarkState } from "../net/protocol/LandmarkState";

/** A rock as last heard of, and the tick its spin angle was given at. */
export interface FieldRock {
  state: AsteroidState;
  tick: number;
}

/**
 * The client's copy of the asteroid belt. The server sends the whole field
 * on join (and whenever the client might have fallen out of step), then only
 * the rocks that change (a block came off), inside snapshots. Rocks never go
 * away: one with nothing left is worked out, scarred and still spinning.
 */
export class AsteroidField {
  readonly asteroids = new Map<EntityId, FieldRock>();
  /** Rubble-pile landmarks: fixed for the level. */
  landmarks: readonly LandmarkState[] = [];
  /** The ice faces the crew has cracked, by rock. */
  faces: ReadonlyMap<EntityId, readonly HarvestSite[]> = new Map();
  /** Bumped whenever the whole field is replaced (new level, resync). */
  generation = 0;
  /** Bumped whenever a rock changes (a new scar), so drawings can follow. */
  revision = 0;

  replace(
    asteroids: readonly AsteroidState[],
    landmarks: readonly LandmarkState[],
    tick: number,
  ): void {
    this.asteroids.clear();
    for (const state of asteroids) this.asteroids.set(state.id, { state, tick });
    this.landmarks = landmarks;
    this.generation++;
    this.revision++;
  }

  /** Applies a snapshot's changes, as of its `tick`. Only `Field` adds rocks. */
  update(changed: readonly AsteroidState[], tick: number): void {
    for (const state of changed) {
      if (this.asteroids.has(state.id)) this.asteroids.set(state.id, { state, tick });
    }
    if (changed.length > 0) this.revision++;
  }

  /** Takes every cracked face at this stop, as the harvest reports them. */
  setFaces(sites: readonly HarvestSite[]): void {
    const faces = new Map<EntityId, HarvestSite[]>();
    for (const site of sites) faces.set(site.rock, [...(faces.get(site.rock) ?? []), site]);
    this.faces = faces;
  }

  clear(): void {
    this.replace([], [], 0);
    this.setFaces([]);
  }
}

const _axis = new Vector3();
const _base = new Quaternion();

/** How a rock is turned at server tick `tick` (fractional), `tickSeconds` apart, written to `out`. */
export function rockTurn(
  { state, tick: given }: FieldRock,
  tick: number,
  tickSeconds: number,
  out: Quaternion,
): Quaternion {
  const angle = state.spinAngle + state.spinRate * (tick - given) * tickSeconds;
  return out
    .setFromAxisAngle(_axis.fromArray(state.spinAxis), angle)
    .multiply(_base.fromArray(state.baseOrientation));
}
