import { Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { AsteroidState } from "../net/protocol/AsteroidState";
import type { DronePhase } from "../net/protocol/DronePhase";
import type { HarvestDrone } from "../net/protocol/HarvestDrone";
import type { HarvestState } from "../net/protocol/HarvestState";
import type { Vec3 } from "../net/protocol/Vec3";
import {
  BUCKET_SHUT,
  type DroneFace,
  type DronePose,
  DronePaths,
  type DroneWorld,
  eased,
  type Obstacle,
  route,
  scoopAt,
} from "./drone-path";

const TICK = 1 / 30;
const SPIN = 0.02;

/** A turning rock 1.2 km out, with the face on its far side from the Meridian. */
function face(at: Vec3 = [40, 0, 0], right: Vec3 = [0, 0, -1]): DroneFace {
  const state = {
    position: [1200, 60, -200],
    radius: 45,
    spinAxis: [0, 1, 0],
    spinRate: SPIN,
    spinAngle: 0.3,
    baseOrientation: [0, 0, 0, 1],
  } as unknown as AsteroidState;
  return { rock: { state, tick: 0 }, site: { at, right, up: [0, 1, 0] }, heights: null };
}

const target = face().rock.state;
const rocks: Obstacle[] = [
  { position: new Vector3().fromArray(target.position), radius: target.radius * 1.05 },
  { position: new Vector3(600, 10, -90), radius: 60 }, // in the way
  { position: new Vector3(800, 90, -100), radius: 40 },
];
const world: DroneWorld = {
  meridian: { position: new Vector3(), orientation: new Quaternion() },
  cells: Array.from({ length: 12 }, (_, i): Vec3 => [
    3.5,
    -29 - 8 * (i % 4),
    23 - 10 * Math.floor(i / 4),
  ]),
  saddles: [
    [4, -65, 2],
    [4, -77, 2],
  ],
  obstacles: rocks,
};

/** One drone in `phase`, its clock at zero at tick 0. */
function pose(
  phase: DronePhase,
  seconds: number,
  more: Partial<HarvestDrone> = {},
  index = 0,
  on = face(),
): DronePose {
  const takes = { outbound: 4800, inbound: 4800, loading: 1800, unloading: 900, stowing: 300 };
  const length = phase in takes ? takes[phase as keyof typeof takes] : 0;
  const drone: HarvestDrone = {
    phase,
    site: 0,
    saddle: null,
    load: 15,
    takes: length,
    left: length,
    ...more,
  };
  const idle: HarvestDrone = { ...drone, phase: "idle", site: null, takes: 0, left: 0 };
  const drones = Array.from({ length: index + 1 }, (_, i) => (i === index ? drone : idle));
  const harvest = { tick: 0, drones } as unknown as HarvestState;
  const poses = new DronePaths().update(harvest, world, () => on, 0, seconds / TICK, TICK);
  const found = poses[index]!;
  return { ...found, position: found.position.clone(), orientation: found.orientation.clone() };
}

const noseOf = (p: DronePose) => new Vector3(0, 0, -1).applyQuaternion(p.orientation);
const roofOf = (p: DronePose) => new Vector3(0, 1, 0).applyQuaternion(p.orientation);

describe("a drone's trip", () => {
  it("starts each phase where the last one ended", () => {
    const pairs: [string, DronePose, DronePose, number][] = [
      // The rock has turned as far at the start of one phase as at the end of the other.
      ["out, then loading", pose("outbound", 4800), pose("loading", 0, {}, 0, turned(4800)), 0.5],
      ["cell, then out", pose("idle", 0), pose("outbound", 0), 0.01],
      ["home, then holding", pose("inbound", 4800), pose("holding", 0), 0.01],
      ["holding, then in", pose("holding", 0), pose("unloading", 0, { saddle: 1 }), 0.01],
      [
        "saddle, then out",
        pose("unloading", 900, { saddle: 1 }),
        pose("outbound", 0, { saddle: 1 }),
        0.01,
      ],
      [
        "saddle, then to its cell",
        pose("unloading", 900, { saddle: 0 }),
        pose("stowing", 0, { saddle: 0 }),
        0.01,
      ],
      ["stowed, then idle", pose("stowing", 300, { saddle: 0 }), pose("idle", 0), 0.01],
    ];
    for (const [what, before, after, within] of pairs) {
      expect(before.position.distanceTo(after.position), what).toBeLessThan(within);
      expect(before.orientation.angleTo(after.orientation), what).toBeLessThan(0.02);
    }
  });

  it("moves at a drone's pace the whole way, without a jump", () => {
    for (const [phase, takes, most] of [
      ["outbound", 4800, 1.6],
      ["inbound", 4800, 1.6],
      ["unloading", 900, 0.8],
      ["stowing", 300, 0.8],
    ] as const) {
      let last = pose(phase, 0, { saddle: 0 });
      for (let t = 5; t <= takes; t += 5) {
        const now = pose(phase, t, { saddle: 0 });
        // The rock's own turning adds to the pace over its face.
        expect(now.position.distanceTo(last.position) / 5, `${phase} at ${t} s`).toBeLessThan(most);
        expect(now.orientation.angleTo(last.orientation), `${phase} at ${t} s`).toBeLessThan(0.35);
        last = now;
      }
    }
  });

  it("goes round the rocks in between, and round its own rock to a face behind it", () => {
    for (const phase of ["outbound", "inbound"] as const) {
      for (let t = 0; t <= 4800; t += 20) {
        const { position } = pose(phase, t);
        for (const rock of rocks.slice(1)) {
          expect(position.distanceTo(rock.position), `${phase} at ${t} s`).toBeGreaterThan(
            rock.radius + 5,
          );
        }
        // Only at the face is a drone nearer its own rock than the rock's furthest point.
        const reach = position.distanceTo(rocks[0]!.position);
        const near = phase === "outbound" ? 4800 - t : t;
        if (near > 240) expect(reach, `${phase} at ${t} s`).toBeGreaterThan(rocks[0]!.radius + 5);
      }
    }
  });

  it("hangs over its own stretch of the face, belly to the ice, turning with the rock", () => {
    const on = face();
    const spots = Array.from({ length: 8 }, (_, i) => pose("loading", 0, {}, i, on).position);
    for (let i = 0; i < 8; i++) {
      for (let j = 0; j < i; j++) {
        expect(spots[i]!.distanceTo(spots[j]!)).toBeGreaterThan(4.9);
      }
    }
    // A scoop takes the drone back to where it began.
    const quarter = Math.PI / 2 / SPIN;
    const later = pose("loading", quarter - (quarter % 24), {}, 0, on);
    const angle = SPIN * (quarter - (quarter % 24));
    const centre = rocks[0]!.position;
    const expected = spots[0]!
      .clone()
      .sub(centre)
      .applyAxisAngle(new Vector3(0, 1, 0), angle);
    expect(later.position.clone().sub(centre).distanceTo(expected)).toBeLessThan(0.05);
    const out = later.position.clone().sub(centre).normalize();
    expect(roofOf(later).dot(out)).toBeGreaterThan(0.95);
    expect(noseOf(later).y).toBeGreaterThan(0.99);
  });

  it("fills its bag at the face and hands it over on the saddle", () => {
    expect(pose("outbound", 2000).full).toBe(0);
    expect(pose("loading", 900).full).toBeCloseTo(0.5);
    expect(pose("inbound", 2000).full).toBe(1);
    const slid = [0, 200, 285, 899].map((t) => pose("unloading", t, { saddle: 0 }));
    expect(slid.map((p) => p.full)).toEqual([1, 1, 0, 0]);
    expect(slid.map((p) => Math.round(p.bagOut * 10) / 10)).toEqual([0, 0, 2.7, 0]);
  });
});

/** The far-side rock as it stands `seconds` on, given at tick 0. */
function turned(seconds: number): DroneFace {
  const f = face();
  return { ...f, rock: { ...f.rock, tick: -seconds / TICK } };
}

describe("the way between two points", () => {
  it("runs straight with nothing in between, and wide of a rock in the middle", () => {
    const [a, b] = [new Vector3(), new Vector3(500, 0, 0)];
    expect(route(a, b, [])).toHaveLength(2);
    const rock = { position: new Vector3(250, 0, 0), radius: 50 };
    const way = route(a, b, [rock]);
    expect(way.length).toBeGreaterThan(2);
    for (const p of way) expect(p.distanceTo(rock.position)).toBeGreaterThan(rock.radius);
  });

  it("speeds up, holds its pace and slows down", () => {
    expect([0, 50, 100].map((t) => eased(t, 100, 20))).toEqual([0, 0.5, 1]);
    const pace = (t: number) => eased(t + 1, 100, 20) - eased(t, 100, 20);
    expect(pace(0)).toBeLessThan(pace(30) / 10);
    expect(pace(30)).toBeCloseTo(pace(60));
  });

  it("scoops with an open bucket and shuts it on the ice", () => {
    expect(scoopAt(0)).toEqual({ bucket: 0, reach: 0 });
    const shut = Array.from({ length: 48 }, (_, i) => scoopAt(i / 2).bucket);
    expect(Math.max(...shut)).toBeCloseTo(BUCKET_SHUT);
    expect(Math.min(...shut)).toBeGreaterThanOrEqual(0);
  });

  it("gives a drone its cell's light in the cell, and none out of the cell", () => {
    expect(pose("idle", 0).berthed).toBe(1);
    expect(pose("loading", 900).berthed).toBe(0);
    expect(pose("unloading", 300, { saddle: 1 }).berthed).toBe(0);
  });
});
