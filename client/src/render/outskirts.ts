import * as THREE from "three";

import type { Resource } from "../net/protocol/Resource";
import { mulberry32 } from "./noise";
import { BELT_CENTRE, type DustSource } from "./post";
import { rockGeometry } from "./rock-geometry";
import { rockMaterial, rockTint } from "./rock-material";
import type { RockTextures } from "./rock-textures";

/**
 * The belt doesn't stop at the edges of the minable field, or behind the
 * mothership: clusters of rock carry on all the way round, out to where
 * the distant belt begins, each in its own cloud of dust. Scenery like the
 * distant belt: no collisions and nothing to mine.
 */
const CLUSTERS = 14;
/** Cluster centres lie this far from the belt's centre, m: just past the field's corners, to the distant belt. */
const RING: [number, number] = [2800, 5200];
/**
 * Clusters go anywhere round the ring, at least this far apart (m), so
 * none merge: spaced evenly, they'd line up along the horizon like a
 * pattern.
 */
const CLUSTER_GAP = 1300;
/** How big a cluster is: rocks in it, how far they spread round its centre (σ, m), and the share that are big. */
interface ClusterSize {
  rocks: [number, number];
  spread: [number, number];
  bigShare: number;
}
const ANYWHERE: ClusterSize = { rocks: [6, 30], spread: [90, 260], bigShare: 0.04 };
/**
 * Behind the mothership, on the side away from the field, the outskirts
 * are all there is to see: more clusters there, and bigger ones, within
 * this angle either side of straight back (rad, round the belt's centre).
 */
const BEHIND: ClusterSize & { clusters: number; arc: number } = {
  clusters: 6,
  arc: 0.9,
  rocks: [12, 36],
  spread: [140, 280],
  bigShare: 0.08,
};
/** The outskirts' dust, relative to the field's: thinner, so the horizon doesn't crowd. */
const DUST = 0.5;
/** Rock radii (m): mostly small, now and then a big one. */
const RADIUS: [number, number] = [6, 34];
const BIG_RADIUS: [number, number] = [40, 85];
/** Clear space between neighbouring rocks, m. */
const GAP = 15;
/**
 * No rock further than this off the belt's mid-plane, or out from its
 * centre (m), so their dust stays well inside its box (see DUST_MIN).
 */
const MAX_HEIGHT = 250;
const MAX_REACH = 5600;
/** Kept clear: the mothership's surroundings, and the field (its slab, padded). */
const MOTHERSHIP_CLEARANCE = 1200;
const FIELD = { minX: 250, maxX: 3800, halfZ: 1400 };
const SHAPES = 5;

/**
 * What each cluster is mostly made of, by share of clusters: like the field
 * (ice, nickel-iron and a little platinum), and carbonaceous rubble.
 */
const COMPOSITIONS: [Resource | undefined, number][] = [
  [undefined, 0.35],
  ["ice", 0.3],
  ["iron", 0.27],
  ["platinum", 0.08],
];
/** How each composition shifts a rock's colour: brightness and warmth. */
const LOOK: Record<Resource | "rubble", [number, number]> = {
  rubble: [0.95, 0],
  ice: [1.15, -0.6],
  iron: [1, 0.8],
  platinum: [1.05, 0.3],
};

/** A rock in the outskirts: where it is, its size, and what its dust is made of. */
export interface OutskirtRock extends DustSource {
  position: [number, number, number];
}

