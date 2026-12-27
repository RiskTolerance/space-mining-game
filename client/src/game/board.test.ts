import { describe, expect, it } from "vite-plus/test";

import type { DepartureState } from "../net/protocol/DepartureState";
import type { Line } from "../net/protocol/Line";
import type { MissionState } from "../net/protocol/MissionState";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { ShipState } from "../net/protocol/ShipState";
import type { VoteCount } from "../net/protocol/VoteCount";
import type { WaitChange } from "../net/protocol/WaitChange";
import type { WaitPreview } from "../net/protocol/WaitPreview";
import {
  ballot,
  changedByWait,
  consequences,
  countWords,
  dayCount,
  formatAboard,
  formatNeeded,
  holdText,
  nearestWait,
  presetWaits,
  standing,
  voteCall,
  waitChange,
  waitUses,
  whenItPasses,
  wouldDecide,
} from "./board";

const PLAYERS = [
  { id: 11, slot: 0, idle: false },
  { id: 12, slot: 1, idle: false },
  { id: 13, slot: 2, idle: false },
] as unknown as PlayerState[];
const SHIPS = [
  { id: 1, tug: 0, dock: "docked", pilot: 11, cutter: null },
  { id: 2, tug: 1, dock: "out", pilot: 12, cutter: 13 },
] as unknown as ShipState[];

describe("the board's figures", () => {
  it("never show a line as met when it isn't", () => {
    expect([formatAboard(71.99), formatNeeded(72)]).toEqual(["71.9", "72.0"]);
    expect([formatAboard(1299.9), formatNeeded(1299.95)]).toEqual(["1299", "1300"]);
    expect([formatNeeded(71.91), formatNeeded(99.95), formatNeeded(0)]).toEqual([
      "72.0",
      "100.0",
      "0.0",
    ]);
    // Rounding slack left by the arithmetic doesn't show.
    expect([formatAboard(71.99999999), formatNeeded(72.00000001)]).toEqual(["72.0", "72.0"]);
  });

  it("count days in words", () => {
    expect([1, 5, 3.44, 59.99, 0.96].map(dayCount)).toEqual([
      "1 day",
      "5 days",
      "3.4 days",
      "60 days",
      "1 day",
    ]);
  });

  it("say where a line stands", () => {
    const at = (held: number) => standing({ floor: 60, target: 100, held });
    expect([at(59), at(60), at(100)]).toEqual(["belowFloor", "betweenFloorAndTarget", "metTarget"]);
  });
});

describe("why a vote is shut", () => {
  const say = (hold: Parameters<typeof holdText>[0], ships = SHIPS) =>
    holdText(hold, ships, PLAYERS, 13);

  it("names the tug that's out, what it's doing and who is aboard", () => {
    expect(say({ kind: "tugAway", ship: 2 })).toBe("Tug 2 is still out · P2, You · P3");
    const docking = SHIPS.map((s) => ({ ...s, dock: "berthing" as const }));
    expect(say({ kind: "tugAway", ship: 2 }, docking)).toBe(
      "Tug 2 is still docking · P2, You · P3",
    );
    expect(say({ kind: "tugAway", ship: 9 })).toBe("A tug is still out");
  });

  it("names the line that's short, and passes on a system's own words", () => {
    expect(say({ kind: "belowFloor", line: "water", short: 57.31 })).toBe(
      "Water is 57.4 t below its floor",
    );
    expect(say({ kind: "system", reason: "The drive is in pieces" })).toBe(
      "The drive is in pieces",
    );
  });
});

describe("the votes", () => {
  it("list everyone connected in slot order", () => {
    expect(ballot([13], [...PLAYERS].reverse(), 11).map((b) => [b.name, b.voted])).toEqual([
      ["You · P1", false],
      ["P2", false],
      ["P3", true],
    ]);
  });

  it("know when the next one settles it", () => {
    expect(wouldDecide([], PLAYERS, 11)).toBe(false);
    expect(wouldDecide([12, 13], PLAYERS, 11)).toBe(true);
    expect(wouldDecide([], PLAYERS.slice(0, 1), 11)).toBe(true);
  });

  it("don't wait for idle players", () => {
    const players = PLAYERS.map((p) => ({ ...p, idle: p.id === 13 }));
    expect(ballot([], players, 11).map((b) => b.idle)).toEqual([false, false, true]);
    expect(wouldDecide([], players, 11)).toBe(false);
    expect(wouldDecide([12], players, 11)).toBe(true);
  });

  it("are called out to docked crew, both sides of a disagreement at once", () => {
    const votes = (wait: number[], leave: number[], newExpedition: number[]) =>
      ({
        board: { wait: wait.length > 0 ? 10 : null, waitVotes: wait, leaveVotes: leave },
        votes: { start: [], newExpedition, countHeld: null },
      }) as unknown as MissionState;
    expect(voteCall(votes([12], [11], []), PLAYERS, 11)).toBe(
      "Votes to wait and to leave · B to vote",
    );
    expect(voteCall(votes([12], [], []), PLAYERS, 11)).toBe("P2 voted to wait 10 days · B to vote");
    expect(voteCall(votes([], [11, 12], []), PLAYERS, 11)).toBe(
      "You, P2 voted to leave · B to vote",
    );
    expect(voteCall(votes([], [11], [13]), PLAYERS, 11)).toBe(
      "Votes on the board and in the shop · B and U",
    );
    expect(voteCall(votes([], [], [13]), PLAYERS, 11)).toBe(
      "P3 chose a new expedition · U to vote",
    );
    expect(voteCall(votes([], [], []), PLAYERS, 11)).toBe(null);
  });
});

