import { type Quaternion, Vector3 } from "three";

import { KEYS } from "../input/key-map";
import {
  boostHeld,
  firingHeld,
  type Keyboard,
  movementAxes,
  rollAxis,
  turnHeld,
} from "../input/keyboard";
import type { Vec3 } from "../net/protocol/Vec3";
import type { UiAction } from "../ui/actions";
import { CutterInput, type CutterSettings, settingsChanged } from "./cutter";
import type { Course } from "./course";
import type { Session, Situation } from "./session";

interface SentInput {
  thrust: Vec3;
  aim: Vec3;
  turn: boolean;
  roll: number;
  boost: boolean;
}
const NO_INPUT: SentInput = {
  thrust: [0, 0, 0],
  aim: [0, 0, 0],
  turn: false,
  roll: 0,
  boost: false,
};

/**
 * What this client is asking the tug to do this frame, sent or not (input
 * goes out at most once a tick), in world axes. The attitude prediction runs
 * on it.
 */
export interface Intent {
  readonly thrust: Vector3;
  /** Along the line of sight while the nose may have to follow it, else zero. */
  readonly aim: Vector3;
  /** The nose follows `aim` whatever the thrust. */
  turn: boolean;
  /** Share of the full roll rate, -1 to 1, positive to the right. */
  roll: number;
}

/**
 * Keys that ask for something once per press. Held keys (thrust, turning,
 * rolling, burn, the beam's trigger and knobs) are read in `fly` and `cut`.
 */
const KEY_ACTIONS: Readonly<Record<string, UiAction>> = {
  [KEYS.back]: { kind: "back" },
  [KEYS.debug]: { kind: "toggleDebug" },
  [KEYS.switchSeat]: { kind: "switchSeat" },
  [KEYS.changeTug]: { kind: "changeTug" },
  [KEYS.assist]: { kind: "assist" },
  [KEYS.launch]: { kind: "launch" },
  [KEYS.board]: { kind: "openPanel", panel: "board" },
  [KEYS.shop]: { kind: "openPanel", panel: "shop" },
  [KEYS.scan]: { kind: "scan" },
  [KEYS.block1]: { kind: "cutBlock", block: 0 },
  [KEYS.block2]: { kind: "cutBlock", block: 1 },
  [KEYS.block3]: { kind: "cutBlock", block: 2 },
  [KEYS.craze]: { kind: "craze" },
  [KEYS.autoCutter]: { kind: "autoCutter" },
  [KEYS.stopCut]: { kind: "stopCut" },
  [KEYS.despin]: { kind: "despin" },
  [KEYS.camera]: { kind: "nextCamera" },
  [KEYS.lights]: { kind: "cabinLights" },
  [KEYS.help]: { kind: "help" },
  [KEYS.systems]: { kind: "openSystem", system: null },
};

/**
 * Turns the keys and the seat they're pressed in into flight input and the
 * cutter's settings for the server, and presses into actions.
 */
export class Controls {
  readonly intent: Intent = { thrust: new Vector3(), aim: new Vector3(), turn: false, roll: 0 };

  private readonly keys: Keyboard;
  private readonly course: Course;
  private readonly session: Session;
  private readonly cutter = new CutterInput();

  private lastInput = NO_INPUT;
  private lastInputAt = -Infinity;
  /** Changes whenever the seat or what it controls does. */
  private lastSeatKey = "";
  /** The tug and seat we last sat in; empty until our first. */
  private seat = "";
  private lastCutter: CutterSettings | null = null;
  private lastCutterAt = -Infinity;

  constructor(keys: Keyboard, course: Course, session: Session) {
    this.keys = keys;
    this.course = course;
    this.session = session;
  }

  /** The server gave us a fresh seat: nothing sent before counts. */
  reset(): void {
    this.lastCutter = null;
    this.lastInput = NO_INPUT;
    this.lastSeatKey = "";
  }

  /**
   * Lets go of every control at once, the beam's trigger included, and tells
   * the server straight away. Used when a panel or text field takes the
   * keyboard, and when the tab loses focus or is hidden: the frame loop that
   * normally sends input stops in a hidden tab, which would leave the tug
   * burning.
   */
  release(): void {
    this.keys.releaseAll();
    const now = performance.now();
    if (this.session.send({ type: "input", ...NO_INPUT })) {
      this.lastInput = NO_INPUT;
      this.lastInputAt = now;
    }
    this.cutter.firing = false;
    if (this.lastCutter?.firing) {
      const settings = { ...this.lastCutter, firing: false };
      if (this.session.send({ type: "cutter", ...settings })) {
        this.lastCutter = settings;
        this.lastCutterAt = now;
      }
    }
  }

