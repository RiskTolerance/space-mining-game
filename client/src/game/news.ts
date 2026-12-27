import type { BayJob } from "../net/protocol/BayJob";
import type { Catalogue } from "../net/protocol/Catalogue";
import type { CrewSlot } from "../net/protocol/CrewSlot";
import type { News } from "../net/protocol/News";
import type { Seat } from "../net/protocol/Seat";
import type { SeatRefusal } from "../net/protocol/SeatRefusal";
import type { SystemAction } from "../net/protocol/SystemAction";
import type { Tonnes } from "../net/protocol/Tonnes";
import { actionSystem, actionText, JET_NAMES, stockParts } from "../ui/systems/words";
import { LINE_INFO } from "./board";
import { otherSeat, SEAT_NAMES, tugName } from "./crew";
import type { NewsLine } from "./news-feed";
import { SPARE_INFO, upgradeName } from "./shop";

/** Seconds that a line about the player's own seat, or the whole stop, stays up. */
const OWN_NEWS = 10;

/** A crewmate who works on a system again within this many seconds is still at the same repair. */
const SAME_REPAIR = 60;

/** What the words depend on besides the news. */
export interface Reader {
  /** The tug the player is aboard; null before the first snapshot. */
  tug: number | null;
  catalogue: Catalogue | null;
}

const name = (who: CrewSlot) => `P${who + 1}`;
const tugWord = (tug: number) => tugName(tug).toLowerCase();
const seatWord = (seat: Seat) => SEAT_NAMES[seat].toLowerCase();

/**
 * The lines that tell `news` to `reader`: one, or one for each thing that the
 * Meridian counted or spent. Main has room for about 49 characters.
 */
export function newsLines(news: News, reader: Reader): NewsLine[] {
  switch (news.kind) {
    case "left":
      return [
        {
          about: seatOf(news.who),
          text: `${name(news.who)} left · ${without(news.tug, news.seat, news.empty)}`,
        },
      ];
    case "arrived":
      return [
        {
          about: seatOf(news.who),
          text: `${name(news.who)} is ${news.back ? "back" : "aboard"} · ${tugWord(news.tug)}'s ${seatWord(news.seat)}`,
        },
      ];
    case "swapped": {
      const [theirs, yours] = [seatWord(otherSeat(news.seat)), seatWord(news.seat)];
      return [
        {
          about: seatOf(news.who),
          text: `${name(news.who)} took the ${theirs}'s seat · you are the ${yours} now`,
        },
      ];
    }
    case "moved": {
      const { who, from, left, empty, tug, seat } = news;
      const text =
        reader.tug === tug
          ? `${name(who)} came over from ${tugWord(from)} · ${tugWord(tug)}'s ${seatWord(seat)} now`
          : `${name(who)} moved to ${tugWord(tug)} · ${without(from, left, empty)}`;
      return [{ about: seatOf(who), text }];
    }
    case "boughtUpgrade":
      return [told(`${name(news.who)} bought ${upgradeName(news.upgrade, reader.catalogue)}`)];
    case "boughtSpare":
      return [
        told(`${name(news.who)} had the workshop strip out one ${SPARE_INFO[news.spare].one}`),
      ];
    case "reseated": {
      const own = `you are ${tugWord(news.tug)}'s ${seatWord(news.seat)}`;
      return [{ ...told(`${name(news.by)} has your old seat · ${own}`), seconds: OWN_NEWS }];
    }
    case "restarted":
      return [
        {
          ...told("The server restarted · both tugs are docked again"),
          seconds: OWN_NEWS,
        },
      ];
    case "delivered":
      return loads(news.counted).map((load) => told(`${tugName(news.tug)} delivered ${load}`));
    case "repaired":
      return stockParts(news.spent).map((spent) =>
        told(`${tugName(news.tug)} got ${partText(news.job)} for ${spent}`),
      );
    case "overhauled":
      return stockParts(news.spent).map((spent) => told(`The tugs' overhaul took ${spent}`));
  }
}

/** The line that tells the player why they stay in their own tug. */
export function seatRefusalLine(reason: SeatRefusal): NewsLine {
  const why = {
    tugOut: "is out in the belt",
    tugFull: "has no free seat",
    seatTaken: reason.kind === "seatTaken" ? `has a ${seatWord(reason.seat)}` : "",
  }[reason.kind];
  const text = `You can't change tugs · ${tugWord(reason.tug)} ${why}`;
  return { about: "change of tugs", text, answers: true };
}

/** The line that tells the player what a crewmate starts to do about a system of their tug. */
export function repairLine(who: CrewSlot, action: SystemAction): NewsLine {
  return {
    about: `${name(who)}'s work on ${actionSystem(action)}`,
    text: `${name(who)} ${actionText(action)}`,
    quiet: SAME_REPAIR,
    logged: true,
  };
}

/** News that no later line replaces. */
function told(text: string): NewsLine {
  return { about: text, text };
}

/** Where a crew member sits: a newer line about that makes the older one wrong. */
function seatOf(who: CrewSlot): string {
  return `${name(who)}'s seat`;
}

/** What a tug goes without once somebody has left `seat`. */
function without(tug: number, seat: Seat, empty: boolean): string {
  return `${tugWord(tug)} ${empty ? "is empty" : `has no ${seatWord(seat)}`}`;
}

/** Each kind of cargo as the departure board counts it: "22 t nickel-iron". */
function loads({ ice, iron, platinum }: Tonnes): string[] {
  return [
    { t: iron, line: LINE_INFO.nickelIron },
    { t: platinum, line: LINE_INFO.pgmOre },
    { t: ice, line: LINE_INFO.water },
  ]
    .filter(({ t }) => t >= 0.05)
    .map(({ t, line }) => `${Math.round(t * 10) / 10} t ${line.name.toLowerCase()}`);
}

/** What a tug has once the bay has finished `job`, for the jobs that take something from the stores. */
function partText(job: BayJob): string {
  switch (job.kind) {
    case "replaceWindow":
      return "a new laser window";
    case "replaceCircuit":
      return "a new circuit";
    case "replaceHarness":
      return "a new harness";
    case "replacePanel":
      return "a new radiator panel";
    case "replacePump":
      return "a new coolant pump";
    case "replaceJet":
      return `a new ${JET_NAMES[job.jet]?.toLowerCase()} jet`;
    case "plateHole":
      return "new hull plate";
    case "repairBus":
      return "bus A repaired";
    case "topUpLoop":
    case "restockHull":
    case "restockOptics":
    case "cleanWindow":
    case "rewire":
    case "lineup":
      return "a repair";
  }
}
