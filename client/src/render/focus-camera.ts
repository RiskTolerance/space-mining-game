import * as THREE from "three";

import { type ScreenPlane, squareOn } from "./screen-plane";

/** Seconds the camera takes between the seat and a screen. */
const EASE_SECONDS = 0.35;

/**
 * Moves the cab's camera between the seat's eye and a screen. Only the
 * picture moves: the player's gaze, which thrust and the line of sight
 * follow, stays theirs (game/look.ts).
 */
export class FocusCamera {
  /** The screen the camera is on or heading to; null for the seat. */
  screen: ScreenPlane | null = null;

  /** How far along the move is, 0..1. */
  private progress = 1;
  private readonly fromPosition = new THREE.Vector3();
  private readonly fromQuaternion = new THREE.Quaternion();

  /** The camera has arrived. */
  get settled(): boolean {
    return this.progress >= 1;
  }

  /** Heads for `screen`, or for the seat if null, from wherever `camera` is now. */
  headFor(screen: ScreenPlane | null, camera: THREE.Camera): void {
    if (screen === this.screen) return;
    this.screen = screen;
    this.progress = 0;
    this.fromPosition.copy(camera.position);
    this.fromQuaternion.copy(camera.quaternion);
  }

  /** Back in the seat at once. */
  reset(): void {
    this.screen = null;
    this.progress = 1;
  }

  /** Places `camera` after `dt` more seconds, for a player at `eye` with their head turned to `head`. */
  place(
    camera: THREE.PerspectiveCamera,
    eye: THREE.Vector3,
    head: THREE.Quaternion,
    dt: number,
  ): void {
    if (this.screen) {
      squareOn(this.screen, camera.fov, camera.aspect, camera.position, camera.quaternion);
    } else {
      camera.position.copy(eye);
      camera.quaternion.copy(head);
    }
    if (!this.settled) {
      this.progress = Math.min(this.progress + dt / EASE_SECONDS, 1);
      const back = 1 - THREE.MathUtils.smoothstep(this.progress, 0, 1);
      camera.position.lerp(this.fromPosition, back);
      camera.quaternion.slerp(this.fromQuaternion, back);
    }
    camera.updateMatrixWorld();
  }
}
