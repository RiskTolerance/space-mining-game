import { CatmullRomCurve3, Matrix4, Quaternion, Vector3 } from "three";

import type { HarvestDrone } from "../net/protocol/HarvestDrone";
import type { HarvestSite } from "../net/protocol/HarvestSite";
import type { HarvestState } from "../net/protocol/HarvestState";
import type { Vec3 } from "../net/protocol/Vec3";
import { type FieldRock, rockTurn } from "./field";

/**
 * Where the Meridian's harvester drones are and what they're doing, worked out
 * from what the server says of each: its phase, its face and its clock. The
 * server has no positions for the drones, so these paths are for show, but
 * every client works out the same ones.
 *
 * A trip runs from the Meridian (a cell, a saddle or a holding point) round
 * the rocks in between to a point over the face, then turns with the rock
 * while the drone closes on the face. Flying home is the same trip backwards.
 */

/** A drone as it should be drawn. */
export interface DronePose {
  /** From 0; the hull number is one more. */
  index: number;
  position: Vector3;
  orientation: Quaternion;
  /** The bucket's angle, radians: 0 lies open for scooping, `BUCKET_SHUT` tips the ice into the bag. */
  bucket: number;
  /** How full the bag is, 0–1. */
  full: number;
  /** How far the bag has slid aft for handover, m. */
  bagOut: number;
  /** How much of its cell's light the drone gets: 1 in the cell, 0 once well off it. */
  berthed: number;
  /** The work lamps are lit. */
  lamps: boolean;
  /** How hard the main nozzles push, 0–1. */
  thrust: number;
}

/** What the drones fly between and round. */
export interface DroneWorld {
  meridian: { position: Vector3; orientation: Quaternion };
  /** Where drones lie, in the Meridian's frame (`Rules`). */
  cells: readonly Vec3[];
  saddles: readonly Vec3[];
  /** Every rock and landmark to fly round. */
  obstacles: readonly Obstacle[];
}

export interface Obstacle {
  position: Vector3;
  radius: number;
}

/** A face as a drone meets it: its rock, its grid, and the surface under the grid as drawn. */
export interface DroneFace {
  rock: FieldRock;
  site: Pick<HarvestSite, "at" | "right" | "up">;
  /** How far the surface stands out of the grid's plane under each cell, m, row by row. */
  heights: ArrayLike<number> | null;
}

/** A cell of a face's grid, and how many there are a side. */
export const FACE_CELL = 2.5; // m
export const FACE_GRID = 8;

/** Drones on one face each have their own stretch of the face: this many across and up. */
const SLOTS_ACROSS = 4;
const SLOTS_UP = 2;
/** A drone past the last stretch waits its turn this much further out, m. */
const LAYER = 7;
/** From a drone's origin down to the ice while it scoops: its open bucket's edge is 1.2 m down, m. */
const HOVER = 1.7;

/** How long a drone takes to match the rock's turning, and to close on the face or leave it, s. */
const MATCH_TIME = 90;
const CLOSE_TIME = 150;
/** Getting up to speed and slowing down, s. */
const RAMP = 60;
/** How far clear of a rock's furthest point a drone passes, m. */
const CLEARANCE = 14;
/** Straight off a cell, before the drone turns to go, m. */
const LIFT = 24;
/** The strips in a cell's wall light a drone up to this far off its place in the cell, m. */
const CELL_LIGHT = 14;
/** Where a drone goes round the ice gantry, off its saddle: forward along the hull, then out, m. */
const GANTRY_AHEAD = { x: 1.5, z: -16 };
const GANTRY_OUT = { x: 20, z: -16 };

/** Unloading: flying in from the holding point, then the bag's slide out and the empty one's back, s. */
const TO_SADDLE = 180;
const BAG_AT = 240;
const BAG_SLIDE = 30;
const BAG_CLEAR = 2.7; // m
/** One scoop: reach under the ice, close, tip the ice into the bag and open again, s. */
const SCOOP = 24;
/** How far a drone moves up and back over its stretch as it scoops, m. */
const SCOOP_REACH = 1.6;

