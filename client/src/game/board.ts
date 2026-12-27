import { keyLabel } from "../input/key-map";
import type { DepartureState } from "../net/protocol/DepartureState";
import type { Hold } from "../net/protocol/Hold";
import type { Line } from "../net/protocol/Line";
import type { MissionState } from "../net/protocol/MissionState";
import type { PlayerId } from "../net/protocol/PlayerId";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { ShipState } from "../net/protocol/ShipState";
import type { Rules } from "../net/protocol/Rules";
import type { Standing } from "../net/protocol/Standing";
import type { VoteCount } from "../net/protocol/VoteCount";
import type { WaitChange } from "../net/protocol/WaitChange";
import type { WaitPreview } from "../net/protocol/WaitPreview";
import { crewLabel, holder, SEATS, tugName } from "./crew";
import { listText } from "./list-text";
import { RESOURCE_INFO } from "./resources";

/** How each line of the departure board is named and coloured. */
export const LINE_INFO: Record<Line, { name: string; color: string }> = {
  water: { name: "Water", color: RESOURCE_INFO.ice.color },
  nickelIron: { name: "Nickel-iron", color: RESOURCE_INFO.iron.color },
  pgmOre: { name: "Platinum ore", color: RESOURCE_INFO.platinum.color },
  carbon: { name: "Carbon", color: "#c3cad0" },
  nitrogen: { name: "Nitrogen", color: "#b8c4ff" },
};

export const STANDING_TEXT: Record<Standing, string> = {
  metTarget: "Target met",
  betweenFloorAndTarget: "Floor met",
  belowFloor: "Below floor",
};

/** Rounding slack, so 72 t that arrived as 72.0000001 isn't shown as 72.1. */
const SLACK = 1e-6;

/** Tonnes aboard, rounded down: the figure never claims more than there is. */
export function formatAboard(t: number): string {
  return tenths(Math.floor(t * 10 + SLACK) / 10, Math.floor(t + SLACK));
}

/** A change in tonnes with its sign, "+2.4" or "−0.6"; null for none worth showing. */
function formatChange(t: number): string | null {
  const size = Math.round(Math.abs(t) * 10) / 10;
  return size === 0 ? null : (t < 0 ? "−" : "+") + tenths(size, Math.round(size));
}

/** Tonnes needed, rounded up: bringing the figure shown is always enough. */
export function formatNeeded(t: number): string {
  return tenths(Math.ceil(Math.max(t, 0) * 10 - SLACK) / 10, Math.ceil(t - SLACK));
}

/** `fine` to a tenth, or the whole number from a thousand up. */
function tenths(fine: number, whole: number): string {
  return fine >= 1000 ? whole.toFixed(0) : fine.toFixed(1);
}

/** Days of the window: whole from ten up, or where they are; else to a tenth. */
export function formatDays(days: number): string {
  const fine = Math.round(days * 10) / 10;
  return fine >= 10 || Number.isInteger(fine) ? Math.round(days).toFixed(0) : fine.toFixed(1);
}

export function dayCount(days: number): string {
  const n = formatDays(days);
  return `${n} ${n === "1" ? "day" : "days"}`;
}

/** Where a line would stand with `held` aboard. */
export function standing(line: { floor: number; target: number; held: number }): Standing {
  if (line.held + SLACK >= line.target) return "metTarget";
  return line.held + SLACK >= line.floor ? "betweenFloorAndTarget" : "belowFloor";
}

/** Who is aboard `ship`, as "P3, P4". */
function crewOf(ship: ShipState, players: readonly PlayerState[], me: PlayerId | null): string {
  return SEATS.flatMap((seat) => holder(ship, seat) ?? [])
    .map((who) => crewLabel(who, players, me))
    .join(", ");
}

