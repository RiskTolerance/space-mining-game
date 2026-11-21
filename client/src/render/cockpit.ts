import * as THREE from "three";

import type { Seat } from "../net/protocol/Seat";
import { type Model, showTugNumber } from "./models";
import { addGlare, type CabPass, type GlareUniforms } from "./post";

/** Near and far planes for the tug: it's drawn in its own pass, so it can sit right at the eye. */
const NEAR = 0.02;
const FAR = 60;
const SHADOW_MAP_SIZE = 2048;
/**
 * A layer only the cab's lights are on. Drawing the scene through a camera
 * that sees just this layer draws no meshes but still updates the sun's
 * shadow map (see updateShadow).
 */
const LIGHTS_ONLY = 31;
/** Until the tug model loads: roughly where the Sidecar's seats are. */
const DEFAULT_EYES: Record<Seat, THREE.Vector3> = {
  pilot: new THREE.Vector3(-5.5, 1.4, -6.1),
  cutter: new THREE.Vector3(-3.6, 1.4, -6.1),
};

/**
 * The local player's own tug, drawn over the world with its own camera
 * (render/post.ts) so the cab can sit centimetres from the eye while the
 * world keeps its 1 m near plane, and no rock ever pokes into the cab. It's
 * the whole tug, not just the cab: from the Sidecar's seats you see the
 * forward bumper, the cargo deck and the radiators through the glass.
 *
 * It draws straight onto the screen after the composite, so its materials
 * are its own copies that add the sun's glare themselves.
 *
 * Everything here is ship-local and never moves. The camera sits at the
 * seat's eye, turned by the head; the world camera takes the same pose with
 * the ship's attitude applied (`placeWorldCamera`). The sun comes in from
 * wherever it is relative to the ship, so the window frames' shadows sweep
 * across the cab as the tug turns.
 */
export class Cockpit implements CabPass {
  readonly scene = new THREE.Scene();
  readonly camera = new THREE.PerspectiveCamera(60, 1, NEAR, FAR);

  private tug: THREE.Object3D | null = null;
  /** The tug's materials, copied so they can add the glare; disposed with the tug. */
  private materials: THREE.Material[] = [];
  private readonly glare: GlareUniforms;
  private tugNumber = 0;
  private eyes = DEFAULT_EYES;
  private readonly sun: THREE.DirectionalLight;
  private readonly cabinLight: THREE.PointLight;
  /** The tug's bounding sphere: what the sun's shadows cover. */
  private readonly bounds = new THREE.Sphere(new THREE.Vector3(), 12);
  private readonly inverse = new THREE.Quaternion();
  /** Sees only the lights: see updateShadow. */
  private readonly lightsCamera = new THREE.Camera();
  /** Somewhere for that empty draw to go. */
  private readonly lightsTarget = new THREE.WebGLRenderTarget(1, 1, { depthBuffer: false });

  constructor(
    environment: THREE.Texture,
    sunColor: THREE.ColorRepresentation,
    sunIntensity: number,
    glare: GlareUniforms,
  ) {
    this.glare = glare;
    this.scene.environment = environment;
    this.scene.environmentIntensity = 0.3;
    // As little fill as the world gets, plus a dim cabin light so the
    // shadowed side of the cab isn't black.
    const fill = new THREE.HemisphereLight(0x6f7f9f, 0x15110d, 0.12);
    this.cabinLight = new THREE.PointLight(0xffe8d0, 1.5, 8, 2);

    this.sun = new THREE.DirectionalLight(sunColor, sunIntensity);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
    this.sun.shadow.bias = -0.0005;
    this.sun.shadow.normalBias = 0.02;
    this.scene.add(fill, this.cabinLight, this.sun, this.sun.target);
    this.fitShadows();

    // See updateShadow. Every light is on the extra layer, so both draws
    // see the same lights and the materials keep their shader programs.
    this.sun.shadow.autoUpdate = false;
    for (const light of [fill, this.cabinLight, this.sun]) light.layers.enable(LIGHTS_ONLY);
    this.lightsCamera.layers.set(LIGHTS_ONLY);
    // A shadow camera with layers of its own draws what's on them, not
    // what the viewing camera sees: here, the whole tug.
    this.sun.shadow.camera.layers.enableAll();
  }

