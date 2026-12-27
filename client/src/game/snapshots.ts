import { Quaternion, Vector3 } from "three";

import type { BlockState } from "../net/protocol/BlockState";
import type { EntityId } from "../net/protocol/EntityId";
import type { EntityKind } from "../net/protocol/EntityKind";
import type { EntityState } from "../net/protocol/EntityState";
import type { HarvestState } from "../net/protocol/HarvestState";
import type { MiningEvent } from "../net/protocol/MiningEvent";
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
  /** The server tick being drawn, with a fraction: what rocks spin to. */
  tick: number;
  entities: EntityFrame[];
  players: readonly PlayerState[];
  ships: readonly ShipState[];
  /** The freed blocks' make-up; their motion is in `entities`. */
  blocks: readonly BlockState[];
  mission: MissionState;
  /** The harvest as the server had last told it when `mission` was sent. */
  harvest: HarvestState | null;
}

/** A snapshot's events, with the tick they happened on. */
export interface TimedEvents {
  tick: number;
  events: readonly MiningEvent[];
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
/**
 * When snapshots run late, carry positions on along their velocity for up
 * to this many ticks rather than freezing; in first person a freeze and
 * jump fills the screen.
 */
const MAX_EXTRAPOLATION_TICKS = 1.5;

interface StoredSnapshot {
  tick: number;
  entities: Map<EntityId, EntityState>;
  players: PlayerState[];
  ships: ShipState[];
  blocks: BlockState[];
  mission: MissionState;
  harvest: HarvestState | null;
}

/**
 * Buffers server snapshots and produces smoothly interpolated entity state
 * for any local render time. Snapshots arrive at the tick rate (with jitter);
 * frames render at the display rate. Positions follow a cubic through both
 * snapshots' positions and velocities, so motion stays smooth through
 * changes of speed. Player, tug and mission state isn't interpolated: it
 * comes from the newer of the two snapshots being blended.
 */
export class SnapshotBuffer {
  private snapshots: StoredSnapshot[] = [];
  /** Events not yet played: they wait for the delayed render clock to reach their tick. */
  private pending: TimedEvents[] = [];
  private lastRenderTick = -Infinity;
  private tickMs = 1000 / 30;
  /** Estimated (server time − local time) in ms. Null until the first snapshot. */
  private clockOffsetMs: number | null = null;

  reset(tickRate: number): void {
    this.snapshots = [];
    this.pending = [];
    this.lastRenderTick = -Infinity;
    this.tickMs = 1000 / tickRate;
    this.clockOffsetMs = null;
  }

  /**
   * Events whose tick the render clock has reached since the last call, so
   * effects line up with the delayed picture. Cosmetic: a client that missed
   * a snapshot misses its events.
   */
  takeEvents(): MiningEvent[] {
    const due: MiningEvent[] = [];
    while (this.pending.length > 0 && this.pending[0]!.tick <= this.lastRenderTick) {
      due.push(...this.pending.shift()!.events);
    }
    return due;
  }

  get latestTick(): number | null {
    return this.snapshots.at(-1)?.tick ?? null;
  }

  /** An entity's attitude in the newest snapshot, written to `out`; false if it isn't there. */
  latestOrientation(id: EntityId, out: Quaternion): boolean {
    const entity = this.snapshots.at(-1)?.entities.get(id);
    if (!entity) return false;
    out.fromArray(entity.orientation);
    return true;
  }

  /** A tug's state in the newest snapshot, about 100 ms ahead of the frame drawn. */
  latestShip(id: EntityId): ShipState | undefined {
    return this.snapshots.at(-1)?.ships.find((ship) => ship.id === id);
  }

