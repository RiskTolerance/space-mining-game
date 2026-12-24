import * as THREE from "three";

import type { DronePose } from "../game/drone-path";
import { DroneLampPlaces, lightDrone } from "./drone-lamps";
import type { Model } from "./models";

/** The most drones a Meridian can carry: one for each of her cells. */
const MOST = 12;
/** The two detail levels look alike from here on (docs/design/clamshell.md), m. */
const DETAIL_RANGE = 150;
/** Drones further than this cast no shadows, m. */
const SHADOW_RANGE = 400;

/**
 * Materials of paint, lenses, seams and rails that lie on the hull or the bag,
 * whose shadows would fall inside the hull's own. A mesh that casts a shadow
 * costs two more draw calls a frame, wherever the player is looking.
 */
const SHADOWLESS = new Set([
  "Bag webbing",
  "Gasket",
  "Livery",
  "Marking dark",
  "Sensor glass",
  "Slate",
  "Work light",
]);

/** The parts of a drone that move on their own. */
type Moving = "hull" | "bucket" | "bag" | "fullBag" | "emptyBag";

/** The model's node for each moving part; anything else is hull. */
const NODES: Record<string, Moving> = {
  Bucket: "bucket",
  LowBucket: "bucket",
  Bag: "bag",
  BagFull: "fullBag",
  BagEmpty: "emptyBag",
  LowBagFull: "fullBag",
  LowBagEmpty: "emptyBag",
};

/**
 * The meshes of the model that move as one, a mesh for each material, drawn
 * once for every drone that shows them. The meshes share their instances'
 * places, so a frame sends the places once and not once for each mesh.
 */
interface Part {
  meshes: { mesh: THREE.InstancedMesh; casts: boolean }[];
  places: THREE.InstancedBufferAttribute;
  lamps: DroneLampPlaces;
  /** How many drones show the part this frame. */
  count: number;
  moves: Moving;
  /** The part's place on whatever moves it. */
  rest: THREE.Matrix4;
  /** The drone whose number this is, from 0; null for a part they all have. */
  number: number | null;
}

/** The lights a drone shows: two work lamps, two nozzles and a strobe. */
const LIGHTS = 5;
const LAMP_COLOR = new THREE.Color(1, 0.88, 0.69);
const DRIVE_COLOR = new THREE.Color(0.45, 0.65, 1);
const STROBE_COLOR = new THREE.Color(1, 0.62, 0.2);
/** The strobe flashes once in this long, for this share of it; each drone in its own time. */
const STROBE_PERIOD = 2.4; // s
const STROBE_DUTY = 0.07;
/** The work lamps point this far below the nose. */
const LAMP_AIM = new THREE.Vector3(0, -Math.sin(0.35), -Math.cos(0.35));

