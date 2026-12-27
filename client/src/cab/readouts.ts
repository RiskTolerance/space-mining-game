import type { Situation } from "../game/session";
import type { Target } from "../game/targeting";
import type { WayRound } from "../game/way-round";
import { keyLabel } from "../input/key-map";
import type { CrazeState } from "../net/protocol/CrazeState";
import type { CutterState } from "../net/protocol/CutterState";
import type { Regime } from "../net/protocol/Regime";
import type { TugSystem } from "../net/protocol/TugSystem";
import { formatIce } from "../game/harvest";
import { CRAZE_SHORT, mustMoveRound, REGIME } from "../ui/cutting";
import type { Approach } from "./approach";
import type { CabData } from "./cab-data";
import type { Level } from "./warnings";

/** How a readout is coloured: `accent` is in progress, `nominal` within limits, `caution` needs a hand. */
export type Tone = "ink" | "dim" | "accent" | "nominal" | "caution";

/** One number beside the crosshair, with its label over it and its limit or its meaning under it. */
export interface Readout {
  label: string;
  value: string;
  unit: string;
  foot: string;
  tone: Tone;
}

/** One stretch of the cut line, as a share of the whole line from 0 to 1. */
export interface KerfStretch {
  from: number;
  to: number;
  state: "cut" | "glazed" | "left";
  /** Of what's left: a crack cuts quickly, and a vein cuts like metal. */
  kind: "stone" | "crack" | "vein";
  /** A volatile pocket lies along the stretch: overdrive bursts it. */
  pocket: boolean;
}

/** What shows round the crosshair on the windscreen. */
export interface Readouts {
  left: Readout | null;
  right: Readout | null;
  /**
   * Where the berth's way in lies from the crosshair, m, and those numbers in
   * words, or what to turn toward the bay before they mean anything (`off` is null).
   */
  alignment: { off: { right: number; up: number } | null; lined: boolean; text: string } | null;
  kerf: { stretches: KerfStretch[]; at: number; text: string } | null;
  /** What crazing an ice face has come to, or that the scanned face can be crazed. */
  craze: { text: string; tone: Tone } | null;
  /** The worst warnings, at most `WARNING_ROWS`, and how many more there are. */
  warnings: { level: Level; text: string }[];
  more: number;
}

export const WARNING_ROWS = 2;
/** Within this of the way in, a tug is lined up with its berth, m. */
export const LINED_UP = 1.5;
/** Within this of the berth's own roll, a tug's roof is lined up with its berth, rad. */
export const ROOF_LINED_UP = (5 * Math.PI) / 180;

/**
 * What the player in `data.seat` needs in their line of sight. `upClose` is
 * the system whose repair panel fills their view: the panel says itself what's
 * wrong with that system.
 */
export function readoutsOf(data: CabData, upClose: TugSystem | null = null): Readouts {
  const { ship, tasks, seat } = data;
  const warnings = data.warnings.filter(({ system }) => !upClose || system !== upClose);
  const task = tasks[seat];
  const cut = task === "kerf" || task === "station";
  return {
    ...numbers(data),
    alignment: task === "docking" && data.approach ? alignment(data.approach) : null,
    kerf: cut && ship.cutting.mode === "kerf" ? kerfOf(data) : null,
    craze: crazeLine(data),
    warnings: warnings.slice(0, WARNING_ROWS).map(({ level, text }) => ({ level, text })),
    more: Math.max(warnings.length - WARNING_ROWS, 0),
  };
}

