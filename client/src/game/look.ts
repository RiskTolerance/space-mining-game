import { Euler, MathUtils, Quaternion, Vector3 } from "three";

/** How far a strapped-in head turns from straight ahead, in radians. */
const PITCH_DOWN = -1.0; // about 57°
const PITCH_UP = 1.2; // about 69°
const YAW = 2.3; // about 130° either way
/** With no seat to be strapped into, look anywhere but straight up or down. */
const FREE_PITCH = 1.5;

/** Radians of head turn per CSS pixel of mouse movement. */
export const MOUSE_SENSITIVITY = 0.0022;

/**
 * Where the local player is looking. The gaze is held in world space, so it
 * stays on the stars while the tug turns under it, clamped to how far a
 * strapped-in head can turn: the mouse stops at the limit, and if the tug
 * turns further the limit drags the gaze along. Roll always comes from the
 * tug, because heads don't counter-roll. A gaze that should go with the tug
 * instead takes `ride` every frame (see `Head`).
 *
 * Thrust and the line of sight use the gaze, never the render camera, so
 * nothing that moves the camera (shake, g-lag) can steer the tug.
 */
export class Look {
  /** World-space gaze. */
  readonly gaze = new Quaternion();
  /** The gaze relative to the seat. Seats face the nose, so this is ship-local. */
  readonly head = new Quaternion();

  private readonly euler = new Euler(0, 0, 0, "YXZ");
  private readonly local = new Quaternion();

  /** Looks straight ahead from the seat. */
  reset(attitude: Quaternion): void {
    this.head.identity();
    this.gaze.copy(attitude);
  }

  /** Keeps the head still in its seat while the tug turns to `attitude`, so the gaze turns too. */
  ride(attitude: Quaternion): void {
    this.gaze.copy(attitude).multiply(this.head);
  }

  /**
   * Turns the gaze by `turn` (world axes), if the head can reach there from a
   * seat in a tug at `attitude`. Returns whether it can.
   */
  follow(turn: Quaternion, attitude: Quaternion): boolean {
    this.local.copy(attitude).invert().multiply(turn).multiply(this.gaze);
    const { x: pitch, y: yaw } = this.euler.setFromQuaternion(this.local, "YXZ");
    if (pitch < PITCH_DOWN || pitch > PITCH_UP || Math.abs(yaw) > YAW) return false;
    this.gaze.premultiply(turn);
    return true;
  }

  /**
   * Turns the head by the mouse movement (radians; right and down are
   * positive) and clamps it against the tug's current `attitude`. With no
   * tug, the head turns freely.
   */
  update(dx: number, dy: number, attitude: Quaternion | null): void {
    if (!attitude) {
      this.euler.setFromQuaternion(this.gaze, "YXZ");
      this.euler.set(
        MathUtils.clamp(this.euler.x - dy, -FREE_PITCH, FREE_PITCH),
        this.euler.y - dx,
        0,
      );
      this.gaze.setFromEuler(this.euler);
      this.head.copy(this.gaze);
      return;
    }
    // Yaw, then pitch, then roll (dropped): roll is about the line of
    // sight, so dropping it leaves where you look unchanged.
    this.local.copy(attitude).invert().multiply(this.gaze);
    this.euler.setFromQuaternion(this.local, "YXZ");
    this.euler.set(
      MathUtils.clamp(this.euler.x - dy, PITCH_DOWN, PITCH_UP),
      MathUtils.clamp(this.euler.y - dx, -YAW, YAW),
      0,
    );
    this.head.setFromEuler(this.euler);
    this.gaze.copy(attitude).multiply(this.head);
  }

  /** How far the head is turned to port of straight ahead, radians. */
  get yaw(): number {
    return this.euler.setFromQuaternion(this.head, "YXZ").y;
  }

  /** The line of sight, in world axes. */
  forward(out = new Vector3()): Vector3 {
    return out.set(0, 0, -1).applyQuaternion(this.gaze);
  }
}
