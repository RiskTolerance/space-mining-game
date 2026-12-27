import { describe, expect, it } from "vite-plus/test";

import { NewsFeed, type NewsLine } from "./news-feed";

const line = (text: string, more: Partial<NewsLine> = {}): NewsLine => ({
  about: text,
  text,
  ...more,
});

/** The lines the feed shows until it's empty, each with the seconds it was up. */
function shown(feed: NewsFeed): [string, number][] {
  const lines: [string, number][] = [];
  for (let tenth = 0; tenth < 1000 && feed.showing; tenth++) {
    const { text } = feed.showing;
    if (lines.at(-1)?.[0] === text) lines.at(-1)![1] += 0.1;
    else lines.push([text, 0.1]);
    feed.play(0.1);
  }
  return lines.map(([text, seconds]) => [text, Math.round(seconds)]);
}

describe("the crew's news", () => {
  it("comes one line at a time, faster while more lines wait", () => {
    const feed = new NewsFeed();
    feed.tell(line("a"), 0);
    feed.tell(line("b"), 0);
    feed.tell(line("c", { seconds: 10 }), 0);
    expect(shown(feed)).toEqual([
      ["a", 4],
      ["b", 4],
      ["c", 10],
    ]);
  });

  it("waits for a player who looks away, but not for good", () => {
    const feed = new NewsFeed();
    feed.tell(line("a"), 0);
    feed.play(20, false);
    expect(feed.showing?.text).toBe("a");
    feed.play(0.9);
    expect(feed.showing?.text).toBe("a");
    feed.play(0.2);
    expect(feed.showing).toBeNull();

    feed.tell(line("b"), 0);
    feed.play(25, false);
    expect(feed.showing).toBeNull();
  });

  it("doesn't repeat a line that is up or waits", () => {
    const feed = new NewsFeed();
    for (const text of ["a", "b", "a", "b"]) feed.tell(line(text), 0);
    expect(shown(feed).map(([text]) => text)).toEqual(["a", "b"]);
  });

  it("puts a newer line in the place of an older one about the same thing", () => {
    const feed = new NewsFeed();
    feed.tell(line("P2 left", { about: "P2's seat" }), 0);
    feed.play(5);
    feed.tell(line("P2 is back", { about: "P2's seat" }), 0);
    expect(shown(feed)).toEqual([["P2 is back", 6]]);
  });

  it("lets an answer to the player go first, and then goes on", () => {
    const feed = new NewsFeed();
    feed.tell(line("a"), 0);
    feed.play(2);
    feed.tell(line("no", { answers: true }), 0);
    feed.tell(line("no", { answers: true }), 0);
    expect(shown(feed)).toEqual([
      ["no", 4],
      ["a", 4],
    ]);
  });

  it("says a crewmate's repair once, however many switches the repair takes", () => {
    const feed = new NewsFeed();
    const act = (text: string, now: number) =>
      feed.tell(line(text, { about: "P2's work on power", quiet: 60 }), now);
    act("P2 opened the main breaker", 0);
    act("P2 opened the laser breaker", 40_000);
    act("P2 closed the main breaker", 80_000);
    expect(shown(feed).map(([text]) => text)).toEqual(["P2 opened the main breaker"]);
    act("P2 switched to bus B", 141_000);
    expect(shown(feed).map(([text]) => text)).toEqual(["P2 switched to bus B"]);
  });

  it("drops the oldest waiting line when too much happens at once", () => {
    const feed = new NewsFeed();
    for (const text of ["a", "b", "c", "d", "e", "f"]) feed.tell(line(text), 0);
    expect(shown(feed).map(([text]) => text)).toEqual(["a", "c", "d", "e", "f"]);
  });
});
