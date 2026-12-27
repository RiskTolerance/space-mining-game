import { MathUtils, Matrix4, Quaternion, Vector3 } from "three";

import type { Rules } from "../net/protocol/Rules";
import type { Intent } from "./controls";

/** Past this much disagreement with the server, swing back to it briskly. */
const RESYNC_ANGLE = MathUtils.degToRad(25);
const RESYNC_RATE = 6; // 1/s
/** While the tug isn't being turned, settle onto the server's attitude this quickly. */
const SETTLE_RATE = 1.5; // 1/s
/**
 * Wait this long after a turn before settling, s: the server is still
 * finishing the turn, and the view would creep back and forth to meet it.
 */
const SETTLE_DELAY = 0.25;
/** A nose this close to where it's going counts as there, so a held turn settles too. */
const ARRIVED = MathUtils.degToRad(0.5);
/**
 * When there's nothing left to predict, the prediction is still ahead of the
 * attitude as drawn, by several degrees in a roll. Lose that lead over this
 * long, s: dropping it at once would jerk the view back.
 */
const LEAD_TIME = 1.5;
/** The server's word that the pilot has rolled the tug arrives within this long, s. */
const NEWS_DELAY = 1;
/** How hard a tug nobody has rolled pulls its roof toward world up (`LEVELLING` in world/turning.rs). */
const LEVELLING = 0.5;

/** What the server last said about how our tug lies. */
export interface ServerAttitude {
  orientation: Quaternion;
  /** `ShipState.rolled` */
  rolled: boolean;
  /** `ShipState.turnBlocked` */
  turnBlocked: boolean;
}

/**
 * The local tug's attitude, predicted.
 *
 * The server turns a tug onto its pilot's line of sight while they thrust
 * along it or ask it to turn, and rolls it on their word
 * (server/src/game/world/turning.rs). Waiting for that to come back in a
 * snapshot would make the view lag the mouse by a round trip plus the
 * interpolation delay, which is sickening in first person. Nothing on the
 * server depends on the attitude except the laser's arc and what the hull
 * runs into, so the client runs the same rule on its own input at render rate
 * and eases onto the server's attitude where they differ: briskly past
 * `RESYNC_ANGLE`, gently otherwise once the turn is over. Both turn toward the
 * same heading, so they agree again shortly after a turn.
 */
export class Attitude {
  readonly orientation = new Quaternion();

  private known = false;
  /** The roll under way, rad/s, positive to the right. */
  private rollRate = 0;
  /** The roll asked for last time, and the last one that wasn't 0: a tap lasts `tapLeft` more seconds. */
  private rollAsked = 0;
  private tapped = 0;
  private tapLeft = 0;
  /** Seconds since our input last turned the tug, and since it last asked for a roll. */
  private sinceTurn = Infinity;
  private sinceRoll = Infinity;
  private readonly facing = new Quaternion();
  /** How far the view was ahead of the attitude as drawn when it began to follow it, and seconds since. */
  private readonly lead = new Quaternion();
  private following = 0;
  /** The last frame's turn, which carries on through the frame the view begins to follow in. */
  private readonly step = new Quaternion();

  /** Forget the prediction: the next update takes the server's attitude as it is. */
  reset(): void {
    this.known = false;
    this.stopRoll();
    this.sinceTurn = this.sinceRoll = Infinity;
    this.following = 0;
    this.step.identity();
  }

  /**
   * Advances the prediction by `dt` seconds, on the input this client is
   * sending (`intent`) and the newest snapshot (`server`). `intent` is null
   * when our input doesn't turn the tug: the Meridian holds it, or somebody
   * else flies it. Then there's nothing to predict, and `server` should be the
   * attitude as drawn, smooth between snapshots.
   */
  update(dt: number, server: ServerAttitude, intent: Intent | null, rules: Rules): Quaternion {
    if (!this.known) {
      this.reset();
      this.orientation.copy(server.orientation);
      this.known = true;
      return this.orientation;
    }
    if (!intent) {
      this.stopRoll();
      this.sinceTurn = this.sinceRoll = Infinity;
      return this.follow(server, dt);
    }
    this.following = 0;
    this.step.copy(this.orientation).invert();
    if (server.turnBlocked) {
      // Something is in the hull's way: stop where the server did.
      this.stopRoll();
      this.sinceTurn = Infinity;
    } else if (this.turn(dt, intent, server.rolled, rules)) this.sinceTurn = 0;
    else this.sinceTurn += dt;

    if (this.orientation.angleTo(server.orientation) > RESYNC_ANGLE) {
      this.towards(server, RESYNC_RATE, dt);
    } else if (this.sinceTurn > SETTLE_DELAY) {
      this.towards(server, SETTLE_RATE, dt);
    }
    this.step.multiply(this.orientation);
    return this.orientation.normalize();
  }