export const BUCKET_SHUT = (80 * Math.PI) / 180;
/** How drones fly with the bucket. */
const BUCKET_FLIGHT = (38 * Math.PI) / 180;

const X = new Vector3(1, 0, 0);
const Y = new Vector3(0, 1, 0);
const Z = new Vector3(0, 0, 1);
/** A drone in a cell or on a saddle points along the Meridian's nose, its roof to starboard. */
const BERTHED = new Quaternion().setFromAxisAngle(Z, -Math.PI / 2);

const smooth = (t: number) => {
  const x = Math.min(Math.max(t, 0), 1);
  return x * x * (3 - 2 * x);
};
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

const _right = new Vector3();
const _up = new Vector3();
const _axis = new Vector3();
const _centre = new Vector3();
const _tangent = new Vector3();
const _normal = new Vector3();
const _back = new Vector3();
const _side = new Vector3();
const _rock = new Quaternion();
const _lag = new Quaternion();
const _q = new Quaternion();
const _basis = new Matrix4();
const ORIGIN = new Vector3();

/** The distance covered after `t` of `total` seconds, as a share, speeding up and slowing down over `ramp`. */
export function eased(t: number, total: number, ramp: number): number {
  if (total <= 0) return 1;
  const r = Math.min(ramp, total / 2);
  const x = Math.min(Math.max(t, 0), total);
  const distance = (s: number) => (s < r ? (s * s) / (2 * r) : s - r / 2);
  const whole = total - r;
  return x <= total / 2 ? distance(x) / whole : 1 - distance(total - x) / whole;
}

/**
 * `from` to `to` by way of a point beside each obstacle in between, so the
 * straight lines through them all pass clear.
 */
export function route(from: Vector3, to: Vector3, obstacles: readonly Obstacle[]): Vector3[] {
  const points = [from.clone()];
  detour(from, to, obstacles, points, 5);
  return points;
}

/** Adds the way from `from` to `to` to `points`, `to` included. */
function detour(
  from: Vector3,
  to: Vector3,
  obstacles: readonly Obstacle[],
  points: Vector3[],
  depth: number,
): void {
  const way = new Vector3().subVectors(to, from);
  const length = way.length();
  const along = way.clone().divideScalar(Math.max(length, 1e-6));
  const near = new Vector3();
  let worst: { obstacle: Obstacle; at: Vector3; depth: number } | null = null;
  for (const obstacle of obstacles) {
    const s = near.subVectors(obstacle.position, from).dot(along);
    // One beside an end of the leg: the ends are clear already.
    if (s <= 1 || s >= length - 1) continue;
    const at = from.clone().addScaledVector(along, s);
    const inside = obstacle.radius + CLEARANCE - at.distanceTo(obstacle.position);
    if (inside > 0.5 && (!worst || inside > worst.depth)) worst = { obstacle, at, depth: inside };
  }
  if (!worst || depth === 0) {
    points.push(to.clone());
    return;
  }
  const { obstacle, at } = worst;
  const out = at.sub(obstacle.position);
  if (out.length() < 1) out.crossVectors(along, Math.abs(along.y) < 0.9 ? Y : X);
  // A little wider than it needs, since the curve through the points cuts corners.
  out.setLength((obstacle.radius + CLEARANCE) * 1.12);
  const round = out.add(obstacle.position);
  detour(from, round, obstacles, points, depth - 1);
  detour(round, to, obstacles, points, depth - 1);
}

