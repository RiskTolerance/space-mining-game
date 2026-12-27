import { Quaternion, Vector3 } from "three";

import { Attitude, type ServerAttitude } from "./attitude";
import type { Intent } from "./controls";
import { Course } from "./course";
import { held } from "./dock";
import { Look, MOUSE_SENSITIVITY } from "./look";
import type { Session, Situation } from "./session";
import { Watch, type Work } from "./watch";

/**
 * The local player strapped into their seat: the tug's predicted attitude
 * and where they look from it. Everything downstream, the camera and the
 * laser's arc included, uses this attitude rather than the snapshot's.
 */
export class Head {
  readonly look = new Look();
  readonly attitude = new Attitude();
  /** The way the player means to go, which outlasts a glance at the cab's screens. */
  readonly course = new Course();

  /** What a player who doesn't fly the tug keeps their eyes on. */
  private readonly watch = new Watch();
  /** The tug's attitude at the last update. */
  private readonly tug = new Quaternion();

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
   * attitude is the snapshots', and the player looks around like a passenger
   * (see `Watch`). While the Meridian holds the tug, the attitude is the
   * snapshots' too, and the gaze turns with the tug. A pilot who reads a screen
   * there will launch along the nose.
   *
   * `meetsCab` says whether a line of sight from the player's eye, ship-local,
   * lands on part of the cab: the course doesn't follow the gaze there, unless
   * the pilot holds the nose to their line of sight. `seat` is the player's
   * eye, ship-local, and `work` what the crew may be at work on.
   */
  update(
    dt: number,
    s: Situation,
    session: Session,
    intent: Intent,
    mouse: { dx: number; dy: number },
    meetsCab: (direction: Vector3) => boolean,
    seat: Vector3,
    work: readonly Work[],
  ): void {
    const { ownShip, myShip, me, rules } = s;
    const berthed = !myShip || held(myShip.dock);
    const place = me && ownShip ? `${me.ship}:${me.seat}` : "";
    if (place !== this.lastSeat) this.attitude.reset();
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
    if (place !== this.lastSeat) {
      this.lastSeat = place;
      if (ownShip) {
        this.look.reset(ownShip.orientation);
        this.tug.copy(ownShip.orientation);
      }
      this.course.reset(this.look.gaze);
      this.watch.reset();
    }
    const passenger = ownShip !== undefined && !berthed && !s.flies;
    if (ownShip) {
      const { orientation, position } = ownShip;
      _eye.copy(seat).applyQuaternion(orientation).add(position);
      _tugTurn.copy(orientation).multiply(this.tug.invert());
      this.tug.copy(orientation);
      if (passenger) {
        this.watch.carry(this.look, this.course, _tugTurn, orientation, _eye, work);
      } else {
        this.watch.reset();
        // A pilot's eyes on a screen stay on the screen when the tug turns or
        // rolls; eyes on the world outside stay on the world, also while the
        // cab passes under them.
        if (berthed || this.course.reading) this.look.ride(orientation);
      }
    }
    const dx = mouse.dx * MOUSE_SENSITIVITY;
    const dy = mouse.dy * MOUSE_SENSITIVITY;
    this.look.update(dx, dy, ownShip ? ownShip.orientation : null);
    if (!ownShip) {
      this.course.reset(this.look.gaze);
      return;
    }
    const steering =
      !berthed && (intent.turn || intent.thrust.lengthSq() > 0 || myShip.cutting.mode === "despin");
    this.course.update(dt, this.look, dx, dy, meetsCab, steering, !berthed && intent.turn);
    if (berthed) this.course.alongNose(ownShip.orientation);
    if (passenger) this.watch.settle(dt, this.look, this.course, _eye, work);
  }
}

const _eye = new Vector3();
const _tugTurn = new Quaternion();
