import type { CampaignState } from "../net/protocol/CampaignState";
import type { Catalogue } from "../net/protocol/Catalogue";
import type { ClientMsg } from "../net/protocol/ClientMsg";
import type { EntityId } from "../net/protocol/EntityId";
import type { HarvestState } from "../net/protocol/HarvestState";
import type { MissionState } from "../net/protocol/MissionState";
import type { PlayerId } from "../net/protocol/PlayerId";
import type { PlayerState } from "../net/protocol/PlayerState";
import { PROTOCOL_VERSION } from "../net/protocol/ProtocolVersion";
import type { Resource } from "../net/protocol/Resource";
import type { Rules } from "../net/protocol/Rules";
import type { ScanState } from "../net/protocol/ScanState";
import type { ServerMsg } from "../net/protocol/ServerMsg";
import type { ShipState } from "../net/protocol/ShipState";
import type { SystemEvent } from "../net/protocol/SystemEvent";
import type { SystemsState } from "../net/protocol/SystemsState";
import type { TugSystem } from "../net/protocol/TugSystem";
import type { WaitRecord } from "../net/protocol/WaitRecord";
import { Connection, type ConnectionStatus, type InboundMsg } from "../net/connection";
import { SeatPass } from "../net/seat-pass";
import { controls } from "./crew";
import { held } from "./dock";
import { newsLines, repairLine, seatRefusalLine } from "./news";
import { NewsFeed, type NewsLine } from "./news-feed";
import { AsteroidField } from "./field";
import { totalTonnes } from "./resources";
import { fitted } from "./shop";
import { type EntityFrame, type Frame, SnapshotBuffer } from "./snapshots";
import { Upkeep } from "./upkeep";

/** Wait this long before retrying when the crew is full. */
const FULL_RETRY_MS = 5000;
/** Wait this long before retrying a server built for a different protocol. */
const MISMATCH_RETRY_MS = 5000;

/** What waiting and leaving would mean, as the server last worked them out. */
export type Outlook = Omit<Extract<ServerMsg, { type: "outlook" }>, "type">;

/**
 * The world as the local player's client sees it this frame, and which of
 * the tug's controls are theirs. The game loop's steps (controls, actions,
 * the HUD) all read this one record.
 */
export interface Situation {
  /** Null until the first snapshot. */
  frame: Frame | null;
  rules: Rules | null;
  players: readonly PlayerState[];
  /** Both tugs, crewed or not. */
  ships: readonly ShipState[];
  mission: MissionState | null;
  /** What the expedition owns and researches; null until the server says. */
  campaign: CampaignState | null;
  mothership: EntityFrame | undefined;
  /** The local player; null while disconnected or not yet in a snapshot. */
  me: PlayerState | null;
  /** Our tug, remembered while disconnected so the view stays put. */
  ownShipId: EntityId | null;
  /** Our tug's game state and its motion, while aboard. */
  myShip: ShipState | null;
  ownShip: EntityFrame | undefined;
  /** Aboard a tug that the Meridian isn't holding (see `held`). */
  flying: boolean;
  /** The pilot's and the cutter's controls are ours (both when alone in a tug). */
  canPilot: boolean;
  canCut: boolean;
  /**
   * The flight keys fly. The seat you sit in decides your keys: a solo
   * player in the cutter seat cuts by hand while the flight computer holds
   * the tug.
   */
  flies: boolean;
  /** Our tug's last scan. */
  scan: ScanState | null;
  /** Our tug's systems, as far as this player may know them; null until the server says. */
  systems: SystemsState | null;
  /** Tonnes in our tug's hold, and whether the hold is full. */
  load: number;
  hauling: boolean;
  /** The player tried to launch, and the other tug is still being drawn in across their way out. */
  launchHeld: boolean;
  /** What the rest of the crew just did, to show the player now. */
  news: NewsLine | null;
}

/** We're connected and aboard a tug, at a stop that's still on. */
export function atWork({ mission, myShip }: Situation): boolean {
  return mission?.phase === "onStation" && myShip !== null;
}

/** The departure board is ours to work: our tug is docked and the Meridian is staying. */
export function atBoard({ mission, myShip }: Situation): boolean {
  return mission?.phase === "onStation" && myShip?.dock === "docked";
}

/**
 * The shop's panel is ours to work: the Meridian is between stops, or our tug
 * is docked at one, where the crew can still see to the research and the spares.
 */
export function atShop(s: Situation): boolean {
  return (s.mission?.phase === "shop" && s.me !== null) || atBoard(s);
}

/**
 * The connection to the game server and everything learned over it: who we
 * are, the rules, the asteroid field, the snapshots and each tug's scan.
 * `onWelcome` runs each time the server gives us a fresh seat.
 */
export class Session {
  readonly field = new AsteroidField();
  readonly snapshots = new SnapshotBuffer();
  /** What each freed block is made of, kept after it's caught so effects can colour it. */
  readonly blockResources = new Map<EntityId, Resource>();
  /** What we know of the tugs' systems. */
  readonly upkeep = new Upkeep();
  /** What the rest of the crew did, and what the Meridian counted and spent. */
  readonly news = new NewsFeed();

