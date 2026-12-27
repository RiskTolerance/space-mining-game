import { Vector3 } from "three";

import { KEYS } from "./key-map";

/**
 * Tracks which physical keys (by `KeyboardEvent.code`) are held, out of
 * those `hears` lets through: while the player types or works a panel, the
 * other keys are the page's.
 */
export class Keyboard {
  private readonly held = new Set<string>();
  private pressed: string[] = [];

  constructor(target: Window, hears: (code: string) => boolean) {
    target.addEventListener("keydown", (e) => {
      // macOS sends no keyup for keys pressed or released while Cmd is held,
      // so a Cmd shortcut would leave its letter stuck down. Ignore those.
      // Keys that compose a character are the text field's, Esc included.
      if (e.metaKey || e.isComposing || !hears(e.code)) return;
      if (GAME_KEYS.has(e.code)) e.preventDefault(); // no page scroll on Space, no focus jump on Tab
      if (!e.repeat) this.pressed.push(e.code);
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
    this.pressed = [];
  }

  isHeld(...codes: string[]): boolean {
    return codes.some((c) => this.held.has(c));
  }

  /** The keys pressed since the last call, oldest first: each physical press counts once. */
  takePressed(): readonly string[] {
    const pressed = this.pressed;
    this.pressed = [];
    return pressed;
  }

  /** -1, 0 or 1 from a pair of opposing keys. */
  axis(negative: string, positive: string): number {
    return Number(this.isHeld(positive)) - Number(this.isHeld(negative));
  }
}

const GAME_KEYS = new Set<string>([KEYS.fire, KEYS.switchSeat, KEYS.stopCut]);

/**
 * Camera-relative movement in three.js camera space (x = right, y = up,
 * -z = forward), length ≤ 1.
 */
export function movementAxes(keys: Keyboard, out = new Vector3()): Vector3 {
  return out
    .set(
      keys.axis(KEYS.left, KEYS.right),
      keys.axis(KEYS.down, KEYS.up),
      keys.axis(KEYS.ahead, KEYS.astern),
    )
    .clampLength(0, 1);
}

export function boostHeld(keys: Keyboard): boolean {
  return keys.isHeld(KEYS.burn, KEYS.burnRight);
}

/** The cutter's trigger: the beam on a cut, or despin pulses. */
export function firingHeld(keys: Keyboard): boolean {
  return keys.isHeld(KEYS.fire);
}
