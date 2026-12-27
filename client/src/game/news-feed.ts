/** Seconds that a line stays up, unless the line says otherwise. */
const READING_TIME = 6;
/** Lines go by this much faster while others wait. */
const HURRY = 1.5;
/** A line lasts this many times as long while the player looks away from it. */
const PATIENCE = 4;
/** Of more lines than this, the oldest that waits is dropped: by its turn, it would be old news. */
const LONGEST = 5;

/** One short line for the player about what somebody else did. */
export interface NewsLine {
  /** What the line is about. A newer line about the same thing takes an older one's place. */
  about: string;
  text: string;
  /** Seconds the line stays up. */
  seconds?: number;
  /**
   * Seconds in which the player hears nothing more about the same thing: a
   * repair takes a crewmate several switches. Each newer line starts them over.
   */
  quiet?: number;
  /** The line answers what the player just asked for, so it comes before any news. */
  answers?: boolean;
  /** The crew's log on the systems panel says the same. */
  logged?: boolean;
}

/** The lines of crew news, one on show at a time. */
export class NewsFeed {
  private lines: { line: NewsLine; left: number }[] = [];
  /** When each line with a `quiet` time last came, ms. */
  private readonly heard = new Map<string, number>();

  /** The line to show now. */
  get showing(): NewsLine | null {
    return this.lines[0]?.line ?? null;
  }

  /** Takes in a line at `now`, ms. */
  tell(line: NewsLine, now: number): void {
    if (line.quiet !== undefined) {
      const last = this.heard.get(line.about) ?? -Infinity;
      this.heard.set(line.about, now);
      if (now - last < line.quiet * 1000) return;
    }
    const entry = { line, left: line.seconds ?? READING_TIME };
    const at = this.lines.findIndex((x) => x.line.about === line.about);
    if (line.answers) {
      if (at >= 0) this.lines.splice(at, 1);
      this.lines.unshift(entry);
    } else if (at < 0) {
      this.lines.push(entry);
    } else if (this.lines[at]!.line.text !== line.text) {
      this.lines[at] = entry;
    }
    if (this.lines.length > LONGEST) this.lines.splice(1, 1);
  }

  /** Counts `dt` seconds of the showing line's time; `seen` is whether the line is in the player's view. */
  play(dt: number, seen = true): void {
    const first = this.lines[0];
    if (!first) return;
    first.left -= (seen ? dt : dt / PATIENCE) * (this.lines.length > 1 ? HURRY : 1);
    if (first.left <= 0) this.lines.shift();
  }

  /** Forgets every line: the server gave us a fresh seat. */
  clear(): void {
    this.lines = [];
    this.heard.clear();
  }
}
