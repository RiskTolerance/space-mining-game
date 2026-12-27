import { afterEach, beforeEach, describe, expect, it, vi } from "vite-plus/test";

import type { InboundMsg } from "../net/connection";
import type { ClientMsg } from "../net/protocol/ClientMsg";
import { PROTOCOL_VERSION } from "../net/protocol/ProtocolVersion";
import type { DockPhase } from "../net/protocol/DockPhase";
import { Session } from "./session";

/** What a browser tab keeps for its pages. */
function tabStorage(kept = new Map<string, string>()): Storage {
  return {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
  } as unknown as Storage;
}

describe("the greeting", () => {
  let tab = tabStorage();
  beforeEach(() => {
    tab = tabStorage();
    vi.stubGlobal("sessionStorage", tab);
  });
  afterEach(() => vi.unstubAllGlobals());

  /** A page in the tab, with what its connection sends. */
  function page() {
    const session = new Session("", () => {});
    const sent: ClientMsg[] = [];
    session["connection"].send = (msg) => sent.push(msg) > 0;
    /** Connects, and returns the first thing the server hears. */
    const greet = () => {
      sent.length = 0;
      session["statusChanged"]("open");
      const [hello] = sent;
      if (hello?.type !== "hello") throw new Error("the server heard no greeting");
      return hello;
    };
    const welcome = (protocolVersion = PROTOCOL_VERSION) =>
      session["receive"]({
        type: "welcome",
        protocolVersion,
        playerId: 1,
        tickRate: 30,
        rules: {},
      } as InboundMsg);
    return { greet, welcome };
  }

  it("shows a token of the page's own, the same each time the page connects", () => {
    const [one, other] = [page(), page()];
    const { token, was } = one.greet();
    expect(token).toMatch(/^[0-9a-f]{32}$/);
    expect(was).toBeNull();
    one.welcome();
    expect(one.greet()).toMatchObject({ token, was: null });
    expect(other.greet().token).not.toBe(token);
  });

  it("shows the token of the page before a reload, until the server has given a seat", () => {
    const first = page();
    const { token } = first.greet();
    first.welcome();
    const reloaded = page();
    expect(reloaded.greet().was).toBe(token);
    expect(reloaded.greet().was, "the crew was full, so the page asks again").toBe(token);
    reloaded.welcome();
    expect(reloaded.greet().was).toBeNull();
  });

  it("keeps the old token while the server speaks another protocol", () => {
    const first = page();
    const { token } = first.greet();
    first.welcome();
    page().welcome(PROTOCOL_VERSION + 1);
    expect(page().greet().was).toBe(token);
  });

  it("goes without the tab's token when that is no token, or can't be read", () => {
    tab.setItem("space-sim.seat", "not a token");
    expect(page().greet().was).toBeNull();
    vi.stubGlobal("sessionStorage", undefined);
    const blocked = page();
    blocked.welcome();
    expect(blocked.greet().was).toBeNull();
  });
});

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

describe("news of the crew", () => {
  const session = new Session("", () => {});
  const receive = (msg: object) => session["receive"](msg as InboundMsg);
  /** P1, the local player, flies tug 1, and P2 cuts. */
  const aboard = () => {
    receive({
      type: "welcome",
      protocolVersion: PROTOCOL_VERSION,
      playerId: 11,
      tickRate: 30,
      rules: {},
    });
    receive({
      type: "snapshot",
      tick: 1,
      entities: [],
      players: [
        { id: 11, slot: 0, ship: 7, seat: "pilot" },
        { id: 12, slot: 1, ship: 7, seat: "cutter" },
      ],
      asteroids: [],
      blocks: [],
      events: [],
      ships: [{ id: 7, tug: 0, pilot: 11, cutter: 12, dock: "docked", cargo: {} }],
      mission: { lastWait: null, board: { wait: null } },
    });
    return () => session.situation(performance.now()).news?.text ?? null;
  };
  const opened = (player: number, ship = 7) => ({
    type: "systemEvent",
    ship,
    event: { kind: "acted", player, action: { kind: "setMain", closed: false } },
  });

  it("shows what the server tells, and forgets that with a fresh seat", () => {
    const line = aboard();
    expect(line()).toBeNull();
    receive({ type: "news", kind: "left", who: 1, tug: 0, seat: "cutter", empty: false });
    expect(line()).toBe("P2 left · tug 1 has no cutter");
    expect(aboard()()).toBeNull();
  });

  it("names a crewmate who starts on a repair in the player's tug", () => {
    const line = aboard();
    line();
    receive(opened(11));
    expect(line(), "the player's own work is no news").toBeNull();
    receive(opened(12, 8));
    expect(line(), "nor is the other tug's").toBeNull();
    receive(opened(12));
    expect(line()).toBe("P2 opened the main breaker");
  });

  it("says why the player can't change tugs, and waits while a launch is refused", () => {
    const line = aboard();
    receive({ type: "seatRefused", reason: { kind: "tugOut", tug: 1 } });
    receive({ type: "launchRefused", by: 8 });
    expect(line()).toBeNull();
    session.launchHeldBy = null;
    expect(line()).toBe("You can't change tugs · tug 2 is out in the belt");
  });
});
