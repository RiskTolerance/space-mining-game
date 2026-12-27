import type { BayState } from "../net/protocol/BayState";
import type { EntityId } from "../net/protocol/EntityId";
import type { ServerMsg } from "../net/protocol/ServerMsg";
import type { SystemsState } from "../net/protocol/SystemsState";
import type { TugSystem } from "../net/protocol/TugSystem";
import { NO_SYSTEMS, type ProbeReading, type SystemsView } from "../ui/systems/view";

/** How long the panel says why the tug refused something, ms. */
const REFUSAL_MS = 5000;
/** How long the crew's log keeps an entry, and how many entries, ms. */
const LOG_MS = 90_000;
const LOG_LENGTH = 6;
/** Readings kept of each circuit's current: about six seconds of a restless one. */
const CURRENT_SAMPLES = 60;

type UpkeepMsg = Extract<
  ServerMsg,
  { type: "systems" | "systemEvent" | "probe" | "systemRefused" }
>;

/** Holes the bay has still to plate; null while the tug isn't alongside. */
function holesToPlate(bay: BayState | null): number | null {
  if (!bay) return null;
  const jobs = [bay.job?.job, ...bay.queue, ...bay.held.map((held) => held.job)];
  return jobs.filter((job) => job?.kind === "plateHole").length;
}

/**
 * What the server has told this player about the tugs' systems, and which
 * panel this player has open. Everything here comes from messages to this
 * player alone; the snapshots everyone gets say nothing about systems.
 */
export class Upkeep {
  private view = NO_SYSTEMS;
  private entries = 0;

  /** Forgets everything: the server gave us a fresh seat. */
  reset(): void {
    this.view = NO_SYSTEMS;
  }

  receive(msg: UpkeepMsg, now: number): void {
    switch (msg.type) {
      case "systems": {
        const { type: _, ...state } = msg;
        if (state.readOnly) {
          // A last message can cross with our leaving that tug's pages.
          if (this.view.patched !== state.ship) break;
          this.change({ other: state, currents: this.traced(state) });
        } else if (this.view.own && this.view.own.ship !== state.ship) {
          // A new tug: the server has shut the panel and unpatched us.
          this.view = { ...NO_SYSTEMS, own: state };
        } else {
          const traced = this.view.patched === null ? { currents: this.traced(state) } : {};
          // A probe's reading is only as good as the hull it was taken on.
          const plated = holesToPlate(state.bay) !== holesToPlate(this.view.own?.bay ?? null);
          this.change({ own: state, ...traced, ...(plated ? { probes: [] } : {}) });
        }
        break;
      }
      case "systemEvent": {
        const { ship, event } = msg;
        // The lights say the same, and stay.
        if (event.kind === "light") break;
        // A patch changes what every probe near it would hear.
        if (event.kind === "acted" && event.action.kind === "patch") this.change({ probes: [] });
        // What the tug refused a moment ago has now been done.
        if (event.kind === "acted" && event.action.kind === this.view.refusal?.action.kind) {
          this.change({ refusal: null });
        }
        const entry = { id: this.entries++, at: now, ship, event };
        this.change({ log: [...this.view.log, entry].slice(-LOG_LENGTH) });
        break;
      }
      case "probe": {
        const { zone, panel, signal } = msg;
        const others = this.view.probes.filter((p) => p.zone !== zone || p.panel !== panel);
        const reading: ProbeReading = { zone, panel, signal };
        this.change({ probes: [...others, reading], refusal: null });
        break;
      }
      case "systemRefused":
        this.change({ refusal: { action: msg.action, reason: msg.reason, at: now } });
        break;
    }
  }

  /** The system whose panel the server knows we have open. */
  get opened(): TugSystem | null {
    return this.view.open;
  }

  /** The player opened the panel of `system`, or the overview with null. */
  open(system: TugSystem | null): void {
    this.change({ open: system, refusal: null, currents: [] });
  }

  /** The player patched into `ship`, or back to their own tug with null. */
  patchIn(ship: EntityId | null): void {
    this.change({ patched: ship, other: null, refusal: null, currents: [] });
  }

  /** What the panels show at `now`, with stale refusals and log entries dropped. */
  at(now: number): SystemsView {
    const { refusal, log } = this.view;
    if (refusal && now - refusal.at > REFUSAL_MS) this.change({ refusal: null });
    if (log[0] && now - log[0].at > LOG_MS) {
      this.change({ log: log.filter((entry) => now - entry.at <= LOG_MS) });
    }
    return this.view;
  }

  /**
   * The traces of the circuits' currents with `state`'s readings added. The
   * server's trends are too slow for a chafed wire's flicker.
   */
  private traced({ page }: SystemsState): SystemsView["currents"] {
    if (page?.system !== "power") return [];
    return page.currents.map((amps, i) =>
      [...(this.view.currents[i] ?? []), amps].slice(-CURRENT_SAMPLES),
    );
  }

  private change(part: Partial<SystemsView>): void {
    this.view = { ...this.view, ...part };
  }
}
