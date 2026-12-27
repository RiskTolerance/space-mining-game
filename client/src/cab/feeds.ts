import type { Seat } from "../net/protocol/Seat";
import type { CabData, Task } from "./cab-data";

/** The cameras a Camera screen can show, by their anchors in the tug's and the Meridian's models. */
export type FeedName = "CamDock" | "CamDeck" | "CamHead" | "CamBay" | "CamMouth";

export interface Feed {
  title: string;
  /** Whose model carries the camera. */
  on: "tug" | "meridian";
  /** How wide the picture is, in degrees. */
  width: number;
  /** How far the picture is turned up from where the anchor points, in degrees; not at all if left out. */
  tilt?: number;
}

export const FEEDS: Record<FeedName, Feed> = {
  CamDock: { title: "DOCKING CAMERA", on: "tug", width: 70 },
  // Turned up until the capture point is in the middle, and wide enough for both stow places and a
  // block that comes in from 40 m to starboard.
  CamDeck: { title: "DECK CAMERA", on: "tug", width: 116, tilt: 24 },
  CamHead: { title: "HEAD CAMERA", on: "tug", width: 40 },
  CamBay: { title: "MERIDIAN · BAY", on: "meridian", width: 80 },
  CamMouth: { title: "MERIDIAN · BAY MOUTH", on: "meridian", width: 80 },
};

/** Pictures a second while the crew works by one, and while nothing in it matters. */
export const LIVE = 10;
export const IDLE = 2;

/** Inside the bay's mouth the tug fills its own docking camera with deck; the bay's camera shows the tug, m. */
const IN_THE_BAY = 28;

export interface FeedChoice {
  feed: FeedName;
  /** Pictures a second. */
  rate: number;
}

/** The camera that helps `seat` most with what it's doing. */
export function usefulFeed({ tasks, approach, s, ship }: CabData, seat: Seat): FeedChoice {
  switch (tasks[seat]) {
    case "berth":
      return { feed: "CamBay", rate: ship.dock === "berthing" ? LIVE : IDLE };
    case "docking": {
      const inside = approach !== null && approach.distance < IN_THE_BAY;
      return { feed: inside ? "CamBay" : "CamDock", rate: LIVE };
    }
    case "kerf":
    case "craze":
    case "station":
      return { feed: "CamHead", rate: LIVE };
    case "despin":
    case "catch":
      return { feed: "CamDeck", rate: LIVE };
    case "blocks":
      return { feed: "CamHead", rate: IDLE };
    case "flight":
    case "search":
      return { feed: s.load > 0 || ship.catch ? "CamDeck" : "CamDock", rate: IDLE };
  }
}

/** The Meridian's cameras are out of touch further off than this, m. */
const MERIDIAN_RANGE = 1000;

/**
 * Which camera the player's screen shows: the useful one, or the one they
 * asked for until their task changes.
 */
export class FeedPicker {
  private asked: FeedName | null = null;
  private task: Task | null = null;
  private showing: FeedName | null = null;

  pick(data: CabData): FeedChoice & { byHand: boolean } {
    const task = data.tasks[data.seat];
    if (task !== this.task) {
      this.task = task;
      this.asked = null;
    }
    const useful = usefulFeed(data, data.seat);
    if (this.asked && !available(data).includes(this.asked)) this.asked = null;
    this.showing = this.asked ?? useful.feed;
    return { feed: this.showing, rate: useful.rate, byHand: this.asked !== null };
  }

  /** Puts the next camera on the screen; coming round to the useful one, the screen picks by itself again. */
  next(data: CabData): void {
    const feeds = available(data);
    const useful = usefulFeed(data, data.seat).feed;
    const at = feeds.indexOf(this.showing ?? useful);
    const next = feeds[(at + 1) % feeds.length]!;
    this.asked = next === useful ? null : next;
  }
}

function available({ approach }: CabData): FeedName[] {
  const near = approach !== null && approach.distance < MERIDIAN_RANGE;
  return near
    ? ["CamDock", "CamDeck", "CamHead", "CamBay", "CamMouth"]
    : ["CamDock", "CamDeck", "CamHead"];
}
