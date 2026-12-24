import { softkeyName, SOFTKEYS } from "../cab/softkeys";
import type { Seat } from "../net/protocol/Seat";
import { SEAT_NAMES, SEATS } from "./crew";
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
  registerBands(controls);
  registerSystemControls(controls);
}

/** The bands' softkeys, and their screens, which a click brings up close. */
function registerBands(controls: ControlRegistry): void {
  for (const seat of SEATS) {
    SOFTKEYS[seat].forEach(({ control }, i) => {
      controls.register(softkeyName(seat, i), { ...control, seats: [seat] });
    });
    for (const [screen, label] of Object.entries(BAND_SCREENS[seat])) {
      const name = `Screen · ${SEAT_NAMES[seat]} · ${screen}`;
      controls.registerScreen(name, { label: `Look closer · ${label}`, seats: [seat] });
    }
  }
}

const BAND_SCREENS: Record<Seat, Record<string, string>> = {
  pilot: { Main: "flight", Left: "tanks", Right: "hold and crew", Camera: "camera" },
  cutter: { Main: "cutting", Left: "beam", Right: "hold and scan", Camera: "camera" },
};