/** Lays the outskirts out: the same every time, whatever the field. */
export function planOutskirts(): OutskirtRock[] {
  const random = mulberry32(5150);
  const gauss = () => Math.sqrt(-2 * Math.log(1 - random())) * Math.cos(2 * Math.PI * random());
  const pick = <T>(table: [T, number][]): T => {
    let u = random();
    for (const [value, share] of table) if ((u -= share) <= 0) return value;
    return table[table.length - 1]![0];
  };
  const rocks: OutskirtRock[] = [];
  const centres: THREE.Vector3[] = [];
  const addClusters = (
    clusters: number,
    bearing: () => number,
    { rocks: rockCount, spread: spreadRange, bigShare }: ClusterSize,
  ) => {
    for (let added = 0, tries = 0; added < clusters && tries < clusters * 50; tries++) {
      const angle = bearing();
      const r = RING[0] + random() * (RING[1] - RING[0]);
      // The belt thickens further out, as the distant belt does.
      const centre = new THREE.Vector3(
        BELT_CENTRE.x + Math.cos(angle) * r,
        gauss() * r * 0.025,
        BELT_CENTRE.y + Math.sin(angle) * r,
      );
      if (centres.some((c) => c.distanceTo(centre) < CLUSTER_GAP)) continue;
      centres.push(centre);
      added++;
      const resource = pick(COMPOSITIONS);
      const spread = spreadRange[0] + random() * (spreadRange[1] - spreadRange[0]);
      const count = rockCount[0] + Math.floor(random() * (rockCount[1] - rockCount[0] + 1));
      for (let placed = 0, tries = 0; placed < count && tries < count * 20; tries++) {
        const radius =
          random() < bigShare
            ? BIG_RADIUS[0] + random() * (BIG_RADIUS[1] - BIG_RADIUS[0])
            : RADIUS[0] + (RADIUS[1] - RADIUS[0]) * random() ** 1.8;
        const position: [number, number, number] = [
          centre.x + gauss() * spread,
          centre.y + gauss() * spread * 0.45,
          centre.z + gauss() * spread,
        ];
        const [x, y, z] = position;
        if (
          Math.abs(y) > MAX_HEIGHT ||
          Math.hypot(x - BELT_CENTRE.x, z - BELT_CENTRE.y) > MAX_REACH ||
          Math.hypot(x, y, z) < MOTHERSHIP_CLEARANCE + radius ||
          (x > FIELD.minX && x < FIELD.maxX && Math.abs(z) < FIELD.halfZ) ||
          rocks.some(
            (o) =>
              Math.hypot(o.position[0] - x, o.position[1] - y, o.position[2] - z) <
              o.radius + radius + GAP,
          )
        ) {
          continue;
        }
        rocks.push({ position, radius, resource, shed: DUST });
        placed++;
      }
    }
  };
  addClusters(CLUSTERS, () => random() * Math.PI * 2, ANYWHERE);
  addClusters(BEHIND.clusters, () => Math.PI + (random() * 2 - 1) * BEHIND.arc, BEHIND);
  return rocks;
}

/** The outskirts' rocks: a few instanced draws. Lives in world space. */
export function createOutskirts(textures: RockTextures, rocks: OutskirtRock[]): THREE.Group {
  const random = mulberry32(6060);
  const material = rockMaterial("rubble", textures);
  const meshes = Array.from({ length: SHAPES }, (_, i) => {
    const mesh = new THREE.InstancedMesh(rockGeometry(7331 + i * 613, 3), material, rocks.length);
    mesh.count = 0;
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    mesh.frustumCulled = false; // spread all round the field
    return mesh;
  });
  const matrix = new THREE.Matrix4();
  const position = new THREE.Vector3();
  const rotation = new THREE.Quaternion();
  const scale = new THREE.Vector3();
  const euler = new THREE.Euler();
  const tint = new THREE.Color();
  for (const rock of rocks) {
    rotation.setFromEuler(euler.set(random() * 6.3, random() * 6.3, random() * 6.3));
    const r = rock.radius;
    scale.set(r, r * (0.6 + random() * 0.4), r * (0.55 + random() * 0.45));
    matrix.compose(position.fromArray(rock.position), rotation, scale);
    const [brightness, warmth] = LOOK[rock.resource ?? "rubble"];
    rockTint(random, tint).multiplyScalar(brightness);
    tint.r *= 1 + 0.06 * warmth;
    tint.b *= 1 - 0.06 * warmth;
    const mesh = meshes[Math.floor(random() * SHAPES)]!;
    mesh.setMatrixAt(mesh.count, matrix);
    mesh.setColorAt(mesh.count++, tint);
  }
  const group = new THREE.Group();
  for (const mesh of meshes) {
    mesh.instanceMatrix.needsUpdate = true;
    if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    group.add(mesh);
  }
  return group;
}
