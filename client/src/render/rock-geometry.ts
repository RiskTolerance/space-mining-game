import * as THREE from "three";
import { mergeVertices, toCreasedNormals } from "three/addons/utils/BufferGeometryUtils.js";

import type { LandmarkShape } from "../net/protocol/LandmarkShape";
import { mulberry32, Noise3 } from "./noise";
import type { ShapeJob } from "./rock-pack";

/** Faces meeting at more than this are shaded as a hard edge (fracture lines). */
const CREASE_ANGLE = THREE.MathUtils.degToRad(40);
/** The rock's furthest point, as a fraction of its collision radius. */
const OUTER_RADIUS = 1.05;

/** Surface radius of a rock along a unit direction, before stretching. */
type RadiusFn = (dir: THREE.Vector3) => number;

/**
 * The asteroid shapes: one seed each, shared by every asteroid whatever its
 * resource, drawn at these icosphere subdivisions (close up, then far). The
 * server picks each rock's shape and collides against a table of their
 * surfaces (`bun run gen:rock-shapes`), so changing a shape means
 * regenerating that table.
 */
export const ASTEROID_SHAPE_SEEDS: readonly number[] = Array.from(
  { length: 18 },
  (_, s) => s * 7919 + 17,
);
export const ASTEROID_DETAILS: readonly number[] = [22, 7];

/**
 * One rock shape at several levels of detail (icosphere subdivisions), all
 * scaled together so they line up. About 1 m in radius; the furthest point
 * sits at 1.05.
 *
 * Each seed picks an archetype (see ROCK_ARCHETYPES), then builds a radius
 * over directions: broad lumps, sharp noise ridges, flat fracture planes
 * sliced through it (r = min(r, d / cos)), craters, then grit on top.
 * Normals are creased so the fracture edges stay sharp.
 *
 * Each geometry carries a `cavity` attribute: 0.5 is flush with the
 * surrounding surface, toward 1 is a hollow, toward 0 an exposed edge.
 */
export function rockGeometries(seed: number, details: readonly number[]): THREE.BufferGeometry[] {
  const { meshes, scale } = scaledRock(seed, details);
  return meshes.map(({ geometry, detail }) => {
    geometry.scale(scale, scale, scale);
    return finish(geometry, Math.max(1, Math.round(detail / 3)));
  });
}

/**
 * How far out a rock shape's surface is along a unit direction, as
 * `rockGeometries(seed, details)` draws it, in its units (the collision
 * radius is 1). For the server's surface table (scripts/gen-rock-shapes.ts).
 */
export function rockSurface(
  seed: number,
  details: readonly number[],
): (dir: THREE.Vector3) => number {
  const { radius, stretch, scale } = scaledRock(seed, details);
  const v = new THREE.Vector3();
  const p = new THREE.Vector3();
  return (dir) => {
    // The mesh puts unit direction v at stretch ⊙ v · r(v), so the point
    // along `dir` comes from the v parallel to dir ÷ stretch.
    v.copy(dir).divide(stretch).normalize();
    return scale * radius(v) * p.copy(v).multiply(stretch).length();
  };
}

/** A rock shape, its meshes at `details`, and the scale that puts its furthest point at OUTER_RADIUS. */
function scaledRock(seed: number, details: readonly number[]) {
  const random = mulberry32(seed);
  const { radius, stretch } = rockShape(seed, random);
  const meshes = details.map((detail) => displacedSphere(detail, radius, stretch));
  let furthest = 0;
  for (const mesh of meshes) furthest = Math.max(furthest, mesh.furthest);
  return { radius, stretch, meshes, scale: OUTER_RADIUS / furthest };
}

/** A single level of detail; see `rockGeometries`. */
export function rockGeometry(seed: number, detail: number): THREE.BufferGeometry {
  return rockGeometries(seed, [detail])[0]!;
}

/**
 * A rubble-pile landmark at several levels of detail: `landmarkSurface`
 * (what the server collides with), roughened with lumps, small craters and a
 * scatter of boulders that stay within a couple of percent of it. Not
 * rescaled: one unit is the landmark's radius. Carries `cavity`.
 */