function numbers(data: CabData): Pick<Readouts, "left" | "right"> {
  const { s, ship, seat, tasks, approach } = data;
  const c = ship.cutting;
  switch (tasks[seat]) {
    case "berth":
      return { left: null, right: null };
    case "docking":
      return approach ? docking(approach, s.rules?.berthSpeed ?? 5) : { left: null, right: null };
    case "kerf":
      return {
        left: {
          label: "BEAM",
          ...power(c.firing ? c.power : 0),
          foot: c.blocked ? pausedWord(c) : REGIME_SHORT[c.regime],
          tone: c.blocked ? "caution" : regimeTone(c.regime),
        },
        right: standoff("SPOT", c.standoff, holdBand(c)),
      };
    case "craze": {
      const least = s.rules?.minLoose ?? 1;
      const enough = c.progress >= least;
      return {
        left: {
          label: "LOOSE",
          value: String(Math.floor(c.progress * 100)),
          unit: "%",
          foot: c.blocked
            ? pausedWord(c)
            : enough
              ? `${keyLabel("craze")} · DONE`
              : `NEEDS ${Math.round(least * 100)} %`,
          tone: c.blocked ? "caution" : enough ? "nominal" : "ink",
        },
        right: standoff("SPOT", c.standoff, holdBand(c)),
      };
    }
    case "station":
      return {
        left: speed(data),
        right:
          c.mode === "kerf" || c.mode === "crazing"
            ? standoff("SPOT", c.standoff, holdBand(c))
            : standoff("FACE", data.target?.distance ?? 0, s.scan?.band ?? [0, 0]),
      };
    case "blocks":
      if (!onScanned(data)) {
        return { left: seat === "pilot" ? speed(data) : elsewhere(data), right: target(data) };
      }
      return {
        left: seat === "pilot" ? speed(data) : offers(data),
        right: standoff("FACE", data.target!.distance, s.scan?.band ?? [0, 0]),
      };
    case "despin": {
      const move = mustMoveRound(c);
      return {
        left: {
          label: "SPIN",
          value: c.spin.toFixed(c.spin < 10 ? 2 : 1),
          unit: "rad/s",
          foot: `NEXT ${c.spinAfterPulse.toFixed(2)}`,
          tone: c.spinAfterPulse < c.spin - 1e-3 ? "nominal" : "caution",
        },
        right: {
          label: "BLOCK",
          ...distance(c.standoff),
          foot: move ? "MOVE ROUND" : c.auto ? "AUTO" : `AIM · ${keyLabel("fire").toUpperCase()}`,
          tone: move ? "caution" : "ink",
        },
      };
    }
    case "catch": {
      const near = ship.catch;
      const rules = s.rules;
      if (!near || !rules) return { left: speed(data), right: null };
      const slow = near.relativeSpeed <= rules.catchSpeed;
      const calm = near.tipSpeed <= rules.catchTipSpeed;
      return {
        left: {
          label: "DRIFT",
          value: near.relativeSpeed.toFixed(near.relativeSpeed < 10 ? 2 : 0),
          unit: "m/s",
          foot: `MAX ${rules.catchSpeed.toFixed(1)}`,
          tone: slow ? "nominal" : "caution",
        },
        right: {
          label: "TO DECK",
          ...distance(near.distance),
          foot: near.check === "ready" ? "CATCHING" : calm ? "BLOCK STEADY" : "TUMBLING",
          tone: near.check === "ready" ? "nominal" : calm ? "ink" : "caution",
        },
      };
    }
    case "flight":
    case "search":
      return { left: speed(data), right: target(data) };
  }
}

/** Whether the rock at the crosshair is the one of the tug's last scan. */
export function onScanned({ target: rock, s: { scan } }: CabData): boolean {
  return rock !== null && rock.asteroid.id === scan?.rock;
}

/**
 * How far off the scanned rock is while the crosshair is on another one, or on
 * none: the keys still pick from the scanned rock's face.
 */
function elsewhere({ s, ship, scanned }: CabData): Readout | null {
  if (!s.scan || !scanned) return null;
  const blocks = `KEYS ${keyLabel("block1")} TO ${keyLabel("block3")}`;
  const keys = s.scan.blocks.length > 0 ? blocks : CRAZE_SHORT[ship.cutting.crazeCheck ?? "ready"];
  const foot = inBeam(scanned, s) ? keys : "OUT OF REACH";
  return { label: "SCANNED", ...distance(scanned.distance), foot, tone: "ink" };
}

/** How many blocks the scanned face offers, or for shattered ice, how many faces its rock still has. */
function offers({ s: { scan }, ship, target: rock, round }: CabData): Readout | null {
  if (!scan) return null;
  const check = ship.cutting.crazeCheck;
  if (scan.blocks.length > 0 || !check) {
    const value = String(scan.blocks.length);
    return {
      label: "BLOCKS",
      value,
      unit: "",
      foot: `KEYS ${keyLabel("block1")} TO ${keyLabel("block3")}`,
      tone: "ink",
    };
  }
  const left = rock?.asteroid.id === scan.rock ? String(rock.asteroid.facesLeft) : "–";
  const tone = check === "ready" ? "nominal" : "ink";
  const foot = round ? roundShort(round) : CRAZE_SHORT[check];
  return { label: "ICE FACES", value: left, unit: "", foot, tone };
}

/** The way round a rock to ice that can be crazed, or the key that scans it from there. */
function roundShort({ way, degrees }: WayRound): string {
  return degrees > 0 ? `${degrees}° ${way.toUpperCase()}` : `${keyLabel("scan")} SCANS`;
}