/** Why a vote can't be taken, in words that name who or what stops it. */
export function holdText(
  hold: Hold,
  ships: readonly ShipState[],
  players: readonly PlayerState[],
  me: PlayerId | null,
): string {
  switch (hold.kind) {
    case "tugAway": {
      const ship = ships.find((s) => s.id === hold.ship);
      if (!ship) return "A tug is still out";
      const where =
        ship.dock === "berthing"
          ? "is still docking"
          : ship.dock === "alongside"
            ? "is alongside but not docked"
            : "is still out";
      const crew = crewOf(ship, players, me);
      return `${tugName(ship.tug)} ${where}${crew ? ` · ${crew}` : ""}`;
    }
    case "belowFloor":
      return `${LINE_INFO[hold.line].name} is ${formatNeeded(hold.short)} t below its floor`;
    case "noWaiting":
      return "The Meridian can't wait at this stop";
    case "system":
      return hold.reason;
  }
}

/**
 * Each connected player, whether their vote is among `votes`, and whether
 * they are idle, so that the vote can pass without them after a count.
 */
export function ballot(
  votes: readonly PlayerId[],
  players: readonly PlayerState[],
  me: PlayerId | null,
): { id: PlayerId; name: string; voted: boolean; idle: boolean }[] {
  return [...players]
    .sort((a, b) => a.slot - b.slot)
    .map((p) => ({
      id: p.id,
      name: crewLabel(p.id, players, me),
      voted: votes.includes(p.id),
      idle: p.idle,
    }));
}

/** Everyone but `me` is in `votes` or idle, so `me` voting too settles it: `whenItPasses` says how soon. */
export function wouldDecide(
  votes: readonly PlayerId[],
  players: readonly PlayerState[],
  me: PlayerId | null,
): boolean {
  return players.every((p) => p.id === me || p.idle || votes.includes(p.id));
}

/**
 * How soon a vote passes once `me` has settled it: "now", or after a count
 * when an idle player hasn't voted.
 */
export function whenItPasses(
  votes: readonly PlayerId[],
  players: readonly PlayerState[],
  me: PlayerId | null,
  rules: Pick<Rules, "idleCount"> | null,
): string {
  const idle = players.filter((p) => p.idle && p.id !== me && !votes.includes(p.id));
  if (idle.length === 0) return "now";
  const names = listText(idle.map((p) => crewLabel(p.id, players, me)));
  return `in ${(rules?.idleCount ?? 10).toFixed(0)} s, without ${names}`;
}

/** What a vote does when its count runs out. */
function outcome(vote: VoteCount["vote"]): string {
  switch (vote.kind) {
    case "leave":
      return "The Meridian leaves";
    case "wait":
      return `${dayCount(vote.days)} pass`;
    case "start":
      return "The next stop starts";
    case "newExpedition":
      return "This expedition ends";
  }
}

/** The words for a vote that counts down because somebody is idle. */
export function countWords(
  { vote, seconds, idle }: VoteCount,
  players: readonly PlayerState[],
  me: PlayerId | null,
): { what: string; who: string; stop: string } {
  const what = `${outcome(vote)} in ${Math.ceil(seconds)} s`;
  if (me !== null && idle.includes(me)) {
    return { what, who: "you are idle", stop: "Press any key to stop the count and have your say" };
  }
  const names = idle.map((id) => crewLabel(id, players, me));
  const who = `${listText(names)} ${names.length === 1 ? "is" : "are"} idle`;
  const any = names.length === 1 ? names[0] : `any of ${listText(names)}`;
  return { what, who, stop: `The count stops when ${any} touches a key or the mouse` };
}

/**
 * The line that tells docked crew a vote is on, and the key to where they
 * vote; null when nobody has voted. Main has room for one vote's words.
 */
export function voteCall(
  { board, votes, count }: Pick<MissionState, "board" | "votes" | "count">,
  players: readonly PlayerState[],
  me: PlayerId | null,
): string | null {
  if (count) {
    const { what, who } = countWords(count, players, me);
    // Main has no room for three names; the count at the top of the view has them.
    return `${what} · ${count.idle.length > 1 ? `${count.idle.length} players are idle` : who}`;
  }
  const names = (ids: readonly PlayerId[]) =>
    ids.map((id) => (id === me ? "You" : crewLabel(id, players, me))).join(", ");
  const wait =
    board.wait !== null && `${names(board.waitVotes)} voted to wait ${dayCount(board.wait)}`;
  const leave = board.leaveVotes.length > 0 && `${names(board.leaveVotes)} voted to leave`;
  const renew =
    votes.newExpedition.length > 0 && `${names(votes.newExpedition)} chose a new expedition`;
  const start = votes.start.length > 0 && `${names(votes.start)} voted to start`;
  const [boardKey, shopKey] = [keyLabel("board"), keyLabel("shop")];
  if ((wait || leave) && renew) {
    return `Votes on the board and in the shop · ${boardKey} and ${shopKey}`;
  }
  if (wait && leave) return `Votes to wait and to leave · ${boardKey} to vote`;
  if (wait || leave) return `${wait || leave} · ${boardKey} to vote`;
  // The shop shows both of its votes side by side.
  if (renew || start) return `${renew || start} · ${shopKey} to vote`;
  return null;
}