  /** Draws `model` as the tug, with the seats' eyes and the cabin light at its anchors. */
  setModel(model: Model): void {
    if (this.tug) this.scene.remove(this.tug);
    for (const material of this.materials) material.dispose();
    this.tug = model.scene.clone();
    this.materials = withOwnMaterials(this.tug, this.glare);
    showTugNumber(this.tug, this.tugNumber);
    this.scene.add(this.tug);
    this.eyes = {
      pilot: model.anchors.get("EyePilot") ?? DEFAULT_EYES.pilot,
      cutter: model.anchors.get("EyeCutter") ?? DEFAULT_EYES.cutter,
    };
    const light = model.anchors.get("CabinLight");
    if (light) this.cabinLight.position.copy(light);
    else this.cabinLight.position.copy(this.eyes.pilot).add(new THREE.Vector3(0, 1, 0));
    new THREE.Box3().setFromObject(this.tug).getBoundingSphere(this.bounds);
    this.fitShadows();
  }

  /** Shows tug `tug`'s hull number (tug 0 is 01). */
  setTug(tug: number): void {
    if (tug === this.tugNumber) return;
    this.tugNumber = tug;
    if (this.tug) showTugNumber(this.tug, tug);
  }

  get sunShadow(): THREE.LightShadow {
    return this.sun.shadow;
  }

  /**
   * The shadow map is drawn by an otherwise empty draw of the scene, early
   * in the frame. Left to the cab's own draw, which goes straight onto the
   * screen, it would break that pass in two.
   */
  updateShadow(renderer: THREE.WebGLRenderer): void {
    const target = renderer.getRenderTarget();
    this.sun.shadow.needsUpdate = true;
    renderer.setRenderTarget(this.lightsTarget);
    renderer.render(this.scene, this.lightsCamera);
    renderer.setRenderTarget(target);
  }

  /** The seat's eye, ship-local. */
  eye(seat: Seat): THREE.Vector3 {
    return this.eyes[seat];
  }

  /**
   * Puts the camera at `seat`'s eye looking along `head` (ship-local), and
   * turns the sun and the reflections to match the ship's `attitude`.
   * `sunDirection` points at the sun in world axes.
   */
  update(
    seat: Seat,
    head: THREE.Quaternion,
    attitude: THREE.Quaternion,
    sunDirection: THREE.Vector3,
  ): void {
    this.camera.position.copy(this.eye(seat));
    this.camera.quaternion.copy(head);
    this.camera.updateMatrixWorld();

    this.inverse.copy(attitude).invert();
    this.sun.position
      .copy(sunDirection)
      .applyQuaternion(this.inverse)
      .multiplyScalar(2 * this.bounds.radius)
      .add(this.bounds.center);
    this.scene.environmentRotation.setFromQuaternion(this.inverse);
  }

  /**
   * Gives the world camera the cockpit camera's pose with `attitude`
   * applied. The own ship is at the scene origin, so no translation is needed.
   */
  placeWorldCamera(camera: THREE.PerspectiveCamera, attitude: THREE.Quaternion): void {
    camera.position.copy(this.camera.position).applyQuaternion(attitude);
    camera.quaternion.copy(attitude).multiply(this.camera.quaternion);
    camera.updateMatrixWorld();
  }

  /** Matches the world camera's field of view and shape. */
  setProjection(fov: number, aspect: number): void {
    this.camera.fov = fov;
    this.camera.aspect = aspect;
    this.camera.updateProjectionMatrix();
  }

  /** Sizes the sun's shadow camera to the whole tug, whichever way the sun comes from. */
  private fitShadows(): void {
    const r = this.bounds.radius;
    const cam = this.sun.shadow.camera;
    cam.left = cam.bottom = -r;
    cam.right = cam.top = r;
    cam.near = 0.1;
    cam.far = 4 * r;
    cam.updateProjectionMatrix();
    this.sun.target.position.copy(this.bounds.center);
  }
}

/**
 * Gives `root`'s meshes their own copies of their materials (shared ones
 * stay shared between its meshes), with the sun's glare added to the lit
 * ones. The originals are the world's tugs' too, which mustn't add it.
 */
function withOwnMaterials(root: THREE.Object3D, glare: GlareUniforms): THREE.Material[] {
  const copies = new Map<THREE.Material, THREE.Material>();
  root.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh)) return;
    const original = obj.material as THREE.Material;
    let copy = copies.get(original);
    if (!copy) {
      copy = original.clone();
      if (copy instanceof THREE.MeshStandardMaterial) addGlare(copy, glare);
      copies.set(original, copy);
    }
    obj.material = copy;
  });
  return [...copies.values()];
}
