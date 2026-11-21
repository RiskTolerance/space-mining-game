import type * as THREE from "three";

/**
 * A model the renderers draw: for now the whitebox stand-ins in whitebox.ts,
 * until the final models are designed (see the README's Models section).
 * Every model: metres, nose toward -Z, +Y up.
 */
export interface Model {
  scene: THREE.Object3D;
  /** Named points in the model's frame, such as `Drive` (nozzle exit) and `Laser` (emitter tip). */
  anchors: Map<string, THREE.Vector3>;
}