describe("a vote with an idle player", () => {
  const players = PLAYERS.map((p) => ({ ...p, idle: p.id !== 11 }));
  const count = (idle: number[], vote: VoteCount["vote"] = { kind: "leave" }): VoteCount => ({
    vote,
    seconds: 6.2,
    idle,
  });

  it("says before the last vote that a count comes first, and without whom", () => {
    const rules = { idleCount: 10 };
    expect(whenItPasses([], players, 11, rules)).toBe("in 10 s, without P2 and P3");
    expect(whenItPasses([12], players, 11, rules)).toBe("in 10 s, without P3");
    expect(whenItPasses([12, 13], players, 11, rules)).toBe("now");
  });

  it("names what happens when the count runs out, and who can stop the count", () => {
    expect(countWords(count([12]), players, 11)).toEqual({
      what: "The Meridian leaves in 7 s",
      who: "P2 is idle",
      stop: "The count stops when P2 touches a key or the mouse",
    });
    const wait = countWords(count([12, 13], { kind: "wait", days: 5 }), players, 11);
    expect(wait.what).toBe("5 days pass in 7 s");
    expect(wait.who).toBe("P2 and P3 are idle");
    expect(wait.stop).toBe("The count stops when any of P2 and P3 touches a key or the mouse");
  });

  it("tells the idle player what a key does", () => {
    const { who, stop } = countWords(count([12, 13]), players, 12);
    expect(who).toBe("you are idle");
    expect(stop).toMatch(/^Press any key/);
  });

  it("shows the count on Main in place of who voted", () => {
    const mission = {
      board: { wait: null, waitVotes: [], leaveVotes: [11] },
      votes: { start: [], newExpedition: [], countHeld: null },
      count: count([12]),
    } as unknown as MissionState;
    expect(voteCall(mission, players, 11)).toBe("The Meridian leaves in 7 s · P2 is idle");
  });
});

describe("the tonnes a wait changed", () => {
  const change = (line: Line, gained: number, used = 0, targetRise = 0): WaitChange => ({
    line,
    gained,
    used,
    targetRise,
  });

  it("carry one sign, for a line that rose and a line that fell", () => {
    expect(waitChange(change("water", 1240.4)).aboard).toBe("+1240 t aboard");
    expect(waitChange(change("water", -0.6, 0.6, 27.3))).toEqual({
      aboard: "−0.6 t aboard",
      target: "target +27.3 t",
    });
  });

  it("say so in words when a figure stayed the same", () => {
    expect(waitChange(change("water", -0.01, 0, 5)).aboard).toBe("no change aboard");
    expect(waitChange(change("nickelIron", -5, 5)).target).toBe("same target");
  });

  it("show for a line that only fell", () => {
    expect(changedByWait(change("nickelIron", -4, 4))).toBe(true);
    expect(changedByWait(change("nickelIron", 0))).toBe(false);
  });

  it("come with where the tonnes went that the tugs used", () => {
    const lines = [change("water", -0.6, 0.6), change("nickelIron", 6, 4), change("pgmOre", 2)];
    expect(waitUses(lines)).toEqual([
      "The tugs' tanks took 0.6 t of the water as propellant",
      "Repairs on the tugs took 4.0 t of nickel-iron",
    ]);
  });
});

describe("the waits on offer", () => {
  const waits = [...Array(12).keys(), 11.6].map((d, i, all) => ({
    days: i === all.length - 1 ? 12.6 : d + 1,
    forcesBurn: i === all.length - 1,
  })) as WaitPreview[];

  it("start at the wait on the table, or a few days", () => {
    expect(waits[nearestWait(waits)]?.days).toBe(5);
    expect(waits[nearestWait(waits, 12.59)]?.days).toBe(12.6);
    expect(nearestWait([], 5)).toBe(0);
  });

  it("have buttons for the presets that fit, and for the close", () => {
    expect(presetWaits(waits).map((w) => w.days)).toEqual([1, 5, 10, 12.6]);
  });
});

describe("what leaving means", () => {
  it("lists the costs, then what's kept", () => {
    const line = { floor: 0, target: 0, held: 0, standing: "metTarget" as const };
    const leave: DepartureState = {
      reason: "voted",
      researched: [],
      day: 10,
      waited: 10,
      shieldLoan: 75,
      lateDays: 0,
      ended: false,
      lines: [
        { ...line, line: "water", surplus: 0, owed: 75 },
        { ...line, line: "nickelIron", surplus: 12.5, owed: 0 },
      ],
    };
    expect(consequences(leave)).toEqual([
      {
        text: "75.0 t of water borrowed from the radiation shield, owed at the next stop",
        cost: true,
      },
      { text: "Nickel-iron: 12.5 t to spare, for the shop or kept for the next stop", cost: false },
    ]);
    const again = [
      { ...line, line: "water" as const, surplus: 0, owed: 195 },
      { ...line, line: "pgmOre" as const, surplus: 0, owed: 20 },
    ];
    expect(consequences({ ...leave, lines: again }).map((c) => c.text)).toEqual([
      "75.0 t of water borrowed from the radiation shield, owed at the next stop",
      "Water: 120.0 t still owed to the shield from before",
      "Platinum ore: 20.0 t added to the next stop's target",
    ]);
    expect(consequences({ ...leave, shieldLoan: 0, lines: [] })).toEqual([]);
  });
});
