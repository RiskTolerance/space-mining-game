import { describe, expect, it } from "vite-plus/test";

import { watchActivity } from "./activity";

/** A page whose clock the test sets, and how many reports went out. */
function page(connected = () => true) {
  const target = new EventTarget();
  const state = { now: 0, reports: 0 };
  watchActivity(
    target,
    () => {
      if (!connected()) return false;
      state.reports += 1;
      return true;
    },
    () => state.now,
  );
  const touch = (type: string, movement = 0) =>
    target.dispatchEvent(Object.assign(new Event(type), { movementX: movement, movementY: 0 }));
  return { state, touch };
}

describe("the player's activity", () => {
  it("is reported at once, then every few seconds while it lasts", () => {
    const { state, touch } = page();
    touch("keydown");
    expect(state.reports).toBe(1);
    for (state.now = 0; state.now < 10_000; state.now += 100) touch("mousemove", 3);
    expect(state.reports).toBe(2);
  });

  it("doesn't include a cursor the page moved under", () => {
    const { state, touch } = page();
    touch("mousemove", 0);
    expect(state.reports).toBe(0);
  });

  it("is reported again at the next touch if it couldn't be sent", () => {
    let connected = false;
    const { state, touch } = page(() => connected);
    touch("mousedown");
    connected = true;
    touch("mousedown");
    expect(state.reports).toBe(1);
  });
});
