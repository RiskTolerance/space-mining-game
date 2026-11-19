import { Vector3 } from "three";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { EntityId } from "../net/protocol/EntityId";
import type { AsteroidField } from "./field";

/** How far off the line of sight (radians) a distant rock can be and still get picked out. */
const SCAN_CONE = 0.2;
const SCAN_RANGE = 3500;

export interface Target {
  asteroid: AsteroidState;
  /** Metres from the ship to the rock's surface. */
  distance: number;
  inRange: boolean;
}

/**
 * Picks the rock the player means: the one nearest the line of sight that the
 * laser can reach, or failing that, the one they're looking at further out
 * (so the HUD can show what it is and how far). Keeps `current` (the rock
 * being cut) while it's still reachable, so the target doesn't flick around
 * mid-cut as the camera moves.
 */
export function pickTarget(
  field: AsteroidField,
  ship: Vector3,
  aim: Vector3,
  miningRange: number,
  current: EntityId | null,
): Target | null {
  const pos = new Vector3();
  const dir = new Vector3();
  let best: Target | null = null;
  let bestScore = Infinity;

  for (const a of field.asteroids.values()) {
    pos.fromArray(a.position);
    const centreDistance = pos.distanceTo(ship);
    const distance = Math.max(centreDistance - a.radius, 0);
    const inRange = distance <= miningRange;
    if (!inRange && distance > SCAN_RANGE) continue;

    if (a.id === current && inRange) return { asteroid: a, distance, inRange };

    // Angle from the line of sight to the rock's nearest edge.
    dir.subVectors(pos, ship).normalize();
    const angle = Math.max(
      Math.acos(Math.min(Math.max(dir.dot(aim), -1), 1)) - Math.atan2(a.radius, centreDistance),
      0,
    );
    if (!inRange && angle > SCAN_CONE) continue;
    // Anything in reach beats anything out of reach.
    const score = (inRange ? 0 : 10) + angle + distance / 20_000;
    if (score < bestScore) {
      bestScore = score;
      best = { asteroid: a, distance, inRange };
    }
  }
  return best;
}
