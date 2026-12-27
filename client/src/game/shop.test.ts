import { describe, expect, it } from "vite-plus/test";

import type { BuyBlock } from "../net/protocol/BuyBlock";
import type { CampaignState } from "../net/protocol/CampaignState";
import type { Catalogue } from "../net/protocol/Catalogue";
import type { MissionState } from "../net/protocol/MissionState";
import type { Rules } from "../net/protocol/Rules";
import type { SpareOffer } from "../net/protocol/SpareOffer";
import type { UpgradeState } from "../net/protocol/UpgradeState";
import {
  blockTexts,
  debtLosses,
  fitted,
  heldRepairs,
  labIsIdle,
  pricedLines,
  priceText,
  queuedProjects,
  researchList,
  stripConfirm,
  stripDebt,
  upgradeStatus,
} from "./shop";

const CATALOGUE = {
  upgrades: [
    { id: "cutter400", name: "Cutter 400 kW" },
    { id: "optics", name: "Optics package" },
  ],
  research: [
    { id: "machining", name: "Machining", days: 90 },
    { id: "pulsedMode", name: "Pulsed mode", days: 150 },
  ],
} as unknown as Catalogue;

function upgrade(blocked: BuyBlock[], boughtBy: number | null = null): UpgradeState {
  return { id: "optics", blocked, boughtBy } as unknown as UpgradeState;
}

describe("an upgrade on the shop's list", () => {
  const SHORT: BuyBlock = { kind: "short", line: "pgmOre", short: 3.42 };
  const MACHINING: BuyBlock = { kind: "research", research: "machining" };

  it("says who bought it, or that the crew can", () => {
    expect(upgradeStatus(upgrade([], 1), CATALOGUE)).toEqual({
      state: "owned",
      text: "Fitted · P2",
    });
    expect(upgradeStatus(upgrade([]), CATALOGUE)).toEqual({ state: "ready", text: "Can buy" });
  });

  it("gives the reason no stock can mend first", () => {
    const status = upgradeStatus(upgrade([{ kind: "closed" }, SHORT, MACHINING]), CATALOGUE);
    expect(status).toEqual({ state: "blocked", text: "Needs Machining" });
    expect(upgradeStatus(upgrade([{ kind: "closed" }]), CATALOGUE).text).toBe("Shop closed");
  });

  it("explains each kind of reason in one sentence", () => {
    const reasons: BuyBlock[] = [
      { kind: "upgrade", upgrade: "cutter400" },
      { kind: "upgrade", upgrade: "optics" },
      MACHINING,
      { kind: "short", line: "nickelIron", short: 12 },
      SHORT,
      { kind: "noSpare", spare: "electronics" },
      { kind: "closed" },
    ];
    expect(blockTexts(reasons, CATALOGUE)).toEqual([
      "The crew has to buy “Cutter 400 kW” and “Optics package” first.",
      "The crew has to research “Machining” first.",
      "The Meridian is 12.0 t of nickel-iron and 3.5 t of platinum ore short.",
      "The Meridian's stores hold too few electronics spares for this upgrade.",
      "The shop is closed during a stop. The shop opens once the Meridian has left.",
    ]);
    expect(blockTexts([], CATALOGUE)).toEqual([]);
  });
});

describe("prices", () => {
  it("read as a list", () => {
    const price = [
      { line: "nickelIron" as const, amount: 12 },
      { line: "pgmOre" as const, amount: 3.41 },
    ];
    expect(priceText(price)).toBe("12.0 t of nickel-iron and 3.5 t of platinum ore");
    expect(priceText(price, { laserCrystals: 1, electronics: 2, superconductors: 0 })).toBe(
      "12.0 t of nickel-iron, 3.5 t of platinum ore, 1 laser crystal and 2 electronics spares",
    );
  });

  it("get a column for each line that any upgrade costs", () => {
    const upgrades = [
      { price: [{ line: "pgmOre", amount: 3 }] },
      { price: [{ line: "nickelIron", amount: 9 }] },
    ];
    expect(pricedLines({ upgrades } as unknown as CampaignState)).toEqual(["nickelIron", "pgmOre"]);
  });
});