  /** Adds the snapshot `msg`, which reached us at `now`, with the last `harvest` sent before it. */
  push(msg: SnapshotMsg, harvest: HarvestState | null, now: number): void {
    const latest = this.latestTick;
    if (latest !== null && msg.tick <= latest) return;

    this.snapshots.push({
      tick: msg.tick,
      entities: new Map(msg.entities.map((e) => [e.id, e])),
      players: msg.players,
      ships: msg.ships,
      blocks: msg.blocks,
      mission: msg.mission,
      harvest,
    });
    if (this.snapshots.length > MAX_SNAPSHOTS) this.snapshots.shift();
    if (msg.events.length > 0) this.pending.push({ tick: msg.tick, events: msg.events });
    if (this.pending.length > MAX_SNAPSHOTS) this.pending.shift();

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
    this.lastRenderTick = renderTick;

    // Newest snapshot at or before renderTick (or the oldest we have).
    let i = this.snapshots.length - 1;
    while (i > 0 && this.snapshots[i]!.tick > renderTick) i--;
    const from = this.snapshots[i];
    if (!from) return null;
    const to = this.snapshots[i + 1] ?? from;
    const span = to.tick - from.tick;
    const t = span > 0 ? Math.min(Math.max((renderTick - from.tick) / span, 0), 1) : 0;
    const spanSeconds = (span * this.tickMs) / 1000;
    // Past the newest snapshot: carry on along the velocity, briefly.
    const ahead =
      span === 0
        ? (Math.min(Math.max(renderTick - from.tick, 0), MAX_EXTRAPOLATION_TICKS) * this.tickMs) /
          1000
        : 0;

    const entities: EntityFrame[] = [];
    const target = new Vector3();
    const targetRot = new Quaternion();
    for (const [id, next] of to.entities) {
      const prev = from.entities.get(id) ?? next; // just spawned: no history yet
      const position =
        span > 0
          ? hermite(prev, next, t, spanSeconds)
          : new Vector3()
              .fromArray(next.position)
              .addScaledVector(target.fromArray(next.velocity), ahead);
      entities.push({
        id,
        kind: next.kind,
        position,
        velocity: new Vector3().fromArray(prev.velocity).lerp(target.fromArray(next.velocity), t),
        orientation:
          span > 0 || !next.spin
            ? new Quaternion()
                .fromArray(prev.orientation)
                .slerp(targetRot.fromArray(next.orientation), t)
            : tumble(next, ahead),
        throttle: prev.throttle + (next.throttle - prev.throttle) * t,
      });
    }
    return {
      tick: renderTick,
      entities,
      players: to.players,
      ships: to.ships,
      blocks: to.blocks,
      mission: to.mission,
      harvest: to.harvest,
    };
  }
}

const _spin = new Vector3();
const _turn = new Quaternion();

/** `entity`'s orientation carried on `seconds` by its spin, past its last snapshot. */
function tumble(entity: EntityState, seconds: number): Quaternion {
  const out = new Quaternion().fromArray(entity.orientation);
  if (!entity.spin) return out;
  _spin.fromArray(entity.spin);
  const rate = _spin.length();
  if (rate < 1e-9) return out;
  _turn.setFromAxisAngle(_spin.divideScalar(rate), rate * seconds);
  return out.premultiply(_turn);
}

/**
 * Cubic Hermite between two states `seconds` apart: matches both positions
 * and both velocities, where a straight lerp kinks at every snapshot.
 */
function hermite(a: EntityState, b: EntityState, t: number, seconds: number): Vector3 {
  const t2 = t * t;
  const t3 = t2 * t;
  const h00 = 2 * t3 - 3 * t2 + 1;
  const h10 = (t3 - 2 * t2 + t) * seconds;
  const h01 = -2 * t3 + 3 * t2;
  const h11 = (t3 - t2) * seconds;
  const out = new Vector3();
  for (let k = 0; k < 3; k++) {
    out.setComponent(
      k,
      h00 * a.position[k]! + h10 * a.velocity[k]! + h01 * b.position[k]! + h11 * b.velocity[k]!,
    );
  }
  return out;
}
