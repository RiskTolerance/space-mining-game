import * as THREE from "three";

import type { Seat } from "../net/protocol/Seat";
import { type Model, showTugNumber } from "./models";

/** Near and far planes for the tug: it's drawn in its own pass, so it can sit right at the eye. */
const NEAR = 0.02;
const FAR = 60;
const SHADOW_MAP_SIZE = 2048;
/** Until the tug model loads: roughly where the Sidecar's seats are. */
const DEFAULT_EYES: Record<Seat, THREE.Vector3> = {
  pilot: new THREE.Vector3(-5.5, 1.4, -6.1),
  cutter: new THREE.Vector3(-3.6, 1.4, -6.1),
};

/**
 * The local player's own tug, drawn after the world in a second pass
 * (render/post.ts) so the cab can sit centimetres from the eye while the
 * world keeps its 1 m near plane, and no rock ever pokes into the cab. It's
 * the whole tug, not just the cab: from the Sidecar's seats you see the
 * forward bumper, the cargo deck and the radiators through the glass.
 *
 * Everything here is ship-local and never moves. The camera sits at the
 * seat's eye, turned by the head; the world camera takes the same pose with
 * the ship's attitude applied (`placeWorldCamera`). The sun comes in from
 * wherever it is relative to the ship, so the window frames' shadows sweep
 * across the cab as the tug turns.
 */
export class Cockpit {
  readonly scene = new THREE.Scene();
  readonly camera = new THREE.PerspectiveCamera(60, 1, NEAR, FAR);

  private tug: THREE.Object3D | null = null;
  private tugNumber = 0;
  private eyes = DEFAULT_EYES;
  private readonly sun: THREE.DirectionalLight;
  private readonly cabinLight: THREE.PointLight;
  /** The tug's bounding sphere: what the sun's shadows cover. */
  private readonly bounds = new THREE.Sphere(new THREE.Vector3(), 12);
  private readonly inverse = new THREE.Quaternion();

  constructor(
    environment: THREE.Texture,
    sunColor: THREE.ColorRepresentation,
    sunIntensity: number,
  ) {
    this.scene.environment = environment;
    this.scene.environmentIntensity = 0.3;
    // As little fill as the world gets, plus a dim cabin light so the
    // shadowed side of the cab isn't black.
    this.scene.add(new THREE.HemisphereLight(0x6f7f9f, 0x15110d, 0.12));
    this.cabinLight = new THREE.PointLight(0xffe8d0, 1.5, 8, 2);
    this.scene.add(this.cabinLight);

    this.sun = new THREE.DirectionalLight(sunColor, sunIntensity);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
    this.sun.shadow.bias = -0.0005;
    this.sun.shadow.normalBias = 0.02;
    this.scene.add(this.sun, this.sun.target);
    this.fitShadows();
  }

  /** Draws `model` as the tug, with the seats' eyes and the cabin light at its anchors. */
  setModel(model: Model): void {
    if (this.tug) this.scene.remove(this.tug);
    this.tug = model.scene.clone();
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
