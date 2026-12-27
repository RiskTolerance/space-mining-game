import type { EntityId } from "../net/protocol/EntityId";
import type { SystemAction } from "../net/protocol/SystemAction";
import type { TugSystem } from "../net/protocol/TugSystem";
import type { Settings } from "./settings";

/**
 * Everything the UI can ask of the game. Components call `ui.act(action)`,
 * keys map to the same actions (`KEY_ACTIONS` in game/controls.ts) and so do
 * the cab's switches (`ControlRegistry` in game/cab-controls.ts), so a key, a
 * button and a switch that do the same thing take the same path.
 *
 * To add an action, add a member here and a case to `Actions.perform` in
 * game/actions.ts; the compiler points at the missing case.
 */
export type UiAction =
  /** Back out one level, as Esc does. */
  | { kind: "back" }
  | { kind: "openPanel"; panel: MenuName }
  | { kind: "closePanel"; panel: MenuName }
  /** Click the cab control with this name in the tug model (`Control · <Panel> · <Name>`). */
  | { kind: "control"; name: string }
  /** Ease the view onto the cab screen with this name in the tug model (`Screen · <Seat> · <Name>`). */
  | { kind: "focusScreen"; name: string }
  | { kind: "leaveScreen" }
  | { kind: "toggleDebug" }
  | { kind: "settings"; change: Partial<Settings> }
  /** Flight assist on or off; without `on`, the other way from now. */
  | { kind: "assist"; on?: boolean }
  /** Launch our docked tug from its berth. */
  | { kind: "launch" }
  /** Put a wait of `days` to the crew, which counts as our vote for it. */
  | { kind: "proposeWait"; days: number }
  /** Vote for the wait of `days` on the departure board, or take that vote back. */
  | { kind: "voteWait"; yes: boolean; days: number }
  /** Vote for the Meridian to leave, or take that vote back. */
  | { kind: "voteLeave"; yes: boolean }
  | { kind: "switchSeat" }
  | { kind: "changeTug" }
  /** Scan the rock in the player's line of sight. */
  | { kind: "scan" }
  /** Start cutting a block from the last scan, by its place in the list. */
  | { kind: "cutBlock"; block: number }
  /** Start crazing the ice face last scanned, or call the one being crazed done. */
  | { kind: "craze" }
  /** The auto-cutter on or off; without `on`, the other way from now. */
  | { kind: "autoCutter"; on?: boolean }
  | { kind: "stopCut" }
  /** Despin the free block nearest the deck. */
  | { kind: "despin" }
  /** Put the next camera on the cab's Camera screen. */
  | { kind: "nextCamera" }
  /** The cabin's lights up or down. */
  | { kind: "cabinLights" }
  /** Show or hide the list of keys. */
  | { kind: "help" }
  /** Open the panel of one of the tug's systems; null opens the overview of all five. */
  | { kind: "openSystem"; system: TugSystem | null }
  /** Work a switch, valve or tool of our tug's systems. */
  | { kind: "interact"; action: SystemAction }
  /** Read the other tug's systems, or go back to our own with null. */
  | { kind: "patchIn"; ship: EntityId | null };

/** Panels over the whole view, which a component or key can open. */
export type MenuName = "settings" | "board" | "systems";

/**
 * The panels that take the keyboard and mouse from flying while they're
 * open: a menu, or the cab screen the view is on (`focusScreen`).
 */
export type PanelName = MenuName | "screen";

/**
 * Actions waiting for the game loop, oldest first. The loop takes them once
 * a frame; an action pushed while they're being carried out waits for the
 * next frame.
 */
export class ActionQueue<T> {
  private waiting: T[] = [];

  push(action: T): void {
    this.waiting.push(action);
  }

  /** Every waiting action, which the queue then forgets. */
  take(): readonly T[] {
    const taken = this.waiting;
    this.waiting = [];
    return taken;
  }
}