/** The middle of the stretch of a face that drone `index` works, in the rock's own frame, and which way is out. */
export function slot(face: DroneFace, index: number, out: Vector3, normal: Vector3): Vector3 {
  const across = index % SLOTS_ACROSS;
  const up = Math.floor(index / SLOTS_ACROSS) % SLOTS_UP;
  const layer = Math.floor(index / (SLOTS_ACROSS * SLOTS_UP));
  const columns = FACE_GRID / SLOTS_ACROSS;
  const rows = FACE_GRID / SLOTS_UP;
  let height = 0;
  if (face.heights) {
    height = -Infinity;
    for (let r = up * rows; r < (up + 1) * rows; r++) {
      for (let c = across * columns; c < (across + 1) * columns; c++) {
        height = Math.max(height, face.heights[r * FACE_GRID + c]!);
      }
    }
  }
  _right.fromArray(face.site.right);
  _up.fromArray(face.site.up);
  normal.crossVectors(_right, _up);
  return out
    .fromArray(face.site.at)
    .addScaledVector(_right, ((across + 0.5) * columns - FACE_GRID / 2) * FACE_CELL)
    .addScaledVector(_up, (FACE_GRID / 2 - (up + 0.5) * rows) * FACE_CELL)
    .addScaledVector(normal, height + HOVER + layer * LAYER);
}

/**
 * The way between the Meridian and a face. `pose` takes seconds since leaving
 * the Meridian's end, so a drone flying home reads the trip backwards.
 */
class Trip {
  private readonly curve: CatmullRomCurve3;
  private readonly cruise: number;
  private readonly match: number;
  private readonly close: number;
  private readonly at = new Vector3();
  private readonly normal = new Vector3();
  /** How far off its stretch of the face a drone turns with the rock before it closes in, m. */
  private readonly off: number;
  private readonly face: DroneFace;
  private readonly tickSeconds: number;
  private readonly length: number;
  private readonly home: Quaternion;
  /** The drone's attitude as it leaves the curve and starts to turn with the rock. */
  private readonly met = new Quaternion();
  /** 1 out to the face, -1 home from it: which way the rock turns as the trip is read. */
  private readonly sense: 1 | -1;

  constructor(
    leaving: readonly Vector3[],
    face: DroneFace,
    index: number,
    world: DroneWorld,
    takes: number,
    /** The server tick at which the drone is `seconds` from the Meridian's end. */
    tickAt: (seconds: number) => number,
    sense: 1 | -1,
    tickSeconds: number,
  ) {
    this.face = face;
    this.sense = sense;
    this.tickSeconds = tickSeconds;
    this.home = world.meridian.orientation.clone().multiply(BERTHED);
    const squeeze = Math.min(1, (0.6 * takes) / (MATCH_TIME + CLOSE_TIME));
    this.match = MATCH_TIME * squeeze;
    this.close = CLOSE_TIME * squeeze;
    this.cruise = takes - this.match - this.close;

    slot(face, index, this.at, this.normal);
    // Out along the face's normal to a point clear of the whole rock.
    const { state } = face.rock;
    const clear = state.radius * 1.08 + CLEARANCE;
    const b = this.at.dot(this.normal);
    this.off = Math.max(Math.sqrt(Math.max(b * b - this.at.lengthSq() + clear * clear, 0)) - b, 12);

    const over = new Vector3();
    this.lockedAt(0, tickAt(this.cruise), this.off, over);
    this.met.copy(this.turnedAt(0, tickAt(this.cruise))).multiply(this.faced(_q));
    const start = leaving.at(-1)!;
    const points = [...leaving.slice(0, -1), ...route(start, over, world.obstacles)];
    this.curve = new CatmullRomCurve3(points, false, "centripetal");
    // Finer than three's own, for the turns at the Meridian's end of a long way.
    this.curve.arcLengthDivisions = Math.min(100 + points.length * 60, 800);
    this.length = this.curve.getLength();
  }

