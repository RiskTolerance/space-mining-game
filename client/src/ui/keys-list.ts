/** The parts of the list of keys, each for something that a crew does, in the list's order. */
export const KEY_GROUPS = ["look", "launch", "board", "shop", "fly", "cut", "cab", "crew"] as const;
export type KeyGroup = (typeof KEY_GROUPS)[number];

/** How long each group of keys stays up for somebody new to its keys, s of play. */
const NEWCOMER = 240;
const STORAGE_KEY = "space-sim.keys-known";

/**
 * Which groups of keys are on the page. A group is up while it's of use, until
 * the player has had it for a newcomer's minutes: so a job that comes later
 * brings back only the keys that are new. The player brings up every group of
 * use, or puts the list away. This browser remembers which groups are known.
 */
export class KeysList {
  /** The groups on the page, in the list's order. A change makes a new array. */
  shown: readonly KeyGroup[] = [];
  private useful: readonly KeyGroup[] = [];
  /** The player asked for the whole list. */
  private asked = false;
  /** What is left of each group's minutes, s. */
  private readonly left = new Map<KeyGroup, number>();

  constructor() {
    const known = knownGroups();
    for (const group of KEY_GROUPS) this.left.set(group, known.includes(group) ? 0 : NEWCOMER);
  }

  /** Counts `dt` seconds of play in which the groups `useful` are of use. */
  play(dt: number, useful: readonly KeyGroup[]): void {
    this.useful = useful;
    let learned = false;
    for (const group of this.shown) {
      const left = this.left.get(group)!;
      if (left <= 0) continue;
      this.left.set(group, left - dt);
      learned ||= left <= dt;
    }
    if (learned) this.remember();
    this.update();
  }

  /** Puts the list away, whose keys the player then knows, or brings up every group of use. */
  toggle(): void {
    this.asked = this.shown.length === 0;
    if (!this.asked) {
      for (const group of this.shown) this.left.set(group, 0);
      this.remember();
    }
    this.update();
  }

  private update(): void {
    const next = this.useful.filter((group) => this.asked || this.left.get(group)! > 0);
    if (next.join() !== this.shown.join()) this.shown = next;
  }

  private remember(): void {
    try {
      const known = KEY_GROUPS.filter((group) => this.left.get(group)! <= 0);
      localStorage.setItem(STORAGE_KEY, known.join(" "));
    } catch {
      // Storage blocked: the groups come up again on the next visit.
    }
  }
}

/** The groups that this browser's player knows. */
function knownGroups(): readonly KeyGroup[] {
  try {
    const known = localStorage.getItem(STORAGE_KEY) ?? "";
    // "yes" stood for the whole list, which left out the cutter's keys in the pilot's seat.
    if (known === "yes") return KEY_GROUPS.filter((group) => group !== "cut");
    const names = known.split(" ");
    return KEY_GROUPS.filter((group) => names.includes(group));
  } catch {
    return [];
  }
}
