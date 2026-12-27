import { Vector3 } from "three";

import { KEYS, RIGHT_BUTTON } from "./key-map";

/**
 * Tracks which physical keys (by `KeyboardEvent.code`) are held, out of
 * those `hears` lets through: while the player types or works a panel, the
 * other keys are the page's.
 */
export class Keyboard {
  private readonly held = new Set<string>();
  /** Held keys that do nothing until the player presses them again. */
  private readonly spent = new Set<string>();
  private pressed: string[] = [];
  private readonly target: Window;
  private readonly hears: (code: string) => boolean;

  constructor(target: Window, hears: (code: string) => boolean) {
    this.target = target;
    this.hears = hears;
    target.addEventListener("keydown", (e) => {
      // macOS sends no keyup for keys pressed or released while Cmd is held,
      // so a Cmd shortcut would leave its letter stuck down. Ignore those.
      // Keys that compose a character are the text field's, Esc included.
      if (e.metaKey || e.isComposing || !hears(e.code)) return;
      if (GAME_KEYS.has(e.code)) e.preventDefault(); // no page scroll on Space, no focus jump on Tab
      if (!e.repeat) {
        this.pressed.push(e.code);
        this.spent.delete(e.code);
      }
      this.held.add(e.code);
    });
    target.addEventListener("keyup", (e) => {
      if (e.key === "Meta") this.releaseAll(); // see above
      else this.held.delete(e.code);
      this.spent.delete(e.code);
    });
    // Keyup never arrives if focus leaves mid-press; avoid stuck keys.
    target.addEventListener("blur", () => this.releaseAll());
  }

  /**
   * Holds the key `RIGHT_BUTTON` while the right mouse button, pressed over
   * `view`, is down, and keeps the browser's context menu off the view. The
   * button may come up anywhere, so any mouse event that says it's up counts.
   */
  watchRightButton(view: EventTarget): void {
    view.addEventListener("contextmenu", (e) => e.preventDefault());
    view.addEventListener("mousedown", (e) => {
      if ((e as MouseEvent).button !== 2 || !this.hears(RIGHT_BUTTON)) return;
      this.spent.delete(RIGHT_BUTTON);
      this.held.add(RIGHT_BUTTON);
    });
    for (const type of ["mouseup", "mousemove"] as const) {
      this.target.addEventListener(type, (e) => {
        if ((e.buttons & 2) === 0) this.held.delete(RIGHT_BUTTON);
      });
    }
  }

  /**
   * Keeps every key that's down now from counting until the player presses it
   * again. Unlike a key let go by `releaseAll`, a spent one stays dead while
   * the browser repeats its keydown.
   */
  spendHeld(): void {
    for (const code of this.held) this.spent.add(code);
  }

  /** Lets go of every key, as if all were released. */
  releaseAll(): void {
    this.held.clear();
    this.pressed = [];
  }

  isHeld(...codes: string[]): boolean {
    return codes.some((c) => this.held.has(c) && !this.spent.has(c));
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

/** How the pilot rolls the tug: -1 to the left, 1 to the right, 0 not at all. */
export function rollAxis(keys: Keyboard): number {
  return keys.axis(KEYS.rollLeft, KEYS.rollRight);
}

/** The pilot turns the tug's nose to where they look, whatever the thrust. */
export function turnHeld(keys: Keyboard): boolean {
  return keys.isHeld(KEYS.turn, KEYS.turnButton);
}

export function boostHeld(keys: Keyboard): boolean {
  return keys.isHeld(KEYS.burn, KEYS.burnRight);
}

/** The cutter's trigger: the beam on a cut, or despin pulses. */
export function firingHeld(keys: Keyboard): boolean {
  return keys.isHeld(KEYS.fire);
}
