import type { DroneView, FaceView, HarvestView } from "../game/harvest";
import type { NewsLine } from "../game/news-feed";
import type { Outlook } from "../game/session";
import type { FrameStats } from "../render/frame-timer";
import type { Rect, ScreenOver } from "../render/screen-plane";
import type { ConnectionStatus } from "../net/connection";
import type { CampaignState } from "../net/protocol/CampaignState";
import type { Catalogue } from "../net/protocol/Catalogue";
import type { EntityId } from "../net/protocol/EntityId";
import type { MissionState } from "../net/protocol/MissionState";
import type { PlayerId } from "../net/protocol/PlayerId";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { Rules } from "../net/protocol/Rules";
import type { ScanState } from "../net/protocol/ScanState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";
import type { WaitRecord } from "../net/protocol/WaitRecord";
import { ActionQueue, type PanelName, type UiAction } from "./actions";
import { KeysList } from "./keys-list";
import { loadSettings, saveSettings, type Settings } from "./settings";
import { NO_SYSTEMS, type SystemsView } from "./systems/view";

export type { PanelName, UiAction };

// The protocol types the components read, so they import game state from
// here and nowhere in net/.
export type { BoardLine } from "../net/protocol/BoardLine";
export type { BoardNote } from "../net/protocol/BoardNote";
export type { BoardState } from "../net/protocol/BoardState";
export type { DepartureState } from "../net/protocol/DepartureState";
export type { Hold } from "../net/protocol/Hold";
export type { Line } from "../net/protocol/Line";
export type { MissionPhase } from "../net/protocol/MissionPhase";
export type { Standing } from "../net/protocol/Standing";
export type { Briefing } from "../net/protocol/Briefing";
export type { EffectRow } from "../net/protocol/EffectRow";
export type { ResearchId } from "../net/protocol/ResearchId";
export type { SpareOffer } from "../net/protocol/SpareOffer";
export type { UpgradeId } from "../net/protocol/UpgradeId";
export type { UpgradeState } from "../net/protocol/UpgradeState";
export type { VoteCount } from "../net/protocol/VoteCount";
export type { WaitPreview } from "../net/protocol/WaitPreview";
export type { Blocked } from "../net/protocol/Blocked";
export type { CatchState } from "../net/protocol/CatchState";
export type { CatchCheck } from "../net/protocol/CatchCheck";
export type { BlockPlanState } from "../net/protocol/BlockPlanState";
export type { SegmentState } from "../net/protocol/SegmentState";
export type { CutterState } from "../net/protocol/CutterState";
export type { AsteroidState } from "../net/protocol/AsteroidState";
export type { CrazeCheck } from "../net/protocol/CrazeCheck";
export type { CrazeState } from "../net/protocol/CrazeState";
export type { DockPhase } from "../net/protocol/DockPhase";
export type { Regime } from "../net/protocol/Regime";
export type { BayJob } from "../net/protocol/BayJob";
export type { BayState } from "../net/protocol/BayState";
export type { Circuit } from "../net/protocol/Circuit";
export type { Deposit } from "../net/protocol/Deposit";
export type { HullPage } from "../net/protocol/HullPage";
export type { HullPatch } from "../net/protocol/HullPatch";
export type { JetsPage } from "../net/protocol/JetsPage";
export type { OpticsPage } from "../net/protocol/OpticsPage";
export type { PowerPage } from "../net/protocol/PowerPage";
export type { RepairStock } from "../net/protocol/RepairStock";
export type { Resource } from "../net/protocol/Resource";
export type { SwitchStates } from "../net/protocol/SwitchStates";
export type { Symptom } from "../net/protocol/Symptom";
export type { SystemAlert } from "../net/protocol/SystemAlert";
export type { SystemHint } from "../net/protocol/SystemHint";
export type { SystemStatus } from "../net/protocol/SystemStatus";
export type { ThermalPage } from "../net/protocol/ThermalPage";
export type { SystemAction } from "../net/protocol/SystemAction";
export type { SystemEvent } from "../net/protocol/SystemEvent";
export type { SystemRefusal } from "../net/protocol/SystemRefusal";
export type { SystemsState } from "../net/protocol/SystemsState";
export type { TugSystem } from "../net/protocol/TugSystem";
export type { ProbeReading, SystemLogEntry, SystemsView } from "./systems/view";
export type {
  CampaignState,
  Catalogue,
  DroneView,
  EntityId,
  FaceView,
  HarvestView,
  MissionState,
  Outlook,
  PlayerId,
  PlayerState,
  Rect,
  Rules,
  ScanState,
  ScreenOver,
  Seat,
  ShipState,
  WaitRecord,
};

/**
 * The bridge between the game loop and the Svelte UI.
 *
 * The game stays imperative: each frame, `main.ts` builds plain snapshots of
 * what the UI needs and assigns them here. Components only read from `Ui`,
 * so they never touch three.js, the network or the snapshot buffer, and the
 * game never touches the DOM. Fields are `$state.raw`: they're replaced
 * wholesale rather than mutated, which keeps updates cheap (no deep proxies).
 *
 * `act` runs the other way: a component asks the game for something with a
 * `UiAction`, and the game loop carries it out on its next frame
 * (game/actions.ts).
 */