export function landmarkGeometries(
  seed: number,
  shape: LandmarkShape,
  details: number[],
): THREE.BufferGeometry[] {
  const radius = landmarkDetail(seed, shape);
  return details.map((detail) => {
    const { geometry } = displacedSphere(detail, radius, new THREE.Vector3(1, 1, 1));
    return finish(geometry, Math.max(1, Math.round(detail / 3)), THREE.MathUtils.degToRad(50));
  });
}

/** Builds one job's shape at each level of detail (see rock-shapes.ts). */
export function buildShape(job: ShapeJob, details: number[]): THREE.BufferGeometry[] {
  return job.kind === "rock"
    ? rockGeometries(job.seed, details)
    : landmarkGeometries(job.seed, job.shape, details);
}

interface CompiledShape {
  squash: number;
  stretch: number;
  profile: number;
  lobes: { centre: THREE.Vector3; radii: THREE.Vector3 }[];
  cuts: { normal: THREE.Vector3; offset: number }[];
  craters: { centre: THREE.Vector3; size: number; depth: number }[];
}

function compile(shape: LandmarkShape): CompiledShape {
  const v = (a: readonly number[]) => new THREE.Vector3().fromArray(a);
  return {
    squash: shape.squash,
    stretch: shape.stretch,
    profile: shape.profile,
    lobes: shape.lobes.map((l) => ({ centre: v(l.centre), radii: v(l.radii) })),
    cuts: shape.cuts.map((c) => ({ normal: v(c.normal), offset: c.offset })),
    craters: shape.craters.map((c) => ({ centre: v(c.centre), size: c.size, depth: c.depth })),
  };
}

const _q = new THREE.Vector3();
const _e = new THREE.Vector3();

/**
 * A landmark's surface along unit `v` (in its own frame), in units of its
 * radius. Must match `Landmark::surface` in server/src/game/field.rs, which
 * ships collide with: a top-shaped body, unioned with ellipsoid lobes,
 * sliced by flat cuts, then dented by craters.
 */
function landmarkSurface(shape: CompiledShape, v: THREE.Vector3): number {
  const { squash, stretch, profile } = shape;
  const across = Math.hypot(v.x / stretch, v.z);
  const along = Math.abs(v.y / squash);
  let r = (across ** profile + along ** profile) ** (-1 / profile);
  for (const lobe of shape.lobes) {
    // Where a ray from the centre leaves the ellipsoid (the far root).
    _q.copy(lobe.centre).negate().divide(lobe.radii);
    _e.copy(v).divide(lobe.radii);
    const a = _e.lengthSq();
    const b = 2 * _q.dot(_e);
    const c = _q.lengthSq() - 1;
    const disc = b * b - 4 * a * c;
    if (disc < 0) continue;
    const t = (-b + Math.sqrt(disc)) / (2 * a);
    if (t > 0) r = Math.max(r, t);
  }
  for (const cut of shape.cuts) {
    const cos = v.dot(cut.normal);
    if (cos > 1e-6) r = Math.min(r, cut.offset / cos);
  }
  for (const crater of shape.craters) {
    const d = Math.acos(THREE.MathUtils.clamp(v.dot(crater.centre), -1, 1)) / crater.size;
    if (d < 1) r -= crater.depth * (1 - d * d);
    else if (d < 1.3) r += crater.depth * 0.25 * Math.sin(((d - 1) / 0.3) * Math.PI);
  }
  return r;
}

/** The furthest a landmark shape reaches from its centre, in units of its radius (sampled). */
export function landmarkExtent(shape: LandmarkShape): number {
  const compiled = compile(shape);
  const v = new THREE.Vector3();
  const samples = 1500;
  const golden = Math.PI * (3 - Math.sqrt(5));
  let furthest = 0;
  for (let i = 0; i < samples; i++) {
    const y = 1 - (2 * (i + 0.5)) / samples;
    const ring = Math.sqrt(1 - y * y);
    v.set(ring * Math.cos(golden * i), y, ring * Math.sin(golden * i));
    furthest = Math.max(furthest, landmarkSurface(compiled, v));
  }
  return furthest * 1.05; // detail and sampling margin
}

