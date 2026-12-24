import type { Component } from "svelte";

import DemoScreen from "./DemoScreen.svelte";
import type { FocusView, Ui } from "./state.svelte";

/** What a screen's panel is given. */
export interface ScreenPanelProps {
  ui: Ui;
  /** The screen the panel is over. */
  focus: FocusView;
}

/**
 * The panel drawn over each cab screen while the view is on that screen, by
 * the screen's name in the tug model (`Screen · <Seat> · <Name>`). A screen
 * without one can still be focused, for a closer look.
 */
const SCREEN_PANELS: Readonly<Record<string, Component<ScreenPanelProps>>> = import.meta.env.DEV
  ? { "Screen · Pilot · Demo": DemoScreen }
  : {};

export function screenPanel(screen: string): Component<ScreenPanelProps> | undefined {
  return SCREEN_PANELS[screen];
}
