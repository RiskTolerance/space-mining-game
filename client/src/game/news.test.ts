import { describe, expect, it } from "vite-plus/test";

import type { Catalogue } from "../net/protocol/Catalogue";
import type { News } from "../net/protocol/News";
import { newsLines, repairLine, seatRefusalLine } from "./news";

const catalogue = {
  upgrades: [{ id: "tugTankage", name: "Tug tankage and engine" }],
  research: [],
} as unknown as Catalogue;
const texts = (news: News, tug = 0) => newsLines(news, { tug, catalogue }).map((line) => line.text);
const text = (news: News, tug = 0) => texts(news, tug).join(" / ");
const NONE = { nickelIron: 0, laserCrystals: 0, electronics: 0 };

describe("a line of crew news", () => {
  it("says who left which seat, and who came", () => {
    const left = { kind: "left", who: 1, tug: 0, seat: "pilot" } as const;
    expect(text({ ...left, empty: false })).toBe("P2 left · tug 1 has no pilot");
    expect(text({ ...left, empty: true })).toBe("P2 left · tug 1 is empty");
    const arrived = { kind: "arrived", who: 1, tug: 0, seat: "cutter" } as const;
    expect(text({ ...arrived, back: false })).toBe("P2 is aboard · tug 1's cutter");
    expect(text({ ...arrived, back: true })).toBe("P2 is back · tug 1's cutter");
  });

  it("tells a player whose seat was swapped which seat is theirs now", () => {
    expect(text({ kind: "swapped", who: 1, seat: "cutter" })).toBe(
      "P2 took the pilot's seat · you are the cutter now",
    );
  });

  it("tells each tug's crew what a change of tugs means for them", () => {
    const moved = {
      kind: "moved",
      who: 1,
      from: 0,
      left: "cutter",
      empty: false,
      tug: 1,
      seat: "pilot",
    } as const;
    expect(text(moved, 0)).toBe("P2 moved to tug 2 · tug 1 has no cutter");
    expect(text(moved, 1)).toBe("P2 came over from tug 1 · tug 2's pilot now");
  });

  it("names what a crewmate bought", () => {
    expect(text({ kind: "boughtUpgrade", who: 2, upgrade: "tugTankage" as never })).toBe(
      "P3 bought Tug tankage and engine",
    );
    expect(text({ kind: "boughtSpare", who: 2, spare: "laserCrystal" })).toBe(
      "P3 had the workshop strip out one laser crystal",
    );
  });

  it("tells a returning player where they sit and why", () => {
    expect(text({ kind: "reseated", by: 2, tug: 0, seat: "cutter" })).toBe(
      "P3 has your old seat · you are tug 1's cutter",
    );
  });

  it("says that a restart put the tugs back in their berths", () => {
    expect(text({ kind: "restarted" })).toBe("The server restarted · both tugs are docked again");
  });

  it("counts a delivery by what the tug brought, a line for each kind", () => {
    const delivered = (ice: number, iron: number, platinum: number) =>
      text({ kind: "delivered", tug: 0, counted: { ice, iron, platinum } });
    expect(delivered(0, 22.04, 0)).toBe("Tug 1 delivered 22 t nickel-iron");
    expect(delivered(3.46, 10, 0.01)).toBe(
      "Tug 1 delivered 10 t nickel-iron / Tug 1 delivered 3.5 t water",
    );
  });

  it("says what a repair in the bay took from the stores", () => {
    const pump = { kind: "repaired", tug: 1, job: { kind: "replacePump" } } as const;
    expect(text({ ...pump, spent: { ...NONE, nickelIron: 5 } })).toBe(
      "Tug 2 got a new coolant pump for 5 t nickel-iron",
    );
    expect(text({ kind: "overhauled", spent: { ...NONE, nickelIron: 9, electronics: 1 } })).toBe(
      "The tugs' overhaul took 9 t nickel-iron / The tugs' overhaul took 1 set of electronics",
    );
  });

  it("says why a player can't change tugs", () => {
    const why = (reason: Parameters<typeof seatRefusalLine>[0]) => seatRefusalLine(reason).text;
    expect(why({ kind: "tugOut", tug: 0 })).toBe(
      "You can't change tugs · tug 1 is out in the belt",
    );
    expect(why({ kind: "tugFull", tug: 1 })).toBe("You can't change tugs · tug 2 has no free seat");
    expect(why({ kind: "seatTaken", tug: 1, seat: "pilot" })).toBe(
      "You can't change tugs · tug 2 has a pilot",
    );
  });

  it("names a crewmate's first step at a repair, once for each system", () => {
    const main = repairLine(1, { kind: "setMain", closed: false });
    expect(main.text).toBe("P2 opened the main breaker");
    expect(repairLine(1, { kind: "setBus", bus: "b" }).about).toBe(main.about);
    expect(repairLine(1, { kind: "purge" }).about).not.toBe(main.about);
    expect(repairLine(2, { kind: "setBus", bus: "b" }).about).not.toBe(main.about);
  });
});