  /** Turns with the attitude as drawn, and eases away the lead over it that the view began with. */
  private follow(server: ServerAttitude, dt: number): Quaternion {
    if (this.following === 0) {
      const { lead, orientation, step } = this;
      lead.copy(server.orientation).invert().multiply(orientation).multiply(step);
    }
    this.following += dt;
    const lost = MathUtils.smoothstep(this.following, 0, LEAD_TIME);
    this.orientation.copy(server.orientation).multiply(_lead.copy(this.lead).slerp(LEVEL, lost));
    return this.orientation.normalize();
  }

  private towards(server: ServerAttitude, rate: number, dt: number): Quaternion {
    return this.orientation.slerp(server.orientation, 1 - Math.exp(-rate * dt)).normalize();
  }

  /** `Ship::steer` in world/turning.rs. Returns whether the tug is still on its way round. */
  private turn(dt: number, intent: Intent, serverSaysRolled: boolean, rules: Rules): boolean {
    this.sinceRoll = intent.roll === 0 ? this.sinceRoll + dt : 0;
    const rolled = serverSaysRolled || this.sinceRoll < NEWS_DELAY;
    const roll = this.rollOn(dt, intent.roll, rules);
    const turning = intent.turn || intent.thrust.dot(intent.aim) > rules.minThrustToTurn;
    const levelling = rolled ? 0 : LEVELLING;
    const onto = turning && turnOnto(intent.aim, this.orientation, levelling, this.facing);
    const arrived = !onto || this.orientation.angleTo(this.facing) < ARRIVED;
    if (onto) this.orientation.slerp(this.facing, 1 - Math.exp(-rules.turnRate * dt));
    if (roll !== 0) this.orientation.multiply(_roll.setFromAxisAngle(NOSE, roll));
    this.orientation.normalize();
    return !arrived || roll !== 0;
  }

  private stopRoll(): void {
    this.rollRate = this.tapLeft = 0;
  }

  /**
   * `Steering::ask` and `roll_on` in world/turning.rs: how far the tug rolls
   * in `dt` seconds, rad, while the pilot asks for `share` of the full rate.
   */
  private rollOn(dt: number, share: number, rules: Rules): number {
    if (share !== 0) {
      if (share * this.rollAsked <= 0) this.tapLeft = rules.rollTap;
      this.tapped = share;
    }
    this.rollAsked = share;
    const tap = Math.min(this.tapLeft, dt);
    this.tapLeft -= tap;
    return (
      this.easeRoll(this.tapped * rules.rollRate, tap, rules) +
      this.easeRoll(share * rules.rollRate, dt - tap, rules)
    );
  }

  /** `Steering::ease_to` in world/turning.rs. */
  private easeRoll(wanted: number, dt: number, rules: Rules): number {
    const change = wanted - this.rollRate;
    const pull = rules.rollRate / rules.rollEase;
    // The rate changes evenly, then holds.
    const easing = Math.min(Math.abs(change) / pull, dt);
    const from = this.rollRate;
    this.rollRate = easing < dt ? wanted : from + Math.sign(change) * pull * dt;
    return ((from + this.rollRate) / 2) * easing + this.rollRate * (dt - easing);
  }
}

const _f = new Vector3();
const _up = new Vector3();
const _right = new Vector3();
const _basis = new Matrix4();
const _roll = new Quaternion();
const _lead = new Quaternion();
const LEVEL = new Quaternion();
const WORLD_UP = new Vector3(0, 1, 0);
const NOSE = new Vector3(0, 0, -1);

/**
 * `turn_onto` in world/turning.rs: the rotation whose -Z points along
 * `forward`, keeping the roof close to where `current` has it but pulled
 * toward world up by `levelling`. Writes it to `out`; false if `forward` is zero.
 */
function turnOnto(
  forward: Vector3,
  current: Quaternion,
  levelling: number,
  out: Quaternion,
): boolean {
  if (forward.lengthSq() < 1e-12) return false;
  const f = _f.copy(forward).normalize();
  const currentUp = new Vector3(0, 1, 0).applyQuaternion(current);
  const candidates = [
    currentUp.clone().addScaledVector(WORLD_UP, levelling),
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
