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

/** Where the players in these tests sit, ship-local. */
const EYE = new Vector3(0, 1, -2);

/** A pilot who looks `down` degrees below the nose while something else turns their tug. */
function aboard(down: number) {
  const head = new Head();
  const tugNow = new Quaternion();
  const latestOrientation = (_: number, out: Quaternion) => out.copy(tugNow) !== null;
  const session = {
    snapshots: { latestShip: () => undefined, latestOrientation },
  } as unknown as Session;
  const frame = (tug: Quaternion, dy = 0) => {
    tugNow.copy(tug);
    // The prediction takes the server's attitude as it is.
    head.attitude.reset();
    const s = {
      ownShip: { id: 1, position: new Vector3(), orientation: tug.clone() },
      myShip: { dock: "out", cutting: { mode: "idle" } },
      me: { ship: 1, seat: "pilot" },
      rules: {},
      flies: true,
    } as unknown as Situation;
    head.update(DT, s, session, IDLE, { dx: 0, dy: dy / 0.0022 }, meetsCab, EYE, []);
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

describe("the head of a pilot whose tug rolls", () => {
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
      ownShip: { id: 1, position: new Vector3(), orientation: berth.clone() },
      myShip: { dock, cutting: { mode: "idle" } },
      me: { ship: 1, seat: "pilot" },
      rules: {},
      flies: true,
    } as unknown as Situation;
    const mouse = { dx: (dx * DEG) / 0.0022, dy: (dy * DEG) / 0.0022 };
    // The tug itself keeps still: these tests are about where W would take it.
    head.attitude.reset();
    const intent = dock === "docked" ? IDLE : thrusting;
    head.update(DT, s, session, intent, mouse, meetsCab, EYE, []);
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

/** Somebody in the cutter's seat of a tug that the pilot turns, with a rock 60 m off, ahead unless `at` says where. */
function passenger({ seat = "cutter", reach = true, at = [0, 0, -60], radius = 15 } = {}) {
  const head = new Head();
  const session = { snapshots: { latestShip: () => undefined } } as unknown as Session;
  const tug = { position: new Vector3(), orientation: new Quaternion() };
  const rock = { id: 5, position: new Vector3().fromArray(at), radius };
  const frame = (dx = 0, dy = 0) => {
    const s = {
      ownShip: { id: 1, position: tug.position.clone(), orientation: tug.orientation.clone() },
      myShip: { dock: "out", cutting: { mode: "idle" } },
      me: { ship: 1, seat },
      rules: {},
      flies: false,
    } as unknown as Situation;
    const before = head.look.gaze.clone();
    const mouse = { dx: (dx * DEG) / 0.0022, dy: (dy * DEG) / 0.0022 };
    const work = reach ? [{ ...rock, position: rock.position.clone() }] : [];
    head.update(DT, s, session, IDLE, mouse, meetsCab, EYE, work);
    most = Math.max(most, head.look.gaze.angleTo(before) / DEG);
  };
  let most = 0;
  const wait = (seconds: number) => {
    for (let i = 0; i < Math.round(seconds / DT); i++) frame();
  };
  wait(0.5);
  return {
    head,
    tug,
    rock,
    wait,
    mouse: (right: number, down: number, seconds = 0.3) => {
      const n = Math.round(seconds / DT);
      for (let i = 0; i < n; i++) frame(right / n, down / n);
    },
    /** Turns the tug by `degrees` about `axis`, ship-local, at the speed that pilots turn. */
    turn: (axis: Vector3, degrees: number, seconds: number) => {
      const n = Math.round(seconds / DT);
      const step = new Quaternion().setFromAxisAngle(axis, (degrees * DEG) / n);
      most = 0;
      for (let i = 0; i < n; i++) {
        tug.orientation.multiply(step).normalize();
        frame();
      }
      return { step: degrees / n, most };
    },
    /** Degrees from the line of sight to the rock's middle. */
    offRock: () => {
      const eye = EYE.clone().applyQuaternion(tug.orientation).add(tug.position);
      return head.look.forward().angleTo(rock.position.clone().sub(eye)) / DEG;
    },
    /** Degrees from straight ahead in the seat to the line of sight. */
    offNose: () => head.look.head.angleTo(new Quaternion()) / DEG,
  };
}

describe("the eyes of somebody who doesn't fly the tug", () => {
  const UP = new Vector3(0, 1, 0);
  const RIGHT = new Vector3(1, 0, 0);

  it("go with the tug, however it turns and rolls", () => {
    for (const seat of ["cutter", "pilot"]) {
      const p = passenger({ seat, reach: false });
      p.turn(UP, 90, 1.5);
      p.turn(NOSE, 115, 2);
      p.turn(RIGHT, 70, 1);
      expect(p.offNose()).toBeLessThan(0.01);
      p.mouse(30, 0);
      p.turn(NOSE, -115, 2);
      expect(p.offNose()).toBeCloseTo(30, 3);
      // Where the beam and the target follow the line of sight, they go with the tug too.
      expect(p.head.course.forward().angleTo(p.head.look.forward()) / DEG).toBeLessThan(0.01);
    }
  });

  it("stay on a rock in reach while the pilot turns, rolls and drifts", () => {
    const p = passenger();
    p.mouse(6, 3);
    p.wait(0.2);
    const before = p.offRock();
    p.turn(NOSE, 115, 2);
    p.turn(UP, 90, 1.5);
    for (let i = 0; i < 60; i++) {
      p.tug.position.x += 0.3;
      p.wait(DT);
    }
    expect(p.offRock()).toBeCloseTo(before, 1);
    p.turn(UP, -90, 1.5);
    expect(p.offRock()).toBeCloseTo(before, 1);
  });

  it("go with the tug again where the head can't reach the rock, without a jump", () => {
    for (const axis of [UP, RIGHT, new Vector3(1, 1, 0).normalize()]) {
      const p = passenger();
      p.wait(0.2);
      const { step, most } = p.turn(axis, 180, 3);
      expect(most).toBeLessThan(step * 1.5);
      const head = p.head.look.head.clone();
      p.turn(axis, 60, 1);
      expect(p.head.look.head.angleTo(head) / DEG).toBeLessThan(0.01);
    }
  });

  it("let go of a rock that a roll carries overhead, without a jump", () => {
    const p = passenger({ at: [60, 0, -8], radius: 40 });
    p.mouse(80, 0);
    p.wait(0.2);
    const { step, most } = p.turn(NOSE, 180, 3);
    expect(most).toBeLessThan(step * 1.5);
    const head = p.head.look.head.clone();
    p.turn(NOSE, 60, 1);
    expect(p.head.look.head.angleTo(head) / DEG).toBeLessThan(0.01);
  });

  it("don't catch on a rock that sweeps past as the pilot turns", () => {
    const p = passenger({ at: [-60, 0, 0] });
    p.turn(UP, 180, 3);
    expect(p.offNose()).toBeLessThan(0.01);
  });

  it("stay on Main while the pilot turns, and leave the target the rock they looked up from", () => {
    const p = passenger();
    p.wait(0.2);
    p.mouse(0, 41);
    p.wait(0.3);
    const head = p.head.look.head.clone();
    p.turn(UP, 30, 0.6);
    expect(p.head.look.head.angleTo(head) / DEG).toBeLessThan(0.01);
    const eye = EYE.clone().applyQuaternion(p.tug.orientation);
    const way = p.rock.position.clone().sub(eye);
    expect(p.head.course.forward().angleTo(way) / DEG).toBeLessThan(2.5);
    const q = passenger({ reach: false });
    q.mouse(0, 41);
    q.turn(UP, 90, 1.5);
    const nose = NOSE.clone().applyQuaternion(q.tug.orientation);
    expect(q.head.course.forward().angleTo(nose) / DEG).toBeLessThan(2.5);
  });
});
