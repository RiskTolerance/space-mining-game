import type { BuyBlock } from "../net/protocol/BuyBlock";
import type { CampaignState } from "../net/protocol/CampaignState";
import type { Catalogue } from "../net/protocol/Catalogue";
import type { Line } from "../net/protocol/Line";
import type { LineAmount } from "../net/protocol/LineAmount";
import type { MissionState } from "../net/protocol/MissionState";
import type { ResearchId } from "../net/protocol/ResearchId";
import type { Rules } from "../net/protocol/Rules";
import type { Spare } from "../net/protocol/Spare";
import type { SpareOffer } from "../net/protocol/SpareOffer";
import type { Spares } from "../net/protocol/Spares";
import type { TugFit } from "../net/protocol/TugFit";
import type { UpgradeId } from "../net/protocol/UpgradeId";
import type { UpgradeState } from "../net/protocol/UpgradeState";
import { formatNeeded, LINE_INFO } from "./board";

/** `rules` as the tugs' upgrades leave them. */
export function fitted(rules: Rules, fit: TugFit): Rules {
  return {
    ...rules,
    propellantCapacity: fit.propellantCapacity,
    catchSpeed: fit.catchSpeed,
    scanRange: fit.scanRange,
    cutter: { ...rules.cutter, power: fit.cutterPower },
  };
}

/** How the screens name each spare, and which count in `Spares` is its own. */
export const SPARE_INFO: Record<Spare, { one: string; many: string; count: keyof Spares }> = {
  laserCrystal: { one: "laser crystal", many: "laser crystals", count: "laserCrystals" },
  electronics: { one: "electronics spare", many: "electronics spares", count: "electronics" },
  superconductor: { one: "superconductor", many: "superconductors", count: "superconductors" },
};

/** `n` of a spare in words, as "2 laser crystals". */
export function spareCount(spare: Spare, n: number): string {
  return `${n} ${n === 1 ? SPARE_INFO[spare].one : SPARE_INFO[spare].many}`;
}

/** A price in words, as "12.0 t of nickel-iron, 3.5 t of platinum ore and 1 laser crystal". */
export function priceText(amounts: readonly LineAmount[], spares?: Spares): string {
  const parts = (Object.keys(SPARE_INFO) as Spare[])
    .map((spare) => ({ spare, n: spares?.[SPARE_INFO[spare].count] ?? 0 }))
    .filter(({ n }) => n > 0)
    .map(({ spare, n }) => spareCount(spare, n));
  const tonnes = amounts.map(
    (a) => `${formatNeeded(a.amount)} t of ${LINE_INFO[a.line].name.toLowerCase()}`,
  );
  return listText([...tonnes, ...parts]);
}

/** `items` as a sentence lists them: "a", "a and b", "a, b and c". */
export function listText(items: readonly string[]): string {
  if (items.length < 2) return items.join("");
  return `${items.slice(0, -1).join(", ")} and ${items.at(-1)}`;
}

export function amountOf(amounts: readonly LineAmount[], line: Line): number {
  return amounts.find((a) => a.line === line)?.amount ?? 0;
}

/** The lines that any upgrade on offer costs, in the board's order. */
export function pricedLines({ upgrades }: CampaignState): Line[] {
  const lines = Object.keys(LINE_INFO) as Line[];
  return lines.filter((line) => upgrades.some((u) => amountOf(u.price, line) > 0));
}

export function upgradeName(id: UpgradeId, catalogue: Catalogue | null): string {
  return catalogue?.upgrades.find((u) => u.id === id)?.name ?? id;
}

export function researchName(id: ResearchId, catalogue: Catalogue | null): string {
  return catalogue?.research.find((r) => r.id === id)?.name ?? id;
}

/** Projects by name, as a sentence lists them; empty for none. */
export function researchList(ids: readonly ResearchId[], catalogue: Catalogue | null): string {
  return listText(ids.map((id) => researchName(id, catalogue)));
}

/** Why the crew can't buy an upgrade now: a sentence for each kind of reason, that says what would help. */
export function blockTexts(blocks: readonly BuyBlock[], catalogue: Catalogue): string[] {
  const upgrades = blocks.flatMap((b) =>
    b.kind === "upgrade" ? [`“${upgradeName(b.upgrade, catalogue)}”`] : [],
  );
  const research = blocks.flatMap((b) =>
    b.kind === "research" ? [`“${researchName(b.research, catalogue)}”`] : [],
  );
  const short = blocks.flatMap((b) =>
    b.kind === "short" ? [{ line: b.line, amount: b.short }] : [],
  );
  const spares = blocks.flatMap((b) => (b.kind === "noSpare" ? [SPARE_INFO[b.spare].many] : []));

  const texts: string[] = [];
  if (upgrades.length > 0) texts.push(`The crew has to buy ${listText(upgrades)} first.`);
  if (research.length > 0) texts.push(`The crew has to research ${listText(research)} first.`);
  if (short.length > 0) texts.push(`The Meridian is ${priceText(short)} short.`);
  if (spares.length > 0) {
    texts.push(`The Meridian's stores hold too few ${listText(spares)} for this upgrade.`);
  }
  if (blocks.some((b) => b.kind === "closed")) {
    texts.push("The shop is closed during a stop. The shop opens once the Meridian has left.");
  }
  return texts;
}

