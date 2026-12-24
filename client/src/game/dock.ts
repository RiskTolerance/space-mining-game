import type { DockPhase } from "../net/protocol/DockPhase";
import { formatDistance } from "./resources";

/** Whether the Meridian holds a tug, in its berth or on the way in: nobody flies it then. */
export function held(dock: DockPhase): boolean {
  return dock === "berthing" || dock === "docked";
}

/**
 * Where a tug is with the Meridian, in a word, or how far it has to go.
 * `distance` is to the edge of the delivery zone, m.
 */
export function dockReadout(dock: DockPhase, distance: number | null): string {
  if (dock !== "out") return dock;
  return distance === null ? "—" : formatDistance(distance);
}