export class Ui {
  /** Game state for the panels. Refreshed ~10 times a second so numbers are readable. */
  hud = $state.raw<HudState>(EMPTY_HUD);
  /** Screen-space markers over the 3D view. Refreshed every frame. */
  markers = $state.raw<MarkerView>(NO_MARKERS);
  showDebug = $state(false);
  /** Decides which groups of keys are listed; `keys` follows it for the components. */
  readonly keysList = new KeysList();
  keys = $state.raw(this.keysList.shown);
  /** The player looks at part of the cab, so marks on the world make way for it. */
  onCab = $state(false);
  /** The player looks at their seat's repair panels, which the list of keys would cover. */
  onRepair = $state(false);
  /** The open panels that take the keyboard and mouse, the one in front last. */
  panels = $state.raw<readonly PanelName[]>([]);
  /** Whether the mouse is captured for looking around (a click on the view takes it). */
  pointerLocked = $state(false);
  /** The cab control or screen under the reticle. */
  aimed = $state.raw<AimedControl | null>(null);
  /** Where the aimed part is over the view, if it's a screen, so its label can stay off the page. Refreshed every frame. */
  aimedScreen = $state.raw<ScreenOver | null>(null);
  /** The cab screen the view is on, for the panel drawn over that screen. Refreshed every frame. */
  focus = $state.raw<FocusView | null>(null);
  /** What this player knows of the tugs' systems. Refreshed with `hud`. */
  systems = $state.raw<SystemsView>(NO_SYSTEMS);
  /** The last wait the crew agreed, for the transition over it. Set the moment it's known. */
  skipped = $state.raw<WaitRecord | null>(null);
  settings = $state.raw<Settings>(loadSettings());

  private readonly actions = new ActionQueue<UiAction>();

  /** Asks the game for `action`. */
  act(action: UiAction): void {
    this.actions.push(action);
  }

  /** For the game loop: the actions asked for since the last call. */
  takeActions(): readonly UiAction[] {
    return this.actions.take();
  }

  get showSettings(): boolean {
    return this.panels.includes("settings");
  }

  get showSystems(): boolean {
    return this.panels.includes("systems");
  }

  get showBoard(): boolean {
    return this.panels.includes("board");
  }

  get showShop(): boolean {
    return this.panels.includes("shop");
  }

  /** Applies a change and saves it, so it survives a reload. The game loop calls this. */
  updateSettings(change: Partial<Settings>): void {
    this.settings = { ...this.settings, ...change };
    saveSettings(this.settings);
  }
}

/** A cab control under the reticle: what a click on it would do. */
export interface AimedControl {
  /** The control's name in the tug model. */
  name: string;
  label: string;
  /** Why a click does nothing now; null when the control is ready. */
  blocked: string | null;
}

/** The cab screen the view is on, or easing onto (focus mode). */
export interface FocusView {
  /** The screen's name in the tug model. */
  screen: string;
  /** Where the screen is over the view, in CSS pixels. */
  rect: Rect;
  /** The same for the screen and the switches that go with it. */
  frame: Rect;
  /** The view has arrived: the screen is square on and keeps still. */
  settled: boolean;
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
  /** What waiting and leaving would mean; null until the server first says. */
  outlook: Outlook | null;
  /** The player's vote for a wait of `days`, which came after the wait on the table had changed to `now` days. */
  missedVote: { days: number; now: number } | null;
  /** What the rest of the crew just did, for a panel that covers the cab's Main screen. */
  news: NewsLine | null;
  /** What the shop sells and the lab teaches; null until the server first says. */
  catalogue: Catalogue | null;
  /** What the expedition owns, holds and researches; null until the server first says. */
  campaign: CampaignState | null;
  /**
   * The cracked ice faces and which drone works where; null until the server
   * first says. Everything the UI shows of the harvest comes from here.
   */
  harvest: HarvestView | null;
  /** The seat the local player sits in, if aboard. */
  seat: Seat | null;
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
    /** What to do about the rock, or empty. */
    hint: string;
    /** How far under the middle of the mark its words start, px. */
    words: number;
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
    /** Where the label's upper edge goes over the view, px. */
    top: number;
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
    /** How far under the middle of the mark its words start, px. */
    words: number;
  } | null;
  /** The way to the nearest rock worth cutting, while the crew has nothing at hand; pinned like `waypoint`. */
  prospect: { x: number; y: number; color: string; label: string; words: number } | null;
  /** The cracked ice faces with ice left on them. */
  faces: {
    number: number;
    x: number;
    y: number;
    /** The face looks away from the player: its rock is in between. */
    hidden: boolean;
    label: string;
    /** How the face is doing, for one near the middle of the view, or empty. */
    detail: string;
    /** How far under the middle of the mark its words start, px. */
    words: number;
  }[];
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
  outlook: null,
  missedVote: null,
  news: null,
  catalogue: null,
  campaign: null,
  harvest: null,
  seat: null,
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
  prospect: null,
  faces: [],
  tags: [],
};
