import { SETTLE_TIME } from "../game/deck";
import { held } from "../game/dock";
import { impactStrength } from "../game/impact";
import { JETS } from "../game/jets";
import { bingo } from "../game/propellant";
import { totalTonnes } from "../game/resources";
import type { EntityId } from "../net/protocol/EntityId";
import type { MiningEvent } from "../net/protocol/MiningEvent";
import type { Vec3 } from "../net/protocol/Vec3";
import type { Heard } from "./heard";
import { type Drive, LOOP_NAMES, type LoopName, loopOf } from "./loops";
import { PLACES } from "./pan";
import type { ShotName } from "./shots";

/** One sound to play once. */
export interface Cue {
  shot: ShotName;
  /** 0–1: how hard. */
  strength?: number;
  /** Where on the tug the sound comes from, in the tug's frame; the console if left out. */
  from?: Vec3;
}

export type Drives = Record<LoopName, Drive>;

/** Seconds cargo or propellant counts as still moving after the last change (a tick is 0.033). */
const STILL_MOVING = 0.3;
/** The beam has to be off this long before its contactor is heard again, s. */
const BEAM_REST = 0.5;
/** The sights have to be empty this long before a new rock is announced, s. */
const LOCK_REST = 2.5;
/** Seconds before the same warning sounds again. */
const WARN_REST = 30;
/** Creaks a second: in a still tug, and more for each full thrust's change of push in a second. */
const CREAK_STILL = 1 / 75;
const CREAK_LOADED = 0.09;

const SILENT = Object.fromEntries(LOOP_NAMES.map((n) => [n, { level: 0 }])) as Drives;

/**
 * Turns the tug's state and events into sounds: which cues to play now, and
 * how each lasting sound stands. No Web Audio here (see Mixer). Sounds come
 * from changes, so a seat, tug or connection that has just begun sets none
 * off.
 */
export class Ears {
  drives: Drives = SILENT;

  private last: Heard | null = null;
  private clock = 0;
  /** When each thing last happened, on `clock`. */
  private readonly at = new Map<string, number>();
  /** When each caught block will be down on the deck, on `clock`. */
  private landings: number[] = [];
  /** How hard the frame has lately been pushed about; makes it creak. */
  private strain = 0;

  constructor(private readonly random: () => number = Math.random) {}

  /** Listens to one frame `dt` seconds long. */
  listen(heard: Heard | null, events: readonly MiningEvent[], dt: number): Cue[] {
    this.clock += dt;
    const last = this.last?.ship.id === heard?.ship.id ? this.last : null;
    this.last = heard;
    if (!heard) {
      this.drives = SILENT;
      return [];
    }
    if (!last) {
      this.at.clear();
      this.strain = 0;
      this.landings = [];
    }
    const cues: Cue[] = [];
    if (last) this.changes(last, heard, cues);
    this.jetsAndDrive(last, heard, cues);
    this.creaks(last, heard, dt, cues);
    for (const event of events) this.event(event, heard.ship.id, cues);
    while (this.landings.length > 0 && this.landings[0]! <= this.clock) {
      this.landings.shift();
      cues.push({ shot: "blockDown", from: PLACES.deck });
    }

    // A new phase can empty a hold at a stroke: nothing is being unloaded then.
    if (last && last.phase === heard.phase) {
      const { cargo, propellant } = last.ship;
      if (totalTonnes(heard.ship.cargo) < totalTonnes(cargo) - 1e-6) this.mark("unload");
      if (heard.ship.propellant > propellant + 1e-6) this.mark("refuel");
      const aboard = heard.ship.stowed;
      if (last.ship.stowed.some(({ id }) => !aboard.some((b) => b.id === id)))
        cues.push({ shot: "blockOff", from: PLACES.deck });
    }
    const input = {
      ...heard,
      unloading: this.since("unload") < STILL_MOVING,
      refuelling: this.since("refuel") < STILL_MOVING,
    };
    this.drives = Object.fromEntries(
      LOOP_NAMES.map((name) => [name, loopOf(name).drive(input)]),
    ) as Drives;
    return cues;
  }

