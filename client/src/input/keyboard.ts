import { Vector3 } from "three";

/** Tracks which physical keys (by `KeyboardEvent.code`) are held. */
export class Keyboard {
  private readonly held = new Set<string>();

  constructor(target: Window) {
    target.addEventListener("keydown", (e) => this.held.add(e.code));
    target.addEventListener("keyup", (e) => this.held.delete(e.code));
    // Keyup never arrives if focus leaves mid-press; avoid stuck keys.
    target.addEventListener("blur", () => this.held.clear());
  }

  isHeld(code: string): boolean {
    return this.held.has(code);
  }

  /** -1, 0 or 1 from a pair of opposing keys. */
  axis(negative: string, positive: string): number {
    return Number(this.isHeld(positive)) - Number(this.isHeld(negative));
  }
}

/**
 * PLACEHOLDER bindings: camera-relative movement in three.js camera space
 * (x = right, y = up, -z = forward), length ≤ 1.
 */
export function movementAxes(keys: Keyboard, out = new Vector3()): Vector3 {
  return out
    .set(keys.axis("KeyA", "KeyD"), keys.axis("KeyQ", "KeyE"), keys.axis("KeyW", "KeyS"))
    .clampLength(0, 1);
}
