import { Vector3 } from "three";

/** Tracks which physical keys (by `KeyboardEvent.code`) are held. */
export class Keyboard {
  private readonly held = new Set<string>();
  private readonly pressed = new Set<string>();

  constructor(target: Window) {
    target.addEventListener("keydown", (e) => {
      // macOS sends no keyup for keys pressed or released while Cmd is held,
      // so a Cmd shortcut would leave its letter stuck down. Ignore those.
      if (e.metaKey) return;
      if (GAME_KEYS.has(e.code)) e.preventDefault(); // no page scroll on Space, no focus jump on Tab
      if (!e.repeat) this.pressed.add(e.code);
      this.held.add(e.code);
    });
    target.addEventListener("keyup", (e) => {
      if (e.key === "Meta") this.releaseAll(); // see above
      else this.held.delete(e.code);
    });
    // Keyup never arrives if focus leaves mid-press; avoid stuck keys.
    target.addEventListener("blur", () => this.releaseAll());
  }

  /** Lets go of every key, as if all were released. */
  releaseAll(): void {
    this.held.clear();
    this.pressed.clear();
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

const GAME_KEYS = new Set(["Space", "Tab", "Backspace"]);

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

/** The cutter's trigger: the beam on a cut, or despin pulses. */
export function firingHeld(keys: Keyboard): boolean {
  return keys.isHeld("Space");
}