  private changes(last: Heard, now: Heard, cues: Cue[]): void {
    const was = last.ship;
    const ship = now.ship;
    const from = PLACES.berthClamps;
    if (was.dock !== ship.dock) {
      if (ship.dock === "berthing") cues.push({ shot: "berthCatch", from });
      if (ship.dock === "docked" && was.dock === "berthing")
        cues.push({ shot: "clampsClose", from });
      if (was.dock === "docked" && !held(ship.dock)) cues.push({ shot: "clampsOpen", from });
    }

    if (was.cutting.firing !== ship.cutting.firing) {
      // On a spinning rock the beam comes and goes once a turn; only a beam
      // that has rested is worth a sound.
      const shot = ship.cutting.firing ? "beamOn" : "beamOff";
      if (this.rested("beam", BEAM_REST)) cues.push({ shot, from: PLACES.cutter });
    }

    if (now.scan && now.scan !== last.scan && scanKey(now.scan) !== scanKey(last.scan)) {
      cues.push({ shot: "toneScan" });
    }
    if (now.lock) {
      if (!last.lock && this.since("lock") > LOCK_REST) cues.push({ shot: "toneLock" });
      this.mark("lock");
    }

    if (bingo(ship) && !bingo(was) && this.rested("bingo", WARN_REST)) {
      cues.push({ shot: "toneCaution" });
    }
    if (ship.propellant <= 0 && was.propellant > 0 && this.rested("dry", WARN_REST)) {
      cues.push({ shot: "toneWarning" });
    }
    if (now.phase === "departing" && last.phase === "onStation") cues.push({ shot: "toneRecall" });
  }

  private jetsAndDrive(last: Heard | null, { jets, throttle }: Heard, cues: Cue[]): void {
    if (last && throttle > 0.15 && last.throttle <= 0.15 && this.rested("drive", 1.5)) {
      cues.push({
        shot: "driveLight",
        strength: 0.5 + 0.5 * Math.min(throttle, 1),
        from: PLACES.drives,
      });
    }
    if (!jets) return;
    // One tick for each bank that opens, however many of its valves do.
    let bank = "";
    for (let i = 0; i < JETS.length; i++) {
      const jet = JETS[i]!;
      if (!jets.opened[i] || jet.bank === bank || !this.rested(jet.bank, 0.05)) continue;
      bank = jet.bank;
      cues.push({ shot: "jetValve", strength: 0.55 + 0.45 * jets.gas[i]!, from: jet.at });
    }
  }

  /** The frame creaks now and then, more when its load changes. */
  private creaks(
    last: Heard | null,
    { throttle, ship, rules }: Heard,
    dt: number,
    cues: Cue[],
  ): void {
    const load = totalTonnes(ship.cargo);
    const change = Math.abs(throttle - (last?.throttle ?? throttle));
    this.strain += change * (1 + load / rules.cargoCapacity);
    const rate = CREAK_STILL + CREAK_LOADED * Math.min(this.strain, 4);
    this.strain *= Math.exp(-dt / 2.5);
    if (this.random() > rate * dt || !this.rested("creak", 3)) return;
    const strength = 0.35 + 0.65 * Math.min(this.strain, 1) * this.random();
    const from: Vec3 = [this.random() * 10 - 6, 0, this.random() * 16 - 7];
    cues.push({ shot: "creak", strength, from });
  }

  private event(event: MiningEvent, own: EntityId, cues: Cue[]): void {
    if (!("ship" in event) || event.ship !== own) return;
    switch (event.kind) {
      case "segmentCut":
        cues.push({ shot: "cutThrough", from: PLACES.cutter });
        break;
      case "glazed":
      case "outOfReach":
        cues.push({ shot: "toneCaution" });
        break;
      case "blockFreed":
        cues.push({ shot: "toneFree" });
        break;
      case "despun":
        cues.push({ shot: "toneCalm" });
        break;
      case "caught":
        cues.push({ shot: "toneCatch" });
        this.landings.push(this.clock + SETTLE_TIME);
        break;
      case "impact":
        cues.push({ ...blow(impactStrength(event)), from: event.hull });
        break;
    }
  }

  private mark(name: string): void {
    this.at.set(name, this.clock);
  }

  /** Seconds since `name` last happened. */
  private since(name: string): number {
    return this.clock - (this.at.get(name) ?? -Infinity);
  }

  /** Whether `name` hasn't happened for `seconds`; it has now. */
  private rested(name: string, seconds: number): boolean {
    const rested = this.since(name) >= seconds;
    this.mark(name);
    return rested;
  }
}

/** Which sound a blow makes: a knock, a hit or a crash, each louder as it nears the next. */
function blow(strength: number): Cue {
  const within = (low: number, high: number) =>
    0.45 + 0.55 * Math.min((strength - low) / (high - low), 1);
  if (strength < 0.35) return { shot: "knock", strength: within(0, 0.35) };
  if (strength < 0.7) return { shot: "hit", strength: within(0.35, 0.7) };
  return { shot: "crash", strength: within(0.7, 1) };
}

/** Tells one scan from another; the server sends the same scan again on a resync. */
function scanKey(scan: Heard["scan"]): string {
  return scan ? `${scan.rock}:${scan.blocks.map((b) => b.tonnes.toFixed(3)).join()}` : "";
}
