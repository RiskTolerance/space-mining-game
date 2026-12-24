import { Vector3 } from "three";

import { boostHeld, firingHeld, type Keyboard, movementAxes } from "../input/keyboard";
import type { CutterJob } from "../net/protocol/CutterJob";
import type { Vec3 } from "../net/protocol/Vec3";
import { holder, otherSeat, SEATS } from "./crew";
import { CutterInput, type CutterSettings, settingsChanged } from "./cutter";
import type { Look } from "./look";
import type { Session, Situation } from "./session";
import type { Target } from "./targeting";

interface SentInput {
  thrust: Vec3;
  aim: Vec3;
  boost: boolean;
}
const NO_INPUT: SentInput = { thrust: [0, 0, 0], aim: [0, 0, 0], boost: false };

/**
 * What this client is asking the tug to do this frame, sent or not (input
 * goes out at most once a tick), in world axes. The attitude prediction runs
 * on it.
 */
export interface Intent {
  readonly thrust: Vector3;
  readonly aim: Vector3;
}

/** The keys pressed since the last frame that ask for something once. */
export interface Presses {
  switchSeat: boolean;
  changeTug: boolean;
  toggleAssist: boolean;
  scan: boolean;
  /** Which scanned block was picked, or -1. */
  pick: number;
  toggleAuto: boolean;
  stop: boolean;
  despin: boolean;
}

/**
 * Turns keys and the seat they're pressed in into messages for the server:
 * flight input, the cutter's settings and jobs, and seat changes.
 */
export class Controls {
  readonly intent: Intent = { thrust: new Vector3(), aim: new Vector3() };

  private readonly keys: Keyboard;
  private readonly look: Look;
  private readonly session: Session;
  private readonly cutter = new CutterInput();

  private lastInput = NO_INPUT;
  private lastInputAt = -Infinity;
  /** Changes whenever the seat or what it controls does. */
  private lastSeatKey = "";
  private lastCutter: CutterSettings | null = null;
  private lastCutterAt = -Infinity;

  constructor(keys: Keyboard, look: Look, session: Session) {
    this.keys = keys;
    this.look = look;
    this.session = session;
  }

  /** The server gave us a fresh seat: nothing sent before counts. */
  reset(): void {
    this.lastCutter = null;
    this.lastInput = NO_INPUT;
    this.lastSeatKey = "";
  }

  /**
   * Lets go of every control at once and tells the server straight away. Used
   * when the tab loses focus or is hidden: the frame loop that normally sends
   * input stops in a hidden tab, which would leave the tug burning.
   */
  release(): void {
    this.keys.releaseAll();
    if (this.session.send({ type: "input", ...NO_INPUT })) {
      this.lastInput = NO_INPUT;
      this.lastInputAt = performance.now();
    }
  }

  /** Read every frame, so a press can't linger until the next time it's allowed. */
  takePresses(): Presses {
    const pressed = (code: string) => this.keys.wasPressed(code);
    return {
      switchSeat: pressed("Tab"),
      changeTug: pressed("KeyT"),
      toggleAssist: pressed("KeyX"),
      scan: pressed("KeyF"),
      pick: ["Digit1", "Digit2", "Digit3"].findIndex(pressed),
      toggleAuto: pressed("KeyC"),
      stop: pressed("Backspace"),
      despin: pressed("KeyG"),
    };
  }

  /** Flight assist and seat changes. */
  crew(presses: Presses, { me, myShip, ships, canPilot }: Situation): void {
    if (presses.toggleAssist && canPilot && myShip) {
      // The tug holds the setting, so this works from whatever is in force now.
      this.session.send({ type: "assist", on: !myShip.assist });
    }
    if (me && presses.switchSeat) {
      this.session.send({ type: "takeSeat", ship: me.ship, seat: otherSeat(me.seat) });
    }
    if (me && presses.changeTug) {
      // The server refuses unless both tugs are at the Meridian.
      const other = ships.find((s) => s.id !== me.ship);
      const seat = other && SEATS.find((s) => holder(other, s) === null);
      if (other && seat) this.session.send({ type: "takeSeat", ship: other.id, seat });
    }
  }

  /**
   * Sends the control state when it changes, at most once per tick. Only the
   * parts this seat controls are filled in; the server ignores the rest anyway.
   * A seat change makes the server drop what that seat was doing, so the new
   * state goes out straight away.
   */
  fly(now: number, { me, flying, flies, canPilot, canCut }: Situation): void {
    const { thrust, aim } = this.intent;
    const fly = flying && flies;
    // Thrust is relative to where you look, not to the tug: W burns toward
    // your line of sight, and the nose swings round onto it.
    if (fly) movementAxes(this.keys, thrust).applyQuaternion(this.look.gaze);
    else thrust.set(0, 0, 0);
    // The nose follows the aim only while thrusting, so leave it out otherwise:
    // looking around shouldn't send anything.
    if (thrust.lengthSq() > 0) this.look.forward(aim);
    else aim.set(0, 0, 0);

    const seatKey = me ? `${me.ship}:${me.seat}:${canPilot}:${canCut}` : "";
    const reseated = seatKey !== this.lastSeatKey;
    if (!reseated && now - this.lastInputAt < this.session.inputIntervalMs) return;
    const last = this.lastInput;
    const input: SentInput = {
      thrust: thrust.toArray(),
      aim: aim.toArray(),
      boost: fly && boostHeld(this.keys),
    };
    const same =
      !reseated &&
      input.boost === last.boost &&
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
   * The cutter: scan, pick a block, and run the beam (or hand it to the
   * auto-cutter). `notches` is how far the wheel turned since the last frame,
   * and `eye` where the player looks from (world).
   */
  cut(
    now: number,
    dt: number,
    presses: Presses,
    notches: number,
    s: Situation,
    target: Target | null,
    eye: Vector3,
  ): void {
    const { myShip, rules, scan } = s;
    if (myShip) this.cutter.follow(myShip.cutting);
    if (!s.flying || !s.canCut || !myShip || !rules) {
      this.lastCutter = null;
      return;
    }
    const cutting = myShip.cutting;
    const job = (j: CutterJob) => this.session.send({ type: "cutterJob", job: j });
    if (presses.scan && target?.inRange && target.inArc) {
      job({ kind: "scan", rock: target.asteroid.id });
    }
    const plan = presses.pick >= 0 ? scan?.blocks[presses.pick] : undefined;
    if (plan && scan) job({ kind: "kerf", rock: scan.rock, block: presses.pick });
    if (presses.toggleAuto) job({ kind: "auto", on: !cutting.auto });
    if (presses.stop && cutting.mode !== "idle") job({ kind: "stop" });
    if (presses.despin && myShip.catch) job({ kind: "despin", block: myShip.catch.block });

    if (cutting.auto) return;
    if (s.me?.seat === "cutter") this.cutter.adjust(this.keys, dt, notches, rules.cutter);
    this.cutter.firing = firingHeld(this.keys);
    const block =
      cutting.mode === "despin" ? s.frame?.entities.find((e) => e.id === cutting.target) : null;
    if (block) this.cutter.aimAlong(eye, this.look.forward(_aim), _block.copy(block.position));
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
