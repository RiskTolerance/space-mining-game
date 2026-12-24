import type { ControlRegistry } from "./cab-controls";
import { registerSystemControls } from "./system-controls";

/**
 * Says what the cab's switches and screens do. Each feature exports a
 * function that registers its own parts, called here with one line
 * (docs/design/cockpit-ui.md shows how):
 *
 *     registerFlightPanel(controls);
 */
export function registerCabControls(controls: ControlRegistry): void {
  registerSystemControls(controls);
}
