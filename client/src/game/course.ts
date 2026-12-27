import { Euler, MathUtils, Quaternion, Vector3 } from "three";

import type { Look } from "./look";

/** A head turning faster than this is sweeping from one thing to another, rad/s. */
const SWEEP = 0.5;
/** A head turning slower than this is as good as still, rad/s. */
const STILL = 0.1;
/** Evens out the mouse's uneven reports, s. */
const RATE_SMOOTHING = 0.035;
/** A sweep is taken to land where it would be this much later, s. */
const LOOK_AHEAD = 0.15;
/** How far back a sweep's start is remembered, s: longer than any glance at a screen takes. */
const MEMORY = 0.6;
/** A sweep began up to this long before it was fast enough to tell, s. */
const ONSET = 0.05;
/** A course held for a sweep waits at most this long for the head to settle, s. */
const SETTLE = 0.35;
/** The course eases back onto the gaze over this long, s. */
const EASE = 0.3;
/** A look out between two glances at the cab says where the pilot means to go once it lasts this long, s. */
const LOOK_OUT = 0.05;

/**
 * The way the pilot means to go: thrust, the nose and the line of sight that
 * picks targets all follow the course. The course is the gaze, except while
 * the player looks at part of the cab: then the course stays where they last
 * looked out of the window, so reading a screen or pressing a switch under
 * way doesn't turn the tug. A pilot who holds the nose to their line of sight
 * means the gaze itself, whatever part of the cab it crosses: the course stays
 * on the gaze, or nobody could turn the nose down past the screens.
 *
 * A glance is a quick sweep of the head, and on its way to a screen the gaze
 * crosses the view. A sweep heading for the cab therefore stops steering
 * before it lands, and the course goes back to where the sweep began.
 *
 * Like the gaze, a course that is held takes its roll from the tug, so up and
 * right stay the tug's own when the pilot rolls while reading a screen.
 *
 * A tug in its berth goes out nose first: there a held course is the nose
 * (`alongNose`), so a pilot can launch while they read a screen.
 */
export class Course {
  /** The course in world axes, like `Look.gaze`. */
  readonly direction = new Quaternion();

  /** `turning` waits for a sweep to end, `easing` is on the way back to the gaze. */
  private phase: "free" | "held" | "turning" | "easing" = "free";
  /** Seconds in this phase. */
  private time = 0;
  /** How fast the mouse turns the head, rad/s: yaw to the right and pitch down are positive. */
  private yawRate = 0;
  private pitchRate = 0;
  /** Where the gaze has been since the head last kept still, newest first. */
  private trail: { age: number; gaze: Quaternion }[] = [];
  private readonly easeFrom = new Quaternion();
  /** The tug's attitude at the last update. */
  private readonly tug = new Quaternion();
  private eyesOnCab = false;

  /** The course isn't the gaze: the player is looking at part of the cab, or just has. */
  get held(): boolean {
    return this.phase !== "free";
  }

  /**
   * The player has turned their eyes to part of the cab. False when the tug's
   * own turn or roll brought the cab under a still gaze: those eyes are on
   * the world outside.
   */
  get reading(): boolean {
    return this.eyesOnCab;
  }

  /** Puts a held course along the nose of a tug at `attitude`. */
  alongNose(attitude: Quaternion): void {
    if (this.held) this.direction.copy(attitude);
  }

  /** Turns the course, and where the gaze has been, by `turn` (world axes), for a player whose view goes with the tug. */
  carry(turn: Quaternion): void {
    this.direction.premultiply(turn);
    this.easeFrom.premultiply(turn);
    for (const { gaze } of this.trail) gaze.premultiply(turn);
  }

  /** Puts the course on `gaze` and forgets what came before. */
  reset(gaze: Quaternion): void {
    this.enter("free");
    this.direction.copy(gaze);
    this.eyesOnCab = false;
    this.trail = [];
    this.yawRate = this.pitchRate = 0;
  }