  pose(seconds: number, tick: number, out: DronePose): void {
    const x = seconds - this.cruise;
    if (x < 0) {
      const share = eased(seconds, this.cruise, RAMP);
      this.curve.getPointAt(share, out.position);
      this.curve.getTangentAt(share, _tangent);
      if (this.sense < 0) _tangent.negate();
      const gone = share * this.length;
      const left = this.length - gone;
      heading(_tangent, out.orientation);
      if (gone < 60) {
        _q.copy(out.orientation);
        out.orientation.copy(this.home).slerp(_q, smooth((gone - LIFT * 0.6) / (60 - LIFT * 0.6)));
      }
      if (left < 60) out.orientation.slerp(this.met, smooth(1 - left / 60));
    } else {
      const closing = smooth((x - this.match) / this.close);
      this.lockedAt(x, tick, this.off * (1 - closing), out.position);
      out.orientation.copy(this.turnedAt(x, tick)).multiply(this.faced(_q));
    }
  }

  /** How far through `seconds` the drone has got on its last approach, 0–1: 1 is at the ice. */
  closeness(seconds: number): number {
    return smooth((seconds - this.cruise - this.match) / this.close);
  }

  /** How hard the drone pushes: getting up to speed, and a little to hold it on the way. */
  thrust(seconds: number): number {
    const leaving = this.sense > 0 ? seconds : this.cruise - seconds;
    return leaving >= 0 && leaving < RAMP ? 1 - smooth(leaving / RAMP - 0.3) : 0;
  }

  /** The rock's turn at `tick`, less what the drone still lags it by `x` seconds after it leaves the curve. */
  private turnedAt(x: number, tick: number): Quaternion {
    const { state } = this.face.rock;
    rockTurn(this.face.rock, tick, this.tickSeconds, _rock);
    const behind = Math.max(this.match - x, 0);
    const lag = (this.sense * state.spinRate * behind * behind) / (2 * Math.max(this.match, 1e-6));
    return _rock.premultiply(_lag.setFromAxisAngle(_axis.fromArray(state.spinAxis), lag));
  }

  /** Over the drone's stretch of the face, `off` metres out. */
  private lockedAt(x: number, tick: number, off: number, out: Vector3): Vector3 {
    return out
      .copy(this.at)
      .addScaledVector(this.normal, off)
      .applyQuaternion(this.turnedAt(x, tick))
      .add(_centre.fromArray(this.face.rock.state.position));
  }

  /** Belly to the face, nose up its grid, in the rock's own frame. */
  private faced(out: Quaternion): Quaternion {
    return pointed(_up.fromArray(this.face.site.up), this.normal, out);
  }
}

/** The attitude with the nose along `nose` and the roof toward `roof`, which is at right angles to it. */
function pointed(nose: Vector3, roof: Vector3, out: Quaternion): Quaternion {
  _back.copy(nose).negate();
  _basis.makeBasis(_side.crossVectors(roof, _back), roof, _back);
  return out.setFromRotationMatrix(_basis);
}

/** The attitude for flying along `way`, the roof up. */
function heading(way: Vector3, out: Quaternion): Quaternion {
  // Straight up or down, any roof will do as long as it holds still.
  return out.setFromRotationMatrix(_basis.lookAt(ORIGIN, way, Math.abs(way.y) < 0.98 ? Y : X));
}

/** A point `off` from `base` (both in the Meridian's frame), in the world. */
function besideShip(world: DroneWorld, base: Vec3, off: Partial<Record<"x" | "y" | "z", number>>) {
  return new Vector3(base[0] + (off.x ?? 0), base[1] + (off.y ?? 0), base[2] + (off.z ?? 0))
    .applyQuaternion(world.meridian.orientation)
    .add(world.meridian.position);
}

/** Drone `index`'s own cell, in the Meridian's frame. */
function cellOf(world: DroneWorld, index: number): Vec3 {
  return world.cells[index % Math.max(world.cells.length, 1)] ?? [0, 0, 0];
}

/** Where drone `index` waits for a saddle: ahead of the gantry and out from the hull. */
export function holdingPoint(world: DroneWorld, index: number): Vector3 {
  const base = world.saddles[0] ?? [0, 0, 0];
  return besideShip(world, base, {
    x: 34 + 13 * (index % 4),
    y: 8 - 13 * Math.floor(index / 4),
    z: -26,
  });
}

