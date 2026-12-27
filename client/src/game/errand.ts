import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { Line } from "../net/protocol/Line";
import type { Resource } from "../net/protocol/Resource";
import type { Situation } from "./session";
import type { Rocks } from "./targeting";

/** The board's line each resource counts towards. */
export const LINE_OF: Record<Resource, Line> = {
  ice: "water",
  iron: "nickelIron",
  platinum: "pgmOre",
};

/** A scan offers no block from a rock with less left than this, t (the server's `MIN_SCAN_TONNES`). */
const LEAST_BLOCK = 1 / 0.85;

/** Whether nothing is left to cut or craze on `rock`. */
export function workedOut({ remaining, facesLeft }: AsteroidState): boolean {
  return remaining < LEAST_BLOCK && !(facesLeft > 0);
}

/** Whether the Meridian still needs what `rock` is made of; without a board, it takes everything. */
export function wanted({ mission }: Pick<Situation, "mission">, rock: AsteroidState): boolean {
  const line = mission?.board.lines.find(({ line }) => line === LINE_OF[rock.resource]);
  return !line || line.held < line.target;
}

/** Where a crew with nothing at hand flies next: home with their load, or to the nearest rock. */
export type Errand = "home" | "rock";

/** The lightest block that a rock with plenty left gives, t (the server's `BLOCK_TONNES`). */
const LIGHTEST = 15;

/** Whether `room` tonnes of hold take a block of `rock`. */
export function fits(room: number, { remaining }: AsteroidState): boolean {
  return Math.min(remaining, LIGHTEST) <= room;
}

/** The room left in our tug's hold, t. */
export function holdRoom({ rules, load }: Pick<Situation, "rules" | "load">): number {
  return (rules?.cargoCapacity ?? Infinity) - load;
}

/**
 * The errand of a crew that is out of its berth with no job, no freed block
 * to catch and no rock in sight worth a cut; null while something is at hand.
 * `toBerth` is how far home is, m. A load goes home once the hold takes no
 * more blocks, or once home is nearer than the nearest rock worth cutting. Ice
 * in sight can still be crazed with a full load: the drones fetch it.
 */
export function errandOf(
  s: Situation,
  { target, prospect }: Pick<Rocks, "target" | "prospect">,
  toBerth: number | null,
): Errand | null {
  const { flying, myShip, load, hauling } = s;
  if (!flying || !myShip || myShip.cutting.mode !== "idle") return null;
  if (hauling) return "home";
  if (myShip.catch && myShip.catch.check !== "noRoom") return null;
  const takes = (rock: AsteroidState) => load === 0 || fits(holdRoom(s), rock);
  if (target && !workedOut(target.asteroid)) {
    if (takes(target.asteroid) || target.asteroid.facesLeft > 0) return null;
  }
  const near = prospect !== null && prospect.distance <= (toBerth ?? Infinity);
  if (load > 0 && !(near && takes(prospect.asteroid))) return "home";
  return prospect ? "rock" : null;
}
