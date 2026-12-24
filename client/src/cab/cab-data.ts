import type { Quaternion } from "three";

import { held } from "../game/dock";
import type { Situation } from "../game/session";
import type { Target } from "../game/targeting";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";
import { CATCH_NEAR } from "../ui/cutting";
import { type Approach, approachOf } from "./approach";
import { type Lamps, lampsOf, type Warning, warningsOf } from "./warnings";

/**
 * What a seat is doing, which decides its Main screen's page and the numbers
 * round its crosshair:
 *
 * - `berth`: the Meridian holds the tug
 * - `docking`: on the way into the bay
 * - `kerf`, `despin`: the beam is on a cut, or on a freed block
 * - `station`: a pilot holds the tug off the face their cutter works
 * - `blocks`: a scanned face offers blocks to cut
 * - `catch`: a freed block is near the deck
 * - `flight`: flying, with nothing of the above
 * - `search`: a cutter looks for a rock
 */
export type Task =
  | "berth"
  | "docking"
  | "kerf"
  | "despin"
  | "station"
  | "blocks"
  | "catch"
  | "flight"
  | "search";

/** What the cab's readouts, screens and cameras draw from, worked out once per refresh. */
export interface CabData {
  s: Situation;
  /** Our tug, which the rest is about. */
  ship: ShipState;
  /** The seat the local player sits in. */
  seat: Seat;
  target: Target | null;
  approach: Approach | null;
  tasks: Record<Seat, Task>;
  /** Everything in force, worst first. */
  warnings: readonly Warning[];
  lamps: Lamps;
  /** The cabin's lights are up. */
  cabinLights: boolean;
  /** The names of the breakers, valves and pumps that are tripped, shut or off. */
  thrown: ReadonlySet<string>;
}

/** What `cabDataOf` takes from the cab itself. */
export type CabState = Pick<CabData, "cabinLights" | "thrown">;

/** From here to the berth, a pilot who's coming home gets the docking readouts, m. */
const APPROACH_RANGE = 300;
/** A tug drawing away from its berth this fast isn't docking, m/s; one that was, only at twice that. */
const LEAVING = 0.5;
/** An empty tug closing this fast is coming home too, m/s. */
const COMING_IN = 1;

/** What `seat` is doing. `was` is what it did at the last refresh, so a task doesn't flicker. */
export function taskOf(
  seat: Seat,
  { s, target, approach, was }: Pick<CabData, "s" | "target" | "approach"> & { was: Task | null },
): Task {
  const { myShip, canPilot, canCut, load, scan } = s;
  if (!myShip || held(myShip.dock)) return "berth";
  const pilot = seat === "pilot";
  if (pilot && approach && approach.distance < APPROACH_RANGE) {
    const leaving = approach.closing < -LEAVING * (was === "docking" ? 2 : 1);
    const homeward = load > 0 || approach.closing > COMING_IN || was === "docking";
    if (homeward && !leaving) return "docking";
  }
  // A lone crew member works both seats' jobs from either one.
  const cuts = !pilot || (canPilot && canCut);
  const { mode } = myShip.cutting;
  if (mode === "kerf") return cuts ? "kerf" : "station";
  if (mode === "despin" && cuts) return "despin";
  if (myShip.catch && myShip.catch.distance <= CATCH_NEAR) return "catch";
  if (scan && scan.blocks.length > 0) {
    // The cutter chooses from the list wherever they look; the pilot flies on.
    if (!pilot) return "blocks";
    if (target?.asteroid.id === scan.rock && target.inRange) return cuts ? "blocks" : "station";
  }
  return pilot ? "flight" : "search";
}

/** Works out the cab's data for one refresh; null while the player isn't aboard a tug. */
export function cabDataOf(
  s: Situation,
  target: Target | null,
  view: Quaternion,
  cab: CabState,
  was: CabData | null,
): CabData | null {
  const { myShip, me } = s;
  if (!myShip || !me || !s.ownShip) return null;
  const approach = approachOf(s, view);
  const warnings = warningsOf(s);
  const task = (seat: Seat) => taskOf(seat, { s, target, approach, was: was?.tasks[seat] ?? null });
  return {
    s,
    ship: myShip,
    seat: me.seat,
    target,
    approach,
    tasks: { pilot: task("pilot"), cutter: task("cutter") },
    warnings,
    lamps: lampsOf(s, warnings),
    ...cab,
  };
}