  playerId: PlayerId | null = null;
  /** The rules as the tugs' upgrades leave them. */
  rules: Rules | null = null;
  /** What the shop sells and the lab teaches. */
  catalogue: Catalogue | null = null;
  /** What the expedition owns, holds and researches. */
  campaign: CampaignState | null = null;
  /** Don't send input faster than the server ticks; `welcome` says how fast that is. */
  inputIntervalMs = 1000 / 30;
  tickSeconds = 1 / 30;
  /** The server turned us away because the crew is full. */
  full = false;
  /** Null until our tug first docks with the rest of the crew's. */
  outlook: Outlook | null = null;
  /**
   * The cracked ice faces and the Meridian's drones; null until the server
   * first says. The newest there is, about 100 ms ahead of `Frame.harvest`.
   */
  harvest: HarvestState | null = null;
  /**
   * The last wait the crew agreed while we were connected. Set as soon as its
   * snapshot arrives, about 100 ms before the frame it changes is drawn, so
   * the transition can cover the belt's jump.
   */
  skipped: WaitRecord | null = null;
  /** Our last vote to wait, if the server refused it because the proposal had changed. */
  missedVote: { days: number; now: number } | null = null;
  /** The tug that kept ours docked when we last tried to launch, while its berth still draws it in. */
  launchHeldBy: EntityId | null = null;
  /** Set while the server speaks a different protocol version; we don't play then. */
  mismatch: { server: number; client: number } | null = null;

  private readonly connection: Connection;
  private readonly pass = new SeatPass();
  private readonly onWelcome: (rules: Rules) => void;
  /** Each tug's last scan, by tug. */
  private readonly scans = new Map<EntityId, ScanState | null>();
  /**
   * Whether this connection got as far as `welcome` or `full`. One that closes
   * without either found no server, so what the last one said no longer holds.
   */
  private answered = false;
  /** The last world state drawn; reused when no newer snapshot has arrived. */
  private lastFrame: Frame | null = null;
  private lastOwnShip: EntityId | null = null;
  /** The tick of the last wait seen; undefined until the first snapshot since `welcome`. */
  private lastWaitTick: number | null | undefined = undefined;

  constructor(url: string, onWelcome: (rules: Rules) => void) {
    this.onWelcome = onWelcome;
    this.connection = new Connection(url, {
      onMessage: (msg) => this.receive(msg),
      onStatus: (status) => this.statusChanged(status),
    });
  }

  connect(): void {
    this.connection.connect();
  }

  /** Leaves the game: the server frees our seat. `connect` comes back. */
  hangUp(): void {
    this.connection.hangUp();
  }

  /** Returns false (and drops the message) if not connected. */
  send(msg: ClientMsg): boolean {
    if (msg.type === "voteWait" || msg.type === "proposeWait") this.missedVote = null;
    return this.connection.send(msg);
  }

  /** Opens the panel of `system`, or the overview with null. */
  openSystem(system: TugSystem | null): void {
    if (this.send({ type: "openSystem", system })) this.upkeep.open(system);
  }

  /** Reads the systems of `ship`, or of our own tug again with null. */
  patchIn(ship: EntityId | null): void {
    if (this.send({ type: "patchIn", ship })) this.upkeep.patchIn(ship);
  }

  /** The systems panel closed: the server stops sending gauges. */
  leaveSystems(): void {
    this.openSystem(null);
    this.patchIn(null);
  }

  get status(): ConnectionStatus {
    return this.connection.status;
  }

  /** Smoothed round-trip time; null until the first pong. */
  get rttMs(): number | null {
    return this.connection.rttMs;
  }

  /** The world at local time `now`, and our part in it. */
  situation(now: number): Situation {
    const frame = this.snapshots.sample(now) ?? this.lastFrame;
    this.lastFrame = frame;
    const rules = this.rules;
    const players = frame?.players ?? [];
    const ships = frame?.ships ?? [];
    const me = players.find((p) => p.id === this.playerId) ?? null;
    if (me) this.lastOwnShip = me.ship;
    const myShip = me ? (ships.find((s) => s.id === me.ship) ?? null) : null;
    const ownShip = me ? frame?.entities.find((e) => e.id === me.ship) : undefined;
    const canPilot = me !== null && myShip !== null && controls(myShip, me.id, "pilot");
    const canCut = me !== null && myShip !== null && controls(myShip, me.id, "cutter");
    const load = myShip ? totalTonnes(myShip.cargo) : 0;
    const systems = this.upkeep.at(now).own;
    return {
      frame,
      rules,
      players,
      ships,
      mission: frame?.mission ?? null,
      campaign: this.campaign,
      mothership: frame?.entities.find((e) => e.kind === "mothership"),
      me,
      ownShipId: me?.ship ?? this.lastOwnShip,
      myShip,
      ownShip,
      flying: myShip !== null && !held(myShip.dock) && ownShip !== undefined,
      canPilot,
      canCut,
      flies: canPilot && me?.seat === "pilot",
      scan: myShip ? (this.scans.get(myShip.id) ?? null) : null,
      systems: systems?.ship === myShip?.id ? systems : null,
      load,
      hauling: rules !== null && load >= rules.cargoCapacity - 1e-6,
      launchHeld: this.launchHeldBy !== null,
      // The way out clears within seconds, and the news waits for that.
      news: this.launchHeldBy === null ? this.news.showing : null,
    };
  }

