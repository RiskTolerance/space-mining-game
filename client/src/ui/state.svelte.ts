import type { Target } from "../game/targeting";
import type { FrameStats } from "../render/frame-timer";
import type { ConnectionStatus } from "../net/connection";
import type { MissionState } from "../net/protocol/MissionState";
import type { PlayerId } from "../net/protocol/PlayerId";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { Rules } from "../net/protocol/Rules";
import type { ScanState } from "../net/protocol/ScanState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";
import { loadSettings, saveSettings, type Settings } from "./settings";

// The protocol types the components read, so they import game state from
// here and nowhere in net/.
export type { MissionPhase } from "../net/protocol/MissionPhase";
export type { Blocked } from "../net/protocol/Blocked";
export type { CatchState } from "../net/protocol/CatchState";
export type { CatchCheck } from "../net/protocol/CatchCheck";
export type { BlockPlanState } from "../net/protocol/BlockPlanState";
export type { SegmentState } from "../net/protocol/SegmentState";
export type { CutterState } from "../net/protocol/CutterState";
export type { DockPhase } from "../net/protocol/DockPhase";
export type { Regime } from "../net/protocol/Regime";
export type { MissionState, PlayerId, PlayerState, Rules, ScanState, Seat, ShipState };

/**
 * The bridge between the game loop and the Svelte UI.
 *
 * The game stays imperative: each frame, `main.ts` builds plain snapshots of
 * what the UI needs and assigns them here. Components only read from `Ui`,
 * so they never touch three.js, the network or the snapshot buffer, and the
 * game never touches the DOM. Fields are `$state.raw`: they're replaced
 * wholesale rather than mutated, which keeps updates cheap (no deep proxies).
 *
 * `settings` runs the other way: the settings panel changes it (through a
 * callback from `App`) and the game reads it each frame.
 */
export class Ui {
  /** Game state for the panels. Refreshed ~10 times a second so numbers are readable. */
  hud = $state.raw<HudState>(EMPTY_HUD);
  /** Screen-space markers over the 3D view. Refreshed every frame. */
  markers = $state.raw<MarkerView>(NO_MARKERS);
  showDebug = $state(false);
  showSettings = $state(false);
  /** Whether the mouse is captured for looking around (a click on the view takes it). */
  pointerLocked = $state(false);
  settings = $state.raw<Settings>(loadSettings());

  /** Applies a change and saves it, so it survives a reload. */
  updateSettings(change: Partial<Settings>): void {
    this.settings = { ...this.settings, ...change };
    saveSettings(this.settings);
  }
}

export interface Size {
  width: number;
  height: number;
}

export interface HudState {
  status: ConnectionStatus;
  /** The server turned us away because the crew is full. */
  full: boolean;
  /** The server speaks a different protocol version, so we can't play. */
  mismatch: { server: number; client: number } | null;
  rules: Rules | null;
  playerId: PlayerId | null;
  players: readonly PlayerState[];
  /** Both tugs, crewed or not. */
  ships: readonly ShipState[];
  mission: MissionState | null;
  /** Speed of the tug we're aboard, m/s. */
  speed: number;
  target: Target | null;
  /** The seat the local player sits in, if aboard. */
  seat: Seat | null;
  /** Our tug's last scan. */
  scan: ScanState | null;
  /** Metres from our tug to the delivery zone's edge (0 inside). */
  dockDistance: number | null;
  /** The 3D view as rendered, and the screen's own resolution, in device pixels. */
  renderSize: Size;
  nativeSize: Size;
  debug: {
    rttMs: number | null;
    tick: number | null;
    frame: FrameStats;
    entities: number;
    asteroids: number;
  };
}

/** Everything the marker layer draws, already projected to CSS pixels. */
export interface MarkerView {
  /** Bracket around the targeted rock. */
  bracket: {
    x: number;
    y: number;
    size: number;
    /** Resource colour. */
    color: string;
    /** Out of reach, in reach, scanned and ready to cut, or being cut. */
    state: "far" | "ready" | "scanned" | "cutting";
    label: string;
    hint: string;
  } | null;
  /** Bracket on the free block nearest the deck, or the one being despun. */
  block: {
    x: number;
    y: number;
    size: number;
    /** Resource colour. */
    color: string;
    /** Drifting free, being despun, or calm and close enough to catch. */
    state: "free" | "despin" | "ready";
    label: string;
    hint: string;
  } | null;
  /** The deck's catch point while a block is near; pinned to the screen edge when off screen. */
  capture: { x: number; y: number; ready: boolean } | null;
  /** The aiming dot: where the beam's spot sits on the cut. */
  spot: { x: number; y: number; live: boolean } | null;
  /** Where despin pulses should land. */
  despinAim: { x: number; y: number } | null;
  /** Waypoint to the mothership's cargo bay; pinned to the screen edge when off screen. */
  waypoint: {
    x: number;
    y: number;
    urgent: boolean;
    label: string;
  } | null;
  /** Name tags on the other tug. */
  tags: { tug: number; x: number; y: number; label: string }[];
}

const EMPTY_HUD: HudState = {
  status: "closed",
  full: false,
  mismatch: null,
  rules: null,
  playerId: null,
  players: [],
  ships: [],
  mission: null,
  speed: 0,
  target: null,
  seat: null,
  scan: null,
  dockDistance: null,
  renderSize: { width: 0, height: 0 },
  nativeSize: { width: 0, height: 0 },
  debug: {
    rttMs: null,
    tick: null,
    frame: { frameMs: 0, cpuMs: 0, gpuMs: null },
    entities: 0,
    asteroids: 0,
  },
};

const NO_MARKERS: MarkerView = {
  bracket: null,
  block: null,
  capture: null,
  spot: null,
  despinAim: null,
  waypoint: null,
  tags: [],
};
