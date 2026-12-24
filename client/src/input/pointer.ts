/**
 * Mouse look under pointer lock. A click on the 3D view takes the pointer
 * (`canTake` can refuse, say while a menu is open); Esc gives it back,
 * which the browser handles. Movement adds up between frames until `take`,
 * and the wheel until `takeNotches`.
 */
export class Pointer {
  private dx = 0;
  private dy = 0;
  private notches = 0;
  private readonly element: HTMLElement;

  constructor(element: HTMLElement, canTake: () => boolean) {
    this.element = element;
    element.addEventListener("click", () => {
      if (!this.locked && canTake()) void this.lock();
    });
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