  /**
   * Moves the course on by `dt` seconds. `dx` and `dy` are how far the mouse
   * turned the head this frame, rad (right and down positive); `onCab` says
   * whether a direction from the seat's eye, ship-local, meets part of the
   * cab; `steering` is whether anything follows the course right now; and
   * `pointing` is whether the pilot holds the nose to their line of sight.
   */
  update(
    dt: number,
    look: Look,
    dx: number,
    dy: number,
    onCab: (direction: Vector3) => boolean,
    steering: boolean,
    pointing: boolean,
  ): void {
    if (dt <= 0) return;
    const follow = 1 - Math.exp(-dt / RATE_SMOOTHING);
    this.yawRate += (dx / dt - this.yawRate) * follow;
    this.pitchRate += (dy / dt - this.pitchRate) * follow;
    const headRate = Math.hypot(this.yawRate, this.pitchRate);
    const sweeping = headRate > SWEEP;
    const tug = tugOf(look, _tug);
    const tugRate = tug.angleTo(this.tug) / dt;
    this.tug.copy(tug);
    this.remember(dt, look.gaze, sweeping);
    this.time += dt;
    if (pointing) {
      this.enter("free");
      this.eyesOnCab = false;
      this.direction.copy(look.gaze);
      return;
    }

    const looking = onCab(_forward.set(0, 0, -1).applyQuaternion(look.head));
    const heading = !looking && sweeping && onCab(this.landing(look));

    switch (this.phase) {
      case "free":
        if (looking || heading) {
          // The frame before, if the tug's own turn brought the cab under a
          // still gaze; where the sweep began, if the head turned to it.
          if (sweeping) this.direction.copy(this.trail.at(-1)!.gaze);
          this.enter(looking ? "held" : "turning");
        }
        break;
      case "held":
        if (!looking) this.enter("turning");
        break;
      case "turning":
        if (looking) this.enter("held");
        else if (!sweeping || this.time > SETTLE) {
          this.easeFrom.copy(this.direction);
          this.enter("easing");
        }
        break;
      case "easing":
        if (looking || heading) {
          // A second glance goes back to where the pilot looked out between the two.
          const lookedOut = sweeping && this.time >= LOOK_OUT;
          this.direction.copy(lookedOut ? this.trail.at(-1)!.gaze : this.easeFrom);
          this.enter(looking ? "held" : "turning");
        }
        break;
    }

    if (this.phase !== "held") this.eyesOnCab = false;
    else if (sweeping || headRate > Math.max(STILL, tugRate)) this.eyesOnCab = true;

    if (this.phase === "easing") {
      // With nothing under way there's nothing to turn smoothly.
      const share = steering ? this.time / EASE : 1;
      if (share >= 1) this.enter("free");
      else {
        const eased = MathUtils.smoothstep(share, 0, 1);
        rollWithTug(this.easeFrom, look);
        this.direction.slerpQuaternions(this.easeFrom, look.gaze, eased);
      }
    }
    if (this.phase === "free") this.direction.copy(look.gaze);
    else rollWithTug(this.direction, look);
  }

  /** The way the pilot means to go, in world axes. */
  forward(out = new Vector3()): Vector3 {
    return out.set(0, 0, -1).applyQuaternion(this.direction);
  }

  private enter(phase: Course["phase"]): void {
    this.phase = phase;
    this.time = 0;
  }

  /** Where the line of sight lands if the head keeps turning, ship-local. */
  private landing(look: Look): Vector3 {
    _euler.setFromQuaternion(look.head, "YXZ");
    _euler.x -= this.pitchRate * LOOK_AHEAD;
    _euler.y -= this.yawRate * LOOK_AHEAD;
    return _forward.set(0, 0, -1).applyEuler(_euler);
  }

  private remember(dt: number, gaze: Quaternion, sweeping: boolean): void {
    const oldest = sweeping ? MEMORY : ONSET;
    for (const past of this.trail) past.age += dt;
    while (this.trail.length > 0 && this.trail.at(-1)!.age > oldest) this.trail.pop();
    this.trail.unshift({ age: 0, gaze: gaze.clone() });
  }
}

/** The attitude of the tug that `look`'s head sits in. */
function tugOf(look: Look, out: Quaternion): Quaternion {
  return out.copy(look.head).invert().premultiply(look.gaze);
}

/** Turns `view` about its own line of sight to the roll a head in the tug's seat would have there. */
function rollWithTug(view: Quaternion, look: Look): void {
  const tug = tugOf(look, _tug);
  _euler.setFromQuaternion(view.premultiply(_toTug.copy(tug).invert()), "YXZ");
  _euler.z = 0;
  view.setFromEuler(_euler).premultiply(tug);
}

const _forward = new Vector3();
const _euler = new Euler(0, 0, 0, "YXZ");
const _tug = new Quaternion();
const _toTug = new Quaternion();
