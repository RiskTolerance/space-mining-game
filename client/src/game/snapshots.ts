import { Quaternion, Vector3 } from "three";

import type { EntityId } from "../net/protocol/EntityId";
import type { EntityKind } from "../net/protocol/EntityKind";
import type { EntityState } from "../net/protocol/EntityState";
import type { MissionState } from "../net/protocol/MissionState";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { ServerMsg } from "../net/protocol/ServerMsg";
import type { ShipState } from "../net/protocol/ShipState";

export type SnapshotMsg = Extract<ServerMsg, { type: "snapshot" }>;

/** An entity as it should be drawn this frame. */
export interface EntityFrame {
  id: EntityId;
  kind: EntityKind;
  position: Vector3;
  velocity: Vector3;
  orientation: Quaternion;
  throttle: number;
}

/** Everything to draw this frame. */
export interface Frame {
  entities: EntityFrame[];
  players: readonly PlayerState[];
  ships: readonly ShipState[];
  mission: MissionState;
}

/**
 * Render this far behind the estimated server time, so there's almost always
 * a newer snapshot to interpolate toward (3 ticks at 30 Hz).
 */
const INTERPOLATION_DELAY_MS = 100;
const MAX_SNAPSHOTS = 64;
/** How quickly the server-clock estimate follows new samples. */
const CLOCK_SMOOTHING = 0.05;
/** Snap the clock estimate instead of easing when it's off by more than this. */
const CLOCK_RESYNC_MS = 250;

interface StoredSnapshot {
  tick: number;
  entities: Map<EntityId, EntityState>;
  players: PlayerState[];
  ships: ShipState[];
  mission: MissionState;
}

/**
 * Buffers server snapshots and produces smoothly interpolated entity state
 * for any local render time. Snapshots arrive at the tick rate (with jitter);
 * frames render at the display rate. Player, tug and mission state isn't
 * interpolated: it comes from the newer of the two snapshots being blended.
 */
export class SnapshotBuffer {
  private snapshots: StoredSnapshot[] = [];
  private tickMs = 1000 / 30;
  /** Estimated (server time − local time) in ms. Null until the first snapshot. */
  private clockOffsetMs: number | null = null;

  reset(tickRate: number): void {
    this.snapshots = [];
    this.tickMs = 1000 / tickRate;
    this.clockOffsetMs = null;
  }

  get latestTick(): number | null {
    return this.snapshots.at(-1)?.tick ?? null;
  }

  push(msg: SnapshotMsg, now: number): void {
    const latest = this.latestTick;
    if (latest !== null && msg.tick <= latest) return;

    this.snapshots.push({
      tick: msg.tick,
      entities: new Map(msg.entities.map((e) => [e.id, e])),
      players: msg.players,
      ships: msg.ships,
      mission: msg.mission,
    });
    if (this.snapshots.length > MAX_SNAPSHOTS) this.snapshots.shift();

    const sample = msg.tick * this.tickMs - now;
    if (this.clockOffsetMs === null || Math.abs(sample - this.clockOffsetMs) > CLOCK_RESYNC_MS) {
      this.clockOffsetMs = sample;
    } else {
      this.clockOffsetMs += (sample - this.clockOffsetMs) * CLOCK_SMOOTHING;
    }
  }

  /** World state at local time `now` (a `performance.now()` timestamp). */
  sample(now: number): Frame | null {
    if (this.clockOffsetMs === null) return null;
    const renderTick = (now + this.clockOffsetMs - INTERPOLATION_DELAY_MS) / this.tickMs;

    // Newest snapshot at or before renderTick (or the oldest we have).
    let i = this.snapshots.length - 1;
    while (i > 0 && this.snapshots[i]!.tick > renderTick) i--;
    const from = this.snapshots[i];
    if (!from) return null;
    const to = this.snapshots[i + 1] ?? from;
    const span = to.tick - from.tick;
    const t = span > 0 ? Math.min(Math.max((renderTick - from.tick) / span, 0), 1) : 0;

    const entities: EntityFrame[] = [];
    const target = new Vector3();
    const targetRot = new Quaternion();
    for (const [id, next] of to.entities) {
      const prev = from.entities.get(id) ?? next; // just spawned: no history yet
      entities.push({
        id,
        kind: next.kind,
        position: new Vector3().fromArray(prev.position).lerp(target.fromArray(next.position), t),
        velocity: new Vector3().fromArray(prev.velocity).lerp(target.fromArray(next.velocity), t),
        orientation: new Quaternion()
          .fromArray(prev.orientation)
          .slerp(targetRot.fromArray(next.orientation), t),
        throttle: prev.throttle + (next.throttle - prev.throttle) * t,
      });
    }
    return { entities, players: to.players, ships: to.ships, mission: to.mission };
  }
}
