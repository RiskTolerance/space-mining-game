/** How long the list of keys stays up for somebody new, s of play. */
const NEWCOMER = 240;
const STORAGE_KEY = "space-sim.keys-known";

/**
 * Whether the list of keys is on the page: for a newcomer's first minutes of
 * play, and whenever the player asks for it. This browser remembers who has
 * had those minutes, or has put the list away.
 */
export class KeysList {
  shown: boolean;
  private left: number;

  constructor() {
    this.left = known() ? 0 : NEWCOMER;
    this.shown = this.left > 0;
  }

  /** Counts `dt` seconds of play toward the newcomer's minutes. */
  play(dt: number): void {
    if (this.left <= 0) return;
    this.left -= dt;
    if (this.left <= 0) this.put(false);
  }

  toggle(): void {
    this.put(!this.shown);
  }

  private put(shown: boolean): void {
    this.shown = shown;
    this.left = 0;
    try {
      localStorage.setItem(STORAGE_KEY, "yes");
    } catch {
      // Storage blocked: the list comes up again on the next visit.
    }
  }
}

function known(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) !== null;
  } catch {
    return false;
  }
}
