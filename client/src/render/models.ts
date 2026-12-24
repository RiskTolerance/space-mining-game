import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";

/**
 * A model the renderers draw: a glTF from client/public/models (Blender
 * sources in assets/; see the README's Models section). Every model: metres,
 * nose toward -Z, +Y up.
 */
export interface Model {
  scene: THREE.Object3D;
  /**
   * Named points in the model's frame, from its empties: `Drive` (nozzle
   * exit; one `Drive…` per nozzle where there are several), `Laser` (the
   * cutting head's output), `EyePilot` and `EyeCutter` (the seated eyes).
   */
  anchors: Map<string, THREE.Vector3>;
  /** The `Cam…` empties, in the model's frame: each camera looks along its -Z, with +Y up. */
  cameras: Map<string, CameraAnchor>;
}

/** Where a camera stands on a model, and which way it looks. */
export interface CameraAnchor {
  position: THREE.Vector3;
  quaternion: THREE.Quaternion;
}

const MODELS_URL = `${import.meta.env.BASE_URL}models/`;
/**
 * Lit materials (lamps, screens, luminous lettering) are authored for
 * Blender's renders. Cap them so they stay small points of light.
 */
const MAX_GLOW = 2.5;

/** Loads `client/public/models/<name>.glb`. */
export async function loadModel(name: string): Promise<Model> {
  const gltf = await new GLTFLoader().loadAsync(`${MODELS_URL}${name}.glb`);
  return prepare(gltf.scene);
}

function prepare(scene: THREE.Object3D): Model {
  scene.updateMatrixWorld(true);
  const anchors = new Map<string, THREE.Vector3>();
  const cameras = new Map<string, CameraAnchor>();
  scene.traverse((obj) => {
    if (obj instanceof THREE.Mesh) {
      const material = obj.material as THREE.MeshStandardMaterial;
      material.emissiveIntensity = Math.min(material.emissiveIntensity, MAX_GLOW);
      // Glass lets light through and doesn't hide what's behind it.
      const glass = material.transparent;
      if (glass) material.depthWrite = false;
      obj.castShadow = obj.receiveShadow = !glass;
    } else if (obj !== scene && obj.children.length === 0) {
      anchors.set(obj.name, obj.getWorldPosition(new THREE.Vector3()));
      if (obj.name.startsWith("Cam")) {
        cameras.set(obj.name, {
          position: obj.getWorldPosition(new THREE.Vector3()),
          quaternion: obj.getWorldQuaternion(new THREE.Quaternion()),
        });
      }
    }
  });
  return { scene, anchors, cameras };
}

/** Each nozzle's exit: the `Drive…` anchors, or `Drive` alone if there's one nozzle. */
export function driveAnchors(model: Model): THREE.Vector3[] {
  const nozzles = [...model.anchors]
    .filter(([name]) => name.startsWith("Drive") && name !== "Drive")
    .map(([, at]) => at);
  if (nozzles.length > 0) return nozzles;
  const drive = model.anchors.get("Drive");
  return drive ? [drive] : [];
}

/**
 * Shows tug `tug`'s hull number and hides the others. The tug model carries
 * one mesh per number (`Numeral01`, `Numeral02`); tug 0 is 01.
 */
export function showTugNumber(root: THREE.Object3D, tug: number): void {
  const wanted = `Numeral${String(tug + 1).padStart(2, "0")}`;
  root.traverse((obj) => {
    if (obj.name.startsWith("Numeral")) obj.visible = obj.name === wanted;
  });
}
