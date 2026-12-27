import { Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import { type FocusState, gameHears } from "../input/focus";
import { Keyboard } from "../input/keyboard";
import type { ClientMsg } from "../net/protocol/ClientMsg";
import type { Vec3 } from "../net/protocol/Vec3";
import { Controls } from "./controls";
import { Course } from "./course";
import { Look } from "./look";
import type { Session, Situation } from "./session";

type Input = Extract<ClientMsg, { type: "input" }>;

const PILOT = { me: null, flying: true, flies: true, canPilot: true, canCut: false };
const at = (part: Partial<Situation> = {}) => ({ ...PILOT, ...part }) as Situation;

/** The pilot's keys and mouse, with a server that only listens. */
function cab() {
  const sent: ClientMsg[] = [];
  const session = {
    send: (msg: ClientMsg) => sent.push(msg) > 0,
    inputIntervalMs: 0,
  } as unknown as Session;
  const page = new EventTarget();
  const view = new EventTarget();
  const state: { focus: FocusState } = { focus: "flying" };
  const keys = new Keyboard(page as Window, (code) => gameHears(state.focus, code));
  keys.watchRightButton(view);
  const look = new Look();
  const course = new Course();
  const controls = new Controls(keys, course, session);
  const key = (type: string, code: string) =>
    page.dispatchEvent(Object.assign(new Event(type), { code, key: code }));
  const mouse = (on: EventTarget, type: string, button: number, buttons: number) =>
    on.dispatchEvent(Object.assign(new Event(type, { cancelable: true }), { button, buttons }));
  let now = 0;
  return {
    controls,
    look,
    page,
    view,
    state,
    mouse,
    sent,
    hold: (...codes: string[]) => codes.forEach((code) => key("keydown", code)),
    /** What the browser sends while a key stays down. */
    repeat: (code: string) =>
      page.dispatchEvent(Object.assign(new Event("keydown"), { code, key: code, repeat: true })),
    lift: (...codes: string[]) => codes.forEach((code) => key("keyup", code)),
    rightButton: (down: boolean) =>
      down ? mouse(view, "mousedown", 2, 2) : mouse(page, "mouseup", 2, 0),
    /** The input that a frame sends, or null if it's what the server already has. */
    frame: (s = at()): Input | null => {
      sent.length = 0;
      course.reset(look.gaze);
      controls.fly((now += 100), s);
      return (sent.at(-1) as Input | undefined) ?? null;
    },
  };
}

const close = (a: Vec3, b: Vec3) => a.forEach((v, i) => expect(v).toBeCloseTo(b[i]!, 6));

describe("the pilot's keys", () => {
  it("thrust along the line of sight, R up and F down", () => {
    const thrusts: [string, Vec3][] = [
      ["KeyW", [0, 0, -1]],
      ["KeyS", [0, 0, 1]],
      ["KeyA", [-1, 0, 0]],
      ["KeyD", [1, 0, 0]],
      ["KeyR", [0, 1, 0]],
      ["KeyF", [0, -1, 0]],
    ];
    for (const [code, thrust] of thrusts) {
      const { hold, frame } = cab();
      hold(code);
      const input = frame()!;
      close(input.thrust, thrust);
      expect(input).toMatchObject({ turn: false, roll: 0 });
    }
  });

  it("roll the tug, Q to the left and E to the right, with nothing else held", () => {
    for (const [code, roll] of [
      ["KeyQ", -1],
      ["KeyE", 1],
    ] as const) {
      const { hold, lift, frame, controls } = cab();
      hold(code);
      expect(frame()).toMatchObject({ thrust: [0, 0, 0], aim: [0, 0, 0], turn: false, roll });
      expect(controls.intent.roll).toBe(roll);
      lift(code);
      expect(frame()).toMatchObject({ roll: 0 });
    }
  });

  it("turn the tug in place to where the pilot looks, with the right button or Z", () => {
    for (const press of [
      (c: ReturnType<typeof cab>) => c.rightButton(true),
      (c: ReturnType<typeof cab>) => c.hold("KeyZ"),
    ]) {
      const c = cab();
      c.look.update(-0.5, 0, new Quaternion());
      expect(c.frame()).toBeNull(); // Looking round asks for nothing.
      press(c);
      const input = c.frame()!;
      expect(input).toMatchObject({ thrust: [0, 0, 0], turn: true, roll: 0 });
      close(input.aim, c.look.forward().toArray());
      expect(input.aim[0]).toBeLessThan(-0.4);
    }
  });

  it("turn, roll and strafe at once", () => {
    const { hold, rightButton, frame } = cab();
    rightButton(true);
    hold("KeyA", "KeyR", "KeyE");
    const input = frame()!;
    close(input.thrust, [-Math.SQRT1_2, Math.SQRT1_2, 0]);
    close(input.aim, [0, 0, -1]);
    expect(input).toMatchObject({ turn: true, roll: 1 });
  });

  it("ask for nothing from the cutter's seat, or while the Meridian holds the tug", () => {
    for (const s of [at({ flies: false }), at({ flying: false })]) {
      const { hold, rightButton, frame, controls } = cab();
      rightButton(true);
      hold("KeyR", "KeyE", "KeyW");
      expect(frame(s)).toBeNull();
      expect(controls.intent).toMatchObject({ turn: false, roll: 0 });
    }
  });

  it("let go of the turn and the roll at once when a panel opens or the page loses focus", () => {
    const { hold, rightButton, frame, controls, sent, state } = cab();
    rightButton(true);
    hold("KeyE");
    expect(frame()).toMatchObject({ turn: true, roll: 1 });
    state.focus = "panel";
    sent.length = 0;
    controls.release();
    expect(sent).toMatchObject([{ type: "input", turn: false, roll: 0, thrust: [0, 0, 0] }]);
    expect(frame()).toBeNull();
    // Nor does the view hear the button while the panel is open.
    rightButton(true);
    expect(frame()).toBeNull();
  });
});

describe("a key held across a seat change", () => {
  const seated = (seat: "pilot" | "cutter", ship = 1) => {
    const pilot = seat === "pilot";
    const me = { id: 11, slot: 0, ship, seat, idle: false, head: [0, 0] };
    return at({ me, flies: pilot, canPilot: pilot, canCut: !pilot } as Partial<Situation>);
  };

  /** The beam's settings after a second with the cutter's keys. */
  function beamAfterASecond(c: ReturnType<typeof cab>) {
    const cutting = {
      auto: false,
      mode: "idle",
      craze: null,
      power: 5,
      sweep: 1,
      spotSetting: 0.05,
      focus: 50,
    };
    const cutter = { power: 10, sweep: [0.2, 5], spot: [0.02, 0.2], focus: [20, 100] };
    const s = {
      ...seated("cutter"),
      myShip: { cutting },
      rules: { cutter },
    } as unknown as Situation;
    c.sent.length = 0;
    for (let i = 1; i <= 10; i++)
      c.controls.cut(10_000 + i * 100, 0.1, 0, s, new Vector3(), new Quaternion());
    return c.sent.at(-1) as Extract<ClientMsg, { type: "cutter" }>;
  }

  it("does nothing in the new seat, even while the key repeats", () => {
    const c = cab();
    c.hold("KeyW", "Space");
    expect(c.frame(seated("pilot"))).toMatchObject({ thrust: [0, 0, -1] });
    c.frame(seated("cutter"));
    c.repeat("KeyW");
    expect(beamAfterASecond(c)).toMatchObject({ power: 5, firing: false });

    // Pressed again, each key is the new seat's.
    c.lift("KeyW", "Space");
    c.hold("KeyW", "Space");
    const beam = beamAfterASecond(c);
    expect(beam.power).toBeGreaterThan(5);
    expect(beam.firing).toBe(true);
  });

  it("does nothing for a cutter whose crewmate hands them the pilot's seat", () => {
    const c = cab();
    c.hold("KeyW", "KeyE");
    c.rightButton(true);
    c.frame(seated("cutter"));
    expect(c.frame(seated("pilot"))).toMatchObject({ thrust: [0, 0, 0], turn: false, roll: 0 });
    c.repeat("KeyE");
    expect(c.frame(seated("pilot"))).toBeNull();
    c.rightButton(false);
    c.rightButton(true);
    expect(c.frame(seated("pilot"))).toMatchObject({ turn: true, roll: 0 });
  });

  it("does nothing after a lost connection ends in another seat, and flies on in the same one", () => {
    for (const [ship, thrust] of [
      [2, [0, 0, 0]],
      [1, [0, 0, -1]],
    ] as const) {
      const c = cab();
      c.hold("KeyW");
      c.frame(seated("pilot"));
      c.frame(at({ flying: false }));
      c.controls.reset();
      expect(c.frame(seated("pilot", ship))).toMatchObject({ thrust });
    }
  });
});

describe("a key press", () => {
  it("scans with V, opens the systems with M and turns to the next camera with H", () => {
    const { hold, controls } = cab();
    hold("KeyV", "KeyM", "KeyH");
    expect(controls.takeActions()).toEqual([
      { kind: "scan" },
      { kind: "openSystem", system: null },
      { kind: "nextCamera" },
    ]);
  });

  it("asks for nothing with the flight keys, which are held", () => {
    const { hold, controls } = cab();
    hold("KeyW", "KeyA", "KeyS", "KeyD", "KeyR", "KeyF", "KeyQ", "KeyE", "KeyZ");
    expect(controls.takeActions()).toEqual([]);
  });
});

describe("the right mouse button", () => {
  it("lets go wherever it comes up, even unseen", () => {
    const { rightButton, frame, mouse, page } = cab();
    rightButton(true);
    expect(frame()).toMatchObject({ turn: true });
    mouse(page, "mousemove", 0, 2);
    expect(frame()).toBeNull();
    mouse(page, "mousemove", 0, 0);
    expect(frame()).toMatchObject({ turn: false });
  });

  it("keeps the browser's menu off the view, and the other buttons don't turn the tug", () => {
    const { view, mouse, frame } = cab();
    const menu = new Event("contextmenu", { cancelable: true });
    view.dispatchEvent(menu);
    expect(menu.defaultPrevented).toBe(true);
    mouse(view, "mousedown", 0, 1);
    expect(frame()).toBeNull();
  });
});

describe("the line of sight", () => {
  it("stays put while the tug rolls under it, and the view rolls with the tug", () => {
    const look = new Look();
    look.update(0.2, -0.1, new Quaternion());
    const sight = look.forward();
    const rolled = new Quaternion().setFromAxisAngle(new Vector3(0, 0, -1), 0.6);
    look.update(0, 0, rolled);
    expect(look.forward().angleTo(sight)).toBeLessThan(1e-6);
    const up = new Vector3(0, 1, 0).applyQuaternion(look.gaze);
    expect(up.x).toBeGreaterThan(0.4);
  });
});