  private receive(msg: InboundMsg): void {
    if (this.mismatch && msg.type !== "welcome") return;
    switch (msg.type) {
      case "welcome":
        this.answered = true;
        if (msg.protocolVersion !== PROTOCOL_VERSION) {
          // Misreading the other side's messages would fail in confusing ways.
          this.mismatch = { server: msg.protocolVersion, client: PROTOCOL_VERSION };
          this.playerId = null;
          this.connection.reconnectLater(MISMATCH_RETRY_MS);
          break;
        }
        this.mismatch = null;
        this.pass.seated();
        this.playerId = msg.playerId;
        this.rules = msg.rules;
        this.inputIntervalMs = 1000 / msg.tickRate;
        this.tickSeconds = 1 / msg.tickRate;
        this.full = false;
        this.snapshots.reset(msg.tickRate);
        this.field.clear();
        this.scans.clear();
        this.blockResources.clear();
        this.upkeep.reset();
        this.news.clear();
        this.lastFrame = null; // the old world, read with the new player id, would mislead
        this.lastOwnShip = null;
        this.outlook = null;
        this.campaign = null;
        this.harvest = null;
        this.skipped = null;
        this.missedVote = null;
        this.launchHeldBy = null;
        this.lastWaitTick = undefined;
        this.onWelcome(msg.rules);
        break;
      case "full":
        this.answered = true;
        this.full = true;
        this.connection.holdOff(FULL_RETRY_MS);
        break;
      case "field":
        this.field.replace(msg.asteroids, msg.landmarks, msg.tick);
        for (const { ship, scan } of msg.scans) this.scans.set(ship, scan);
        break;
      case "harvest":
        this.harvest = msg;
        this.field.setFaces(msg.sites);
        break;
      case "scan":
        this.scans.set(msg.ship, msg.scan);
        break;
      case "catalogue":
        this.catalogue = { upgrades: msg.upgrades, research: msg.research };
        break;
      case "campaign":
        this.campaign = msg;
        if (this.rules) this.rules = fitted(this.rules, msg.fit);
        break;
      case "outlook":
        this.outlook = { waits: msg.waits, leave: msg.leave, harvest: msg.harvest };
        break;
      case "snapshot":
        this.noteWait(msg.mission.lastWait);
        if (msg.mission.board.wait === null) this.missedVote = null;
        if (this.launchHeldBy !== null) {
          const holder = msg.ships.find((ship) => ship.id === this.launchHeldBy);
          if (holder?.dock !== "berthing") this.launchHeldBy = null;
        }
        this.field.update(msg.asteroids, msg.tick);
        for (const block of msg.blocks) this.blockResources.set(block.id, block.resource);
        this.snapshots.push(msg, this.harvest, performance.now());
        break;
      case "waitVoteRefused":
        this.missedVote = { days: msg.days, now: msg.now };
        break;
      case "launchRefused":
        this.launchHeldBy = msg.by;
        break;
      case "news": {
        const { type: _, ...news } = msg;
        const tug = this.lastFrame?.ships.find((ship) => ship.id === this.lastOwnShip)?.tug ?? null;
        newsLines(news, { tug, catalogue: this.catalogue }).forEach((line) => this.tell(line));
        break;
      }
      case "seatRefused":
        this.tell(seatRefusalLine(msg.reason));
        break;
      case "systems":
      case "systemEvent":
      case "probe":
      case "systemRefused":
        this.upkeep.receive(msg, performance.now());
        if (msg.type === "systemEvent" && msg.ship === this.lastOwnShip) this.noteRepair(msg.event);
        break;
    }
  }

  private tell(line: NewsLine): void {
    this.news.tell(line, performance.now());
  }

  /** Tells the player of a crewmate's work on their tug's systems. */
  private noteRepair(event: SystemEvent): void {
    if (event.kind !== "acted" || event.player === this.playerId) return;
    const who = this.lastFrame?.players.find((p) => p.id === event.player);
    if (who) this.tell(repairLine(who.slot, event.action));
  }

  /** Marks a wait as skipped time to show, unless it was over before we joined. */
  private noteWait(wait: WaitRecord | null): void {
    const tick = wait?.tick ?? null;
    if (tick !== null && this.lastWaitTick !== undefined && tick !== this.lastWaitTick) {
      this.skipped = wait;
    }
    this.lastWaitTick = tick;
  }

  private statusChanged(status: ConnectionStatus): void {
    if (status === "connecting") this.answered = false;
    // The server seats nobody before it has read this greeting.
    if (status === "open") {
      const { token, was } = this.pass;
      this.connection.send({ type: "hello", protocolVersion: PROTOCOL_VERSION, token, was });
    }
    if (status !== "open") this.playerId = null;
    if (status === "closed" && !this.answered) {
      this.full = false;
      this.mismatch = null;
    }
  }
}
