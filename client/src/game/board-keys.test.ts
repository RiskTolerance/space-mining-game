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
    leaveSystems: () => {},
    upkeep: { opened: null },
    inputIntervalMs: 0,
  } as unknown as Session;
  const focus = new InputFocus<PanelName>();
  const target = new EventTarget();
  const keys = new Keyboard(target as Window, (code) => gameHears(focus.state, code));
  const controls = new Controls(keys, new Course(), session);
  const actions = new Actions(
    session,
    { focus: null } as Ui,
    focus,
    {} as Pointer,
    {} as Cab,
    {} as CabDisplay,
  );
  let s = {} as Situation;
  return {
    sent,
    focus,
    /** With `dock` null, the player isn't aboard a tug yet. */
    at(dock: DockPhase | null, phase: MissionPhase = "onStation") {
      const aboard = dock && { me: { id: 11 }, myShip: { dock } };
      s = {
        canPilot: true,
        me: null,
        myShip: null,
        ...aboard,
        mission: { phase },
      } as unknown as Situation;
      actions.keepUp(s);
    },
    /** Puts the player in the midst of `situation`. */
    board(situation: object) {
      s = situation as Situation;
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

describe("the shop", () => {
  it("opens by itself as the Meridian leaves a stop behind, and closes as the next one starts", () => {
    const g = game();
    g.at("docked", "complete");
    expect(g.focus.panels).toEqual([]);
    g.at("docked", "shop");
    expect(g.focus.panels).toEqual(["shop"]);
    g.at("docked");
    expect(g.focus.state).toBe("flying");
  });

  it("stays closed once the player closed it, and U opens it again", () => {
    const g = game();
    g.at("docked", "shop");
    g.press("Escape");
    g.at("docked", "shop");
    expect(g.focus.panels).toEqual([]);
    g.press("KeyU");
    expect(g.focus.panels).toEqual(["shop"]);
  });

  it("opens for a player who joins between stops or comes back there, once they are aboard", () => {
    const g = game();
    for (let i = 0; i < 2; i++) {
      g.at(null, "shop");
      expect(g.focus.panels).toEqual([]);
      g.at("docked", "shop");
      expect(g.focus.panels).toEqual(["shop"]);
    }
  });

  it("comes up behind the settings the player has open, and shows once those close", () => {
    const g = game();
    g.at("docked", "complete");
    g.focus.openPanel("settings");
    g.at("docked", "shop");
    expect(g.focus.panels).toEqual(["shop", "settings"]);
    g.at("docked", "shop");
    expect(g.focus.panels).toEqual(["shop", "settings"]);
    g.press("Escape");
    expect(g.focus.panels).toEqual(["shop"]);
  });

  it("takes the place of the systems panel, which has no work between stops", () => {
    const g = game();
    g.at("docked");
    g.focus.openPanel("systems");
    g.at("docked", "shop");
    expect(g.focus.panels).toEqual(["shop"]);
  });

  it("opened from the departure board gives way to the board again", () => {
    const g = game();
    g.at("docked");
    g.press("KeyB");
    g.act({ kind: "openPanel", panel: "shop" });
    g.at("docked");
    expect(g.focus.panels).toEqual(["board", "shop"]);
    g.press("Escape");
    expect(g.focus.panels).toEqual(["board"]);
  });

  it("opens with U at a stop only while docked, and closes when the tug launches", () => {
    const g = game();
    g.at("out");
    g.press("KeyU");
    expect(g.focus.panels).toEqual([]);
    g.at("docked");
    g.press("KeyU");
    expect(g.focus.panels).toEqual(["shop"]);
    g.at("alongside");
    expect(g.focus.panels).toEqual([]);
  });

  it("sends what the crew asks for, and nothing from a tug that's out", () => {
    const g = game();
    const asks: UiAction[] = [
      { kind: "buyUpgrade", upgrade: "optics" },
      { kind: "buySpare", spare: "electronics" },
      { kind: "queueResearch", research: "machining" },
      { kind: "moveResearch", research: "machining", to: 1 },
      { kind: "unqueueResearch", research: "machining" },
      { kind: "voteStart", yes: true },
      { kind: "voteNewExpedition", yes: true },
    ];
    g.at("out");
    asks.forEach(g.act);
    expect(g.sent).toEqual([]);
    g.at("docked", "shop");
    asks.forEach(g.act);
    expect(g.sent).toEqual([
      { type: "buyUpgrade", upgrade: "optics" },
      { type: "buySpare", spare: "electronics" },
      { type: "queueResearch", research: "machining" },
      { type: "moveResearch", research: "machining", to: 1 },
      { type: "unqueueResearch", research: "machining" },
      { type: "voteStart", yes: true },
      { type: "voteNewExpedition", yes: true },
    ]);
  });
});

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

describe("the key that changes tugs", () => {
  /** P1 in tug 1 presses T while `pilot` and `cutter` sit in tug 2. */
  function presses(pilot: number | null, cutter: number | null) {
    const g = game();
    g.board({
      me: { id: 11, ship: 1, seat: "pilot" },
      ships: [
        { id: 1, tug: 0, pilot: 11, cutter: null },
        { id: 2, tug: 1, pilot, cutter },
      ],
    });
    g.press("KeyT");
    return g.sent;
  }

  it("asks for the free seat of the other tug", () => {
    expect(presses(null, null)).toEqual([{ type: "takeSeat", ship: 2, seat: "pilot" }]);
    expect(presses(12, null)).toEqual([{ type: "takeSeat", ship: 2, seat: "cutter" }]);
  });

  it("asks with no seat free too, so that the server says why not", () => {
    expect(presses(12, 13)).toEqual([{ type: "takeSeat", ship: 2, seat: "pilot" }]);
  });
});