/** One drone's phase, worked out once and then read every frame: the drone at server tick `tick`. */
type Flight = (tick: number, out: DronePose) => void;

/**
 * Works out drone `index`'s phase. Null if its face isn't known (yet), so
 * there's nowhere to draw the drone.
 */
export function planFlight(
  drone: HarvestDrone,
  index: number,
  given: number,
  world: DroneWorld,
  face: DroneFace | null,
  tickSeconds: number,
): Flight | null {
  const { phase, takes, left } = drone;
  const began = given - (takes - left) / tickSeconds;
  const ends = given + left / tickSeconds;
  const since = (tick: number) => Math.min(Math.max((tick - began) * tickSeconds, 0), takes);
  const home = world.meridian.orientation.clone().multiply(BERTHED);
  const saddle = drone.saddle === null ? null : world.saddles[drone.saddle];
  const aroundGantry = (at: Vec3) => [
    besideShip(world, at, {}),
    besideShip(world, at, GANTRY_AHEAD),
    besideShip(world, at, GANTRY_OUT),
  ];
  const cell = cellOf(world, index);

  switch (phase) {
    case "idle":
      return (_tick, out) => {
        // The Meridian may be under way, so the cell is read off her afresh.
        const { position, orientation } = world.meridian;
        out.position.fromArray(cell).applyQuaternion(orientation).add(position);
        out.orientation.copy(orientation).multiply(BERTHED);
        out.bucket = BUCKET_FLIGHT;
        out.lamps = false;
      };
    case "stowing": {
      const from = saddle ? aroundGantry(saddle) : [holdingPoint(world, index)];
      const way = along([
        ...from,
        besideShip(world, cell, { x: LIFT }),
        besideShip(world, cell, {}),
      ]);
      return (tick, out) => {
        way.getPointAt(eased(since(tick), takes, RAMP / 2), out.position);
        out.orientation.copy(home);
        out.bucket = BUCKET_FLIGHT;
      };
    }
    case "holding": {
      const at = holdingPoint(world, index);
      return (_tick, out) => {
        out.position.copy(at);
        out.orientation.copy(home);
        out.bucket = BUCKET_FLIGHT;
        out.full = 1;
      };
    }
    case "unloading": {
      if (!saddle) return null;
      const arrive = Math.min(TO_SADDLE, takes / 3);
      const way = along([...aroundGantry(saddle), holdingPoint(world, index)].reverse());
      return (tick, out) => {
        const t = since(tick);
        way.getPointAt(eased(t, arrive, RAMP / 2), out.position);
        out.orientation.copy(home);
        out.bucket = BUCKET_FLIGHT;
        // The bag slides out to the gantry, which hangs an empty one in its place.
        const out1 = smooth((t - BAG_AT) / BAG_SLIDE);
        const back = smooth((t - BAG_AT - 2 * BAG_SLIDE) / BAG_SLIDE);
        out.bagOut = BAG_CLEAR * (out1 - back);
        out.full = t < BAG_AT + 1.5 * BAG_SLIDE ? 1 : 0;
      };
    }
    case "outbound": {
      if (!face) return null;
      const leaving = saddle
        ? aroundGantry(saddle)
        : [besideShip(world, cell, {}), besideShip(world, cell, { x: LIFT })];
      const tickAt = (seconds: number) => began + seconds / tickSeconds;
      const trip = new Trip(leaving, face, index, world, takes, tickAt, 1, tickSeconds);
      return (tick, out) => {
        const t = since(tick);
        trip.pose(t, tick, out);
        out.bucket = lerp(BUCKET_FLIGHT, 0, trip.closeness(t));
        out.thrust = trip.thrust(t);
      };
    }
    case "inbound": {
      if (!face) return null;
      const leaving = [holdingPoint(world, index)];
      const tickAt = (seconds: number) => ends - seconds / tickSeconds;
      const trip = new Trip(leaving, face, index, world, takes, tickAt, -1, tickSeconds);
      return (tick, out) => {
        const t = takes - since(tick);
        trip.pose(t, tick, out);
        out.bucket = lerp(BUCKET_FLIGHT, 0, trip.closeness(t));
        out.thrust = trip.thrust(t);
        out.full = 1;
      };
    }
    case "loading": {
      if (!face) return null;
      const at = new Vector3();
      slot(face, index, at, _normal);
      const nose = new Vector3().fromArray(face.site.up);
      const lie = pointed(nose, _normal, new Quaternion());
      const centre = new Vector3().fromArray(face.rock.state.position);
      return (tick, out) => {
        const t = since(tick);
        const scoop = scoopAt(t);
        rockTurn(face.rock, tick, tickSeconds, _rock);
        out.position
          .copy(at)
          .addScaledVector(nose, scoop.reach * SCOOP_REACH)
          .applyQuaternion(_rock)
          .add(centre);
        out.orientation.multiplyQuaternions(_rock, lie);
        out.bucket = scoop.bucket;
        out.full = takes > 0 ? t / takes : 1;
      };
    }
  }
}

