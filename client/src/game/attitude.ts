import { MathUtils, Matrix4, Quaternion, Vector3 } from "three";

import type { Rules } from "../net/protocol/Rules";

/** Past this much disagreement with the server, swing back to it briskly. */
const RESYNC_ANGLE = MathUtils.degToRad(25);
const RESYNC_RATE = 6; // 1/s
/** While the nose isn't being turned, settle onto the server's attitude this quickly. */
const SETTLE_RATE = 1.5; // 1/s
/** While the Meridian holds the tug, follow the server's attitude this closely. */
const HELD_RATE = 12; // 1/s

/**
 * The local tug's attitude, predicted.
 *
 * The server turns a tug onto its pilot's line of sight while they thrust
 * along it (`fly_ships` in world/flight.rs). Waiting for that to come back in a
 * snapshot would make the view lag the mouse by a round trip plus the
 * interpolation delay, which is sickening in first person. Nothing on the
 * server depends on the attitude except the laser's arc, so the client runs
 * the same rule on its own input at render rate and eases onto the server's
 * attitude where they differ: briskly past `RESYNC_ANGLE`, gently otherwise
 * once the turn is over. Both turn toward the same heading, so they agree
 * again shortly after a turn.
 */
export class Attitude {
  readonly orientation = new Quaternion();

  private known = false;
  private readonly facing = new Quaternion();

  /** Forget the prediction: the next update takes the server's attitude as it is. */
  reset(): void {
    this.known = false;
  }

  /**
   * Advances the prediction by `dt` seconds. `server` is the newest
   * snapshot's attitude; `thrust` and `aim` are the input this client is
   * sending (world axes; zero when it isn't flying). While the Meridian holds
   * the tug (`held`), in its berth or on the way in, there's nothing to
   * predict: pass the attitude as drawn, smooth between snapshots, as `server`.
   */
  update(
    dt: number,
    server: Quaternion,
    thrust: Vector3,
    aim: Vector3,
    held: boolean,
    rules: Rules,
  ): Quaternion {
    if (!this.known) {
      this.orientation.copy(server);
      this.known = true;
      return this.orientation;
    }
    if (held) return this.orientation.slerp(server, 1 - Math.exp(-HELD_RATE * dt)).normalize();
    const turning = thrust.dot(aim) > rules.minThrustToTurn;
    if (turning && lookRotation(aim, this.orientation, this.facing)) {
      this.orientation.slerp(this.facing, 1 - Math.exp(-rules.turnRate * dt));
    }
    const error = this.orientation.angleTo(server);
    if (error > RESYNC_ANGLE) {
      this.orientation.slerp(server, 1 - Math.exp(-RESYNC_RATE * dt));
    } else if (!turning) {
      this.orientation.slerp(server, 1 - Math.exp(-SETTLE_RATE * dt));
    }
    return this.orientation.normalize();
  }
}

const _f = new Vector3();
const _up = new Vector3();
const _right = new Vector3();
const _basis = new Matrix4();
const WORLD_UP = new Vector3(0, 1, 0);

/**
 * `look_rotation` in world/flight.rs: the rotation whose -Z points along
 * `forward`, keeping roll close to `current` with a gentle pull toward
 * world up. Writes it to `out`; false if `forward` is zero.
 */
export function lookRotation(forward: Vector3, current: Quaternion, out: Quaternion): boolean {
  if (forward.lengthSq() < 1e-12) return false;
  const f = _f.copy(forward).normalize();
  const currentUp = new Vector3(0, 1, 0).applyQuaternion(current);
  const candidates = [
    currentUp.clone().addScaledVector(WORLD_UP, 0.5),
    currentUp,
    new Vector3(1, 0, 0).applyQuaternion(current),
  ];
  const right = candidates.some((up) => _right.crossVectors(f, up).lengthSq() > 1e-12)
    ? _right.normalize()
    : null;
  if (!right) return false;
  const up = _up.crossVectors(right, f);
  _basis.makeBasis(right, up, f.clone().negate());
  out.setFromRotationMatrix(_basis);
  return true;
}
