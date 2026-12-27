import { Vector3 } from "three";

import { held } from "../game/dock";
import { bingo } from "../game/propellant";
import { formatTonnes, RESOURCE_INFO } from "../game/resources";
import type { Situation } from "../game/session";
import type { Blocked } from "../net/protocol/Blocked";
import type { TugSystem } from "../net/protocol/TugSystem";
import { SYSTEMS, systemWarnings } from "../ui/systems/words";

/** `caution` asks a crew to act soon, and `warning` to act now. */
export type Level = "caution" | "warning";

/** Something the crew has to act on, shown to both seats by the crosshair and on the strip of lamps. */
export interface Warning {
  /** Names the warning, so a list holds each one once. */
  id: string;
  level: Level;
  /** What's wrong, in capitals and a few words: the windscreen has room for about 26 letters. */
  text: string;
  /** The system whose lamp the warning lights; the MASTER lamp lights for every warning. */
  system?: TugSystem;
}

/** Reads the warnings one feature raises off this frame's `Situation`. */
export type WarningSource = (s: Situation) => readonly Warning[];

/**
 * Where the cab's warnings come from. To add a feature's warnings, add its
 * source here: the windscreen, the lamps and the Main screens show them.
 */
export const WARNING_SOURCES: WarningSource[] = [propellant, berthing, systemTrouble, beam, hold];

/** How a lamp is lit: for a warning, or with a `note` that needs nobody's hand. */
export type LampLevel = Level | "note";

/**
 * Lamps lit for something other than a warning, such as a system that's
 * working round a fault. To light one, add its source here; the worst level
 * of a lamp's sources shows.
 */
export type LampSource = (s: Situation) => Partial<Record<TugSystem, LampLevel>>;
export const LAMP_SOURCES: LampSource[] = [systemLights];

/** Every warning in force, the worst first, then in the order of the sources. */
export function warningsOf(s: Situation, sources = WARNING_SOURCES): Warning[] {
  const all = new Map<string, Warning>();
  for (const source of sources) {
    for (const warning of source(s)) if (!all.has(warning.id)) all.set(warning.id, warning);
  }
  const rank = ({ level }: Warning) => (level === "warning" ? 0 : 1);
  return [...all.values()].sort((a, b) => rank(a) - rank(b));
}

export type Lamps = Record<TugSystem | "master", LampLevel | null>;

const RANK: Record<LampLevel, number> = { note: 1, caution: 2, warning: 3 };

/** How each lamp of the strip is lit. */
export function lampsOf(s: Situation, warnings: readonly Warning[], sources = LAMP_SOURCES): Lamps {
  const lamps: Lamps = {
    optics: null,
    thermal: null,
    power: null,
    hull: null,
    jets: null,
    master: null,
  };
  const light = (lamp: keyof Lamps, level: LampLevel) => {
    const lit = lamps[lamp];
    if (lit === null || RANK[level] > RANK[lit]) lamps[lamp] = level;
  };
  for (const { system, level } of warnings) {
    light("master", level);
    if (system) light(system, level);
  }
  for (const source of sources) {
    for (const [system, level] of Object.entries(source(s))) light(system as TugSystem, level);
  }
  return lamps;
}

function propellant({ myShip }: Situation): Warning[] {
  if (!myShip || held(myShip.dock)) return [];
  if (myShip.propellant <= 0) {
    return [{ id: "tanks", level: "warning", text: "TANKS DRY · COLD GAS ONLY" }];
  }
  if (!bingo(myShip)) return [];
  const home = myShip.propellantHome;
  return myShip.propellant < home
    ? [{ id: "tanks", level: "warning", text: "TOO LITTLE PROP TO GET HOME" }]
    : [{ id: "tanks", level: "caution", text: `BINGO PROP · HOME IS ${formatTonnes(home)} t` }];
}

/** A berth further than this has nothing to say about speed yet, m. */
const BERTH_NEAR = 45;

/** The berth lets a tug that comes in too fast go past, into the bay's back wall. */
function berthing({ myShip, ownShip, mothership, rules, flying }: Situation): Warning[] {
  const berth = myShip && rules?.berths[myShip.tug];
  if (!flying || !ownShip || !mothership || !berth || !rules) return [];
  const way = _way.fromArray(berth).applyQuaternion(mothership.orientation);
  way.add(mothership.position).sub(ownShip.position);
  if (way.length() > BERTH_NEAR) return [];
  const closing = _speed.subVectors(ownShip.velocity, mothership.velocity).dot(way.normalize());
  return closing > rules.berthSpeed
    ? [{ id: "berth", level: "warning", text: `TOO FAST · BERTH TAKES ${rules.berthSpeed} m/s` }]
    : [];
}

/** What the crew should mend: the server's alerts, as the systems panel lists them. */
function systemTrouble({ systems }: Situation): Warning[] {
  return systemWarnings(systems).map(({ system, severity, text }) => ({
    id: `${system} ${text}`,
    level: severity,
    text: text.toUpperCase(),
    system,
  }));
}

function systemLights({ systems }: Situation): Partial<Record<TugSystem, LampLevel>> {
  const lamps: Partial<Record<TugSystem, LampLevel>> = {};
  systems?.lights.forEach((status, i) => {
    if (status === "nominal") return;
    const level = { advisory: "note", caution: "caution", warning: "warning", failed: "warning" };
    lamps[SYSTEMS[i]!] = level[status] as LampLevel;
  });
  return lamps;
}

const BEAM_BLOCKED: Record<Blocked, string> = {
  faceTurnedAway: "BEAM PAUSED · FACE AWAY",
  outOfRange: "BEAM PAUSED · CLOSE IN",
  outOfArc: "BEAM PAUSED · TURN NOSE",
  rockSpent: "ROCK SPENT · STOP CUT",
  faceCracked: "FACE CRACKED · STOP CUT",
  unsteady: "BEAM PAUSED · BOOSTING",
  cooling: "HEAT SINK HOT · BEAM WAITS",
  offTarget: "NO SHOT · AIM AT THE BLOCK",
};

function beam({ myShip }: Situation): Warning[] {
  const c = myShip?.cutting;
  if (!c || c.mode === "idle" || !c.blocked) return [];
  return [{ id: "beam", level: "caution", text: BEAM_BLOCKED[c.blocked] }];
}

function hold({ myShip, flying, hauling, frame }: Situation): Warning[] {
  if (!flying || !myShip) return [];
  if (hauling && myShip.dock === "out") {
    return [{ id: "hold", level: "caution", text: "HOLD FULL · TAKE IT HOME" }];
  }
  const block = myShip.catch;
  if (block?.check !== "noRoom" || block.distance > 40) return [];
  const resource = frame?.blocks.find((b) => b.id === block.block)?.resource;
  const what = resource ? RESOURCE_INFO[resource].short.toUpperCase() : "THE";
  return [{ id: "hold", level: "caution", text: `NO ROOM FOR ${what} BLOCK` }];
}

const _way = new Vector3();
const _speed = new Vector3();
