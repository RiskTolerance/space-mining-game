import * as THREE from "three";

import { holder, SEAT_NAMES, SEATS } from "../game/crew";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";

/** How far the helmet turns before it meets the headrest, radians. */
const YAW = THREE.MathUtils.degToRad(90);
const PITCH_UP = THREE.MathUtils.degToRad(8);
const PITCH_DOWN = THREE.MathUtils.degToRad(10);
/** A head covers most of a turn in this long, s, which also smooths over the gaps between messages. */
const TURN_TIME = 0.16;

interface Figure {
  root: THREE.Object3D;
  /** The jointed figure's nodes, and the plain figure in one mesh for further off. */
  near: THREE.Object3D[];
  low: THREE.Object3D;
  /** The seat's own belts, laid ready: the figure wears belts too. */
  harness: THREE.Object3D | undefined;
  head: THREE.Object3D;
  yaw: number;
  pitch: number;
}

/**
 * The people strapped into one tug's seats: a figure for each player aboard,
 * whose head turns with where that player looks (docs/design/sidecar-tug.md).
 */
export class Crew {
  /** Goes in the tug's own frame. */
  readonly group = new THREE.Group();
  private readonly figures = new Map<Seat, Figure>();

  /**
   * `model` is the crew figure, whose origin is the seated eye, `tug` the
   * tug's own model and `eyes` its anchors.
   */
  constructor(model: THREE.Object3D, tug: THREE.Object3D, eyes: Record<Seat, THREE.Vector3>) {
    for (const seat of SEATS) {
      const root = model.clone();
      root.position.copy(eyes[seat]);
      root.visible = false;
      const part = (name: string) =>
        root.children.find((child) => child.userData.name === name) ?? new THREE.Object3D();
      const low = part("Crew low");
      this.group.add(root);
      this.figures.set(seat, {
        root,
        near: root.children.filter((child) => child !== low),
        low,
        harness: tug.children.find((c) => c.userData.name === `Harness · ${SEAT_NAMES[seat]}`),
        head: part("Crew · Head"),
        yaw: 0,
        pitch: 0,
      });
    }
  }

  /**
   * Seats the crew of tug `ship`. `close` draws the jointed figures. The
   * player in seat `self` goes without a head, because the camera is in it.
   */
  sync(
    ship: ShipState,
    players: readonly PlayerState[],
    close: boolean,
    self: Seat | null,
    dt: number,
  ): void {
    for (const [seat, figure] of this.figures) {
      const id = holder(ship, seat);
      const looks = id === null ? undefined : players.find((p) => p.id === id)?.head;
      figure.root.visible = id !== null;
      if (figure.harness) figure.harness.visible = id === null;
      if (id === null) continue;
      for (const part of figure.near) part.visible = close;
      figure.low.visible = !close;
      figure.head.visible = close && seat !== self;
      const [yaw, pitch] = looks ?? [0, 0];
      const ease = 1 - Math.exp(-dt / TURN_TIME);
      figure.yaw += (THREE.MathUtils.clamp(yaw, -YAW, YAW) - figure.yaw) * ease;
      figure.pitch += (THREE.MathUtils.clamp(pitch, -PITCH_DOWN, PITCH_UP) - figure.pitch) * ease;
      figure.head.rotation.set(figure.pitch, -figure.yaw, 0, "YXZ");
    }
  }
}