describe("the research queue", () => {
  const campaign = (queue: string[], known = false) =>
    ({
      queue,
      research: [
        { id: "machining", doneDays: 40, known },
        { id: "pulsedMode", doneDays: 0, known },
      ],
    }) as unknown as CampaignState;

  it("works one project after another, from the days already put in", () => {
    const until = (queue: string[]) =>
      queuedProjects(campaign(queue), CATALOGUE).map((p) => [p.name, p.until]);
    expect(until(["machining", "pulsedMode"])).toEqual([
      ["Machining", 50],
      ["Pulsed mode", 200],
    ]);
    expect(until(["pulsedMode", "machining"])).toEqual([
      ["Pulsed mode", 150],
      ["Machining", 200],
    ]);
  });

  it("is a worry when it's empty, unless there is nothing left to learn", () => {
    expect(labIsIdle(campaign([]))).toBe(true);
    expect(labIsIdle(campaign(["machining"]))).toBe(false);
    expect(labIsIdle(campaign([], true))).toBe(false);
  });

  it("names projects in a sentence", () => {
    expect(researchList(["machining", "pulsedMode"], CATALOGUE)).toBe("Machining and Pulsed mode");
    expect(researchList([], CATALOGUE)).toBe("");
  });
});

describe("a spare stripped out of the Meridian", () => {
  const offer = (owed: SpareOffer["owed"], panelsLost: number, refineryLost = 0): SpareOffer => ({
    spare: "electronics",
    price: [{ line: "nickelIron", amount: 15 }],
    owed,
    panelsLost,
    refineryLost,
    left: 1,
  });

  it("costs its price and nothing more while the stock covers it", () => {
    expect(stripDebt(offer([], 0), true)).toBeNull();
    expect(debtLosses([offer([], 0)])).toEqual([]);
    expect(stripConfirm(offer([], 0))).toBe("Press again to strip out one electronics spare");
  });

  it("says how much of the price is owed, and at which stop", () => {
    const part = offer([{ line: "nickelIron", amount: 5 }], 1);
    expect(stripDebt(part, true)).toBe(
      "5.0 t of nickel-iron of the price goes on the next stop's targets.",
    );
    const whole = offer([{ line: "nickelIron", amount: 15 }], 0);
    expect(stripDebt(whole, false)).toBe("The whole price goes on this stop's targets.");
  });

  it("says what a debt breaks, once for all the spares and on the second press", () => {
    const metal = offer([{ line: "nickelIron", amount: 5 }], 1);
    const both = offer([{ line: "pgmOre", amount: 5 }], 1, 0.25);
    expect(debtLosses([metal, both])).toEqual([
      "While nickel-iron is owed, each tug loses 1 of its 3 radiator panels.",
      "While platinum ore is owed, the refinery works at 75% of its rate.",
    ]);
    expect(stripConfirm(metal)).toBe("Press again: each tug loses a radiator panel now");
    expect(stripConfirm({ ...both, panelsLost: 0 })).toBe(
      "Press again: the refinery slows to 75% now",
    );
    expect(stripConfirm(both)).toBe(
      "Press again: each tug loses a radiator panel and the refinery slows to 75% now",
    );
  });
});

describe("repairs on hold", () => {
  const note = (label: string, value: string, detail: string, caution: boolean) => ({
    label,
    value,
    detail,
    caution,
  });

  it("are told in the shop, tug by tug, and left to the board at a stop", () => {
    const notes = [
      note("Tug 1", "repairs on hold", "the laser won't fire", true),
      note("Tug 2", "overhaul done", "every system is like new", false),
    ];
    const at = (phase: string) => ({ phase, board: { notes } }) as unknown as MissionState;
    expect(heldRepairs(at("shop"))).toEqual(["Tug 1 repairs on hold: the laser won't fire."]);
    expect(heldRepairs(at("onStation"))).toEqual([]);
  });
});

describe("the rules", () => {
  it("follow the tugs' upgrades and keep everything else", () => {
    const rules = {
      cargoCapacity: 60,
      propellantCapacity: 18,
      catchSpeed: 0.5,
      scanRange: 100,
      cutter: { power: 0.15, spot: [2, 9] },
    } as unknown as Rules;
    const fit = { cutterPower: 0.4, propellantCapacity: 26, catchSpeed: 1, scanRange: 600 };
    expect(fitted(rules, fit)).toEqual({
      cargoCapacity: 60,
      propellantCapacity: 26,
      catchSpeed: 1,
      scanRange: 600,
      cutter: { power: 0.4, spot: [2, 9] },
    });
  });
});
