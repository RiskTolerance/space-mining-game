import { Vector3 } from "three";

/** Tracks which physical keys (by `KeyboardEvent.code`) are held. */
export class Keyboard {
  private readonly held = new Set<string>();
  private readonly pressed = new Set<string>();

  constructor(target: Window) {
    target.addEventListener("keydown", (e) => {
      if (GAME_KEYS.has(e.code)) e.preventDefault(); // no page scroll on Space, no focus jump on Tab
      if (!e.repeat) this.pressed.add(e.code);
      this.held.add(e.code);
    });
    target.addEventListener("keyup", (e) => this.held.delete(e.code));
    // Keyup never arrives if focus leaves mid-press; avoid stuck keys.
    target.addEventListener("blur", () => this.held.clear());
  }

  isHeld(...codes: string[]): boolean {
    return codes.some((c) => this.held.has(c));
  }

  /** True once per physical press. */
  wasPressed(code: string): boolean {
    return this.pressed.delete(code);
  }

  /** -1, 0 or 1 from a pair of opposing keys. */
  axis(negative: string, positive: string): number {
    return Number(this.isHeld(positive)) - Number(this.isHeld(negative));
  }
}

const GAME_KEYS = new Set(["Space", "Tab"]);

/**
 * Camera-relative movement in three.js camera space (x = right, y = up,
 * -z = forward), length ≤ 1.
 */
export function movementAxes(keys: Keyboard, out = new Vector3()): Vector3 {
  return out
    .set(keys.axis("KeyA", "KeyD"), keys.axis("KeyQ", "KeyE"), keys.axis("KeyW", "KeyS"))
    .clampLength(0, 1);
}

export function boostHeld(keys: Keyboard): boolean {
  return keys.isHeld("ShiftLeft", "ShiftRight");
}

export function miningHeld(keys: Keyboard): boolean {
  return keys.isHeld("Space");
}
