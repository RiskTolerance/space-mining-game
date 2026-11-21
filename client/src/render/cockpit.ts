import * as THREE from "three";

import type { Seat } from "../net/protocol/Seat";
import { type CabInterior, whiteboxCab } from "./whitebox";

/** Near and far planes for the cab: it's drawn in its own pass, so it can sit right at the eye. */
const NEAR = 0.02;
const FAR = 60;
/** Shadows through the windows cover the cab and a little round it. */
const SHADOW_HALF_SIZE = 3.5;
/** Where the cab's sunlight and shadows centre (ship-local). */
const CAB_CENTRE = new THREE.Vector3(0, 1.1, -7.6);

/**
 * The inside of the local player's tug, drawn after the world in a second
 * pass (render/post.ts) so the cab can sit centimetres from the eye while
 * the world keeps its 1 m near plane, and no rock ever pokes into the cab.
 *
 * Everything here is ship-local and never moves. The camera sits at the
 * seat's eye, turned by the head; the world camera takes the same pose with
 * the ship's attitude applied (`placeWorldCamera`). The sun comes in through
 * the windows from wherever it is relative to the ship, casting the frames'
 * shadows across the cab.
 */
export class Cockpit {
  readonly scene = new THREE.Scene();
  readonly camera = new THREE.PerspectiveCamera(60, 1, NEAR, FAR);

  private readonly cab: CabInterior;
  private readonly sun: THREE.DirectionalLight;
  private readonly inverse = new THREE.Quaternion();

  constructor(
    environment: THREE.Texture,
    sunColor: THREE.ColorRepresentation,
    sunIntensity: number,
  ) {
    this.cab = whiteboxCab();
    this.scene.add(this.cab.group);

    this.scene.environment = environment;
    this.scene.environmentIntensity = 0.3;
    // As little fill as the world gets, plus a dim cabin light so the
    // shadowed side of the cab isn't black.
    this.scene.add(new THREE.HemisphereLight(0x6f7f9f, 0x15110d, 0.12));
    const cabinLight = new THREE.PointLight(0xffe8d0, 1.2, 6, 2);
    cabinLight.position.set(0, 2.0, -6.9);
    this.scene.add(cabinLight);

    this.sun = new THREE.DirectionalLight(sunColor, sunIntensity);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(1024, 1024);
    const cam = this.sun.shadow.camera;
    cam.left = cam.bottom = -SHADOW_HALF_SIZE;
    cam.right = cam.top = SHADOW_HALF_SIZE;
    cam.near = 0.1;
    cam.far = 20;
    this.sun.shadow.bias = -0.0005;
    this.sun.shadow.normalBias = 0.02;
    this.sun.target.position.copy(CAB_CENTRE);
    this.scene.add(this.sun, this.sun.target);
  }

  /** The seat's eye, ship-local. */
  eye(seat: Seat): THREE.Vector3 {
    return this.cab.eyes[seat];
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
      .multiplyScalar(10)
      .add(CAB_CENTRE);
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
}