/** What the crew should know of an ice face next to the crosshair's own numbers. */
function crazeLine(data: CabData): Readouts["craze"] {
  const { s, ship, tasks, seat } = data;
  const c = ship.cutting;
  const task = tasks[seat];
  const offered = task === "blocks" && onScanned(data);
  if (offered && s.scan?.blocks.length && c.crazeCheck === "ready") {
    return { text: `${keyLabel("craze")} CRAZES THE WHOLE FACE`, tone: "nominal" };
  }
  if (!c.craze || (task !== "craze" && task !== "station")) return null;
  const { water, bursts } = c.craze;
  if (task === "craze" && !c.auto && pocketNearBursting(c.craze)) {
    return { text: "GAS POCKET ABOUT TO BURST", tone: "caution" };
  }
  const parts = [
    task === "station" && `LOOSE ${Math.floor(c.progress * 100)} %`,
    water > 0 && `GIVES ${formatIce(water)}`,
    bursts > 0 && `${bursts} ${bursts === 1 ? "BURST" : "BURSTS"}`,
  ].filter(Boolean);
  if (parts.length === 0) return null;
  return { text: parts.join(" · "), tone: water > 0 ? "nominal" : "ink" };
}

/** A gas pocket this far on the way to bursting wants the beam off its cell. */
export const POCKET_HOT = 0.6;

/** Whether cell `index` of an 8 × 8 face, row by row, is set in `rows`, a byte a row. */
export function cellIn(rows: readonly number[], index: number): boolean {
  return (((rows[Math.floor(index / 8)] ?? 0) >> (index % 8)) & 1) === 1;
}

/** Whether the beam is about to burst the gas under its cell. A loose cell's pocket bursts like any other. */
function pocketNearBursting({ cell, heat, pockets, burstHeat }: CrazeState): boolean {
  const at = cell[0] * 8 + cell[1];
  return cellIn(pockets, at) && (heat[at] ?? 0) / burstHeat > POCKET_HOT;
}

/** Why the beam is off, in a word. A face that the other tug cracked never takes the beam again. */
export function pausedWord({ blocked }: CutterState): string {
  if (blocked === "cooling") return "COOLING";
  return blocked === "faceCracked" ? "CRACKED" : "PAUSED";
}

function docking(a: Approach, limit: number): Pick<Readouts, "left" | "right"> {
  const away = a.closing < -0.05;
  return {
    left: {
      label: away ? "OPENING" : "CLOSING",
      value: Math.abs(a.closing).toFixed(Math.abs(a.closing) < 20 ? 1 : 0),
      unit: "m/s",
      foot: `MAX ${limit.toFixed(1)}`,
      tone: a.closing > limit ? "caution" : "ink",
    },
    right: {
      label: "BERTH",
      ...distance(a.distance),
      foot: timeToGo(a.seconds),
      tone: "ink",
    },
  };
}

/** The tug's speed, against the flight computer's limit. */
function speed({ s, ship }: CabData): Readout {
  const v = s.ownShip?.velocity.length() ?? 0;
  return {
    label: "SPEED",
    value: v.toFixed(v < 10 ? 1 : 0),
    unit: "m/s",
    foot: ship.speedLimit === null ? "ASSIST OFF" : `MAX ${ship.speedLimit.toFixed(0)}`,
    tone: ship.speedLimit === null ? "caution" : "ink",
  };
}

/** Whether the beam reaches `rock` from here. A lidar scans a rock from much further out. */
export function inBeam(rock: Target, { rules }: Situation): boolean {
  return rock.distance <= (rules?.beamRange ?? 0);
}

/** The rock in sight and how long until the tug is there, or the way home when there's none. */
function target({ s, target: rock, approach }: CabData): Readout | null {
  if (rock) {
    if (rock.inRange) {
      return {
        label: "ROCK",
        ...distance(rock.distance),
        foot: !rock.inArc ? "TURN NOSE" : inBeam(rock, s) ? "IN REACH" : "CAN SCAN",
        tone: rock.inArc ? "nominal" : "ink",
      };
    }
    const to = rock.asteroid.position;
    const at = s.ownShip;
    let seconds: number | null = null;
    if (at) {
      const [x, y, z] = [to[0] - at.position.x, to[1] - at.position.y, to[2] - at.position.z];
      const v = (x * at.velocity.x + y * at.velocity.y + z * at.velocity.z) / Math.hypot(x, y, z);
      const left = rock.distance - rock.reach;
      if (v > 0.5) seconds = left / v;
    }
    return { label: "ROCK", ...distance(rock.distance), foot: timeToGo(seconds), tone: "ink" };
  }
  if (!approach) return null;
  return {
    label: "BAY",
    ...distance(approach.distance),
    foot: timeToGo(approach.seconds),
    tone: "ink",
  };
}

/**
 * Which way to move, and how many whole metres, from `metres` off the spot
 * into the band `lo` to `hi`; null inside the band. The windscreen, Main and
 * the status line all take the move from here, so they agree.
 */
export function moveInto(
  [lo, hi]: readonly [number, number],
  metres: number,
): { way: "back" | "close"; metres: string } | null {
  if (metres < lo) return { way: "back", metres: Math.max(lo - metres, 1).toFixed(0) };
  if (metres > hi) return { way: "close", metres: Math.max(metres - hi, 1).toFixed(0) };
  return null;
}

