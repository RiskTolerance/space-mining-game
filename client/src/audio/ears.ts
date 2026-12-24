import { SETTLE_TIME } from "../game/deck";
import { held } from "../game/dock";
import { impactStrength } from "../game/impact";
import { JETS } from "../game/jets";
import { bingo } from "../game/propellant";
import { totalTonnes } from "../game/resources";
import type { CampaignState } from "../net/protocol/CampaignState";
import type { CrazeState } from "../net/protocol/CrazeState";
import type { EntityId } from "../net/protocol/EntityId";
import type { MiningEvent } from "../net/protocol/MiningEvent";
import type { PlayerId } from "../net/protocol/PlayerId";
import type { Vec3 } from "../net/protocol/Vec3";
import type { Heard } from "./heard";
import { type Drive, LOOP_NAMES, type LoopName, loopOf } from "./loops";
import { PLACES } from "./pan";
import type { ShotName } from "./shots";
import { UpkeepEars } from "./upkeep-ears";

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
/** From the tone for an agreed wait to the tug shutting down, s. */
const SHUT_DOWN = 0.45;
/** From an agreed wait to the tug waking, s: as the skipped-time screen fades (`--animate-skip`, style.css). */
const WAKE = 2.8;
/** From the tone for the vote to leave, or the tug waking, to the call for all hands, s. */
const ALL_HANDS = 1;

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
  /** Sounds still to come, and when, on `clock`. */
  private coming: { at: number; cue: Cue }[] = [];
  /** When the last agreed wait has been shown, on `clock`. */
  private awake = -Infinity;
  /** How hard the frame has lately been pushed about; makes it creak. */
  private strain = 0;
  private readonly upkeep = new UpkeepEars();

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
      this.coming = [];
      this.awake = -Infinity;
      this.upkeep.reset();
    }
    const cues: Cue[] = [];
    if (last) this.changes(last, heard, cues);
    this.jetsAndDrive(last, heard, cues);
    this.creaks(last, heard, dt, cues);
    cues.push(...this.upkeep.listen(last, heard, this.clock));
    for (const event of events) this.event(event, heard.ship.id, cues);
    if (last) this.mission(last, heard, cues);
    for (const { at, cue } of this.coming) if (at <= this.clock) cues.push(cue);
    this.coming = this.coming.filter(({ at }) => at > this.clock);

    // A new phase or a wait empties holds and fills tanks at a stroke: nothing
    // is being unloaded or pumped then.
    if (last && last.mission?.phase === heard.mission?.phase && !waited(last, heard)) {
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
      waiting: this.clock < this.awake,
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

    // Ice coming loose under the tug's own beam throws vapour at the hull.
    const [before, face] = [was.cutting.craze, ship.cutting.craze];
    const fresh = before && face ? looseCells(face) - looseCells(before) : 0;
    if (fresh > 0) {
      cues.push({
        shot: "iceCrack",
        strength: Math.min(0.4 + 0.2 * fresh, 1),
        from: PLACES.cutter,
      });
    }

    // A drone landing on the Meridian's intake is felt through her clamps.
    // After a wait the drones are simply somewhere else.
    if (
      was.dock === "docked" &&
      ship.dock === "docked" &&
      !waited(last, now) &&
      droneLanded(last, now)
    ) {
      cues.push({ shot: "droneLands", from });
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
  }

  /** The departure board, and what the crew settles there. */
  private mission(last: Heard, now: Heard, cues: Cue[]): void {
    const [was, is] = [last.mission, now.mission];
    if (!was || !is) return;
    if (waited(last, now)) {
      cues.push({ shot: "toneCarried" });
      this.awake = this.clock + WAKE;
      this.later(SHUT_DOWN, { shot: "powerDown" });
      this.later(WAKE, { shot: "powerUp" });
    }
    if (is.phase === "departing" && was.phase === "onStation") {
      const voted = is.departure?.reason === "voted";
      if (voted) cues.push({ shot: "toneCarried" });
      // A wait that ran to the window's close burns at once: the crew wakes to it.
      const waking = Math.max(this.awake - this.clock, 0);
      this.later(waking + (voted || waking > 0 ? ALL_HANDS : 0), { shot: "toneRecall" });
    }
    if (is.phase === "onStation" && was.phase === "shop") cues.push({ shot: "toneStop" });
    if (last.campaign && now.campaign && owned(now.campaign) > owned(last.campaign)) {
      cues.push({ shot: "toneBought" });
    }
    // The vote that settles things is never on the board: it's carried at once.
    const cast = (before: readonly PlayerId[], after: readonly PlayerId[]) =>
      after.some((id) => !before.includes(id));
    if (
      cast(was.board.waitVotes, is.board.waitVotes) ||
      cast(was.board.leaveVotes, is.board.leaveVotes)
    ) {
      cues.push({ shot: "toneVote" });
    }
  }

  private later(seconds: number, cue: Cue): void {
    this.coming.push({ at: this.clock + seconds, cue });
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
  private creaks(last: Heard | null, now: Heard, dt: number, cues: Cue[]): void {
    const load = totalTonnes(now.ship.cargo);
    const change = last ? Math.abs(push(now) - push(last)) : 0;
    this.strain += change * (1 + load / now.rules.cargoCapacity);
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
      case "faceCracked":
        cues.push({ shot: "faceCrack", from: PLACES.cutter }, { shot: "toneFree" });
        break;
      case "despun":
        cues.push({ shot: "toneCalm" });
        break;
      case "caught":
        cues.push({ shot: "toneCatch" });
        this.later(SETTLE_TIME, { shot: "blockDown", from: PLACES.deck });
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

/** How many cells of a face being crazed are loose. */
function looseCells({ loose }: CrazeState): number {
  let cells = 0;
  for (const row of loose) for (let bits = row; bits; bits &= bits - 1) cells++;
  return cells;
}

/** Whether a drone took a saddle at the Meridian's intake between two frames. */
function droneLanded(last: Heard, now: Heard): boolean {
  if (last.harvest === now.harvest || !last.harvest || !now.harvest) return false;
  const before = last.harvest.drones;
  return now.harvest.drones.some(
    ({ phase }, i) => phase === "unloading" && before[i]?.phase !== "unloading",
  );
}

/** Whether an agreed wait went by between two frames. */
function waited(last: Heard, now: Heard): boolean {
  const tick = now.mission?.lastWait?.tick;
  return tick !== undefined && tick !== last.mission?.lastWait?.tick;
}

/** How many upgrades the expedition has bought. */
function owned({ upgrades }: CampaignState): number {
  return upgrades.filter((u) => u.boughtBy !== null).length;
}

/** How hard the tug is being pushed: by its own drives, or by the Meridian's while the tug is docked. */
function push({ throttle, ship, meridianDrive }: Heard): number {
  return throttle + (ship.dock === "docked" ? Math.max(meridianDrive - 1, 0) : 0);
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
