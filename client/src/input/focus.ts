import { KEYS } from "./key-map";

/**
 * Who has the keyboard and mouse:
 * - `flying`: the tug. The keys work its controls and a click takes the mouse.
 * - `panel`: an open panel. The keys do what they do in any page (Tab moves,
 *   Space presses) and the mouse is free.
 * - `typing`: a text field, in a panel or on its own.
 */
export type FocusState = "flying" | "panel" | "typing";

/** What backing out one level (Esc) does. */
export type BackStep<P> =
  /** Leave the text field. */
  | { kind: "stopTyping" }
  /** Close the panel in front. */
  | { kind: "closePanel"; panel: P }
  /** Give the mouse back. */
  | { kind: "freeMouse" }
  /** Nothing left to back out of: open the menu. */
  | { kind: "openMenu" };

/**
 * The one record of who has the keyboard and mouse. Panels open in a stack;
 * a text field takes over from whatever is under it. `onChange` runs after
 * each change of state or panels, with the state before it: the game lets go
 * of the tug's controls and frees the mouse there.
 */
export class InputFocus<P extends string = string> {
  /** The open panels, the one in front last. */
  panels: readonly P[] = [];

  private typing = false;
  private readonly onChange: (was: FocusState) => void;

  constructor(onChange: (was: FocusState) => void = () => {}) {
    this.onChange = onChange;
  }

  get state(): FocusState {
    if (this.typing) return "typing";
    return this.panels.length > 0 ? "panel" : "flying";
  }

  /** Puts `panel` in front, opening it if it isn't open. */
  openPanel(panel: P): void {
    if (this.panels.at(-1) === panel) return;
    this.change(() => {
      this.panels = [...this.panels.filter((p) => p !== panel), panel];
    });
  }

  /** Opens `panel` behind the open ones, for a panel that comes up by itself. */
  openBehind(panel: P): void {
    if (this.panels.includes(panel)) return;
    this.change(() => {
      this.panels = [panel, ...this.panels];
    });
  }

  closePanel(panel: P): void {
    if (!this.panels.includes(panel)) return;
    this.change(() => {
      this.panels = this.panels.filter((p) => p !== panel);
    });
  }

  /** Whether a text field has the keyboard (see `isTextField`). */
  setTyping(typing: boolean): void {
    if (typing === this.typing) return;
    this.change(() => {
      this.typing = typing;
    });
  }

  /** What backing out one level does now; `mouseCaptured` is whether the view has the mouse. */
  back(mouseCaptured: boolean): BackStep<P> {
    if (this.typing) return { kind: "stopTyping" };
    const panel = this.panels.at(-1);
    if (panel !== undefined) return { kind: "closePanel", panel };
    return mouseCaptured ? { kind: "freeMouse" } : { kind: "openMenu" };
  }

  private change(apply: () => void): void {
    const was = this.state;
    apply();
    this.onChange(was);
  }
}

/** Keys the game still hears while a panel is open: backing out, and the debug overlay. */
const PANEL_KEYS: ReadonlySet<string> = new Set(["Escape", "Backquote"]);

/** The keys that the softkeys and the line on top of Main name, out of those that ask for something once per press. */
const SCREEN_KEYS: ReadonlySet<string> = new Set([
  KEYS.launch,
  KEYS.board,
  KEYS.shop,
  KEYS.assist,
  KEYS.camera,
  KEYS.lights,
  KEYS.systems,
  KEYS.scan,
  KEYS.block1,
  KEYS.block2,
  KEYS.block3,
  KEYS.craze,
  KEYS.autoCutter,
  KEYS.despin,
  KEYS.stopCut,
]);

/**
 * Whether the game hears the key `code` while the keyboard belongs to `state`.
 * `onScreen` is whether the panel in front is the view up close on a cab screen
 * without keys of its own: the keys that Main names work there.
 */
export function gameHears(state: FocusState, code: string, onScreen = false): boolean {
  if (state === "flying") return true;
  if (state === "panel") return PANEL_KEYS.has(code) || (onScreen && SCREEN_KEYS.has(code));
  return code === "Escape";
}

/** `<input>` types that take no text: letters pressed on them do nothing. */
const TEXTLESS_INPUTS: ReadonlySet<string> = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "image",
  "radio",
  "range",
  "reset",
  "submit",
]);

/** The parts of a DOM element that say whether it takes text. */
export interface FieldLike {
  tagName: string;
  type?: string;
  isContentEditable?: boolean;
}

/** Whether letters typed at `element` belong to it: a text field, or a list you pick from by typing. */
export function isTextField(element: FieldLike | null): boolean {
  if (!element) return false;
  switch (element.tagName) {
    case "INPUT":
      return !TEXTLESS_INPUTS.has(element.type ?? "text");
    case "TEXTAREA":
    case "SELECT":
      return true;
    default:
      return element.isContentEditable ?? false;
  }
}

/**
 * Notes whether a text field has the keyboard. The game calls this on every
 * `focusin` and once a frame, because a focused field taken off the page
 * gives up the keyboard without an event.
 */
export function syncTyping(focus: { setTyping(typing: boolean): void }): void {
  focus.setTyping(isTextField(document.activeElement as HTMLInputElement | null));
}

/** Takes the keyboard from the text field that has it. */
export function leaveTextField(): void {
  (document.activeElement as HTMLElement | null)?.blur();
}
