import { Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { Keyboard } from "../input/keyboard";
import type { ClientMsg } from "../net/protocol/ClientMsg";
import type { CutterState } from "../net/protocol/CutterState";
import { Controls } from "./controls";
import { Course } from "./course";
import { CutterInput } from "./cutter";
import type { Session, Situation } from "./session";

const EYE = new Vector3(0, 0, 0);
const BLOCK = new Vector3(0, 0, -40);
/** The gaze turned `degrees` to the left of the block. */
const turned = (degrees: number) =>
  new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), (degrees * Math.PI) / 180);
const missOf = (degrees: number) => {
  const cutter = new CutterInput();
  cutter.aimAlong(EYE, new Vector3(0, 0, -1).applyQuaternion(turned(degrees)), BLOCK);
  return cutter.aim.length();
};

describe("a despin pulse's aim", () => {
  it("is as far from the block as the line of sight passes it", () => {
    expect(missOf(0)).toBeCloseTo(0);
    expect(missOf(2)).toBeCloseTo(40 * Math.sin((2 * Math.PI) / 180));
    for (const away of [90, 130, 180]) expect(missOf(away)).toBeCloseTo(40);
  });

  it("follows the gaze, even while the course stays on the block", () => {
    const sent: ClientMsg[] = [];
    const session = {
      send: (msg: ClientMsg) => sent.push(msg) > 0,
      inputIntervalMs: 0,
    } as unknown as Session;
    const keys = { axis: () => 0, isHeld: () => true } as unknown as Keyboard;
    const controls = new Controls(keys, new Course(), session);
    const s = {
      me: null,
      flying: true,
      canCut: true,
      myShip: { cutting: { mode: "despin", target: 7, auto: false } as CutterState },
      rules: {},
      frame: { entities: [{ id: 7, position: BLOCK }] },
    } as unknown as Situation;
    const aimed = (degrees: number, now: number) => {
      controls.cut(now, 0.03, 0, s, EYE, turned(degrees));
      const last = sent.at(-1) as Extract<ClientMsg, { type: "cutter" }>;
      return Math.hypot(...last.aim);
    };
    expect(aimed(0, 100)).toBeCloseTo(0);
    expect(aimed(130, 200)).toBeCloseTo(40);
  });
});
