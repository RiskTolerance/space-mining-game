import type { TugJets } from "../game/jets";
import type { Situation } from "../game/session";
import type { Target } from "../game/targeting";
import type { MissionState } from "../net/protocol/MissionState";
import type { Rules } from "../net/protocol/Rules";
import type { ScanState } from "../net/protocol/ScanState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";

/**
 * Everything the sounds are made from: one frame of the player's own tug.
 * Vacuum carries no sound, so nothing about the other tug, the rocks or the
 * Meridian is here unless it touches the hull.
 */
export interface Heard {
  /** The player's tug. */
  ship: ShipState;
  seat: Seat;
  rules: Rules;
  phase: MissionState["phase"] | null;
  /** Main drive output: 1 is full thrust, more while boosting. */
  throttle: number;
  /** The tug's manoeuvring jets as they fire. */
  jets: TugJets | undefined;
  /** How far the head is turned to port, radians. */
  yaw: number;
  /** A rock the player's cutter can reach is in the sights. */
  lock: boolean;
  scan: ScanState | null;
}

/** What the player hears this frame, or null while they aren't aboard a tug. */
export function hear(
  s: Situation,
  jets: TugJets | undefined,
  yaw: number,
  target: Target | null,
): Heard | null {
  const { me, myShip, ownShip, rules } = s;
  if (!me || !myShip || !ownShip || !rules) return null;
  return {
    ship: myShip,
    seat: me.seat,
    rules,
    phase: s.mission?.phase ?? null,
    throttle: ownShip.throttle,
    jets,
    yaw,
    lock: s.canCut && target !== null && target.inRange && target.inArc,
    scan: s.scan,
  };
}
