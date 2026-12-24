import { describe, expect, it } from "vite-plus/test";

import { ActionQueue, type UiAction } from "./actions";

describe("ActionQueue", () => {
  it("hands over every action once, in the order asked", () => {
    const queue = new ActionQueue<UiAction>();
    queue.push({ kind: "scan" });
    queue.push({ kind: "cutBlock", block: 1 });
    expect(queue.take()).toEqual([{ kind: "scan" }, { kind: "cutBlock", block: 1 }]);
    expect(queue.take()).toEqual([]);
  });

  it("keeps an action pushed while the taken ones are carried out for the next take", () => {
    const queue = new ActionQueue<number>();
    queue.push(1);
    queue.push(2);
    const done: number[] = [];
    for (const n of queue.take()) {
      done.push(n);
      queue.push(n + 10);
    }
    expect(done).toEqual([1, 2]);
    expect(queue.take()).toEqual([11, 12]);
  });
});
