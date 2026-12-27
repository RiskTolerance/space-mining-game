import { hear } from "../audio/heard";
import type { CabDisplay } from "../cab/display";
import { rock, situation } from "../cab/testing";
import { describe, expect, it } from "vite-plus/test";

import { gameHears, InputFocus } from "../input/focus";
import type { Pointer } from "../input/pointer";
import { Keyboard } from "../input/keyboard";
import type { ClientMsg } from "../net/protocol/ClientMsg";
import type { DockPhase } from "../net/protocol/DockPhase";
import type { PanelName } from "../ui/actions";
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
  // The view up close on Main, or on a repair screen, which has keys of its own.
  const screen = { repair: false };
  const cab = {
    leaveScreen: () => focus.closePanel("screen"),
    get readsScreen() {
      return focus.panels.at(-1) === "screen" && !screen.repair;
    },
  } as unknown as Cab;
  const keys = new Keyboard(target as Window, (code) =>
    gameHears(focus.state, code, cab.readsScreen),
  );
  const controls = new Controls(keys, new Course(), session);
  const actions = new Actions(session, {} as Ui, focus, {} as Pointer, cab, {} as CabDisplay);
  return {
    focus,
    screen,
    actions,
    sent,
    /** Presses L with our tug in `dock`; returns what the server hears. */
    pressL: (dock: DockPhase, canPilot = true) => {
      sent.length = 0;
      target.dispatchEvent(Object.assign(new Event("keydown"), { code: "KeyL", key: "l" }));
      target.dispatchEvent(Object.assign(new Event("keyup"), { code: "KeyL", key: "l" }));
      const s = { canPilot, myShip: { dock } } as unknown as Situation;
      for (const action of controls.takeActions()) actions.perform(action, s, null);
      return [...sent];
    },
  };
}

describe("L", () => {
  it("launches a docked tug whose pilot's controls are ours", () => {
    const { pressL } = game();
    expect(pressL("docked")).toEqual([{ type: "launch" }]);
    expect(pressL("docked", false)).toEqual([]);
    for (const dock of ["out", "alongside", "berthing"] as const) expect(pressL(dock)).toEqual([]);
  });

  it("doesn't launch while a panel is open or the player types, nor once they're done", () => {
    const { focus, pressL } = game();
    focus.openPanel("settings");
    expect(pressL("docked")).toEqual([]);
    focus.setTyping(true);
    expect(pressL("docked")).toEqual([]);
    focus.closePanel("settings");
    expect(pressL("docked")).toEqual([]);
    focus.setTyping(false);
    expect(pressL("docked")).toEqual([{ type: "launch" }]);
  });
});

describe("a launch from a cab screen up close", () => {
  it("comes from L, which Main names, and puts the pilot back at the controls", () => {
    const { focus, pressL } = game();
    focus.openPanel("screen");
    expect(pressL("docked")).toEqual([{ type: "launch" }]);
    expect(focus.state).toBe("flying");
  });

  it("puts the pilot back at the controls after a click on LAUNCH too", () => {
    const { focus, actions } = game();
    focus.openPanel("screen");
    const s = { canPilot: true, myShip: { dock: "docked" } } as unknown as Situation;
    actions.perform({ kind: "launch" }, s, null);
    expect(focus.state).toBe("flying");
  });

  it("doesn't come from L on a repair screen, or with a panel in front of the screen", () => {
    const { focus, screen, pressL } = game();
    focus.openPanel("screen");
    screen.repair = true;
    expect(pressL("docked")).toEqual([]);
    screen.repair = false;
    focus.openPanel("settings");
    expect(pressL("docked")).toEqual([]);
  });
});

describe("a rock in the sights of a pilot whose cutter is aboard", () => {
  it("is only to fly by: the pilot's scan key sends nothing, and no lock sounds", () => {
    const { actions, sent } = game();
    for (const canCut of [false, true]) {
      sent.length = 0;
      const s = situation({ s: { canCut } });
      actions.perform({ kind: "scan" }, s, rock(45));
      expect(sent).toHaveLength(canCut ? 1 : 0);
      const view = { log: [], probes: new Map() } as unknown as Parameters<typeof hear>[4];
      expect(hear(s, undefined, 0, rock(45), view)!.lock).toBe(canCut);
    }
  });
});