/** The first wait the board offers when nobody has proposed one, days. */
const FIRST_OFFER = 5;
/** Waits with a button of their own, days; the wait to the close always has one. */
const PRESETS: readonly number[] = [1, 5, 10, 20, 30];

/** The place in `waits` of the wait closest to `days`. */
export function nearestWait(waits: readonly WaitPreview[], days: number = FIRST_OFFER): number {
  let best = 0;
  waits.forEach((w, i) => {
    if (Math.abs(w.days - days) < Math.abs(waits[best]!.days - days)) best = i;
  });
  return best;
}

/** The waits that get a button: the presets the window has room for, then the one to the close. */
export function presetWaits(waits: readonly WaitPreview[]): WaitPreview[] {
  return waits.filter((w) => w.forcesBurn || PRESETS.includes(w.days));
}

/** What a wait did to one line: what came aboard or went, and what the target rose by. */
export function waitChange({ gained, targetRise }: WaitChange): { aboard: string; target: string } {
  const change = formatChange(gained);
  return {
    aboard: change === null ? "no change aboard" : `${change} t aboard`,
    target: targetRise > 0.05 ? `target +${formatNeeded(targetRise)} t` : "same target",
  };
}

/** Whether a wait did anything to the line that shows. */
export function changedByWait({ gained, used, targetRise }: WaitChange): boolean {
  return Math.abs(gained) > 0.05 || used > 0.05 || targetRise > 0.05;
}

/** Where the tonnes went that the tugs used during a wait: the reason a line can fall. */
export function waitUses(lines: readonly WaitChange[]): string[] {
  return lines
    .filter(({ used }) => used > 0.05)
    .map(({ line, used }) => {
      const tonnes = `${tenths(Math.round(used * 10) / 10, Math.round(used))} t`;
      return line === "water"
        ? `The tugs' tanks took ${tonnes} of the water as propellant`
        : `Repairs on the tugs took ${tonnes} of ${LINE_INFO[line].name.toLowerCase()}`;
    });
}

export interface Consequence {
  text: string;
  /** Something the crew pays for later. */
  cost: boolean;
}

/** What a departure means for the next stop, costs first. */
export function consequences(leave: DepartureState): Consequence[] {
  const costs: string[] = [];
  const gains: string[] = [];
  if (leave.shieldLoan > 0) {
    const loan = formatNeeded(leave.shieldLoan);
    costs.push(`${loan} t of water borrowed from the radiation shield, owed at the next stop`);
  }
  if (leave.lateDays > 0) {
    costs.push(`The long way round: ${dayCount(leave.lateDays)} late at the next stop`);
  }
  for (const line of leave.lines) {
    const { name } = LINE_INFO[line.line];
    // Water's debt is what the shield has lent: this loan, and any before it.
    const before = line.line === "water" ? line.owed - leave.shieldLoan : 0;
    if (before > SLACK) {
      costs.push(`${name}: ${formatNeeded(before)} t still owed to the shield from before`);
    } else if (line.owed > SLACK && line.line !== "water") {
      costs.push(`${name}: ${formatNeeded(line.owed)} t added to the next stop's target`);
    }
    if (line.surplus > SLACK) {
      const spare = `${formatAboard(line.surplus)} t to spare`;
      gains.push(`${name}: ${spare}, for the shop or kept for the next stop`);
    }
  }
  return [
    ...costs.map((text) => ({ text, cost: true })),
    ...gains.map((text) => ({ text, cost: false })),
  ];
}
