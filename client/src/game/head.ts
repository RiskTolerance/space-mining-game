import { Quaternion } from "three";

import { Attitude, type ServerAttitude } from "./attitude";
import type { Intent } from "./controls";
import { held } from "./dock";
import { Look, MOUSE_SENSITIVITY } from "./look";
import type { Session, Situation } from "./session";

/**
 * The local player strapped into their seat: the tug's predicted attitude
 * and where they look from it. Everything downstream, the camera and the
 * laser's arc included, uses this attitude rather than the snapshot's.
 */
export class Head {
  readonly look = new Look();
  readonly attitude = new Attitude();

  /** Which seat of which tug the view is in; a new one starts looking straight ahead. */
  private lastSeat = "";
  private readonly server: ServerAttitude = {
    orientation: new Quaternion(),
    rolled: false,
    turnBlocked: false,
  };

  /** Forgets the seat, so the next one starts looking straight ahead. */
  reset(): void {
    this.lastSeat = "";
  }

  /**
   * Predicts our tug's attitude from what we're asking of it (`intent`; see
   * Attitude), writes the prediction into `s.ownShip`, and turns the head by
   * the mouse movement (CSS pixels). While somebody else flies the tug, the
   * attitude is the snapshots'. While the Meridian holds the tug, it is too,
   * and the gaze turns with the tug.
   */
  update(
    dt: number,
    s: Situation,
    session: Session,
    intent: Intent,
    mouse: { dx: number; dy: number },
  ): void {
    const { ownShip, myShip, me, rules } = s;
    const berthed = !myShip || held(myShip.dock);
    const seat = me && ownShip ? `${me.ship}:${me.seat}` : "";
    if (seat !== this.lastSeat) this.attitude.reset();
    if (ownShip && rules) {
      const flown = !berthed && s.flies;
      const { orientation } = this.server;
      if (!flown || !session.snapshots.latestOrientation(ownShip.id, orientation)) {
        orientation.copy(ownShip.orientation);
      }
      const newest = session.snapshots.latestShip(ownShip.id);
      this.server.rolled = newest?.rolled ?? false;
      this.server.turnBlocked = newest?.turnBlocked ?? false;
      this.attitude.update(dt, this.server, flown ? intent : null, rules);
      ownShip.orientation.copy(this.attitude.orientation);
    }
    if (seat !== this.lastSeat) {
      this.lastSeat = seat;
      if (ownShip) this.look.reset(ownShip.orientation);
    }
    if (berthed && ownShip) this.look.ride(ownShip.orientation);
    this.look.update(
      mouse.dx * MOUSE_SENSITIVITY,
      mouse.dy * MOUSE_SENSITIVITY,
      ownShip ? ownShip.orientation : null,
    );
  }
}
