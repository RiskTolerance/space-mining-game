import { describe, expect, it } from "vite-plus/test";

import type { BuyBlock } from "../net/protocol/BuyBlock";
import type { CampaignState } from "../net/protocol/CampaignState";
import type { Catalogue } from "../net/protocol/Catalogue";
import type { Rules } from "../net/protocol/Rules";
import type { UpgradeState } from "../net/protocol/UpgradeState";
import {
  blockText,
  fitted,
  labIsIdle,
  pricedLines,
  priceText,
  queuedProjects,
  researchList,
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

  it("explains every reason in a sentence", () => {
    const reasons: BuyBlock[] = [
      { kind: "upgrade", upgrade: "cutter400" },
      MACHINING,
      SHORT,
      { kind: "noSpare", spare: "laserCrystal" },
      { kind: "closed" },
    ];
    expect(reasons.map((r) => blockText(r, CATALOGUE))).toEqual([
      "The crew has to buy “Cutter 400 kW” first.",
      "The crew has to research “Machining” first.",
      "The Meridian is 3.5 t of platinum ore short.",
      "The Meridian's stores hold no spare laser crystal for this upgrade.",
      "The shop is closed during a stop. The shop opens once the Meridian has left.",
    ]);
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
