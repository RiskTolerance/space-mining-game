import type { SystemAction } from "../net/protocol/SystemAction";
import type { SystemsState } from "../net/protocol/SystemsState";
import type { SystemStatus } from "../net/protocol/SystemStatus";
import { SYSTEMS } from "../ui/systems/words";
import type { Cue } from "./ears";
import type { Heard } from "./heard";
import { PLACES } from "./pan";
import type { ShotName } from "./shots";

/** How bad each status is; nothing under a caution makes a sound. */
const LEVEL: Record<SystemStatus, number> = {
  nominal: 0,
  advisory: 0,
  caution: 1,
  warning: 2,
  failed: 3,
};
/** Each level's alarm, and how long until the alarm sounds again if nobody looks, s. */
const ALARMS: readonly { shot: ShotName; again: number }[] = [
  { shot: "toneCaution", again: Infinity },
  { shot: "toneCaution", again: 40 },
  { shot: "toneWarning", again: 12 },
  { shot: "toneFailure", again: 20 },
];
/** Alarms leave each other this long, s, unless the next one is worse. */
const ALARM_GAP = 1.6;
/** A light has to stay lower this long, s, before its rise is news again: gauges hover at their limits. */
const SETTLED = 10;
/** Probe readings under this are silence. */
const FAINTEST = 0.03;
/**
 * The hiss's strength is the reading to this power. A reading doubles from one
 * panel to the next, and the far ones would otherwise drown in the cab's air.
 */
const HISS_CURVE = 0.7;

interface Alarm {
  /** The worst the light has been, until it has settled lower. */
  level: number;
  /** When the light last stood at that level. */
  at: number;
  /** When to sound the alarm next; never again once someone has looked. */
  due: number;
}

/**
 * Turns the tug's own systems into sounds: alarms, the switches and valves
 * the crew throw, breakers that trip, and the hull probe. An alarm repeats
 * until someone aboard opens that system's panel, and after that only a turn
 * for the worse sounds it again.
 */
export class UpkeepEars {
  private alarms: Alarm[] | null = null;
  private lastAlarm = { at: -Infinity, level: 0 };
  /** The last entry of the crew's log that has been heard. */
  private entry = -1;
  /** When the window's carousel began to turn, while it's turning. */
  private turning: number | null = null;

  /** Forgets the tug: the player is aboard another one, or none. */
  reset(): void {
    this.alarms = null;
    this.lastAlarm = { at: -Infinity, level: 0 };
    this.turning = null;
  }

  /** Listens to one frame at `clock` seconds; `last` is the frame before it in the same tug. */
  listen(last: Heard | null, now: Heard, clock: number): Cue[] {
    const cues: Cue[] = [];
    const { systems, log, probes } = now;
    if (systems) this.sound(systems, now.ship.dock === "docked", clock, cues);

    for (const { id, ship, event } of log) {
      if (id <= this.entry) continue;
      this.entry = id;
      if (!last || ship !== now.ship.id) continue;
      if (event.kind === "tripped") {
        const strength = event.circuit === null ? 1 : 0.7;
        cues.push({ shot: "breakerTrip", strength, from: PLACES.breakers });
      } else if (event.kind === "acted") {
        const cue = worked(event.action);
        if (cue) cues.push(cue);
        if (event.action.kind === "indexSlide") this.turning = clock;
      }
    }
    if (this.turning !== null && clock - this.turning > 1 && !windowBusy(systems)) {
      this.turning = null;
      cues.push({ shot: "slideIn", from: PLACES.cutter });
    }

    const reading = probes.at(-1);
    if (last && reading && reading !== last.probes.at(-1) && probes !== last.probes) {
      cues.push({ shot: "probeTouch" });
      if (reading.signal > FAINTEST) {
        cues.push({ shot: "probeHiss", strength: reading.signal ** HISS_CURVE });
      }
    }
    return cues;
  }

  /** Sounds the worst alarm that's due; the lights and the panel tell the rest. */
  private sound(systems: SystemsState, docked: boolean, clock: number, cues: Cue[]): void {
    if (!this.alarms) {
      // What was wrong before the player came aboard waits its turn.
      this.alarms = systems.lights.map((light) => {
        const level = LEVEL[light];
        return { level, at: clock, due: clock + ALARMS[level]!.again };
      });
    }
    let worst = 0;
    const due: Alarm[] = [];
    for (const [i, light] of systems.lights.entries()) {
      const alarm = this.alarms[i]!;
      const level = LEVEL[light];
      const worse = level > alarm.level;
      if (worse) {
        alarm.level = level;
        alarm.due = clock;
      } else if (clock - alarm.at > SETTLED) {
        alarm.level = level;
        if (alarm.due < Infinity) alarm.due = clock + ALARMS[level]!.again;
      }
      if (level === alarm.level) alarm.at = clock;
      // At the Meridian the bay is dealing with it.
      const looked = docked || systems.panels.some((use) => use.system === SYSTEMS[i]);
      if (looked && !worse) alarm.due = Infinity;
      if (level === 0 || level !== alarm.level || clock < alarm.due) continue;
      due.push(alarm);
      worst = Math.max(worst, level);
    }
    const { at, level } = this.lastAlarm;
    if (worst === 0 || (clock - at < ALARM_GAP && worst <= level)) return;
    this.lastAlarm = { at: clock, level: worst };
    cues.push({ shot: ALARMS[worst]!.shot });
    for (const alarm of due) alarm.due = clock + ALARMS[alarm.level]!.again;
  }
}

/** What a switch, valve or tool sounds like as someone aboard works it. */
function worked(action: SystemAction): Cue | null {
  switch (action.kind) {
    case "setMain":
      return { shot: "breaker", strength: action.closed ? 1 : 0.7, from: PLACES.breakers };
    case "setBus":
      return { shot: "breaker", strength: 0.9, from: PLACES.breakers };
    case "setBreaker":
      return { shot: "breaker", strength: action.closed ? 0.7 : 0.45, from: PLACES.breakers };
    case "reroute":
    case "setJet":
      return { shot: "breaker", strength: 0.45, from: PLACES.breakers };
    case "setPanel":
      return { shot: "valve", strength: action.open ? 0.7 : 1, from: PLACES.radiators };
    case "setVent":
      return { shot: "valve", strength: 0.8, from: PLACES.tanks };
    case "setPump":
      return { shot: "pumpOver", from: PLACES.pumps };
    case "setHatch": {
      const from = action.hatch === 0 ? PLACES.cockpitHatch : PLACES.tunnelHatch;
      return { shot: "hatch", strength: action.open ? 0.55 : 1, from };
    }
    case "purge":
      return { shot: "purge", from: PLACES.cutter };
    case "indexSlide":
      return { shot: "slideTurn", from: PLACES.cutter };
    default:
      return null; // the beam's warmth and a patch pressed on by hand make no noise
  }
}

/** A purge, a warm-off or a slide change is under way. */
function windowBusy(systems: SystemsState | null): boolean {
  return systems?.alerts.some((alert) => alert.symptom === "windowWork") ?? false;
}
