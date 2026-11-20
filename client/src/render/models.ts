import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";

/**
 * The game's glTF models. Sources live in assets/*.blend; see README.
 * Every model: metres, nose toward -Z, +Y up.
 */
const MODELS_URL = `${import.meta.env.BASE_URL}models/`;

export interface Model {
  scene: THREE.Object3D;
  /** Named empties from the model, as positions in the model's frame. */
  anchors: Map<string, THREE.Vector3>;
}

export interface Models {
  /** The crew's mining tug. Anchors: `Drive` (nozzle exit), `Laser` (emitter tip). */
  prospector: Model | null;
  /** EEV Meridian. Anchors: `Drive` (nozzle exit), `Dock` (cargo bay opening). */
  mothership: Model | null;
}

const ANCHOR_NAMES = ["Drive", "Laser", "Dock"];

/** Loads every model; a model that fails to load is reported and left null. */
export async function loadModels(): Promise<Models> {
  const loader = new GLTFLoader();
  const load = async (name: string): Promise<Model | null> => {
    const url = `${MODELS_URL}${name}.glb`;
    try {
      const gltf = await loader.loadAsync(url);
      return prepare(gltf.scene);
    } catch (err) {
      console.error(`Couldn't load ${url}; using a placeholder.`, err);
      return null;
    }
  };
  const [prospector, mothership] = await Promise.all([load("prospector"), load("mothership")]);
  return { prospector, mothership };
}

function prepare(scene: THREE.Object3D): Model {
  scene.updateMatrixWorld(true);
  const anchors = new Map<string, THREE.Vector3>();
  for (const name of ANCHOR_NAMES) {
    const node = scene.getObjectByName(name);
    if (node) anchors.set(name, node.getWorldPosition(new THREE.Vector3()));
  }
  scene.traverse((obj) => {
    if (obj instanceof THREE.Mesh) obj.castShadow = obj.receiveShadow = true;
    // The models' lamps are authored bright for Blender renders. Keep them
    // as small points of light rather than glaring white panels.
    if (obj instanceof THREE.Mesh && obj.material instanceof THREE.MeshStandardMaterial) {
      if (obj.material.name === "Light")
        obj.material.emissiveIntensity = Math.min(obj.material.emissiveIntensity, MAX_LAMP_GLOW);
    }
  });
  return { scene, anchors };
}

const MAX_LAMP_GLOW = 2.5;

/** Stand-in tug until (or unless) prospector.glb loads: a cone, nose -Z. */
export function placeholderShip(): Model {
  const group = new THREE.Group();
  const accent = new THREE.MeshStandardMaterial({ name: "Accent", flatShading: true });
  const cone = new THREE.Mesh(new THREE.ConeGeometry(3, 14, 10).rotateX(-Math.PI / 2), accent);
  group.add(cone);
  return {
    scene: group,
    anchors: new Map([
      ["Drive", new THREE.Vector3(0, 0, 7)],
      ["Laser", new THREE.Vector3(0, 0, -7)],
    ]),
  };
}

/** Stand-in mothership: a stack of drums along Z with a drive bell at the stern. */
export function placeholderMothership(): Model {
  const group = new THREE.Group();
  const hull = new THREE.MeshStandardMaterial({
    color: 0xb8bcc0,
    roughness: 0.7,
    metalness: 0.3,
    flatShading: true,
  });
  const dark = new THREE.MeshStandardMaterial({
    color: 0x3a3e44,
    roughness: 0.6,
    metalness: 0.5,
    flatShading: true,
  });
  const sections: [number, number, number, THREE.Material][] = [
    // radius, length, centre z
    [16, 60, -165, hull],
    [26, 90, -90, dark],
    [30, 120, 15, hull],
    [24, 50, 100, dark],
    [28, 40, 145, hull],
  ];
  for (const [r, len, z, mat] of sections) {
    const drum = new THREE.Mesh(
      new THREE.CylinderGeometry(r, r, len, 12).rotateX(Math.PI / 2),
      mat,
    );
    drum.position.z = z;
    group.add(drum);
  }
  const bell = new THREE.Mesh(
    new THREE.CylinderGeometry(14, 26, 40, 16, 1, true).rotateX(Math.PI / 2),
    dark,
  );
  bell.position.z = 182;
  group.add(bell);
  return {
    scene: group,
    anchors: new Map([
      ["Drive", new THREE.Vector3(0, 0, 202)],
      ["Dock", new THREE.Vector3(30, 0, 20)],
    ]),
  };
}
