import { MathUtils, type Quaternion, Vector3 } from "three";

import type { DrawnRock } from "../render/view";
import type { AsteroidField } from "./field";
import { facePoint } from "./harvest";
import type { Situation } from "./session";
import type { Target } from "./targeting";

/** Which way a tug flies round an ice rock to reach a side that can still be crazed. */
export interface WayRound {
  way: "right" | "left" | "up" | "down";
  /** How far round the rock, in degrees, rounded up to tens; 0 where the tug is there already. */
  degrees: number;
}

/** The server cracks no face nearer than this to another one's middle, m (its `FACE_SPACING`). */
const FACE_SPACING = 25;
/** A side to fly to is this much further from every crack, so the tug needn't find one spot, m. */
const SPARE = 0.5;
/** A side this close to straight above or below the tug's needs no flying to the right or left. */
const STRAIGHT = 10;

/**
 * The way round the rock of our tug's last scan to the nearest side clear of
 * its cracked faces, as a pilot who looks along `view` at the rock sees it:
 * first to the right or left, then up or down. Null unless that scan was too
 * near a cracked face, or if no side is clear. The server measures from the
 * rock's true surface, so a long, narrow rock may have no other side to offer.
 */
export function wayRound(
  { myShip, ownShip, rules, frame }: Situation,
  scanned: Target | null,
  field: AsteroidField,
  view: Quaternion,
  tickSeconds: number,
  drawn: Pick<DrawnRock, "surface" | "eachCorner"> | undefined,
): WayRound | null {
  if (myShip?.cutting.crazeCheck !== "alreadyCracked") return null;
  const rock = scanned && field.asteroids.get(scanned.asteroid.id);
  if (!rock || !drawn || !ownShip || !rules || !frame) return null;
  const cracked = (field.faces.get(scanned.asteroid.id) ?? []).map((site) =>
    facePoint(site, rock, frame.tick, tickSeconds),
  );
  const clear = (at: Vector3, room: number) => cracked.every((face) => face.distanceTo(at) >= room);
  const head = new Vector3()
    .fromArray(rules.cuttingHead)
    .applyQuaternion(ownShip.orientation)
    .add(ownShip.position);
  // The face a scan reads from here is the one under the cutting head.
  const here = drawn.surface(head);
  if (here && clear(here, FACE_SPACING)) return { way: "right", degrees: 0 };

  const centre = new Vector3().fromArray(rock.state.position);
  const out = head.sub(centre).normalize();
  const right = new Vector3(1, 0, 0).applyQuaternion(view);
  right.addScaledVector(out, -right.dot(out)).normalize();
  const up = new Vector3().crossVectors(out, right);
  const side = new Vector3();
  let best: WayRound | null = null;
  let least = Infinity;
  drawn.eachCorner((at) => {
    if (!clear(at, FACE_SPACING + SPARE)) return;
    side.subVectors(at, centre).normalize();
    const turn = MathUtils.RAD2DEG * Math.atan2(side.dot(right), side.dot(out));
    const climb = MathUtils.RAD2DEG * Math.asin(MathUtils.clamp(side.dot(up), -1, 1));
    // Close to straight over the rock, a turn to the side hardly moves the tug.
    const aside = Math.abs(turn) * Math.cos(climb * MathUtils.DEG2RAD);
    // Of two sides about as far off, the better one takes a single leg.
    const legs = Math.min(aside, Math.abs(climb));
    const cost = MathUtils.RAD2DEG * side.angleTo(out) + legs / 2;
    if (cost >= least) return;
    least = cost;
    const first = aside > STRAIGHT;
    const way = first ? (turn > 0 ? "right" : "left") : climb > 0 ? "up" : "down";
    best = { way, degrees: Math.max(Math.ceil(Math.abs(first ? turn : climb) / 10), 1) * 10 };
  });
  return best;
}
