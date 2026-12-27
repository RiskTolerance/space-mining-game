import { describe, expect, it } from "vite-plus/test";

import type { InboundMsg } from "../net/connection";
import { Session } from "./session";

describe("a refused vote to wait", () => {
  const session = new Session("", () => {});
  const receive = (msg: object) => session["receive"](msg as InboundMsg);
  const refuse = () => receive({ type: "waitVoteRefused", days: 5, now: 40 });
  let tick = 0;
  const board = (wait: number | null) =>
    receive({
      type: "snapshot",
      tick: ++tick,
      entities: [],
      asteroids: [],
      blocks: [],
      events: [],
      mission: { lastWait: null, board: { wait } },
    });

  it("is remembered until the player votes again or the proposal goes", () => {
    refuse();
    board(40);
    expect(session.missedVote).toEqual({ days: 5, now: 40 });
    session.send({ type: "voteLeave", yes: false });
    expect(session.missedVote).not.toBeNull();
    session.send({ type: "voteWait", yes: true, days: 40 });
    expect(session.missedVote).toBeNull();
    refuse();
    board(null);
    expect(session.missedVote).toBeNull();
  });
});
