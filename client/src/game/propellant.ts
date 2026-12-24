import type { ShipState } from "../net/protocol/ShipState";

/** Warn once the tanks hold less than this multiple of the propellant needed to get home. */
const BINGO_MARGIN = 1.25;

/** Whether a tug has only just enough propellant left to fly home. */
export function bingo(ship: ShipState): boolean {
  return ship.propellantHome > 0 && ship.propellant < ship.propellantHome * BINGO_MARGIN;
}
