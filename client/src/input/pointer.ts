/**
 * Mouse look under pointer lock. A click on the 3D view takes the pointer
 * (`canTake` can refuse, say while a menu is open); Esc gives it back,
 * which the browser handles. While a panel has the mouse, `suspend` and
 * `resume` lend it out and take it back. Movement adds up between frames until `take`,
 * and the wheel until `takeNotches`.
 */
export class Pointer {
  private dx = 0;
  private dy = 0;
  private notches = 0;
  /** `suspend` freed the mouse, so `resume` takes it again. */
  private suspended = false;
  private readonly element: HTMLElement;
  /** Where the free mouse is over the view, -1 to 1 right and up; null while it's elsewhere. */
  cursor: { x: number; y: number } | null = null;

  /** `onClick` hears the main button's clicks on the view that don't take the mouse. */
  constructor(element: HTMLElement, canTake: () => boolean, onClick: () => void) {
    this.element = element;
    element.addEventListener("click", (e) => {
      // While the page has the mouse, Chrome sends a click for the right button
      // too, and that button turns the tug.
      if (e.button !== 0) return;
      if (!this.locked && canTake()) void this.lock();
      else onClick();
    });
    element.addEventListener("mousemove", (e) => {
      const { clientWidth, clientHeight } = element;
      this.cursor = {
        x: (e.offsetX / clientWidth) * 2 - 1,
        y: 1 - (e.offsetY / clientHeight) * 2,
      };
    });
    element.addEventListener("mouseleave", () => (this.cursor = null));
    element.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        this.notches -= Math.sign(e.deltaY);
      },
      { passive: false },
    );
    document.addEventListener("mousemove", (e) => {
      if (!this.locked) return;
      this.dx += e.movementX;
      this.dy += e.movementY;
    });
    document.addEventListener("pointerlockchange", () => {
      // Movement from before the change would jolt the view.
      this.dx = this.dy = 0;
    });
  }

  get locked(): boolean {
    return document.pointerLockElement === this.element;
  }

  /** Mouse movement since the last call, in CSS pixels (right and down positive). */
  take(): { dx: number; dy: number } {
    const moved = { dx: this.dx, dy: this.dy };
    this.dx = this.dy = 0;
    return moved;
  }

  /** Wheel notches since the last call (positive: rolled away from you). */
  takeNotches(): number {
    const notches = this.notches;
    this.notches = 0;
    return notches;
  }

  release(): void {
    if (this.locked) document.exitPointerLock();
  }

  /** Frees the mouse for a while, noting whether the view had it. */
  suspend(): void {
    this.suspended = this.locked;
    this.release();
  }

  /**
   * Takes the mouse again if `suspend` freed it. Browsers allow that without
   * a click, because the page let the mouse go rather than the player; one
   * that refuses leaves the mouse free, and a click takes it.
   */
  resume(): void {
    if (this.suspended) void this.lock();
    this.suspended = false;
  }

  /** Raw mouse movement where the browser offers it (no OS acceleration), else the default. */
  private async lock(): Promise<void> {
    try {
      await this.element.requestPointerLock({ unadjustedMovement: true });
    } catch {
      try {
        await this.element.requestPointerLock();
      } catch {
        // Refused (too soon after leaving lock, or not allowed): the next click tries again.
      }
    }
  }
}
