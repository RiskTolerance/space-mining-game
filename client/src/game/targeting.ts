import { Vector3 } from "three";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { EntityId } from "../net/protocol/EntityId";
import { wanted, workedOut } from "./errand";
import type { AsteroidField } from "./field";
import type { Situation } from "./session";

/** How far off the line of sight (radians) a distant rock can be and still get picked out. */
const SCAN_CONE = 0.2;
const SCAN_RANGE = 3500;

export interface Target {
  asteroid: AsteroidState;
  /** Metres from the cutting head to the rock's surface. */
  distance: number;
  /** Within `reach`. */
  inRange: boolean;
  /** How near the rock has to be, m: the beam's range to cut, the scanners' to scan. */
  reach: number;
  /** The laser turret can swing onto it from where the nose points. */
  inArc: boolean;
}

/** What the laser can reach from the tug's cutting head, from the server's `Rules`. */
export interface LaserReach {
  /** Metres from the cutting head to the rock's surface. */
  range: number;
  /** Metres within which a rock is picked wherever the player looks. */
  close: number;
  /** Radians off the nose, to the rock's nearest edge. */
  arc: number;
  /** Unit vector along the tug's nose. */
  nose: Vector3;
}

/** Finds where a drawn rock's surface is nearest `from` (world), if the rock is drawn. */
export type RockSurface = (rock: EntityId, from: Vector3) => Vector3 | undefined;

/** The rocks the cab's readouts are about. */
export interface Rocks {
  /**
   * The rock the laser is on, or else the one the player's line of sight picks
   * out. A pilot with a cutter aboard has a target too, to fly by: whatever
   * puts the beam to work asks `Situation.canCut` first.
   */
  target: Target | null;
  /** The rock of our tug's last scan, whose blocks the cutter's keys pick, wherever the player looks. */
  scanned: Target | null;
  /** The nearest rock with something left that the Meridian still needs, wherever the player looks. */
  prospect: Target | null;
}

/** Another rock has to be this much nearer to become the prospect, so the prospect doesn't flick between two. */
const NEARER = 0.85;

/** `was` is the prospect at the last look. */
export function findRocks(
  s: Situation,
  field: AsteroidField,
  sight: { forward(): Vector3 },
  surface: RockSurface,
  was: EntityId | null,
): Rocks {
  const { flying, ownShip, myShip, rules, systems, scan } = s;
  if (!flying || !ownShip || !myShip || !rules) {
    return { target: null, scanned: null, prospect: null };
  }
  // Range and arc are measured from the tug's cutting head.
  const head = new Vector3()
    .fromArray(rules.cuttingHead)
    .applyQuaternion(ownShip.orientation)
    .add(ownShip.position);
  // Hold on to the rock being cut or crazed; otherwise follow the line of sight.
  const { mode, target: worked } = myShip.cutting;
  const job = mode === "kerf" || mode === "crazing" ? worked : null;
  const range =
    job === null ? rules.scanRange * (systems?.limits.sensorRange ?? 1) : rules.beamRange;
  const laser = {
    range,
    close: Math.min(range, rules.beamRange),
    arc: rules.laserArc,
    nose: new Vector3(0, 0, -1).applyQuaternion(ownShip.orientation),
  };
  // Measured to the rock as drawn, as the server measures it, not to its
  // bounding sphere: a long rock's side can be well inside that.
  const measured = (rock: Target | null): Target | null => {
    const drawn = rock && surface(rock.asteroid.id, head);
    if (!drawn) return rock;
    const distance = drawn.distanceTo(head);
    return { ...rock, distance, inRange: distance <= laser.range };
  };
  const target = measured(pickTarget(field, head, sight.forward(), laser, job));
  let prospect: Target | null = null;
  let least = Infinity;
  for (const { state } of field.asteroids.values()) {
    if (workedOut(state) || !wanted(s, state)) continue;
    const seen = seenFrom(head, state, laser);
    const score = seen.distance * (state.id === was ? NEARER : 1);
    if (score < least) [prospect, least] = [seen, score];
  }
  if (!scan || target?.asteroid.id === scan.rock) {
    return { target, scanned: scan && target, prospect };
  }
  const rock = field.asteroids.get(scan.rock);
  const scanned = measured(rock ? seenFrom(head, rock.state, laser) : null);
  return { target, scanned, prospect };
}

/**
 * Picks the rock the player means: the one nearest the line of sight within
 * `laser.close`, or failing that, the one they're looking at further out, which
 * a lidar may still scan (so the HUD can show what it is and how far). Keeps `current` (the rock
 * being cut) while the laser can still reach it, so the target doesn't flick
 * around mid-cut as the camera moves. A rock in range but outside the
 * turret's arc is still picked, so the HUD can say to turn toward it.
 */
export function pickTarget(
  field: AsteroidField,
  head: Vector3,
  aim: Vector3,
  laser: LaserReach,
  current: EntityId | null,
): Target | null {
  const dir = new Vector3();
  let best: Target | null = null;
  let bestScore = Infinity;

  for (const { state: a } of field.asteroids.values()) {
    const target = seenFrom(head, a, laser);
    const { distance, inRange, inArc } = target;
    const close = distance <= laser.close;
    if (!inRange && distance > SCAN_RANGE) continue;
    if (a.id === current && inRange && inArc) return target;

    // Angle from the line of sight to the rock's nearest edge.
    dir.fromArray(a.position).sub(head);
    const centreDistance = dir.length();
    dir.normalize();
    const angle = Math.max(
      Math.acos(Math.min(Math.max(dir.dot(aim), -1), 1)) - Math.atan2(a.radius, centreDistance),
      0,
    );
    if (!close && angle > SCAN_CONE) continue;
    // Anything close by beats anything further out.
    const score = (close ? 0 : 10) + angle + distance / 20_000;
    if (score < bestScore) {
      bestScore = score;
      best = target;
    }
  }
  return best;
}

/** Rock `asteroid` from the cutting head at `head`, measured to the rock's bounding sphere. */
function seenFrom(
  head: Vector3,
  asteroid: AsteroidState,
  { range, arc, nose }: LaserReach,
): Target {
  const to = new Vector3().fromArray(asteroid.position).sub(head);
  const centre = to.length();
  const distance = Math.max(centre - asteroid.radius, 0);
  // Same test as the server: the angle off the nose to the rock's nearest edge.
  const inArc =
    centre <= asteroid.radius ||
    angleBetween(to.normalize(), nose) - Math.asin(asteroid.radius / centre) <= arc;
  return { asteroid, distance, inRange: distance <= range, reach: range, inArc };
}

function angleBetween(a: Vector3, b: Vector3): number {
  return Math.acos(Math.min(Math.max(a.dot(b), -1), 1));
}
