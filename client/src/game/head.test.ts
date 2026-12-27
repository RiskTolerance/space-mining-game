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
  };
}

describe("the head of a player whose tug rolls", () => {
  it("stays on the screen it's looking at, and the course on the way the player meant to go", () => {
    const { head, roll } = aboard(26);
    const course = head.course.forward();
    const before = head.look.head.clone();
    roll();
    expect(head.look.head.angleTo(before) / DEG).toBeLessThan(0.1);
    expect(head.course.onCab).toBe(true);
    expect(head.course.forward().angleTo(course) / DEG).toBeLessThan(0.1);
  });

  it("stays on the world when the player looks out", () => {
    const { head, roll } = aboard(12);
    const seen = head.look.forward();
    roll();
    expect(head.look.forward().angleTo(seen) / DEG).toBeLessThan(0.1);
  });
});
