import { Quaternion, Vector3 } from "three";

import type { EntityId } from "../net/protocol/EntityId";
import { CATCH_NEAR } from "../ui/cutting";
import type { Course } from "./course";
import type { AsteroidField } from "./field";
import type { Look } from "./look";
import type { Situation } from "./session";
import type { Target } from "./targeting";

/** Eyes this far past a rock's or a block's edge are still on it, rad. */
const SLACK = 0.07;
/** Eyes that slide over a rock or a block slower than this rest on it, rad/s. */
const RESTING = 0.1;

/** A rock or a block that our tug's crew may be at work on, as a sphere (world). */
export interface Work {
  id: EntityId;
  position: Vector3;
  radius: number;
}

/**
 * What our tug's crew may be at work on: the rock or block of the cutter's
 * job, a block near the deck, and the player's `target` within reach.
 */
export function workOf(
  { flying, frame, myShip }: Situation,
  field: AsteroidField,
  target: Target | null,
): Work[] {
  if (!flying || !frame || !myShip) return [];
  const { cutting, catch: near } = myShip;
  const ids = [
    cutting.mode === "idle" ? null : cutting.target,
    near && near.distance <= CATCH_NEAR ? near.block : null,
    target?.inRange ? target.asteroid.id : null,
  ];
  return ids.flatMap((id) => {
    if (id === null) return [];
    const rock = field.asteroids.get(id)?.state;
    if (rock) return [{ id, position: new Vector3(...rock.position), radius: rock.radius }];
    const block = frame.blocks.find((b) => b.id === id);
    const entity = frame.entities.find((e) => e.id === id);
    if (!block || !entity) return [];
    return [{ id, position: entity.position, radius: Math.hypot(...block.halfExtents) }];
  });
}

/**
 * The eyes of somebody aboard who doesn't fly the tug. They look around like a
 * passenger: their view turns with the tug. Once their eyes rest on a rock or
 * a block the crew is at work on, the view stays on that one for as long as
 * the head can reach, however the tug turns or drifts. A rock that only sweeps
 * past as the tug turns doesn't catch the eye.
 *
 * The course goes where the view goes. While the player reads a screen the
 * view rides with the tug, and the course stays on the work they looked up from.
 */
export class Watch {
  /** What the eyes are on, and the way there from the eye as of the last frame. */
  private on: { id: EntityId; way: Vector3 } | null = null;
  /** The view stays on what the eyes are on. */
  private stays = false;
  /** Where the eyes would point now if they had kept still on what they're on. */
  private readonly still = new Vector3();

  reset(): void {
    this.on = null;
    this.stays = false;
  }

  /**
   * Turns the view, and the course, for how the tug turned (`tugTurn`, world
   * axes) to `attitude` and moved the player's `eye` (world) since the last
   * frame. Call before the mouse turns the head, then `settle`.
   */
  carry(
    look: Look,
    course: Course,
    tugTurn: Quaternion,
    attitude: Quaternion,
    eye: Vector3,
    work: readonly Work[],
  ): void {
    const { on } = this;
    const found = on && work.find(({ id }) => id === on.id);
    if (!on || !found) this.reset();
    else {
      const way = wayTo(found, eye);
      _turn.setFromUnitVectors(on.way, way);
      on.way.copy(way);
      look.forward(this.still).applyQuaternion(_turn);
    }
    const reading = course.reading;
    if (this.stays && !reading) this.stays = look.follow(_turn, attitude);
    if (!this.stays || reading) look.ride(attitude);
    course.carry(this.stays ? _turn : tugTurn);
  }

  /** Works out what the eyes are on, after the mouse has turned the head and the course has followed. */
  settle(dt: number, look: Look, course: Course, eye: Vector3, work: readonly Work[]): void {
    if (course.reading) return; // what the player looked up from stays theirs
    const gaze = look.forward(_gaze);
    const under = work.filter((w) => gaze.angleTo(wayTo(w, eye)) < sizeOf(w, eye) + SLACK);
    const same = under.find(({ id }) => id === this.on?.id);
    const next = same ?? under[0];
    if (!next) this.reset();
    else {
      // A cab part between the eyes and the rock has the player's eyes instead.
      const rests = same && !course.held && gaze.angleTo(this.still) < RESTING * dt;
      this.on = { id: next.id, way: wayTo(next, eye).clone() };
      this.stays ||= rests === true;
    }
  }
}

/** The way from `eye` to the middle of `work`. */
function wayTo({ position }: Work, eye: Vector3): Vector3 {
  return _way.subVectors(position, eye).normalize();
}

/** Half the angle that `work` fills, seen from `eye`, rad. */
function sizeOf({ position, radius }: Work, eye: Vector3): number {
  return Math.asin(Math.min(radius / position.distanceTo(eye), 1));
}

const _turn = new Quaternion();
const _way = new Vector3();
const _gaze = new Vector3();
