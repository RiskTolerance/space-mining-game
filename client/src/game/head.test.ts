import { MathUtils, Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { Intent } from "./controls";
import { Head } from "./head";
import type { Session, Situation } from "./session";

const DEG = MathUtils.DEG2RAD;
const DT = 1 / 60;
const NOSE = new Vector3(0, 0, -1);
const IDLE: Intent = { thrust: new Vector3(), aim: new Vector3(), turn: false, roll: 0 };
/** A cab with only a lower band: everything more than 19° down. */
const meetsCab = (d: Vector3) => Math.asin(MathUtils.clamp(d.y, -1, 1)) < -19 * DEG;

/** A player aboard a tug that somebody else flies, looking `down` degrees below the nose. */
function aboard(down: number) {
  const head = new Head();
  const session = { snapshots: { latestShip: () => undefined } } as unknown as Session;
  const frame = (tug: Quaternion, dy = 0) => {
    const s = {
      ownShip: { id: 1, orientation: tug.clone() },
      myShip: { dock: "out", cutting: { mode: "idle" } },
      me: { ship: 1, seat: "cutter" },
      rules: {},
      flies: false,
    } as unknown as Situation;
    head.update(DT, s, session, IDLE, { dx: 0, dy: dy / 0.0022 }, meetsCab);
  };
  const level = new Quaternion();
  for (let i = 0; i < 30; i++) frame(level, (down * DEG) / 30);
  for (let i = 0; i < 60; i++) frame(level);
  return {
    head,
    /** Rolls the tug 90° to the right in a second and a half. */
    roll: () => {
      for (let i = 1; i <= 90; i++) frame(new Quaternion().setFromAxisAngle(NOSE, i * DEG));
    },
    /** Pitches the tug's nose up from `from` to `to` degrees, then holds it there for a second. */
    pitch: (from: number, to: number) => {
      for (let i = 1; i <= 90; i++) {
        const up = MathUtils.lerp(from, to, Math.min(i / 30, 1));
        frame(new Quaternion().setFromAxisAngle(new Vector3(1, 0, 0), up * DEG));
      }
    },
  };
}

describe("the head of a player whose tug rolls", () => {
  it("stays on the screen it's looking at, and the course on the way the player meant to go", () => {
    const { head, roll } = aboard(26);
    const course = head.course.forward();
    const before = head.look.head.clone();
    roll();
    expect(head.look.head.angleTo(before) / DEG).toBeLessThan(0.1);
    expect(head.course.reading).toBe(true);
    expect(head.course.forward().angleTo(course) / DEG).toBeLessThan(0.1);
  });

  it("stays on the world when the player looks out", () => {
    const { head, roll } = aboard(12);
    const seen = head.look.forward();
    roll();
    expect(head.look.forward().angleTo(seen) / DEG).toBeLessThan(0.1);
  });

  it("stays on the world when the tug's own turn brings a screen under the player's gaze", () => {
    const { head, pitch } = aboard(12);
    const seen = head.look.forward();
    // The turn stops with the screen in view, and goes on.
    pitch(0, 15);
    expect(head.course.held).toBe(true);
    pitch(15, 30);
    expect(head.course.reading).toBe(false);
    expect(head.look.forward().angleTo(seen) / DEG).toBeLessThan(0.1);
  });
});

/** A pilot in a tug that the Meridian holds at `berth`, who has just taken the seat. */
function docked(berth = new Quaternion()) {
  const head = new Head();
  const session = {
    snapshots: { latestShip: () => undefined, latestOrientation: () => false },
  } as unknown as Session;
  const thrusting: Intent = { ...IDLE, thrust: new Vector3(0, 0, -1) };
  let dock = "docked";
  const frame = (dx = 0, dy = 0) => {
    const s = {
      ownShip: { id: 1, orientation: berth.clone() },
      myShip: { dock, cutting: { mode: "idle" } },
      me: { ship: 1, seat: "pilot" },
      rules: {},
      flies: false,
    } as unknown as Situation;
    const mouse = { dx: (dx * DEG) / 0.0022, dy: (dy * DEG) / 0.0022 };
    head.update(DT, s, session, dock === "docked" ? IDLE : thrusting, mouse, meetsCab);
  };
  return {
    head,
    turn: (right: number, down: number, seconds: number) => {
      const frames = Math.max(Math.round(seconds / DT), 1);
      for (let i = 0; i < frames; i++) frame(right / frames, down / frames);
    },
    wait: (seconds: number) => {
      for (let i = 0; i < seconds / DT; i++) frame();
    },
    launch: () => {
      dock = "alongside";
      frame();
    },
    /** Degrees from the tug's nose to the way W pushes the tug. */
    swing: () => head.course.forward().angleTo(NOSE.clone().applyQuaternion(berth)) / DEG,
  };
}

describe("a pilot who launches while they read a screen", () => {
  const berths = [new Quaternion(), new Quaternion(-0.5, -0.5, -0.5, 0.5)];

  it("goes out nose first, however they came to look at the screen", () => {
    for (const berth of berths) {
      for (const seconds of [0, 0.2, 2]) {
        const p = docked(berth);
        p.turn(-6, 41, seconds);
        p.wait(1);
        p.launch();
        expect(p.swing()).toBeLessThan(0.1);
        p.wait(3);
        expect(p.head.course.reading).toBe(true);
        expect(p.swing()).toBeLessThan(0.1);
      }
    }
  });

  it("goes out nose first after looking round the bay, and in the middle of a glance down", () => {
    const p = docked();
    p.turn(50, 0, 0.4);
    p.wait(1);
    p.turn(-50, 41, 0.3);
    p.wait(0.5);
    p.launch();
    p.wait(1);
    expect(p.swing()).toBeLessThan(0.1);

    const q = docked();
    q.wait(1);
    q.turn(0, 15, 0.1);
    q.launch();
    q.turn(0, 26, 0.15);
    q.wait(1);
    expect(q.swing()).toBeLessThan(0.1);
  });

  it("flies where they look once they look out", () => {
    const p = docked();
    p.turn(0, 41, 0.2);
    p.launch();
    p.wait(1);
    p.turn(20, -41, 0.3);
    p.wait(1);
    expect(p.head.course.held).toBe(false);
    expect(p.swing()).toBeCloseTo(20, 1);
  });
});
