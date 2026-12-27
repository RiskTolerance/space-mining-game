import { Quaternion, Vector3 } from "three";

import type { HarvestView } from "../game/harvest";
import type { Situation } from "../game/session";
import type { Target } from "../game/targeting";
import type { WayRound } from "../game/way-round";
import type { CatchState } from "../net/protocol/CatchState";
import type { CrazeState } from "../net/protocol/CrazeState";
import type { CutterState } from "../net/protocol/CutterState";
import type { ScanState } from "../net/protocol/ScanState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";
import type { SystemsState } from "../net/protocol/SystemsState";
import { type CabData, cabDataOf } from "./cab-data";

/** What a test changes about the tug `cab` describes: one flying in the belt with nothing going on. */
export interface TugLike {
  seat?: Seat;
  ship?: Partial<ShipState>;
  cutting?: Partial<CutterState>;
  systems?: Partial<SystemsState> | null;
  s?: Partial<Situation>;
  target?: Target | null;
  /** The rock of the scan in `s`, where that isn't the target. */
  scanned?: Target | null;
  /** The nearest rock worth cutting. */
  prospect?: Target | null;
  round?: WayRound | null;
  harvest?: HarvestView | null;
  /** Which way the pilot means to go; along the axes of the world if left out. */
  view?: Quaternion;
  was?: CabData | null;
}

const CUTTING: CutterState = {
  mode: "idle",
  auto: true,
  firing: false,
  blocked: null,
  target: null,
  block: null,
  spotAt: null,
  regime: "off",
  charge: 0,
  window: [250, 500],
  lineEnergy: 0,
  lineBand: [1e5, 2e5],
  spot: 0.05,
  focalBand: [40, 60],
  standoff: 0,
  band: [30, 70],
  progress: 0,
  timeLeft: null,
  segment: [0, 4],
  glazed: [],
  quality: 1,
  spin: 0,
  axialSpin: 0,
  spinAfterPulse: 0,
  aim: null,
  power: 5,
  sweep: 1,
  spotSetting: 0.05,
  focus: 50,
  stationAccel: 0,
  craze: null,
  crazeCheck: null,
};

const SHIP: ShipState = {
  id: 1,
  tug: 0,
  pilot: 11,
  cutter: null,
  cargo: { ice: 0, iron: 0, platinum: 0 },
  propellant: 17,
  deltaV: 2100,
  propellantHome: 1,
  assist: true,
  speedLimit: 50,
  haul: { ice: 0, iron: 0, platinum: 0 },
  delivered: { ice: 0, iron: 0, platinum: 0 },
  cutting: CUTTING,
  catch: null,
  stowed: [],
  dock: "out",
} as unknown as ShipState;

export const HEALTHY = {
  lights: ["nominal", "nominal", "nominal", "nominal", "nominal"],
  alerts: [],
  switches: {
    main: true,
    breakers: [true, true, true, true, true],
    bus: "a",
    pump: "a",
    panels: [true, true, true],
    vent: false,
    hatches: [true, true],
    jets: [true, true, true, true, true, true],
  },
  limits: { cutterPower: 1, thrust: 1, sensorRange: 1, helmets: false },
  page: null,
  panels: [],
  hint: null,
  bay: null,
} as unknown as SystemsState;

export const BLOCK: CatchState = {
  block: 9,
  check: "tooFast",
  relativeSpeed: 1.2,
  tipSpeed: 0.1,
  distance: 20,
};

/** A face scanned on rock 5: a mixed bag of segments in every block. */
export const SCAN: ScanState = {
  rock: 5,
  resource: "iron",
  resistance: 0.6,
  crackDensity: 0.3,
  instability: 0.4,
  grade: 0.31,
  band: [35, 60],
  ready: true,
  blocks: [0, 1, 2].map((i) => ({
    tonnes: 12.4 + i,
    grade: 0.3,
    time: 145,
    band: [35, 60],
    segments: [
      { length: 2, crack: false, grain: false, pocket: false },
      { length: 3, crack: true, grain: false, pocket: false },
      { length: 2, crack: false, grain: true, pocket: false },
      { length: 3, crack: false, grain: false, pocket: true },
    ],
  })),
};

/** The same for a face of ice on rock 5. */
export const ICE: ScanState = { ...SCAN, resource: "ice", band: [35, 90] };

/** An ice face being crazed: every other cell of the top rows is loose, and two cells hold gas. */
export const CRAZE: CrazeState = {
  centre: [0, 0, -50],
  right: [1, 0, 0],
  up: [0, 1, 0],
  cellSize: 2.5,
  cell: [5, 2],
  heat: Array.from({ length: 64 }, (_, i) => (i === 42 ? 18 : i % 7)),
  loose: [255, 255, 255, 255, 170, 0, 0, 0],
  pockets: [0, 0, 0, 0, 1, 4, 0, 128],
  burstHeat: 25,
  bursts: 1,
  water: 0,
};

