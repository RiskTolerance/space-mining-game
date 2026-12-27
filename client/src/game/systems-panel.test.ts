import { describe, expect, it } from "vite-plus/test";

import type { CabDisplay } from "../cab/display";
import { InputFocus } from "../input/focus";
import type { Pointer } from "../input/pointer";
import type { MissionPhase } from "../net/protocol/MissionPhase";
import type { PanelName } from "../ui/actions";
import type { Ui } from "../ui/state.svelte";
import { Actions } from "./actions";
import type { Cab } from "./cab";
import type { Session, Situation } from "./session";

/** The actions with a session that counts how often the systems panel is left. */
function game() {
  const count = { left: 0 };
  const session = {
    openSystem: () => {},
    upkeep: { opened: null },
    leaveSystems: () => count.left++,
  } as unknown as Session;
  const focus = new InputFocus<PanelName>();
  const actions = new Actions(
    session,
    { focus: null } as Ui,
    focus,
    {} as Pointer,
    {} as Cab,
    {} as CabDisplay,
  );
  const at = (phase: MissionPhase, connected = true): Situation =>
    ({
      me: connected ? { id: 1 } : null,
      myShip: connected ? { dock: "docked" } : null,
      mission: { phase },
    }) as unknown as Situation;
  return {
    count,
    focus,
    /** Presses M in a situation, then lets a few frames of it pass. */
    pressM(phase: MissionPhase) {
      actions.perform({ kind: "openSystem", system: null }, at(phase), null);
      this.frames(phase);
    },
    frames(phase: MissionPhase, connected = true) {
      for (let i = 0; i < 3; i++) actions.keepUp(at(phase, connected));
    },
  };
}

describe("the systems panel", () => {
  it("stays open while the player is aboard at a stop that's still on", () => {
    const g = game();
    g.pressM("onStation");
    expect(g.focus.panels).toEqual(["systems"]);
    expect(g.count.left).toBe(0);
  });

  it("closes once when the connection drops or the Meridian leaves", () => {
    const changes: [MissionPhase, boolean][] = [
      ["onStation", false],
      ["departing", true],
      ["complete", true],
    ];
    for (const [phase, connected] of changes) {
      const g = game();
      g.pressM("onStation");
      g.frames(phase, connected);
      expect(g.focus.state).toBe("flying");
      expect(g.count.left).toBe(1);
    }
  });

  it("doesn't open over the summary of a stop that's over", () => {
    const g = game();
    g.pressM("complete");
    expect(g.focus.panels).toEqual([]);
    expect(g.count.left).toBe(0);
  });
});