/** The distance to a face against the band the cut needs held. */
function standoff(label: string, metres: number, band: readonly [number, number]): Readout {
  const move = moveInto(band, metres);
  const [lo, hi] = band;
  return {
    label,
    ...distance(metres),
    foot: move
      ? `${move.way === "back" ? "BACK" : "CLOSE"} ${move.metres} m`
      : `HOLD ${lo.toFixed(0)}–${hi.toFixed(0)}`,
    tone: move ? "caution" : "nominal",
  };
}

/** Metal has to be held to the spot's focus, a narrower band than the material's own. */
export function holdBand(c: CutterState): [number, number] {
  const focal = c.focalBand[1] - c.focalBand[0];
  // Crazing spreads the beam over a cell, with no focus to hold.
  const tight = focal > 0 && focal < c.band[1] - c.band[0];
  return tight ? c.focalBand : c.band;
}

/** What a pilot does first about a nose or a view that lies across the way in, in two short lines. */
export const TURN_IN: Record<NonNullable<Approach["across"]>, readonly [string, string]> = {
  nose: ["POINT THE NOSE", "UP THE BAY"],
  view: ["LOOK", "UP THE BAY"],
};

function alignment({ right, up, across: astray }: Approach): Readouts["alignment"] {
  if (astray) return { off: null, lined: false, text: TURN_IN[astray].join(" ") };
  const across = Math.abs(right);
  const along = Math.abs(up);
  const metres = (m: number) => (m < 10 ? m.toFixed(1) : m.toFixed(0));
  const words = [
    across >= 0.5 && `${metres(across)} m ${right > 0 ? "RIGHT" : "LEFT"}`,
    along >= 0.5 && `${metres(along)} m ${up > 0 ? "UP" : "DOWN"}`,
  ].filter(Boolean);
  return {
    off: { right, up },
    lined: Math.hypot(right, up) <= LINED_UP,
    text: words.length > 0 ? words.join(" · ") : "LINED UP",
  };
}

/** The cut line as the scan planned it, or one plain line while this client lacks the scan. */
export function kerfOf({ s, ship }: Pick<CabData, "s" | "ship">): Readouts["kerf"] {
  const c = ship.cutting;
  const plan = c.block !== null && s.scan?.rock === c.target ? s.scan.blocks[c.block] : undefined;
  const text = `KERF ${Math.floor(c.progress * 100)} %`;
  const segments = plan?.segments ?? [{ length: 1, crack: false, grain: false, pocket: false }];
  const total = segments.reduce((sum, { length }) => sum + length, 0) || 1;
  const stretches: KerfStretch[] = [];
  let from = 0;
  segments.forEach((segment, i) => {
    const to = from + segment.length / total;
    const cut = !plan || i < c.segment[0];
    stretches.push({
      from,
      to,
      state: c.glazed.includes(i) ? "glazed" : cut && plan ? "cut" : "left",
      kind: segment.grain ? "vein" : segment.crack ? "crack" : "stone",
      pocket: segment.pocket,
    });
    from = to;
  });
  // The beam is in the current segment, however the segments' lengths and times differ.
  const now = plan ? stretches[c.segment[0]] : undefined;
  const at = now ? Math.min(Math.max(c.progress, now.from), now.to) : c.progress;
  return { stretches, at, text };
}

/** What the beam does to the face, short enough for the windscreen. */
const REGIME_SHORT: Record<Regime, string> = {
  off: "OFF",
  outOfRange: "OUT OF RANGE",
  soak: "TOO COLD",
  dross: "TOO WIDE",
  window: "IN WINDOW",
  glaze: "TOO HOT",
  spatter: "TOO HOT",
  steam: "TOO HOT",
};

function regimeTone(regime: Regime): Tone {
  const { tone } = REGIME[regime];
  return tone === "ok" ? "nominal" : tone === "caution" ? "caution" : "dim";
}

export function distance(metres: number): { value: string; unit: string } {
  if (metres >= 1000)
    return { value: (metres / 1000).toFixed(metres < 10_000 ? 2 : 1), unit: "km" };
  return { value: metres.toFixed(metres < 10 ? 1 : 0), unit: "m" };
}

function power(mw: number): { value: string; unit: string } {
  if (mw > 0 && mw < 1) return { value: (mw * 1000).toFixed(0), unit: "kW" };
  return { value: mw.toFixed(1), unit: "MW" };
}

/** "IN 32 s", or "IN 4 min" from three minutes up. Under a second changes nothing to act on. */
export function timeToGo(seconds: number | null): string {
  if (seconds === null || seconds > 3600) return "";
  if (seconds >= 180) return `IN ${Math.round(seconds / 60)} min`;
  return `IN ${Math.max(Math.round(seconds), 0)} s`;
}