/** Five cracked faces, one of them worked out, and the drones all about. */
export const HARVEST: HarvestView = {
  limit: "drones",
  refineryRate: 700,
  dry: 12.5,
  faces: [0.75, 0.92, 1, 0.86, 0.79].map((loose, i) => ({
    number: i + 1,
    rock: 20 + i,
    loose,
    cells: [255, 255, 255, 255, 255, 255, 0, 0],
    water: 4200,
    left: i === 0 ? 0 : 4100 - 900 * i,
    delivered: 100,
    distance: 640,
    drones: i === 1 ? [1, 2, 3, 4, 5] : i === 2 ? [6, 7] : [],
    dry: 4,
  })),
  drones: (
    [
      "outbound",
      "outbound",
      "loading",
      "loading",
      "inbound",
      "outbound",
      "holding",
      "idle",
    ] as const
  ).map((phase, i) => ({ number: i + 1, phase, face: 2, load: 15, progress: 0.5 })),
};

/** Rock 5 in sight, `distance` metres from the cutting head, to scanners that read `reach` metres out. */
export function rock(distance: number, inArc = true, reach = 100): Target {
  return {
    asteroid: {
      id: 5,
      resource: "iron",
      position: [0, -2000, -distance - 20],
      radius: 20,
      remaining: 144,
      workable: 120,
      mass: 40_000,
      spinRate: 0,
    } as unknown as Target["asteroid"],
    distance,
    inRange: distance <= reach,
    reach,
    inArc,
  };
}

/** Rock 5 made of ice, with three faces still to crack. */
export function iceRock(distance: number): Target {
  const target = rock(distance);
  const asteroid = { ...target.asteroid, resource: "ice", faces: 4, facesLeft: 3 } as const;
  return { ...target, asteroid };
}

/** The Meridian sits at the origin, the tug 2 km under its bay unless `at` or `s` says otherwise. */
export function situation({ seat = "pilot", ship, cutting, systems, s }: TugLike = {}): Situation {
  const myShip = { ...SHIP, ...ship, cutting: { ...CUTTING, ...cutting } } as ShipState;
  return {
    frame: { blocks: [], asteroids: [] },
    rules: {
      cargoCapacity: 60,
      propellantCapacity: 18,
      beamRange: 100,
      scanRange: 100,
      berths: [
        [0, 0, 0],
        [30, 0, 0],
      ],
      berthSpeed: 5,
      catchSpeed: 1.5,
      catchTipSpeed: 0.5,
      catchReach: 4,
      cutter: { power: 10, sweep: [0.2, 5], spot: [0.02, 0.2], focus: [20, 100] },
      finePointingAccel: 0.05,
      minLoose: 0.75,
    },
    players: [{ id: 11, slot: 0, ship: 1, seat, idle: false }],
    ships: [myShip],
    mission: null,
    mothership: { position: new Vector3(), velocity: new Vector3(), orientation: new Quaternion() },
    me: { id: 11, slot: 0, ship: 1, seat, idle: false },
    ownShipId: 1,
    myShip,
    ownShip: {
      position: new Vector3(0, -2000, 0),
      velocity: new Vector3(),
      orientation: new Quaternion(),
      throttle: 0,
    },
    flying: true,
    canPilot: true,
    canCut: true,
    flies: seat === "pilot",
    scan: null,
    systems: systems === null ? null : { ...HEALTHY, ...systems },
    load: 0,
    hauling: false,
    launchHeld: false,
    news: null,
    ...s,
  } as unknown as Situation;
}

/** Our tug `below` metres under its berth, nose into the bay and `roll` degrees off the berth's roof. */
export function inbound(roll: number, below = 60, closing = 3): Partial<Situation> {
  const nose = new Vector3(0, 0, -1);
  const noseIn = new Quaternion().setFromAxisAngle(new Vector3(1, 0, 0), Math.PI / 2);
  const off = new Quaternion().setFromAxisAngle(nose, ((90 - roll) * Math.PI) / 180);
  return {
    ownShip: {
      position: new Vector3(-7.4, -below, 12.8),
      velocity: new Vector3(0.7, closing, -0.4),
      orientation: noseIn.multiply(off),
      throttle: 0,
    },
  } as unknown as Partial<Situation>;
}

export function cab(like: TugLike = {}): CabData {
  const { target = null, prospect = null, round = null } = like;
  const { harvest = null, view = new Quaternion(), was = null } = like;
  const s = situation(like);
  const inSight = target !== null && target.asteroid.id === s.scan?.rock;
  const scanned = inSight ? target : (like.scanned ?? null);
  return cabDataOf(s, { target, scanned, prospect }, round, harvest, view, true, was)!;
}
