import { describe, expect, it, vi } from "vite-plus/test";

import { SOFTKEYS } from "../cab/softkeys";
import { cab } from "../cab/testing";
import { type FocusState, gameHears, InputFocus, isTextField } from "./focus";
import { KEYS } from "./key-map";

type Panel = "settings" | "screen";

describe("InputFocus", () => {
  it("flies until a panel or a text field takes over", () => {
    const focus = new InputFocus<Panel>();
    expect(focus.state).toBe("flying");
    focus.openPanel("settings");
    expect(focus.state).toBe("panel");
    focus.setTyping(true);
    expect(focus.state).toBe("typing");
    focus.closePanel("settings");
    expect(focus.state).toBe("typing");
    focus.setTyping(false);
    expect(focus.state).toBe("flying");
  });

  it("reports each change once, with the state before it", () => {
    const seen: [FocusState, FocusState][] = [];
    const focus: InputFocus<Panel> = new InputFocus<Panel>((was) => seen.push([was, focus.state]));
    focus.openPanel("screen");
    focus.openPanel("screen");
    focus.setTyping(true);
    focus.setTyping(true);
    focus.setTyping(false);
    focus.closePanel("settings");
    focus.closePanel("screen");
    expect(seen).toEqual([
      ["flying", "panel"],
      ["panel", "typing"],
      ["typing", "panel"],
      ["panel", "flying"],
    ]);
  });

  it("brings an open panel to the front rather than opening it twice", () => {
    const focus = new InputFocus<Panel>();
    focus.openPanel("screen");
    focus.openPanel("settings");
    focus.openPanel("screen");
    expect(focus.panels).toEqual(["settings", "screen"]);
  });

  it("puts a panel that opens by itself behind the ones the player opened", () => {
    const focus = new InputFocus<Panel>();
    focus.openPanel("settings");
    focus.openBehind("screen");
    focus.openBehind("settings");
    expect(focus.panels).toEqual(["screen", "settings"]);
    focus.closePanel("settings");
    expect(focus.panels).toEqual(["screen"]);
  });

  it("backs out one level at a time: field, panels, mouse, then the menu", () => {
    const focus = new InputFocus<Panel>();
    focus.openPanel("screen");
    focus.openPanel("settings");
    focus.setTyping(true);
    expect(focus.back(false)).toEqual({ kind: "stopTyping" });
    focus.setTyping(false);
    expect(focus.back(false)).toEqual({ kind: "closePanel", panel: "settings" });
    focus.closePanel("settings");
    expect(focus.back(false)).toEqual({ kind: "closePanel", panel: "screen" });
    focus.closePanel("screen");
    expect(focus.back(true)).toEqual({ kind: "freeMouse" });
    expect(focus.back(false)).toEqual({ kind: "openMenu" });
  });

  it("changes nothing by saying what backing out would do", () => {
    const onChange = vi.fn();
    const focus = new InputFocus<Panel>(onChange);
    focus.back(true);
    expect(onChange).not.toHaveBeenCalled();
  });
});

describe("gameHears", () => {
  it("leaves the tug's keys to the page unless the player is flying", () => {
    expect(gameHears("flying", "KeyW")).toBe(true);
    expect(gameHears("panel", "KeyW")).toBe(false);
    expect(gameHears("panel", "Tab")).toBe(false);
    expect(gameHears("typing", "KeyW")).toBe(false);
  });

  it("always hears Esc, and the debug key except while typing", () => {
    for (const state of ["flying", "panel", "typing"] as const) {
      expect(gameHears(state, "Escape")).toBe(true);
    }
    expect(gameHears("panel", "Backquote")).toBe(true);
    expect(gameHears("typing", "Backquote")).toBe(false);
  });

  it("hears the keys that Main names while the view is up close on a cab screen", () => {
    for (const seat of ["pilot", "cutter"] as const) {
      const data = [cab({ seat }), cab({ seat, cutting: { mode: "crazing" } })];
      for (const key of SOFTKEYS[seat].flatMap(({ key }) => data.map(key))) {
        expect(gameHears("panel", KEYS[key], true), key).toBe(true);
        expect(gameHears("panel", KEYS[key]), key).toBe(false);
        expect(gameHears("typing", KEYS[key], true), key).toBe(false);
      }
    }
    for (const key of ["launch", "board", "shop", "systems"] as const) {
      expect(gameHears("panel", KEYS[key], true)).toBe(true);
    }
    // Held keys fly the tug, and Tab moves about the page.
    for (const key of ["ahead", "rollLeft", "turn", "fire", "switchSeat"] as const) {
      expect(gameHears("panel", KEYS[key], true)).toBe(false);
    }
  });
});

describe("isTextField", () => {
  it("knows which elements take text", () => {
    expect(isTextField(null)).toBe(false);
    expect(isTextField({ tagName: "BODY" })).toBe(false);
    expect(isTextField({ tagName: "BUTTON", type: "button" })).toBe(false);
    expect(isTextField({ tagName: "INPUT", type: "radio" })).toBe(false);
    expect(isTextField({ tagName: "INPUT", type: "text" })).toBe(true);
    expect(isTextField({ tagName: "INPUT", type: "number" })).toBe(true);
    expect(isTextField({ tagName: "TEXTAREA", type: "textarea" })).toBe(true);
    expect(isTextField({ tagName: "DIV", isContentEditable: true })).toBe(true);
  });
});
