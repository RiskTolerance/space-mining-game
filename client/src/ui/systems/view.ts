import type { EntityId } from "../../net/protocol/EntityId";
import type { SystemAction } from "../../net/protocol/SystemAction";
import type { SystemEvent } from "../../net/protocol/SystemEvent";
import type { SystemRefusal } from "../../net/protocol/SystemRefusal";
import type { SystemsState } from "../../net/protocol/SystemsState";
import type { TugSystem } from "../../net/protocol/TugSystem";

/** What this player knows of the tugs' systems, and where they are in the panels. */
export interface SystemsView {
  /** Our tug's systems; null until the server's first word of them. */
  own: SystemsState | null;
  /** The other tug's systems, while patched in: gauges only. */
  other: SystemsState | null;
  /** The other tug, once we ask to patch in. */
  patched: EntityId | null;
  /** The system whose panel is open; null for the overview. */
  open: TugSystem | null;
  /** What our own probe heard, a reading for each panel, until someone patches the hull. */
  probes: readonly ProbeReading[];
  /** The last thing the tug refused to do for us. */
  refusal: { action: SystemAction; reason: SystemRefusal; at: number } | null;
  /** Each circuit's current while the breaker board is open, A, oldest first. */
  currents: readonly (readonly number[])[];
  /** What the crew did and what tripped, oldest first. */
  log: readonly SystemLogEntry[];
}

export interface ProbeReading {
  zone: number;
  panel: number;
  /** How loud the hiss is, 0–1. */
  signal: number;
}

export interface SystemLogEntry {
  id: number;
  at: number;
  ship: EntityId;
  event: SystemEvent;
}

export const NO_SYSTEMS: SystemsView = {
  own: null,
  other: null,
  patched: null,
  open: null,
  probes: [],
  refusal: null,
  currents: [],
  log: [],
};
