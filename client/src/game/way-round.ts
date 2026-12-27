import { Quaternion, Vector3 } from "three";

import type { AsteroidField } from "./field";
import { facePoint } from "./harvest";
import type { Situation } from "./session";
import type { RockSurface, Target } from "./targeting";

/** Which way a tug flies round an ice rock to reach a side that can still be crazed. */
export interface WayRound {
  way: "right" | "left" | "up" | "down";
  /** How far round the rock, in degrees, rounded up to tens; 0 where the tug is there already. */
  degrees: number;
}

/** The server cracks no face nearer than this to another one's middle, m (its `FACE_SPACING`). */
const FACE_SPACING = 25;
/** Room for the rock's lumps, which put a face elsewhere than a ball's surface would, m. */
const LUMPS = 2;
const STEP = 10;

/**
 * The shortest way round the rock of our tug's last scan to a side clear of
 * its cracked faces, as a pilot who looks along `view` sees it. Null unless
 * that scan was too near a cracked face, or if no side is clear.
 */
export function wayRound(
  { myShip, ownShip, rules, frame }: Situation,
  scanned: Target | null,
  field: AsteroidField,
  view: Quaternion,
  tickSeconds: number,
  surface: RockSurface,
): WayRound | null {
  const rock = scanned && field.asteroids.get(scanned.asteroid.id);
  if (!rock || !ownShip || !rules || !frame) return null;
  if (myShip?.cutting.crazeCheck !== "alreadyCracked") return null;
  const centre = new Vector3().fromArray(rock.state.position);
  const head = new Vector3()
    .fromArray(rules.cuttingHead)
    .applyQuaternion(ownShip.orientation)
    .add(ownShip.position);
  const out = head.clone().sub(centre).normalize();
  // The face a scan would read from here: the one nearest the cutting head.
  const here = surface(scanned.asteroid.id, head)?.sub(centre);
  const reach = here?.length() ?? rock.state.radius;
  const cracked = (field.faces.get(scanned.asteroid.id) ?? []).map((site) =>
    facePoint(site, rock, frame.tick, tickSeconds).sub(centre),
  );
  const clear = (at: Vector3, room: number) => cracked.every((face) => face.distanceTo(at) >= room);
  if (clear(here ?? out.clone().multiplyScalar(reach), FACE_SPACING)) {
    return { way: "right", degrees: 0 };
  }
  const right = across(new Vector3(1, 0, 0).applyQuaternion(view), out);
  const up = across(new Vector3(0, 1, 0).applyQuaternion(view), out);
  const ways = [
    ["right", right],
    ["left", right.clone().negate()],
    ["up", up],
    ["down", up.clone().negate()],
  ] as const;
  for (let degrees = STEP; degrees <= 180; degrees += STEP) {
    const angle = (degrees * Math.PI) / 180;
    for (const [way, side] of ways) {
      const at = out.clone().multiplyScalar(Math.cos(angle));
      at.addScaledVector(side, Math.sin(angle)).multiplyScalar(reach);
      if (clear(at, FACE_SPACING + LUMPS)) return { way, degrees };
    }
  }
  return null;
}

/** The part of `axis` that is square to `out`, one long. */
function across(axis: Vector3, out: Vector3): Vector3 {
  return axis.addScaledVector(out, -axis.dot(out)).normalize();
}
