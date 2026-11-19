import type { Target } from "../game/targeting";
import type { FrameStats } from "../render/frame-timer";
import type { ConnectionStatus } from "../net/connection";
import type { MissionState } from "../net/protocol/MissionState";
import type { PlayerId } from "../net/protocol/PlayerId";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { Rules } from "../net/protocol/Rules";
import type { ShipState } from "../net/protocol/ShipState";

/**
 * The bridge between the game loop and the Svelte UI.
 *
 * The game stays imperative: each frame, `main.ts` builds plain snapshots of
 * what the UI needs and assigns them here. Components only read from `Ui`,
 * so they never touch three.js, the network or the snapshot buffer, and the
 * game never touches the DOM. Fields are `$state.raw`: they're replaced
 * wholesale rather than mutated, which keeps updates cheap (no deep proxies).
 */
export class Ui {
  /** Game state for the panels. Refreshed ~10 times a second so numbers are readable. */
  hud = $state.raw<HudState>(EMPTY_HUD);
  /** Screen-space markers over the 3D view. Refreshed every frame. */
  markers = $state.raw<MarkerView>(NO_MARKERS);
  showDebug = $state(false);
}

export interface HudState {
  status: ConnectionStatus;
  /** The server turned us away because the crew is full. */
  full: boolean;
  rules: Rules | null;
  playerId: PlayerId | null;
  players: readonly PlayerState[];
  /** Both tugs, crewed or not. */
  ships: readonly ShipState[];
  mission: MissionState | null;
  /** Speed of the tug we're aboard, m/s. */
  speed: number;
  target: Target | null;
  /** Metres from our tug to the delivery zone's edge (0 inside). */
  dockDistance: number | null;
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
    state: "far" | "ready" | "cutting";
    label: string;
    hint: string;
  } | null;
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
  rules: null,
  playerId: null,
  players: [],
  ships: [],
  mission: null,
  speed: 0,
  target: null,
  dockDistance: null,
  debug: {
    rttMs: null,
    tick: null,
    frame: { frameMs: 0, cpuMs: 0, gpuMs: null },
    entities: 0,
    asteroids: 0,
  },
};

const NO_MARKERS: MarkerView = { bracket: null, waypoint: null, tags: [] };
