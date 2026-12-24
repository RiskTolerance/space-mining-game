import * as THREE from "three";

/** The head's sway after a blow: how fast it rocks, 1/s (about 5 a second), and how soon it stills. */
const SWAY = 32;
const DAMPING = 0.28;
/** Speed the hardest blow gives the head, m/s: a sway of about 2 cm. */
const HARDEST = 0.95;
/** The head never leaves its place by more than this, m, however many blows come. */
const FURTHEST = 0.025;
/** Blows softer than this don't move anyone, 0–1. */
const UNFELT = 0.12;
const STEP = 1 / 240; // s

/**
 * Shakes the crew's heads in their seats after a blow to the hull: a small
 * sway of the eye that dies away in under a second. The eye moves and never
 * turns, so the stars, the reticle and the aim stay where they were while the
 * cab moves round the player. Thrust and the line of sight don't use the
 * camera at all (game/look.ts).
 */
export class Shake {
  /** Where the eye is from its place, m, in the tug's frame. */
  readonly offset = new THREE.Vector3();
  private readonly velocity = new THREE.Vector3();
  private readonly pull = new THREE.Vector3();

  /** A blow of `strength` (0–1) pushed the tug along `push` (unit, tug's frame). */
  hit(push: THREE.Vector3, strength: number): void {
    if (strength < UNFELT) return;
    // The tug is thrown one way and the crew's heads are left behind.
    this.velocity.addScaledVector(push, -HARDEST * strength).clampLength(0, HARDEST);
  }

  /** Stills everything at once. */
  still(): void {
    this.offset.setScalar(0);
    this.velocity.setScalar(0);
  }

  update(dt: number): void {
    if (this.velocity.lengthSq() + this.offset.lengthSq() === 0) return;
    for (let left = dt; left > 0; left -= STEP) {
      const step = Math.min(left, STEP);
      this.pull.copy(this.offset).multiplyScalar(-SWAY * SWAY);
      this.pull.addScaledVector(this.velocity, -2 * DAMPING * SWAY);
      this.velocity.addScaledVector(this.pull, step);
      this.offset.addScaledVector(this.velocity, step).clampLength(0, FURTHEST);
    }
    if (this.velocity.length() < 1e-3 && this.offset.length() < 1e-4) this.still();
  }
}