/** What stands in the way first: know-how, then the price, then the closed shop. */
const BLOCK_ORDER: readonly BuyBlock["kind"][] = [
  "upgrade",
  "research",
  "short",
  "noSpare",
  "closed",
];

export interface UpgradeStatus {
  state: "owned" | "ready" | "blocked";
  text: string;
}

/** An upgrade's place in the shop's list, in a word or two. */
export function upgradeStatus(upgrade: UpgradeState, catalogue: Catalogue): UpgradeStatus {
  if (upgrade.boughtBy !== null) {
    return { state: "owned", text: `Fitted · P${upgrade.boughtBy + 1}` };
  }
  const first = [...upgrade.blocked].sort(
    (a, b) => BLOCK_ORDER.indexOf(a.kind) - BLOCK_ORDER.indexOf(b.kind),
  )[0];
  return first
    ? { state: "blocked", text: blockLabel(first, catalogue) }
    : { state: "ready", text: "Can buy" };
}

/** What `blockTexts` explains, short enough for the shop's list. */
function blockLabel(block: BuyBlock, catalogue: Catalogue): string {
  switch (block.kind) {
    case "upgrade":
      return `Needs ${upgradeName(block.upgrade, catalogue)}`;
    case "research":
      return `Needs ${researchName(block.research, catalogue)}`;
    case "short":
      return "Too little stock";
    case "noSpare":
      return "Too few spares";
    case "closed":
      return "Shop closed";
  }
}

/** A project in the research queue, and when the lab gets through it. */
export interface QueuedProject {
  id: ResearchId;
  name: string;
  doneDays: number;
  days: number;
  /** Days of research until the project is known, those ahead of it included. */
  until: number;
}

/** The research queue in order. The lab works one project at a time. */
export function queuedProjects(campaign: CampaignState, catalogue: Catalogue): QueuedProject[] {
  let until = 0;
  return campaign.queue.flatMap((id) => {
    const info = catalogue.research.find((r) => r.id === id);
    if (!info) return [];
    const doneDays = campaign.research.find((r) => r.id === id)?.doneDays ?? 0;
    until += Math.max(info.days - doneDays, 0);
    return [{ id, name: info.name, doneDays, days: info.days, until }];
  });
}

/** Nobody has queued anything, though there is something left to learn: days pass for nothing. */
export function labIsIdle(campaign: CampaignState): boolean {
  return campaign.queue.length === 0 && campaign.research.some((r) => !r.known);
}

/** How much of the price of a spare on `offer` the crew would owe, as a sentence; null for nothing. */
export function stripDebt({ price, owed }: SpareOffer, inShop: boolean): string | null {
  if (owed.length === 0) return null;
  const whole = price.every((p) => formatNeeded(amountOf(owed, p.line)) === formatNeeded(p.amount));
  const part = whole ? "The whole price" : `${priceText(owed)} of the price`;
  return `${part} goes on ${inShop ? "the next stop's" : "this stop's"} targets.`;
}

/** What a debt for any of the spares on offer would break, a sentence for each. */
export function debtLosses(offers: readonly SpareOffer[]): string[] {
  const panels = Math.max(0, ...offers.map((o) => o.panelsLost));
  const refinery = Math.max(0, ...offers.map((o) => o.refineryLost));
  const losses: string[] = [];
  if (panels > 0) {
    losses.push(`While nickel-iron is owed, each tug loses ${panels} of its 3 radiator panels.`);
  }
  if (refinery > 0) {
    losses.push(
      `While platinum ore is owed, the refinery works at ${rateLeft(refinery)} of its rate.`,
    );
  }
  return losses;
}

/** What the second press for a spare on `offer` does. */
export function stripConfirm(offer: SpareOffer): string {
  const losses: string[] = [];
  if (offer.panelsLost > 0) {
    const panels =
      offer.panelsLost === 1 ? "a radiator panel" : `${offer.panelsLost} radiator panels`;
    losses.push(`each tug loses ${panels}`);
  }
  if (offer.refineryLost > 0) {
    losses.push(`the refinery slows to ${rateLeft(offer.refineryLost)}`);
  }
  return losses.length > 0
    ? `Press again: ${listText(losses)} now`
    : `Press again to strip out one ${SPARE_INFO[offer.spare].one}`;
}

/** What is left of a rate once the share `lost` is gone, as "75%". */
export function rateLeft(lost: number): string {
  return `${Math.round((1 - lost) * 100)}%`;
}

/**
 * The repairs the bay couldn't finish before the shop opened, a sentence for
 * each tug. Between stops every caution on the board is one of them.
 */
export function heldRepairs({ phase, board }: MissionState): string[] {
  if (phase !== "shop") return [];
  return board.notes
    .filter((note) => note.caution)
    .map((note) => `${note.label} ${note.value}: ${note.detail}.`);
}
