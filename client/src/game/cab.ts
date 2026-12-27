import { Vector2 } from "three";

import type { ShipAudio } from "../audio/ship-audio";
import type { InputFocus } from "../input/focus";
import type { Pointer } from "../input/pointer";
import type { EntityId } from "../net/protocol/EntityId";
import type { Seat } from "../net/protocol/Seat";
import type { SystemsState } from "../net/protocol/SystemsState";
import type { View } from "../render/view";
import type { PanelName, UiAction } from "../ui/actions";
import type { AimedControl, FocusView, Ui } from "../ui/state.svelte";
import type { ControlRegistry } from "./cab-controls";
import { atWork, type Situation } from "./session";
import { screenSystem, thrownSwitches } from "./system-controls";

/**
 * The cab as something to work: finds the control under the reticle, turns a
 * click into an action, and puts the view on a screen and back (focus mode).
 */
export class Cab {
  private readonly view: View;
  private readonly audio: ShipAudio;
  private readonly ui: Ui;
  private readonly focus: InputFocus<PanelName>;
  private readonly controls: ControlRegistry;
  /** The seat the view went to a screen from. */
  private focusedFrom = "";
  /** The systems the switches were last set by. */
  private thrownFor: SystemsState | null = null;

  constructor(
    view: View,
    audio: ShipAudio,
    ui: Ui,
    focus: InputFocus<PanelName>,
    controls: ControlRegistry,
  ) {
    this.view = view;
    this.audio = audio;
    this.ui = ui;
    this.focus = focus;
    this.controls = controls;
  }

  /**
   * Once a frame, after `View.sync`: updates `ui.aimed`, `ui.aimedScreen` and `ui.focus`. The
   * reticle aims while the mouse is captured, and `cursor`, the free mouse
   * over the view, while the view is on a screen.
   */
  update(s: Situation, mouseCaptured: boolean, cursor: Pointer["cursor"]): void {
    this.updateScreen(s);
    this.throwSwitches(s);
    const onScreen = this.focus.panels.at(-1) === "screen";
    const aiming = onScreen || (mouseCaptured && this.focus.state === "flying");
    const name = aiming ? this.view.aimedPart(cursor && _cursor.copy(cursor)) : null;
    // The screen the view is on already has nothing more to open.
    const spent = onScreen && name !== null && this.isOn(name) && !screenSystem(name);
    const part = spent ? null : name;
    const aimed = part === null ? null : this.describe(part, s);
    const style = onScreen && aimed ? "pointer" : "";
    if (this.view.canvas.style.cursor !== style) this.view.canvas.style.cursor = style;
    this.view.lightPart(aimed?.name ?? null, aimed?.blocked === null);
    if (!sameControl(aimed, this.ui.aimed)) this.ui.aimed = aimed;
    const over = aimed && !onScreen && s.me ? this.view.screenOver(aimed.name, s.me.seat) : null;
    if (over !== this.ui.aimedScreen) this.ui.aimedScreen = over;
  }

  /** A click on the view: works the control under the reticle or the mouse, if any. */
  click(): void {
    if (this.ui.aimed) this.ui.act({ kind: "control", name: this.ui.aimed.name });
  }

  /**
   * Pushes the key named `name` down in tug `ship`'s cab, whoever worked it
   * and however. A key in our own cab (`own`) clicks.
   */
  pushKey(ship: EntityId, name: string, own: boolean): void {
    const down = this.view.switches(ship).map((switches) => switches.press(name));
    if (own && down.includes(true)) this.audio.play({ shot: "key" });
  }

  /** Turns the cabin's lights up or down. */
  toggleLights(): void {
    this.view.cab.bright = !this.view.cab.bright;
  }

  /**
   * What working control `name` asks for; null if the control does nothing
   * now. A repair screen comes up close first, with its switches in reach of
   * the mouse, and opens everything on its system when it's clicked there.
   */
  press(name: string, s: Situation): UiAction | null {
    const asked = this.controls.press(name, s);
    if (asked && screenSystem(name) && !this.isOn(name)) return { kind: "focusScreen", name };
    return asked;
  }

  private isOn(screen: string): boolean {
    return this.view.focusedScreen()?.name === screen;
  }

  /** The view is on a cab screen, with no panel in front of it, whose keys are the game's: a repair screen has its own. */
  get readsScreen(): boolean {
    const screen = this.focus.panels.at(-1) === "screen" ? this.view.focusedScreen() : null;
    return screen !== null && !screenSystem(screen.name);
  }

  /** Whether the news of the crew is in the player's view: on Main, or on the panel in front of Main. */
  showsNews(seat: Seat): boolean {
    return this.focus.panels.length > 0 || this.view.seesMainLine(seat);
  }

  /** Puts the view on the screen named `name`, which takes the keyboard and frees the mouse. */
  focusScreen(name: string, s: Situation): void {
    if (!this.view.focusScreen(name)) return;
    this.focusedFrom = seatOf(s);
    this.focus.openPanel("screen");
  }

  /** Puts the view back in the seat. The panel over the screen goes at once. */
  leaveScreen(): void {
    this.view.leaveScreen();
    this.ui.focus = null;
    this.focus.closePanel("screen");
  }

  /** Puts our tug's breakers and pumps where the server has them, whoever worked them. */
  private throwSwitches({ systems, myShip }: Situation): void {
    if (!systems || !myShip || systems === this.thrownFor) return;
    this.thrownFor = systems;
    const cabs = this.view.switches(myShip.id);
    for (const [name, over] of thrownSwitches(systems.switches)) {
      for (const switches of cabs) switches.set(name, over);
    }
  }

  private updateScreen(s: Situation): void {
    if (!this.focus.panels.includes("screen")) return;
    const screen = this.view.focusedScreen();
    // The tug was swapped, the crew moved us, the stop ended, or the connection went.
    if (!screen || seatOf(s) !== this.focusedFrom || !atWork(s)) {
      this.leaveScreen();
      return;
    }
    const { name, rect, frame, settled } = screen;
    const focus = rect && frame && { screen: name, rect, frame, settled };
    if (!sameFocus(focus, this.ui.focus)) this.ui.focus = focus;
  }

  private describe(name: string, s: Situation): AimedControl | null {
    const known = this.controls.describe(name, s);
    if (known || !import.meta.env.DEV) return known;
    // In development, name the parts that still need registering.
    return { name, label: name, blocked: "Not registered" };
  }
}

const _cursor = new Vector2();

function seatOf({ me }: Situation): string {
  return me ? `${me.ship}:${me.seat}` : "";
}

function sameControl(a: AimedControl | null, b: AimedControl | null): boolean {
  return a === b || (a?.name === b?.name && a?.label === b?.label && a?.blocked === b?.blocked);
}

function sameFocus(a: FocusView | null, b: FocusView | null): boolean {
  if (!a || !b) return a === b;
  return (
    a.screen === b.screen &&
    a.settled === b.settled &&
    a.rect.x === b.rect.x &&
    a.rect.y === b.rect.y &&
    a.rect.width === b.rect.width &&
    a.rect.height === b.rect.height &&
    a.frame.y === b.frame.y &&
    a.frame.height === b.frame.height
  );
}
