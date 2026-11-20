import * as THREE from "three";

import type { LandmarkShape } from "../net/protocol/LandmarkShape";

/** Rock shapes cross a worker boundary as plain arrays; see rock-shapes.ts. */

/** One shape to build: an asteroid, or a rubble-pile landmark. */
export type ShapeJob =
  | { kind: "rock"; seed: number }
  | { kind: "landmark"; seed: number; shape: LandmarkShape };

export interface ShapeRequest {
  jobs: ShapeJob[];
  /** Levels of detail to build each shape at, in this order. */
  details: number[];
}

/** A rock geometry as plain arrays, to cross a worker boundary. */
export interface PackedGeometry {
  position: Float32Array;
  normal: Float32Array;
  cavity: Float32Array;
  index: Uint16Array | Uint32Array;
  sphere: [number, number, number, number];
}

/** Copies out the arrays a rock geometry needs, listing their buffers for transfer. */
export function packGeometry(
  geometry: THREE.BufferGeometry,
  transfer: ArrayBuffer[],
): PackedGeometry {
  const array = (name: string) =>
    (geometry.getAttribute(name) as THREE.BufferAttribute).array as Float32Array;
  const sphere = geometry.boundingSphere ?? new THREE.Sphere();
  const packed: PackedGeometry = {
    position: array("position"),
    normal: array("normal"),
    cavity: array("cavity"),
    index: geometry.getIndex()!.array as Uint16Array | Uint32Array,
    sphere: [sphere.center.x, sphere.center.y, sphere.center.z, sphere.radius],
  };
  transfer.push(
    packed.position.buffer as ArrayBuffer,
    packed.normal.buffer as ArrayBuffer,
    packed.cavity.buffer as ArrayBuffer,
    packed.index.buffer as ArrayBuffer,
  );
  return packed;
}

export function unpackGeometry(packed: PackedGeometry): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(packed.position, 3));
  geometry.setAttribute("normal", new THREE.BufferAttribute(packed.normal, 3));
  geometry.setAttribute("cavity", new THREE.BufferAttribute(packed.cavity, 1));
  geometry.setIndex(new THREE.BufferAttribute(packed.index, 1));
  const [x, y, z, r] = packed.sphere;
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(x, y, z), r);
  return geometry;
}
