import { REPAIR_PAGES } from "../cab/pages/repair";
import { softkeyName, SOFTKEYS } from "../cab/softkeys";
import type { Seat } from "../net/protocol/Seat";
import { SEAT_NAMES, SEATS } from "./crew";
import type { ControlRegistry } from "./cab-controls";

/**
 * Says what the cab's switches and screens do. Each feature exports a
 * function that registers its own parts, called here with one line
 * (docs/design/cockpit-ui.md shows how):
 *
 *     registerFlightPanel(controls);
 */
export function registerCabControls(controls: ControlRegistry): void {
  registerBands(controls);
  registerRepairPanels(controls);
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

/** The repair panels: a click on a panel's screen opens its system. */
function registerRepairPanels(controls: ControlRegistry): void {
  for (const [name, { system, title }] of Object.entries(REPAIR_PAGES)) {
    controls.register(name, {
      label: `Open · ${title.toLowerCase()}`,
      seats: SEATS.filter((seat) => name.includes(` ${SEAT_NAMES[seat]} `)),
      press: () => ({ kind: "openSystem", system }),
    });
  }
}