/** The surface plus small detail the server doesn't know about. */
function landmarkDetail(seed: number, shape: LandmarkShape): RadiusFn {
  const compiled = compile(shape);
  const random = mulberry32(seed);
  const noise = new Noise3(seed);
  const craters = Array.from({ length: 8 + Math.floor(random() * 8) }, () => ({
    centre: randomDirection(random),
    size: 0.04 + random() ** 2 * 0.12,
    depth: 0.006 + random() * 0.012,
  }));
  // Mostly small boulders, a few big ones: power-law sizes (angular, rad).
  const boulders = Array.from({ length: 420 }, () => {
    const size = 0.012 * (1 - random() * 0.97) ** (-1 / 1.4);
    return {
      centre: randomDirection(random),
      size,
      cos: Math.cos(size),
      height: Math.min(size * 0.32, 0.03),
    };
  });

  return (v) => {
    // Lumps, dents and sharp ridges, sunk a little so they mostly sit inside
    // the surface ships collide with.
    let r =
      0.972 +
      0.085 * noise.fbm(v.x * 2.2, v.y * 2.2, v.z * 2.2, 4) +
      0.02 * noise.fbm(v.x * 9, v.y * 9, v.z * 9, 2);
    const ridge =
      1 - Math.min(1, Math.abs(noise.fbm(v.x * 3.1 + 17, v.y * 3.1, v.z * 3.1, 3)) * 2.4);
    r += 0.025 * ridge ** 4;
    for (const c of craters) {
      const d = v.angleTo(c.centre) / c.size;
      if (d < 1) r -= c.depth * (1 - d * d);
      else if (d < 1.3) r += c.depth * 0.25 * Math.sin(((d - 1) / 0.3) * Math.PI);
    }
    for (const b of boulders) {
      const cos = v.dot(b.centre);
      if (cos <= b.cos) continue;
      const d = Math.acos(Math.min(cos, 1)) / b.size;
      r += b.height * Math.sqrt(1 - d * d);
    }
    return r * landmarkSurface(compiled, v);
  };
}

/**
 * A random landmark shape for scenery (the distant giants), built from the
 * same archetypes the server uses for real landmarks (`landmark_shape` in
 * field.rs): a spinning top, a contact binary, an elongated bent rock, or a
 * faceted one.
 */
export function randomLandmarkShape(random: () => number): LandmarkShape {
  const range = (a: number, b: number) => a + (b - a) * random();
  const count = (a: number, b: number) => a + Math.floor(random() * (b - a + 1));
  const dir = () => randomDirection(random).toArray();
  const craters = (n: number, size: [number, number], depth: [number, number]) =>
    Array.from({ length: n }, () => ({
      centre: dir(),
      size: range(...size),
      depth: range(...depth),
    }));
  const cuts = (n: number, offset: [number, number]) =>
    Array.from({ length: n }, () => ({ normal: dir(), offset: range(...offset) }));
  const side = random() < 0.5 ? -1 : 1;

  switch (Math.floor(random() * 4)) {
    case 0: // spinning top
      return {
        squash: range(0.78, 0.9),
        stretch: range(1, 1.15),
        profile: range(1.5, 1.75),
        lobes: Array.from({ length: count(0, 2) }, () => {
          const r = range(0.25, 0.4);
          return {
            centre: randomDirection(random).multiplyScalar(range(0.6, 0.75)).toArray(),
            radii: [r, r * 0.85, r],
          };
        }),
        cuts: [],
        craters: craters(count(4, 7), [0.15, 0.5], [0.03, 0.08]),
      };
    case 1: // contact binary
      return {
        squash: range(0.7, 0.85),
        stretch: range(1.2, 1.4),
        profile: 2,
        lobes: [
          {
            centre: [-range(0.95, 1.15), range(-0.1, 0.1), range(-0.15, 0.15)],
            radii: [range(0.65, 0.8), range(0.55, 0.7), range(0.6, 0.75)],
          },
        ],
        cuts: cuts(count(0, 2), [0.85, 1]),
        craters: craters(count(2, 5), [0.15, 0.4], [0.03, 0.07]),
      };
    case 2: // elongated and bent
      return {
        squash: range(0.55, 0.7),
        stretch: range(1.6, 1.9),
        profile: 2,
        lobes: [-1, 1].map((end) => ({
          centre: [end * range(1, 1.25), range(-0.1, 0.1), side * range(0.22, 0.38)],
          radii: [range(0.55, 0.7), range(0.4, 0.5), range(0.45, 0.55)],
        })),
        cuts: cuts(count(1, 3), [0.8, 1.1]),
        craters: craters(count(3, 6), [0.12, 0.35], [0.03, 0.07]),
      };
    default: // faceted
      return {
        squash: range(0.8, 0.95),
        stretch: range(1.1, 1.3),
        profile: 1.9,
        lobes: [],
        cuts: cuts(count(4, 7), [0.72, 0.9]),
        craters: craters(count(2, 4), [0.15, 0.4], [0.03, 0.07]),
      };
  }
}