  /**
   * What the keys pressed since the last frame ask for. Read every frame, so
   * a press can't linger until the next time it's allowed.
   */
  takeActions(): UiAction[] {
    return this.keys.takePressed().flatMap((code) => KEY_ACTIONS[code] ?? []);
  }

  /**
   * Sends the control state when it changes, at most once per tick. Only the
   * parts this seat controls are filled in; the server ignores the rest anyway.
   * A seat change makes the server drop what that seat was doing, so the new
   * state goes out straight away. A key held through the change was meant for
   * the old seat, so the key does nothing in the new one until it's pressed again.
   */
  fly(now: number, { me, flying, flies, canPilot, canCut }: Situation): void {
    const { thrust, aim } = this.intent;
    const seat = me ? `${me.ship}:${me.seat}` : this.seat;
    if (this.seat !== "" && seat !== this.seat) this.keys.spendHeld();
    this.seat = seat;
    const fly = flying && flies;
    this.intent.turn = fly && turnHeld(this.keys);
    this.intent.roll = fly ? rollAxis(this.keys) : 0;
    const { turn, roll } = this.intent;
    // Thrust is relative to where you look, not to the tug: ahead burns toward
    // your line of sight, and the nose swings round onto it. A look at the
    // cab's screens doesn't count (see Course).
    if (fly) movementAxes(this.keys, thrust).applyQuaternion(this.course.direction);
    else thrust.set(0, 0, 0);
    // The nose follows the aim only while thrusting or turning, so leave it out
    // otherwise: looking around shouldn't send anything.
    if (turn || thrust.lengthSq() > 0) this.course.forward(aim);
    else aim.set(0, 0, 0);

    const seatKey = me ? `${me.ship}:${me.seat}:${canPilot}:${canCut}` : "";
    const reseated = seatKey !== this.lastSeatKey;
    if (!reseated && now - this.lastInputAt < this.session.inputIntervalMs) return;
    const last = this.lastInput;
    const input: SentInput = {
      thrust: thrust.toArray(),
      aim: aim.toArray(),
      turn,
      roll,
      boost: fly && boostHeld(this.keys),
    };
    const same =
      !reseated &&
      input.boost === last.boost &&
      input.turn === last.turn &&
      input.roll === last.roll &&
      near(input.thrust, last.thrust) &&
      near(input.aim, last.aim);
    if (same) return;
    if (this.session.send({ type: "input", ...input })) {
      this.lastInput = input;
      this.lastInputAt = now;
      this.lastSeatKey = seatKey;
    }
  }

  /**
   * Runs the beam by hand while the auto-cutter doesn't have it. `notches` is
   * how far the wheel turned since the last frame, `eye` where the player
   * looks from and `gaze` which way they look (world). Pulses follow the gaze
   * itself, not the course: the course stays on the block while the player
   * looks at the cab.
   */
  cut(
    now: number,
    dt: number,
    notches: number,
    s: Situation,
    eye: Vector3,
    gaze: Quaternion,
  ): void {
    const { myShip, rules } = s;
    if (myShip && this.cutter.follow(myShip.cutting)) this.lastCutter = null;
    if (!s.flying || !s.canCut || !myShip || !rules) {
      this.lastCutter = null;
      return;
    }
    const cutting = myShip.cutting;
    if (cutting.auto) return;
    if (s.me?.seat === "cutter") this.cutter.adjust(this.keys, dt, notches, rules.cutter);
    this.cutter.firing = firingHeld(this.keys);
    const block =
      cutting.mode === "despin" ? s.frame?.entities.find((e) => e.id === cutting.target) : null;
    if (block) {
      const sight = _aim.set(0, 0, -1).applyQuaternion(gaze);
      this.cutter.aimAlong(eye, sight, _block.copy(block.position));
    }
    if (cutting.craze) this.cutter.aimAtCell(eye, this.course.forward(_aim), cutting.craze);
    this.sendCutter(now);
  }

  /** Sends the cutter seat's settings when they change, at most once a tick. */
  private sendCutter(now: number): void {
    const settings = this.cutter.settings();
    if (this.lastCutter && !settingsChanged(settings, this.lastCutter)) return;
    if (now - this.lastCutterAt < this.session.inputIntervalMs) return;
    if (this.session.send({ type: "cutter", ...settings })) {
      this.lastCutter = settings;
      this.lastCutterAt = now;
    }
  }
}

function near(a: Vec3, b: Vec3): boolean {
  return a.every((v, i) => Math.abs(v - b[i]!) < 1e-3);
}

const _aim = new Vector3();
const _block = new Vector3();
