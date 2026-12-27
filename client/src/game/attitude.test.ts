import { MathUtils, Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import script from "../../../server/src/game/world/turning_script.json";
import type { Rules } from "../net/protocol/Rules";
import { Attitude, type ServerAttitude } from "./attitude";
import type { Intent } from "./controls";

const RULES = script.rules as Rules;
const AHEAD = new Vector3(0, 0, -1);

function intent(part: Partial<Intent> = {}): Intent {
  return { thrust: new Vector3(), aim: new Vector3(), turn: false, roll: 0, ...part };
}

function server(part: Partial<ServerAttitude> = {}): ServerAttitude {
  return { orientation: new Quaternion(), rolled: false, turnBlocked: false, ...part };
}

const degrees = (a: Quaternion, b: Quaternion) => MathUtils.radToDeg(a.angleTo(b));

/** Our tug, level with its nose ahead, as the prediction has just met it. */
function met(): Attitude {
  const attitude = new Attitude();
  attitude.update(0, server(), intent(), RULES);
  return attitude;
}

/** Runs `seconds` of `input` with a server that agrees with the prediction all along. */
function fly(attitude: Attitude, input: Intent, seconds: number, dt = 1 / 60, rolled = false) {
  for (let i = 0; i < Math.round(seconds / dt); i++) {
    const agreed = server({ orientation: attitude.orientation.clone(), rolled });
    attitude.update(dt, agreed, input, RULES);
  }
}

describe("the predicted attitude", () => {
  /**
   * Flies the server's script in steps of `dt`, each stretch from where the
   * server started it, and returns how far off each stretch ends, degrees.
   */
  const errors = (dt: number): number[] => {
    const attitude = met();
    let rolled = false;
    return script.stretches.map((stretch) => {
      const [thrust, aim] = [stretch.thrust, stretch.aim].map((v) => new Vector3().fromArray(v));
      const { turn, roll } = stretch;
      rolled ||= roll !== 0;
      fly(
        attitude,
        { thrust: thrust!, aim: aim!, turn, roll },
        stretch.ticks * script.tick,
        dt,
        rolled,
      );
      const end = new Quaternion().fromArray(stretch.orientation);
      const error = degrees(attitude.orientation, end);
      attitude.orientation.copy(end);
      return error;
    });
  };

  it("is the server's, step for step", () => {
    for (const error of errors(script.tick)) expect(error).toBeLessThan(1e-3);
  });

  // Longer steps carry the roof a little differently through a big turn. The
  // script's turns are past 90°; the prediction settles onto the server's after each.
  it("stays with the server's at a display's frame rate", () => {
    for (const error of errors(script.tick / 5)) expect(error).toBeLessThan(4);
  });

  it("keeps a roll before the server's word on it arrives", () => {
    const attitude = met();
    fly(attitude, intent({ roll: 1 }), 1);
    const rolled = attitude.orientation.clone();
    fly(attitude, intent({ turn: true, aim: AHEAD }), 0.3);
    // The roll eases out over a few degrees more; levelling would have taken it back.
    expect(new Vector3(0, 1, 0).applyQuaternion(attitude.orientation).x).toBeGreaterThan(
      new Vector3(0, 1, 0).applyQuaternion(rolled).x,
    );
  });

  it("settles onto the server's roll while the pilot holds a turn that's done", () => {
    const attitude = met();
    const off = server({
      orientation: new Quaternion().setFromAxisAngle(AHEAD, 0.05),
      rolled: true,
    });
    const input = intent({ turn: true, aim: AHEAD });
    for (let i = 0; i < 240; i++) attitude.update(1 / 60, off, input, RULES);
    expect(degrees(attitude.orientation, off.orientation)).toBeLessThan(0.1);
  });

  it("stops where the server says something is in the way", () => {
    const attitude = met();
    const stuck = server({ rolled: true, turnBlocked: true });
    const input = intent({ roll: 1, turn: true, aim: new Vector3(1, 0, 0) });
    for (let i = 0; i < 120; i++) attitude.update(1 / 60, stuck, input, RULES);
    expect(degrees(attitude.orientation, stuck.orientation)).toBeLessThan(1e-3);
  });

  it("follows the tug without the player's input while somebody else has it", () => {
    const attitude = met();
    const turned = new Quaternion().setFromAxisAngle(AHEAD, 0.4);
    let last = attitude.orientation.clone();
    for (let i = 0; i < 100; i++) {
      attitude.update(1 / 60, server({ orientation: turned }), null, RULES);
      expect(attitude.orientation.angleTo(turned)).toBeLessThanOrEqual(last.angleTo(turned) + 1e-9);
      last = attitude.orientation.clone();
    }
    expect(degrees(last, turned)).toBeLessThan(0.1);
  });

  it("goes smoothly from the pilot's own roll to the berth's hold on the tug", () => {
    const attitude = met();
    const dt = 1 / 60;
    const full = RULES.rollRate;
    // The berth catches the tug 2 s in and lets its roll ease off over 0.8 s. We hear 0.1 s later.
    const drawn = (t: number) => {
      const eased = 0.8 / 3;
      const left = Math.max(1 - (t - 2) / 0.8, 0);
      return t < 2 ? full * (t - 0.2) : full * (1.8 + eased * (1 - left ** 3));
    };
    let last = 0;
    let hardest = 0;
    for (let t = 0; t < 5; t += dt) {
      const orientation = new Quaternion().setFromAxisAngle(AHEAD, drawn(t - 0.1));
      const input = t < 2.1 ? intent({ roll: 1 }) : null;
      const before = attitude.orientation.clone();
      attitude.update(dt, server({ orientation, rolled: true }), input, RULES);
      const rate = (-2 * before.invert().multiply(attitude.orientation).z) / dt;
      if (t > 1) hardest = Math.max(hardest, Math.abs(rate - last) / dt);
      last = rate;
    }
    expect(hardest).toBeLessThan((1.6 * full) / RULES.rollEase);
    expect(
      degrees(attitude.orientation, new Quaternion().setFromAxisAngle(AHEAD, drawn(5))),
    ).toBeLessThan(0.01);
  });

  it("doesn't creep back when a roll ends a moment sooner than the server's", () => {
    const attitude = met();
    // The server runs 100 ms behind: a roll, then nothing.
    const past: Quaternion[] = [];
    let backwards = 0;
    let rolled = 0;
    for (let i = 0; i < 150; i++) {
      past.push(attitude.orientation.clone());
      const seen = server({ orientation: past[Math.max(i - 6, 0)]!, rolled: i > 6 });
      const before = attitude.orientation.clone();
      attitude.update(1 / 60, seen, intent({ roll: i < 60 ? 1 : 0 }), RULES);
      const step = 2 * before.invert().multiply(attitude.orientation).z;
      rolled -= step;
      backwards = Math.max(backwards, step);
    }
    expect(MathUtils.radToDeg(rolled)).toBeGreaterThan(50);
    expect(MathUtils.radToDeg(backwards)).toBeLessThan(0.01);
  });
});