/**
 * Asteroid archetypes, picked per shape so the field isn't one kind of rock:
 * counts are [min, max], other ranges [min, max). `stretch` scales y and z
 * (x is the long axis, then everything is normalised). `cuts` are big
 * fracture planes; `chips` small ones flaking off whatever sticks out.
 */
const ROCK_ARCHETYPES = [
  // Blocky fragments: lots of flat fracture faces. The commonest.
  {
    weight: 3,
    cuts: [7, 13],
    chips: [18, 30],
    offset: [0.6, 0.86],
    lumps: 0.26,
    craters: [0, 2],
    craterSize: [0.16, 0.38],
    craterDepth: [0.025, 0.065],
    stretch: [
      [0.7, 1],
      [0.62, 0.94],
    ],
    lobes: false,
  },
  // Shards: long and thin.
  {
    weight: 1,
    cuts: [5, 9],
    chips: [12, 22],
    offset: [0.55, 0.8],
    lumps: 0.18,
    craters: [0, 1],
    craterSize: [0.16, 0.3],
    craterDepth: [0.02, 0.05],
    stretch: [
      [0.45, 0.62],
      [0.4, 0.58],
    ],
    lobes: false,
  },
  // Lumpy and rounded, barely fractured.
  {
    weight: 1.5,
    cuts: [0, 3],
    chips: [6, 12],
    offset: [0.75, 0.9],
    lumps: 0.34,
    craters: [1, 4],
    craterSize: [0.18, 0.4],
    craterDepth: [0.03, 0.07],
    stretch: [
      [0.75, 1],
      [0.7, 0.95],
    ],
    lobes: false,
  },
  // Slabs: flattened plates.
  {
    weight: 1,
    cuts: [6, 10],
    chips: [14, 24],
    offset: [0.6, 0.85],
    lumps: 0.2,
    craters: [0, 2],
    craterSize: [0.16, 0.3],
    craterDepth: [0.02, 0.05],
    stretch: [
      [0.38, 0.5],
      [0.8, 1],
    ],
    lobes: false,
  },
  // Peanuts: two lobes stuck together.
  {
    weight: 1,
    cuts: [2, 5],
    chips: [10, 18],
    offset: [0.8, 0.95],
    lumps: 0.16,
    craters: [0, 2],
    craterSize: [0.15, 0.3],
    craterDepth: [0.02, 0.05],
    stretch: [
      [0.62, 0.8],
      [0.58, 0.75],
    ],
    lobes: true,
  },
  // Battered: big, deep craters.
  {
    weight: 1,
    cuts: [2, 5],
    chips: [10, 18],
    offset: [0.75, 0.92],
    lumps: 0.2,
    craters: [4, 7],
    craterSize: [0.25, 0.5],
    craterDepth: [0.06, 0.12],
    stretch: [
      [0.72, 1],
      [0.65, 0.92],
    ],
    lobes: false,
  },
] as const;

