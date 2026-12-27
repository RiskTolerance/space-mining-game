import type { Quaternion } from "three";

import { held } from "../game/dock";
import { type Errand, errandOf } from "../game/errand";
import type { HarvestView } from "../game/harvest";
import type { Situation } from "../game/session";
import type { Rocks, Target } from "../game/targeting";
import type { WayRound } from "../game/way-round";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";
import { CATCH_NEAR } from "../ui/cutting";
import { type Approach, approachOf, POINTS_IN } from "./approach";
import { type Lamps, lampsOf, type Warning, warningsOf } from "./warnings";

/**
 * What a seat is doing, which decides its Main screen's page and the numbers
 * round its crosshair:
 *
 * - `berth`: the Meridian holds the tug
 * - `docking`: on the way into the bay
 * - `kerf`, `craze`, `despin`: the beam is on a cut, an ice face for the drones, or a freed block
 * - `station`: a pilot holds the tug off the face their cutter works
 * - `blocks`: a scanned face offers blocks to cut, or ice to craze
 * - `catch`: a freed block is near the deck
 * - `flight`: flying, with nothing of the above
 * - `search`: a cutter looks for a rock
 */
export type Task =
  | "berth"
  | "docking"
  | "kerf"
  | "craze"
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
  /** The rock of the tug's last scan, whose blocks the cutter's keys pick (see `Rocks`). */
  scanned: Target | null;
  /** The nearest rock worth cutting (see `Rocks`). */
  prospect: Target | null;
  /** Where to fly next with nothing at hand. */
  errand: Errand | null;
  /** The way round the scanned rock to ice clear of its cracked faces, once a scan was too near one. */
  round: WayRound | null;
  /** The cracked ice faces and the Meridian's drones; null at a stop without a water line. */
  harvest: HarvestView | null;
  approach: Approach | null;
  tasks: Record<Seat, Task>;
  /** Everything in force, worst first. */
  warnings: readonly Warning[];
  lamps: Lamps;
  /** The cabin's lights are up. */
  cabinLights: boolean;
}

/** From here to the berth, a pilot who's coming home gets the docking readouts, m. */
const APPROACH_RANGE = 300;
/** A tug drawing away from its berth this fast isn't docking, m/s. */
const LEAVING = 0.5;
/** One that was docking has to draw away this fast: its flight computer overshoots a stop by 1 or 2 m/s. */
const TURNED_BACK = 2.5;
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
    const leaving = approach.closing < -(was === "docking" ? TURNED_BACK : LEAVING);
    // A pilot who stops in front of the bay to turn and roll is still on the way in.
    const facingIn = myShip.dock === "alongside" && approach.noseIn > POINTS_IN;
    const homeward = load > 0 || facingIn || approach.closing > COMING_IN || was === "docking";
    if (homeward && !leaving) return "docking";
  }
  // A lone crew member works both seats' jobs from either one.
  const cuts = !pilot || (canPilot && canCut);
  const { mode } = myShip.cutting;
  if (mode === "kerf") return cuts ? "kerf" : "station";
  if (mode === "crazing") return cuts ? "craze" : "station";
  if (mode === "despin" && cuts) return "despin";
  if (myShip.catch && myShip.catch.distance <= CATCH_NEAR) return "catch";
  if (scan) {
    const { crazeCheck } = myShip.cutting;
    const offers = scan.blocks.length > 0 || crazeCheck === "ready";
    const near = target?.asteroid.id === scan.rock && target.inRange;
    // The cutter chooses from the list wherever they look; the pilot flies on.
    if (offers && !pilot) return "blocks";
    if (offers && near) return cuts ? "blocks" : "station";
    // An ice face with nothing to choose still says why.
    if (crazeCheck && near && cuts) return "blocks";
  }
  return pilot ? "flight" : "search";
}

/** Works out the cab's data for one refresh; null while the player isn't aboard a tug. */
export function cabDataOf(
  s: Situation,
  { target, scanned, prospect }: Rocks,
  round: WayRound | null,
  harvest: HarvestView | null,
  view: Quaternion,
  cabinLights: boolean,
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
    scanned,
    prospect,
    errand: errandOf(s, { target, prospect }, approach?.distance ?? null),
    round,
    harvest: harvest?.limit === "off" ? null : harvest,
    approach,
    tasks: { pilot: task("pilot"), cutter: task("cutter") },
    warnings,
    lamps: lampsOf(s, warnings),
    cabinLights,
  };
}
