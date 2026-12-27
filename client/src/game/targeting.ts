import { Vector3 } from "three";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { EntityId } from "../net/protocol/EntityId";
import type { AsteroidField } from "./field";
import type { Look } from "./look";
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

/**
 * The rock the laser is on or could be put on: for the cutter, whatever the
 * line of sight picks out; for a pilot with a cutter aboard, only the rock
 * being cut.
 */
export function findTarget(
  { flying, ownShip, myShip, rules, canCut, systems }: Situation,
  field: AsteroidField,
  look: Look,
  surface: RockSurface,
): Target | null {
  if (!flying || !ownShip || !myShip || !rules) return null;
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
  if (!canCut && job === null) return null;
  const target = pickTarget(field, head, look.forward(), laser, job);
  if (!target || (!canCut && target.asteroid.id !== job)) return null;
  // Measured to the rock as drawn, as the server measures it, not to its
  // bounding sphere: a long rock's side can be well inside that.
  const drawn = surface(target.asteroid.id, head);
  if (!drawn) return target;
  const distance = drawn.distanceTo(head);
  return { ...target, distance, inRange: distance <= laser.range };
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
  const pos = new Vector3();
  const dir = new Vector3();
  let best: Target | null = null;
  let bestScore = Infinity;

  for (const { state: a } of field.asteroids.values()) {
    pos.fromArray(a.position);
    const centreDistance = pos.distanceTo(head);
    const distance = Math.max(centreDistance - a.radius, 0);
    const inRange = distance <= laser.range;
    const close = distance <= laser.close;
    if (!inRange && distance > SCAN_RANGE) continue;

    dir.subVectors(pos, head).normalize();
    // Same test as the server: the angle off the nose to the rock's nearest edge.
    const inArc =
      centreDistance <= a.radius ||
      angleBetween(dir, laser.nose) - Math.asin(a.radius / centreDistance) <= laser.arc;
    const target = { asteroid: a, distance, inRange, reach: laser.range, inArc };
    if (a.id === current && inRange && inArc) return target;

    // Angle from the line of sight to the rock's nearest edge.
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

function angleBetween(a: Vector3, b: Vector3): number {
  return Math.acos(Math.min(Math.max(a.dot(b), -1), 1));
}
