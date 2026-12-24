import { type Quaternion, Vector3 } from "three";

import type { Situation } from "../game/session";

/** The way out of the Meridian's bay, in the Meridian's frame: every berth points a tug's nose along it. */
export const BAY_OUT: Readonly<Vector3> = new Vector3(0, -1, 0);

/** Our tug on its way to its own berth. Speeds are relative to the Meridian, m/s. */
export interface Approach {
  /** Metres from the tug to where the berth holds it. */
  distance: number;
  /** Towards the berth; below 0 the tug is drawing away. */
  closing: number;
  /** Seconds to the berth at this speed, or null while the tug isn't closing. */
  seconds: number | null;
  /**
   * How far the berth's way in lies to the right and up of the tug, m, as a
   * pilot sees it whose view is turned by the `view` given to `approachOf`.
   */
  right: number;
  up: number;
  /** The tug's drift across the way in, in the same axes. */
  driftRight: number;
  driftUp: number;
}

/** Below this closing speed there's no useful time to go, m/s. */
const CLOSING = 0.2;

export function approachOf(
  { rules, myShip, ownShip, mothership }: Situation,
  view: Quaternion,
): Approach | null {
  const berth = myShip && rules?.berths[myShip.tug];
  if (!berth || !ownShip || !mothership) return null;
  const to = _to.fromArray(berth).applyQuaternion(mothership.orientation);
  to.add(mothership.position).sub(ownShip.position);
  const speed = _speed.subVectors(ownShip.velocity, mothership.velocity);
  const distance = to.length();
  const closing = distance > 1e-3 ? speed.dot(to) / distance : 0;
  const out = _out.copy(BAY_OUT).applyQuaternion(mothership.orientation);
  const aside = to.addScaledVector(out, -to.dot(out));
  const drift = speed.addScaledVector(out, -speed.dot(out));
  const right = _axis.set(1, 0, 0).applyQuaternion(view);
  const [asideRight, driftRight] = [aside.dot(right), drift.dot(right)];
  const up = _axis.set(0, 1, 0).applyQuaternion(view);
  return {
    distance,
    closing,
    seconds: closing > CLOSING ? distance / closing : null,
    right: asideRight,
    up: aside.dot(up),
    driftRight,
    driftUp: drift.dot(up),
  };
}

const _to = new Vector3();
const _speed = new Vector3();
const _out = new Vector3();
const _axis = new Vector3();