function rockShape(
  seed: number,
  random: () => number,
): { radius: RadiusFn; stretch: THREE.Vector3 } {
  const noise = new Noise3(seed);
  const total = ROCK_ARCHETYPES.reduce((sum, a) => sum + a.weight, 0);
  let pick = random() * total;
  const kind = ROCK_ARCHETYPES.find((a) => (pick -= a.weight) <= 0) ?? ROCK_ARCHETYPES[0];
  const range = ([a, b]: readonly [number, number]) => a + (b - a) * random();
  const count = ([a, b]: readonly [number, number]) => a + Math.floor(random() * (b - a + 1));

  const cuts = Array.from({ length: count(kind.cuts) }, () => ({
    normal: randomDirection(random),
    offset: range(kind.offset),
  }));
  const craters = Array.from({ length: count(kind.craters) }, () => ({
    centre: randomDirection(random),
    size: range(kind.craterSize),
    depth: range(kind.craterDepth),
  }));
  // Peanut lobes: two spheres either side of the centre, both containing it.
  const lobeOffset = range([0.38, 0.48]);
  const lobeRadius = lobeOffset + range([0.15, 0.24]);
  const stretch = new THREE.Vector3(1, range(kind.stretch[0]), range(kind.stretch[1]));
  // Drawn after everything above, so adding chips left each shape's big
  // features where they were.
  const chips = Array.from({ length: count(kind.chips) }, () => ({
    normal: randomDirection(random),
    depth: range([0.03, 0.1]),
  }));

  const body: RadiusFn = (v) => {
    let base = 1;
    if (kind.lobes) {
      // Where a ray from the centre leaves either sphere; the further one.
      const exit = (side: number) => {
        const vc = v.x * side * lobeOffset;
        return vc + Math.sqrt(lobeRadius * lobeRadius - lobeOffset * lobeOffset + vc * vc);
      };
      base = Math.max(exit(1), exit(-1));
    }
    let r = base * (1 + kind.lumps * noise.fbm(v.x * 1.3, v.y * 1.3, v.z * 1.3, 4));
    // Ridges: sharp crests where a noise field crosses zero.
    const ridge =
      1 - Math.min(1, Math.abs(noise.fbm(v.x * 2.4 + 31, v.y * 2.4, v.z * 2.4, 3)) * 2.4);
    r += 0.06 * ridge ** 4;
    // Fracture planes slice the lumps flat. A small smooth-min chips the edges.
    for (const cut of cuts) {
      const cos = v.dot(cut.normal);
      if (cos > 0.05) r = smoothMin(r, cut.offset / cos, 0.02);
    }
    for (const c of craters) {
      const d = v.angleTo(c.centre) / c.size;
      if (d < 1) r -= c.depth * (1 - d * d);
      else if (d < 1.3) r += c.depth * 0.3 * Math.sin(((d - 1) / 0.3) * Math.PI);
    }
    return r;
  };
  // Chips: small flat faces a few per cent below the surface they cut, so
  // the outline stays angular from afar (5–15% of the rock across), where
  // the surface texture has blurred away.
  const chipPlanes = chips.map((c) => ({
    normal: c.normal,
    offset: body(c.normal) * (1 - c.depth),
  }));

  const radius: RadiusFn = (v) => {
    let r = body(v);
    for (const chip of chipPlanes) {
      const cos = v.dot(chip.normal);
      if (cos > 0.3) r = smoothMin(r, chip.offset / cos, 0.008);
    }
    // Grit over everything, fracture faces included.
    r += 0.016 * noise.fbm(v.x * 7 + 5, v.y * 7, v.z * 7, 3);
    r += 0.006 * noise.fbm(v.x * 19, v.y * 19 - 3, v.z * 19, 2);
    return r;
  };
  return { radius, stretch };
}

