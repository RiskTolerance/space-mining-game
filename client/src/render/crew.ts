import * as THREE from "three";

import { holder, SEAT_NAMES, SEATS } from "../game/crew";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";

/**
 * How far a head turns and tilts before the helmet meets the headrest or the
 * collar, radians: `up` and `down` are the furthest tilts at each of `turns`,
 * the same to either side. The crew model's `Crew · Head` carries its own.
 */
export interface HeadLimits {
  turns: number[];
  up: number[];
  down: number[];
}
/** For a model that carries none. */
const NARROW: HeadLimits = { turns: [0, Math.PI / 2], up: [0.09, 0.09], down: [0.1, 0.1] };

/** The nearest a head within `limits` comes to a gaze `yaw` to the right and `pitch` up. */
export function headTurn(
  { turns, up, down }: HeadLimits,
  yaw: number,
  pitch: number,
): [yaw: number, pitch: number] {
  const furthest = turns.at(-1)!;
  const turn = Math.min(Math.abs(yaw), furthest);
  const row = Math.max(turns.findIndex((t) => t >= turn) - 1, 0);
  const along = (turn - turns[row]!) / (turns[row + 1]! - turns[row]!);
  const at = (tilts: number[]) => THREE.MathUtils.lerp(tilts[row]!, tilts[row + 1]!, along);
  return [Math.sign(yaw) * turn, THREE.MathUtils.clamp(pitch, -at(down), at(up))];
}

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
  limits: HeadLimits;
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
      const head = part("Crew · Head");
      this.group.add(root);
      this.figures.set(seat, {
        root,
        near: root.children.filter((child) => child !== low),
        low,
        harness: tug.children.find((c) => c.userData.name === `Harness · ${SEAT_NAMES[seat]}`),
        head,
        limits: head.userData.turns ? (head.userData as HeadLimits) : NARROW,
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
      const [yaw, pitch] = headTurn(figure.limits, ...(looks ?? [0, 0]));
      const ease = 1 - Math.exp(-dt / TURN_TIME);
      figure.yaw += (yaw - figure.yaw) * ease;
      figure.pitch += (pitch - figure.pitch) * ease;
      figure.head.rotation.set(figure.pitch, -figure.yaw, 0, "YXZ");
    }
  }
}