/** A drone's bucket and its reach over the ice (0–1) at `t` seconds into its scooping. */
export function scoopAt(t: number): { bucket: number; reach: number } {
  const p = (t % SCOOP) / SCOOP;
  const shut = smooth((p - 0.4) / 0.2) - smooth((p - 0.7) / 0.2);
  return { bucket: BUCKET_SHUT * shut, reach: smooth(p / 0.4) - smooth((p - 0.65) / 0.3) };
}

function along(points: Vector3[]): CatmullRomCurve3 {
  return new CatmullRomCurve3(points, false, "centripetal");
}

/**
 * The whole fleet, frame by frame. A drone's way is planned when its phase
 * begins, and again if the rocks are laid out anew.
 */
export class DronePaths {
  private readonly flights: { key: string; plan: Flight | null }[] = [];
  private readonly poses: DronePose[] = [];
  /** What the plans were last checked against. */
  private checked: readonly unknown[] = [];

  /**
   * Every drone at server tick `tick`. `laid` changes whenever anything else
   * the plans rest on does: the rocks' places, or a face's surface becoming known.
   */
  update(
    harvest: HarvestState,
    world: DroneWorld,
    faceOf: (site: number) => DroneFace | null,
    laid: string | number,
    tick: number,
    tickSeconds: number,
  ): readonly DronePose[] {
    const against = [harvest, laid];
    const stale = against.some((x, i) => x !== this.checked[i]);
    this.checked = against;
    const shown: DronePose[] = [];
    harvest.drones.forEach((drone, index) => {
      const flight = (this.flights[index] ??= { key: "", plan: null });
      if (stale) {
        const began = harvest.tick - (drone.takes - drone.left) / tickSeconds;
        const key = [drone.phase, drone.site, drone.saddle, began.toFixed(0), laid].join();
        if (key !== flight.key || !flight.plan) {
          flight.key = key;
          const face = drone.site === null ? null : faceOf(drone.site);
          flight.plan = planFlight(drone, index, harvest.tick, world, face, tickSeconds);
        }
      }
      if (!flight.plan) return;
      const pose = (this.poses[index] ??= {
        index,
        position: new Vector3(),
        orientation: new Quaternion(),
        bucket: 0,
        full: 0,
        bagOut: 0,
        berthed: 0,
        lamps: false,
        thrust: 0,
      });
      pose.full = pose.bagOut = pose.thrust = pose.bucket = 0;
      pose.lamps = true;
      flight.plan(tick, pose);
      const fromCell = pose.position.distanceTo(besideShip(world, cellOf(world, index), {}));
      pose.berthed = 1 - smooth(fromCell / CELL_LIGHT);
      shown.push(pose);
    });
    return shown;
  }
}