function displacedSphere(
  detail: number,
  radius: RadiusFn,
  stretch: THREE.Vector3,
): { geometry: THREE.BufferGeometry; detail: number; furthest: number } {
  let geometry: THREE.BufferGeometry = new THREE.IcosahedronGeometry(1, detail);
  geometry.deleteAttribute("normal");
  geometry.deleteAttribute("uv");
  geometry = mergeVertices(geometry);

  const pos = geometry.getAttribute("position") as THREE.BufferAttribute;
  const v = new THREE.Vector3();
  let furthest = 0;
  for (let i = 0; i < pos.count; i++) {
    v.fromBufferAttribute(pos, i).normalize();
    v.multiplyScalar(radius(v)).multiply(stretch);
    furthest = Math.max(furthest, v.length());
    pos.setXYZ(i, v.x, v.y, v.z);
  }
  return { geometry, detail, furthest };
}

/**
 * Adds the cavity attribute and normals to an indexed rock mesh: creased at
 * `creaseAngle` (radians), or smooth everywhere if it's null.
 */
function finish(
  geometry: THREE.BufferGeometry,
  smoothing: number,
  creaseAngle: number | null = CREASE_ANGLE,
): THREE.BufferGeometry {
  geometry.computeVertexNormals();
  geometry.setAttribute("cavity", new THREE.BufferAttribute(cavity(geometry, smoothing), 1));
  const result =
    creaseAngle === null ? geometry : mergeVertices(toCreasedNormals(geometry, creaseAngle));
  result.computeBoundingSphere();
  return result;
}

/**
 * How far each vertex sits below (hollow) or above (edge) a smoothed copy
 * of the surface, along its normal. Cheap stand-in for baked occlusion.
 */
function cavity(geometry: THREE.BufferGeometry, iterations: number): Float32Array {
  const pos = geometry.getAttribute("position") as THREE.BufferAttribute;
  const normal = geometry.getAttribute("normal") as THREE.BufferAttribute;
  const index = geometry.getIndex()!;
  const n = pos.count;

  const neighbours: number[][] = Array.from({ length: n }, () => []);
  for (let i = 0; i < index.count; i += 3) {
    const a = index.getX(i);
    const b = index.getX(i + 1);
    const c = index.getX(i + 2);
    neighbours[a]!.push(b, c);
    neighbours[b]!.push(c, a);
    neighbours[c]!.push(a, b);
  }

  let smooth = Float32Array.from(pos.array as ArrayLike<number>);
  let next = new Float32Array(smooth.length);
  for (let it = 0; it < iterations; it++) {
    for (let i = 0; i < n; i++) {
      const list = neighbours[i]!;
      let x = 0;
      let y = 0;
      let z = 0;
      for (const j of list) {
        x += smooth[j * 3]!;
        y += smooth[j * 3 + 1]!;
        z += smooth[j * 3 + 2]!;
      }
      const k = 1 / list.length;
      next[i * 3] = x * k;
      next[i * 3 + 1] = y * k;
      next[i * 3 + 2] = z * k;
    }
    [smooth, next] = [next, smooth];
  }

  const out = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const dx = smooth[i * 3]! - pos.getX(i);
    const dy = smooth[i * 3 + 1]! - pos.getY(i);
    const dz = smooth[i * 3 + 2]! - pos.getZ(i);
    const depth = dx * normal.getX(i) + dy * normal.getY(i) + dz * normal.getZ(i);
    out[i] = THREE.MathUtils.clamp(0.5 + depth * 9, 0, 1);
  }
  return out;
}

function smoothMin(a: number, b: number, k: number): number {
  const h = Math.max(k - Math.abs(a - b), 0) / k;
  return Math.min(a, b) - h * h * k * 0.25;
}

function randomDirection(random: () => number): THREE.Vector3 {
  const z = random() * 2 - 1;
  const a = random() * Math.PI * 2;
  const s = Math.sqrt(1 - z * z);
  return new THREE.Vector3(s * Math.cos(a), s * Math.sin(a), z);
}
