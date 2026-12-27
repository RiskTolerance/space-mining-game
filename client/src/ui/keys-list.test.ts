import { afterEach, beforeEach, describe, expect, it, vi } from "vite-plus/test";

import { rock, SCAN, situation, type TugLike } from "../cab/testing";
import { keysOfUse } from "../game/keys-of-use";
import type { Target } from "../game/targeting";
import type { Seat } from "../net/protocol/Seat";
import { type KeyGroup, KeysList } from "./keys-list";

const FLYING: KeyGroup[] = ["look", "fly", "cab", "crew"];
const CUTTING: KeyGroup[] = ["look", "fly", "cut", "cab", "crew"];

describe("the list of keys", () => {
  let stored: Map<string, string>;
  beforeEach(() => {
    stored = new Map();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => stored.get(key) ?? null,
      setItem: (key: string, value: string) => void stored.set(key, value),
    });
  });
  afterEach(() => vi.unstubAllGlobals());

  /** Plays `seconds` in which the groups `useful` are of use. */
  const play = (list: KeysList, seconds: number, useful: KeyGroup[]) => {
    for (let t = 0; t < seconds; t++) list.play(1, useful);
    return list.shown;
  };

  it("is up for a newcomer's first four minutes of play", () => {
    const list = new KeysList();
    list.play(0, FLYING);
    expect(list.shown).toEqual(FLYING);
    expect(play(list, 238, FLYING)).toEqual(FLYING);
    expect(play(list, 4, FLYING)).toEqual([]);
    expect(play(new KeysList(), 1, FLYING)).toEqual([]);
  });

  it("brings back only the keys that a new job adds, for as long", () => {
    const list = new KeysList();
    play(list, 300, FLYING);
    expect(play(list, 1, CUTTING)).toEqual(["cut"]);
    expect(play(list, 200, CUTTING)).toEqual(["cut"]);
    expect(play(list, 60, FLYING)).toEqual([]);
    expect(play(list, 100, CUTTING)).toEqual([]);
    // Another visit starts with the same keys known.
    expect(play(new KeysList(), 1, CUTTING)).toEqual([]);
  });

  it("goes and comes back whole on the player's key", () => {
    const list = new KeysList();
    play(list, 5, FLYING);
    list.toggle();
    expect(list.shown).toEqual([]);
    expect(play(list, 5, CUTTING)).toEqual(["cut"]);
    list.toggle();
    expect(play(list, 5, CUTTING)).toEqual([]);
    list.toggle();
    expect(play(list, 500, CUTTING)).toEqual(CUTTING);
    list.toggle();
    expect(play(list, 5, CUTTING)).toEqual([]);
  });

  it("has the cutter's keys once for somebody who put away the list that lacked them", () => {
    stored.set("space-sim.keys-known", "yes");
    expect(play(new KeysList(), 1, FLYING)).toEqual([]);
    expect(play(new KeysList(), 1, CUTTING)).toEqual(["cut"]);
  });
});

describe("the keys that are of use", () => {
  const at = (distance: number): Target => ({ ...rock(distance), inRange: distance < 100 });
  const use = (seat: Seat, prospect: Target | null, like: TugLike = {}, target = prospect) =>
    keysOfUse(situation({ ...like, seat }), { target, prospect });

  it("have the cutter's, for a lone pilot, once a rock is in reach or a job runs", () => {
    expect(use("pilot", at(640))).toEqual(FLYING);
    expect(use("pilot", at(60))).toEqual(CUTTING);
    // The pilot looks somewhere else.
    expect(use("pilot", at(60), {}, null)).toEqual(CUTTING);
    expect(use("pilot", at(640), { s: { scan: SCAN } })).toEqual(CUTTING);
    expect(use("pilot", null, { cutting: { mode: "despin" } })).toEqual(CUTTING);
    expect(use("pilot", at(60), { s: { canCut: false } })).toEqual(FLYING);
  });

  it("are the seat's own", () => {
    expect(use("cutter", at(640))).toEqual(["look", "cut", "cab", "crew"]);
    const mission = { phase: "onStation" } as NonNullable<TugLike["s"]>["mission"];
    const docked: TugLike = { ship: { dock: "docked" }, s: { mission } };
    expect(use("pilot", null, docked)).toEqual([
      "look",
      "launch",
      "board",
      "shop",
      "fly",
      "cab",
      "crew",
    ]);
    const passenger = { ...docked, s: { mission, canPilot: false } };
    expect(use("cutter", null, passenger)).toEqual(["look", "board", "shop", "cut", "cab", "crew"]);
  });
});
