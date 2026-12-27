import type { CabDisplay } from "../cab/display";
import { describe, expect, it } from "vite-plus/test";

import { gameHears, InputFocus } from "../input/focus";
import type { Pointer } from "../input/pointer";
import { Keyboard } from "../input/keyboard";
import type { ClientMsg } from "../net/protocol/ClientMsg";
import type { DockPhase } from "../net/protocol/DockPhase";
import type { MissionPhase } from "../net/protocol/MissionPhase";
import type { PanelName, UiAction } from "../ui/actions";
import type { Ui } from "../ui/state.svelte";
import { Actions } from "./actions";
import type { Cab } from "./cab";
import { Controls } from "./controls";
import { Course } from "./course";
import type { Session, Situation } from "./session";

/** The keys, their owner and the actions, as main.ts wires them, with a server that only listens. */
function game() {
  const sent: ClientMsg[] = [];
  const session = {
    send: (msg: ClientMsg) => sent.push(msg) > 0,
    inputIntervalMs: 0,
  } as unknown as Session;
  const focus = new InputFocus<PanelName>();
  const target = new EventTarget();
  const keys = new Keyboard(target as Window, (code) => gameHears(focus.state, code));
  const controls = new Controls(keys, new Course(), session);
  const actions = new Actions(session, {} as Ui, focus, {} as Pointer, {} as Cab, {} as CabDisplay);
  let s = {} as Situation;
  return {
    sent,
    focus,
    at(dock: DockPhase, phase: MissionPhase = "onStation") {
      s = { canPilot: true, myShip: { dock }, mission: { phase } } as unknown as Situation;
      actions.keepUp(s);
    },
    press(code: string) {
      target.dispatchEvent(Object.assign(new Event("keydown"), { code, key: code }));
      target.dispatchEvent(Object.assign(new Event("keyup"), { code, key: code }));
      for (const action of controls.takeActions()) actions.perform(action, s, null);
    },
    act: (action: UiAction) => actions.perform(action, s, null),
  };
}

const VOTES: UiAction[] = [
  { kind: "proposeWait", days: 5 },
  { kind: "voteWait", yes: true, days: 5 },
  { kind: "voteLeave", yes: true },
];

describe("the departure board", () => {
  it("opens with B only while docked at a stop that's still on", () => {
    const g = game();
    for (const dock of ["out", "alongside", "berthing"] as const) {
      g.at(dock);
      g.press("KeyB");
      expect(g.focus.panels).toEqual([]);
    }
    g.at("docked", "departing");
    g.press("KeyB");
    expect(g.focus.panels).toEqual([]);
    g.at("docked");
    g.press("KeyB");
    expect(g.focus.panels).toEqual(["board"]);
  });

  it("keeps every flight and cutter key to itself while it's open, but Esc closes it", () => {
    const g = game();
    g.at("docked");
    g.press("KeyB");
    for (const code of ["KeyL", "KeyW", "KeyG", "KeyV", "KeyT", "Tab", "Space"]) g.press(code);
    expect(g.sent).toEqual([]);
    g.press("Escape");
    expect(g.focus.panels).toEqual([]);
  });

  it("closes by itself when the tug leaves its berth or the Meridian leaves", () => {
    const changes: [DockPhase, MissionPhase][] = [
      ["alongside", "onStation"],
      ["docked", "departing"],
    ];
    for (const [dock, phase] of changes) {
      const g = game();
      g.at("docked");
      g.press("KeyB");
      g.at(dock, phase);
      expect(g.focus.state).toBe("flying");
    }
  });

  it("closes on a launch, so the keys fly at once", () => {
    const g = game();
    g.at("docked");
    g.press("KeyB");
    g.act({ kind: "launch" });
    expect(g.sent).toEqual([{ type: "launch" }]);
    expect(g.focus.state).toBe("flying");
  });

  it("sends votes from a docked tug, and none from a tug that's out", () => {
    const g = game();
    g.at("out");
    VOTES.forEach(g.act);
    expect(g.sent).toEqual([]);
    g.at("docked");
    VOTES.forEach(g.act);
    expect(g.sent).toEqual([
      { type: "proposeWait", days: 5 },
      { type: "voteWait", yes: true, days: 5 },
      { type: "voteLeave", yes: true },
    ]);
  });
});
