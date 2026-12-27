import { Quaternion, Vector3 } from "three";

import type { DronePhase } from "../net/protocol/DronePhase";
import type { EntityId } from "../net/protocol/EntityId";
import type { HarvestDrone } from "../net/protocol/HarvestDrone";
import type { HarvestForecast } from "../net/protocol/HarvestForecast";
import type { HarvestLimit } from "../net/protocol/HarvestLimit";
import type { HarvestSite } from "../net/protocol/HarvestSite";
import type { HarvestState } from "../net/protocol/HarvestState";
import { type FieldRock, rockTurn } from "./field";

/**
 * The Meridian's harvest as the crew reads it: every cracked ice face, and
 * which drone is where. The panels, the markers and the cab's screens all
 * read this one record (`HudState.harvest`). Amounts are in tonnes.
 */
export interface HarvestView {
  /** What holds the harvest back; "off" while there's no water line. */
  limit: HarvestLimit;
  /** The most water the refinery makes in a day. */
  refineryRate: number;
  /** In the order the faces were cracked. A worked-out face stays on the list. */
  faces: readonly FaceView[];
  /** Every drone, by number. */
  drones: readonly DroneView[];
  /**
   * If the crew waits: days until the drones have claimed the last loose ice
   * and stop. Null if there's enough to last to the close of the burn window,
   * or while the server's forecast is older than the newest face.
   */
  dry: number | null;
}

export interface FaceView {
  /** From 1: the face is F1, F2 and so on wherever the crew sees it. */
  number: number;
  rock: EntityId;
  /** Share of the face that came loose, 0–1, and which cells: a byte a row, the lowest bit leftmost. */
  loose: number;
  cells: readonly number[];
  /** What the face held when it was cracked. */
  water: number;
  /** Still lying on the face. */
  left: number;
  /** Handed over at the intake so far. */
  delivered: number;
  /** From the intake, m. */
  distance: number;
  /** The drones on this face's trip, by number. */
  drones: readonly number[];
  /** As `HarvestView.dry`, for this face alone. */
  dry: number | null;
}

export interface DroneView {
  /** From 1, as painted on the hull: H01 and on. */
  number: number;
  phase: DronePhase;
  /** The face of the drone's trip, by number. */
  face: number | null;
  /** In the bag now. */
  load: number;
  /** How far through its phase the drone is, 0–1; 0 for one that isn't timed. */
  progress: number;
}

/** How far through its phase `drone` is at server tick `tick`, 0–1. The clock was read at `given`. */
export function phaseProgress(
  drone: HarvestDrone,
  given: number,
  tick: number,
  tickSeconds: number,
): number {
  if (drone.takes <= 0) return 0;
  const left = drone.left - (tick - given) * tickSeconds;
  return Math.min(Math.max(1 - left / drone.takes, 0), 1);
}

/**
 * The ice still lying on each face at server tick `tick`, t. A drone claims
 * its load as it sets out, but scoops it up only at the face.
 */
export function iceLeft(state: HarvestState, tick: number, tickSeconds: number): number[] {
  const left = state.sites.map((site) => site.unclaimed);
  for (const drone of state.drones) {
    if (drone.site === null || left[drone.site] === undefined) continue;
    if (drone.phase === "outbound") left[drone.site]! += drone.load;
    else if (drone.phase === "loading") {
      left[drone.site]! += drone.load * (1 - phaseProgress(drone, state.tick, tick, tickSeconds));
    }
  }
  return left;
}

/** The harvest at server tick `tick`, with how it would fare if the crew waited. */
export function harvestView(
  state: HarvestState,
  forecast: HarvestForecast | null,
  tick: number,
  tickSeconds: number,
): HarvestView {
  const left = iceLeft(state, tick, tickSeconds);
  const onTrip = ["outbound", "loading", "inbound", "holding"];
  const current = forecast?.facesDry.length === state.sites.length ? forecast : null;
  return {
    dry: current?.dry ?? null,
    limit: state.limit,
    refineryRate: state.refineryRate,
    faces: state.sites.map((site, i) => ({
      number: i + 1,
      rock: site.rock,
      loose: site.loose,
      cells: site.cells,
      water: site.water,
      left: left[i]!,
      delivered: site.delivered,
      distance: site.distance,
      drones: state.drones.flatMap((d, n) =>
        d.site === i && onTrip.includes(d.phase) ? [n + 1] : [],
      ),
      dry: current?.facesDry[i] ?? null,
    })),
    drones: state.drones.map((d, i) => {
      const progress = phaseProgress(d, state.tick, tick, tickSeconds);
      const aboard = { outbound: 0, loading: progress, inbound: 1, holding: 1 };
      return {
        number: i + 1,
        phase: d.phase,
        face: d.site === null ? null : d.site + 1,
        load: d.phase in aboard ? d.load * aboard[d.phase as keyof typeof aboard] : 0,
        progress,
      };
    }),
  };
}

/** The faces with ice still on them, and how much there is in all. */
export function looseIce(view: HarvestView): { faces: readonly FaceView[]; total: number } {
  const faces = view.faces.filter((f) => f.left >= 0.5);
  return { faces, total: faces.reduce((sum, f) => sum + f.left, 0) };
}

/** Whether every drone waits in its cell for ice to be cracked. */
export function dronesIdle(view: HarvestView): boolean {
  return looseIce(view).faces.length === 0 && view.drones.every((d) => d.phase === "idle");
}

/** Ice in kilotonnes from a thousand tonnes up: faces hold thousands. */
export function formatIce(t: number): string {
  return t >= 999.5 ? `${(t / 1000).toFixed(1)} kt` : `${t.toFixed(0)} t`;
}

/** What the drones are up to, in a few words. */
export function fleetSummary(view: HarvestView): string {
  const count = (...phases: DronePhase[]) =>
    view.drones.filter((d) => phases.includes(d.phase)).length;
  const parts = [
    [count("outbound"), "flying out"],
    [count("loading"), "loading"],
    [count("inbound"), "flying home"],
    [count("holding", "unloading"), "at the intake"],
  ] as const;
  const busy = parts.filter(([n]) => n > 0).map(([n, what]) => `${n} ${what}`);
  return busy.length > 0 ? busy.join(" · ") : "all in their cells";
}

/** A drone as its hull has it: H01 and on. */
export function droneName(number: number): string {
  return `H${String(number).padStart(2, "0")}`;
}

/** Where the middle of a cracked face is (world) at server tick `tick`. */
export function facePoint(
  site: Pick<HarvestSite, "at">,
  rock: FieldRock,
  tick: number,
  tickSeconds: number,
  out = new Vector3(),
): Vector3 {
  return out
    .fromArray(site.at)
    .applyQuaternion(rockTurn(rock, tick, tickSeconds, _turn))
    .add(_centre.fromArray(rock.state.position));
}

const _turn = new Quaternion();
const _centre = new Vector3();
