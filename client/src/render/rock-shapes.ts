import * as THREE from "three";

import type { LandmarkShape } from "../net/protocol/LandmarkShape";
import { buildShape } from "./rock-geometry";
import { type PackedGeometry, type ShapeJob, type ShapeRequest, unpackGeometry } from "./rock-pack";

/** Workers to split the shapes across. Each one is a few hundred kB of three.js to parse. */
const MAX_WORKERS = 3;

/** Asteroid shapes: one array of levels per seed, in `details` order. */
export function loadRockShapes(
  seeds: number[],
  details: number[],
): Promise<THREE.BufferGeometry[][]> {
  return loadShapes(
    seeds.map((seed) => ({ kind: "rock", seed })),
    details,
  );
}

/** Landmark shapes: one array of levels per landmark, in `details` order. */
export function loadLandmarkShapes(
  landmarks: { seed: number; shape: LandmarkShape }[],
  details: number[],
): Promise<THREE.BufferGeometry[][]> {
  return loadShapes(
    landmarks.map(({ seed, shape }) => ({ kind: "landmark", seed, shape })),
    details,
  );
}

/**
 * Builds shapes in Web Workers, so the geometry work (about half a second
 * for the asteroids) doesn't hold up frames. Falls back to building them
 * here if workers aren't available.
 */
async function loadShapes(jobs: ShapeJob[], details: number[]): Promise<THREE.BufferGeometry[][]> {
  const workers = Math.max(
    1,
    Math.min(MAX_WORKERS, (navigator.hardwareConcurrency || 2) - 1, jobs.length),
  );
  const batches: ShapeJob[][] = Array.from({ length: workers }, () => []);
  jobs.forEach((job, i) => batches[i % workers]!.push(job));
  try {
    const results = await Promise.all(
      batches.map((batch) => buildInWorker({ jobs: batch, details })),
    );
    // Put the shapes back in job order.
    return jobs.map((_, i) => results[i % workers]![Math.floor(i / workers)]!.map(unpackGeometry));
  } catch (err) {
    console.warn("Building rock shapes on the main thread; workers failed.", err);
    return jobs.map((job) => buildShape(job, details));
  }
}

function buildInWorker(request: ShapeRequest): Promise<PackedGeometry[][]> {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL("./rock-worker.ts", import.meta.url), { type: "module" });
    worker.addEventListener("message", (event: MessageEvent<PackedGeometry[][]>) => {
      resolve(event.data);
      worker.terminate();
    });
    worker.addEventListener("error", (event) => {
      reject(new Error(event.message || "rock worker failed"));
      worker.terminate();
    });
    worker.postMessage(request);
  });
}
