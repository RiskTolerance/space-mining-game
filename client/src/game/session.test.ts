import { describe, expect, it } from "vite-plus/test";

import type { InboundMsg } from "../net/connection";
import type { DockPhase } from "../net/protocol/DockPhase";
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

describe("a refused launch", () => {
  const session = new Session("", () => {});
  const receive = (msg: object) => session["receive"](msg as InboundMsg);
  let tick = 0;
  const other = (dock: DockPhase) =>
    receive({
      type: "snapshot",
      tick: ++tick,
      entities: [],
      asteroids: [],
      blocks: [],
      events: [],
      ships: [{ id: 7, dock, cutting: { scan: null } }],
      mission: { lastWait: null, board: { wait: null } },
    });

  it("is explained for as long as the other tug is on its way into its berth", () => {
    other("berthing");
    expect(session.launchHeldBy).toBeNull();
    receive({ type: "launchRefused", by: 7 });
    other("berthing");
    expect(session.launchHeldBy).toBe(7);
    other("docked");
    expect(session.launchHeldBy).toBeNull();
  });
});
