import { Vector3 } from "three";

import { KEYS } from "../input/key-map";
import type { Keyboard } from "../input/keyboard";
import type { CutterLimits } from "../net/protocol/CutterLimits";
import type { CrazeState } from "../net/protocol/CrazeState";
import type { CutterState } from "../net/protocol/CutterState";
import type { Vec3 } from "../net/protocol/Vec3";

/** Held W/S moves power this share of the rating per second. */
const POWER_RATE = 0.5;
/** Held A/D and Q/E scale sweep and spot by e to this power per second (log scales). */
const SWEEP_RATE = 1.2;
const SPOT_RATE = 1.2;
/** The smallest spot the keys ask for, m (the optics have their own limit). */
const MIN_SPOT = 0.001;
/** One mouse-wheel notch moves the focus this far, m. */
const FOCUS_STEP = 1;

/** What goes to the server as `ClientMsg::Cutter`. */
export interface CutterSettings {
  firing: boolean;
  power: number;
  sweep: number;
  spot: number;
  focus: number;
  aim: Vec3;
  /** Crazing: the cell the beam heats, as [row, column] from the face's top left. */
  cell: [number, number];
}

/**
 * The cutter seat's settings on this client: what its keys set and what's
 * sent to the server. They follow the server's while the auto-cutter has the
 * beam and whenever a new job starts (a cut starts from the auto-cutter's
 * mid-window settings), so a hand on the beam only has to nudge.
 */
export class CutterInput {
  power = 0;
  sweep = 1;
  spot = 0.1;
  focus = 50;
  firing = false;
  /** Despin: where pulses land, as an offset from the block's centre (world axes). */
  readonly aim = new Vector3();
  /** Crazing: the cell the beam heats, [row, column]. */
  cell: [number, number] = [0, 0];
  private job = "";

  /**
   * Takes the settings in force on the server when they should lead. Returns
   * whether a new job has started, which lets go of the trigger on the server.
   */
  follow(state: CutterState): boolean {
    const job = `${state.mode}:${state.target}`;
    const started = job !== this.job;
    if (state.auto || started) {
      this.power = state.power;
      this.sweep = state.sweep;
      this.spot = state.spotSetting;
      this.focus = state.focus;
      if (state.craze) this.cell = state.craze.cell;
    }
    this.job = job;
    return started;
  }

  /**
   * Nudges the power, the sweep and the spot from held keys over `dt` seconds,
   * and the focus by `wheel` notches (positive focuses further out).
   */
  adjust(keys: Keyboard, dt: number, wheel: number, limits: CutterLimits): void {
    const clamp = (v: number, [lo, hi]: readonly [number, number]) => Math.min(Math.max(v, lo), hi);
    this.power = clamp(
      this.power + keys.axis(KEYS.powerDown, KEYS.powerUp) * POWER_RATE * limits.power * dt,
      [0, limits.power],
    );
    this.sweep = clamp(
      this.sweep * Math.exp(keys.axis(KEYS.sweepSlower, KEYS.sweepFaster) * SWEEP_RATE * dt),
      limits.sweep,
    );
    this.spot = clamp(
      Math.max(this.spot, MIN_SPOT) *
        Math.exp(keys.axis(KEYS.spotTighter, KEYS.spotWider) * SPOT_RATE * dt),
      [Math.max(limits.spot[0], MIN_SPOT), limits.spot[1]],
    );
    this.focus = clamp(this.focus + wheel * FOCUS_STEP, limits.focus);
  }

  /**
   * Aims despin pulses where the line of sight passes the block: the point
   * on the ray from `eye` along `gaze` nearest the block's centre, as an
   * offset from the centre. The server fires no pulse at an aim past the
   * block's corners, so a player who looks away from the block can't hit it.
   */
  aimAlong(eye: Vector3, gaze: Vector3, block: Vector3): void {
    const along = _v.subVectors(block, eye).dot(gaze);
    this.aim.copy(eye).addScaledVector(gaze, Math.max(along, 0)).sub(block);
  }

  /**
   * Crazing: puts the beam on the cell of `craze`'s face that the line of
   * sight from `eye` along `gaze` passes through. Looking off the face leaves
   * the beam on the cell it was last on.
   */
  aimAtCell(eye: Vector3, gaze: Vector3, craze: CrazeState): void {
    const right = _right.fromArray(craze.right);
    const up = _up.fromArray(craze.up);
    const normal = _v.crossVectors(right, up);
    const toFace = _at.fromArray(craze.centre).sub(eye);
    const toward = gaze.dot(normal);
    const along = toFace.dot(normal) / toward;
    if (!(toward < 0) || !(along > 0)) return;
    // From the face's centre to where the line of sight meets its plane.
    const hit = toFace.multiplyScalar(-1).addScaledVector(gaze, along);
    const size = craze.loose.length;
    const column = Math.floor(hit.dot(right) / craze.cellSize + size / 2);
    const row = Math.floor(size / 2 - hit.dot(up) / craze.cellSize);
    // A cell's width of slack, so a hand near the edge doesn't lose the face.
    if (Math.min(row, column) < -1 || Math.max(row, column) > size) return;
    const inside = (n: number) => Math.min(Math.max(n, 0), size - 1);
    this.cell = [inside(row), inside(column)];
  }

  settings(): CutterSettings {
    return {
      firing: this.firing,
      power: this.power,
      sweep: this.sweep,
      spot: this.spot,
      focus: this.focus,
      aim: this.aim.toArray(),
      cell: this.cell,
    };
  }
}

const _v = new Vector3();
const _at = new Vector3();
const _right = new Vector3();
const _up = new Vector3();

/** Whether two sets of settings differ enough to send. */
export function settingsChanged(a: CutterSettings, b: CutterSettings): boolean {
  const rel = (x: number, y: number) =>
    Math.abs(x - y) > 1e-3 * Math.max(Math.abs(x), Math.abs(y), 1e-3);
  return (
    a.firing !== b.firing ||
    rel(a.power, b.power) ||
    rel(a.sweep, b.sweep) ||
    rel(a.spot, b.spot) ||
    rel(a.focus, b.focus) ||
    a.aim.some((v, i) => Math.abs(v - b.aim[i]!) > 0.01) ||
    a.cell.some((v, i) => v !== b.cell[i])
  );
}