const lightVertex = /* glsl */ `
  attribute float aSize;
  attribute vec3 aColor;
  uniform float uScale;
  varying vec3 vColor;
  void main() {
    vec4 at = modelViewMatrix * vec4(position, 1.0);
    // A light too far off to fill two pixels stays two pixels wide, and dims a little.
    float pixels = aSize * uScale / max(-at.z, 0.1);
    gl_PointSize = aSize > 0.0 ? clamp(pixels, 2.0, 96.0) : 0.0;
    vColor = aColor * clamp(0.35 + pixels / 2.0, 0.0, 1.0);
    gl_Position = projectionMatrix * at;
  }
`;
const lightFragment = /* glsl */ `
  varying vec3 vColor;
  void main() {
    float a = smoothstep(0.5, 0.0, length(gl_PointCoord - 0.5));
    gl_FragColor = vec4(vColor * a * a * 2.0, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

const _drone = new THREE.Matrix4();
const _one = new THREE.Vector3(1, 1, 1);
const _scale = new THREE.Vector3();
const _at = new THREE.Vector3();
const _aim = new THREE.Vector3();
const _placed = new THREE.Matrix4();
const _moved: Record<Moving, THREE.Matrix4> = {
  hull: new THREE.Matrix4(),
  bucket: new THREE.Matrix4(),
  bag: new THREE.Matrix4(),
  fullBag: new THREE.Matrix4(),
  emptyBag: new THREE.Matrix4(),
};

/**
 * Draws the Meridian's harvester drones (client/public/models/clamshell.glb).
 * Each of the model's meshes is drawn once for the whole fleet, so eight
 * drones cost no more draw calls than one.
 */
export class DroneRenderer {
  readonly group = new THREE.Group();

  private levels: { near: Part[]; far: Part[] } | null = null;
  /** Holds every drone drawn, so the fleet can be skipped when it's off screen. */
  private readonly spheres = { near: new THREE.Sphere(), far: new THREE.Sphere() };
  private pivots = { bucket: new THREE.Vector3(), bag: new THREE.Vector3() };
  private lampsAt: THREE.Vector3[] = [];
  private nozzlesAt: THREE.Vector3[] = [];

  private readonly lights: THREE.Points;
  private readonly lightAt = new THREE.BufferAttribute(new Float32Array(MOST * LIGHTS * 3), 3);
  private readonly lightColor = new THREE.BufferAttribute(new Float32Array(MOST * LIGHTS * 3), 3);
  private readonly lightSize = new THREE.BufferAttribute(new Float32Array(MOST * LIGHTS), 1);

  constructor() {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", this.lightAt.setUsage(THREE.DynamicDrawUsage));
    geometry.setAttribute("aColor", this.lightColor.setUsage(THREE.DynamicDrawUsage));
    geometry.setAttribute("aSize", this.lightSize.setUsage(THREE.DynamicDrawUsage));
    const material = new THREE.ShaderMaterial({
      vertexShader: lightVertex,
      fragmentShader: lightFragment,
      uniforms: { uScale: { value: 600 } },
      blending: THREE.AdditiveBlending,
      transparent: true,
      depthWrite: false,
    });
    this.lights = new THREE.Points(geometry, material);
    this.lights.frustumCulled = false;
    this.lights.visible = false;
    this.lights.onBeforeRender = (renderer, _scene, camera) => {
      // Half the picture's height in pixels, for each unit a point is up per unit it is away.
      const up = camera.projectionMatrix.elements[5]!;
      material.uniforms.uScale!.value = (renderer.domElement.height / 2) * up;
    };
    this.group.add(this.lights);
  }

  setModel(model: Model): void {
    const pivot = (name: string) =>
      model.scene.getObjectByName(name)?.position.clone() ?? new THREE.Vector3();
    this.pivots = { bucket: pivot("Bucket"), bag: pivot("Bag") };
    const anchor = (name: string) => model.anchors.get(name) ?? new THREE.Vector3();
    this.lampsAt = [anchor("LampPort"), anchor("LampStarboard")];
    this.nozzlesAt = [anchor("DrivePort"), anchor("DriveStarboard")];
    const materials = new Set<THREE.Material>();
    model.scene.traverse((obj) => {
      if (obj instanceof THREE.Mesh) materials.add(obj.material as THREE.Material);
    });
    for (const material of materials) {
      if (material instanceof THREE.MeshStandardMaterial) lightDrone(material);
    }
    this.levels = {
      near: this.parts(model.scene.getObjectByName("HighDetail"), this.spheres.near),
      far: this.parts(model.scene.getObjectByName("LowDetail"), this.spheres.far),
    };
  }

  /** Draws the fleet as `poses` has it (world coordinates), seen from `viewer` at `time` seconds. */
  sync(poses: readonly DronePose[], viewer: THREE.Vector3, time: number): void {
    if (!this.levels) return;
    const { near, far } = this.levels;
    const close: DronePose[] = [];
    const away: DronePose[] = [];
    let nearest = Infinity;
    for (const pose of poses.slice(0, MOST)) {
      const range = pose.position.distanceTo(viewer);
      nearest = Math.min(nearest, range);
      // Only the detailed bag can slide out, so a drone at handover needs it.
      (range < DETAIL_RANGE || (pose.bagOut > 0 && range < 2 * DETAIL_RANGE) ? close : away).push(
        pose,
      );
    }
    this.place(near, close, this.spheres.near, true);
    this.place(far, away, this.spheres.far, nearest < SHADOW_RANGE);
    this.shine(poses, viewer, time);
  }

  /** The model's meshes under `root` as instanced meshes, gathered by what moves them. */
  private parts(root: THREE.Object3D | undefined, sphere: THREE.Sphere): Part[] {
    const parts: Part[] = [];
    root?.traverse((obj) => {
      if (!(obj instanceof THREE.Mesh)) return;
      // The nearest named node above the mesh is what moves it.
      let node: THREE.Object3D | null = obj;
      while (node && node !== root && !(node.name in NODES)) node = node.parent;
      const moves = node && node !== root ? NODES[node.name]! : "hull";
      const rest = new THREE.Matrix4();
      for (let up: THREE.Object3D | null = obj; up && up !== node && up !== root; up = up.parent) {
        rest.premultiply(up.matrix);
      }
      const digits = /^Numeral(\d+)$/.exec(obj.name);
      const number = digits ? Number(digits[1]) - 1 : null;
      let part = parts.find((p) => p.moves === moves && p.number === number && p.rest.equals(rest));
      if (!part) {
        const places = new THREE.InstancedBufferAttribute(new Float32Array(MOST * 16), 16);
        places.setUsage(THREE.DynamicDrawUsage);
        const lamps = new DroneLampPlaces(MOST);
        part = { meshes: [], places, lamps, count: 0, moves, rest, number };
        parts.push(part);
      }
      const material = obj.material as THREE.Material;
      const mesh = new THREE.InstancedMesh(obj.geometry, material, MOST);
      mesh.instanceMatrix = part.places;
      part.lamps.join(obj.geometry);
      mesh.receiveShadow = true;
      mesh.count = 0;
      mesh.visible = false;
      mesh.boundingSphere = sphere;
      this.group.add(mesh);
      part.meshes.push({ mesh, casts: !SHADOWLESS.has(material.name) });
    });
    return parts;
  }

  private place(
    parts: readonly Part[],
    poses: readonly DronePose[],
    sphere: THREE.Sphere,
    shadows: boolean,
  ): void {
    sphere.makeEmpty();
    for (const part of parts) part.count = 0;
    for (const pose of poses) {
      this.move(pose);
      sphere.union(_reach.set(pose.position, 9));
      for (const part of parts) {
        const { places, lamps, moves, rest, number } = part;
        if (number !== null && number !== pose.index) continue;
        if (moves === "fullBag" && pose.full <= 0.02) continue;
        if (moves === "emptyBag" && pose.full > 0.02) continue;
        lamps.set(part.count, pose.position, pose.orientation, pose.berthed);
        _placed.multiplyMatrices(_moved[moves], rest).toArray(places.array, 16 * part.count++);
      }
    }
    for (const { meshes, places, lamps, count } of parts) {
      for (const { mesh, casts } of meshes) {
        mesh.count = count;
        mesh.visible = count > 0;
        mesh.castShadow = shadows && casts;
      }
      if (count === 0) continue;
      places.needsUpdate = true;
      lamps.update();
    }
  }

  /** Works out where each moving part of a drone is, into `_moved`. */
  private move(pose: DronePose): void {
    const { bucket, bag } = this.pivots;
    _drone.compose(pose.position, pose.orientation, _one);
    _moved.hull.copy(_drone);
    _moved.bucket
      .makeRotationX(pose.bucket)
      .setPosition(bucket.x, bucket.y, bucket.z)
      .premultiply(_drone);
    _moved.bag.makeTranslation(bag.x, bag.y, bag.z + pose.bagOut).premultiply(_drone);
    _moved.emptyBag.copy(_moved.bag);
    // A bag fills out as the ice goes in.
    const full = Math.min(Math.max(pose.full, 0), 1);
    _moved.fullBag
      .copy(_moved.bag)
      .scale(_scale.set(0.7 + 0.3 * full, 0.35 + 0.65 * full, 0.8 + 0.2 * full));
  }

  /** Lights the lamps, the nozzles and the strobes. */
  private shine(poses: readonly DronePose[], viewer: THREE.Vector3, time: number): void {
    let any = false;
    const light = (slot: number, at: THREE.Vector3, color: THREE.Color, size: number, k = 1) => {
      this.lightAt.setXYZ(slot, at.x, at.y, at.z);
      this.lightColor.setXYZ(slot, color.r * k, color.g * k, color.b * k);
      this.lightSize.setX(slot, size);
      any ||= size > 0;
    };
    for (let i = 0; i < MOST; i++) {
      const pose = poses[i];
      const first = i * LIGHTS;
      if (!pose) {
        for (let n = 0; n < LIGHTS; n++) this.lightSize.setX(first + n, 0);
        continue;
      }
      _aim.copy(LAMP_AIM).applyQuaternion(pose.orientation);
      this.lampsAt.forEach((lamp, n) => {
        _at.copy(lamp).applyQuaternion(pose.orientation).add(pose.position);
        // A lamp is bright from ahead, and only a rim of light from the side.
        const facing = _aim.dot(_toViewer.subVectors(viewer, _at).normalize());
        light(first + n, _at, LAMP_COLOR, pose.lamps && facing > 0 ? 0.5 + 2 * facing ** 6 : 0);
      });
      this.nozzlesAt.forEach((nozzle, n) => {
        _at.copy(nozzle).applyQuaternion(pose.orientation).add(pose.position);
        light(first + 2 + n, _at, DRIVE_COLOR, pose.thrust > 0.02 ? 1.8 : 0, pose.thrust);
      });
      const flash = (time / STROBE_PERIOD + pose.index * 0.381) % 1 < STROBE_DUTY;
      _at.set(0, 2.1, 0.4).applyQuaternion(pose.orientation).add(pose.position);
      light(first + 4, _at, STROBE_COLOR, pose.lamps && flash ? 2.4 : 0, 1.6);
    }
    this.lights.visible = any;
    if (!any) return;
    this.lightAt.needsUpdate = this.lightColor.needsUpdate = this.lightSize.needsUpdate = true;
  }
}

const _reach = new THREE.Sphere();
const _toViewer = new THREE.Vector3();
