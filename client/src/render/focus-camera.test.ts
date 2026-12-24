import * as THREE from "three";
import { describe, expect, it } from "vite-plus/test";

import { FocusCamera } from "./focus-camera";
import { screenPlane, squareOn } from "./screen-plane";

const EYE = new THREE.Vector3(0, 1.3, 0);
const HEAD = new THREE.Quaternion().setFromEuler(new THREE.Euler(-0.4, 0.2, 0, "YXZ"));
const SCREEN = screenPlane(
  [new THREE.Mesh(new THREE.PlaneGeometry(0.5, 0.33).translate(0.3, 1, -1))],
  EYE,
)!;

describe("FocusCamera", () => {
  it("sits in the seat, eases onto the screen and comes back to where the head is by then", () => {
    const focus = new FocusCamera();
    const camera = new THREE.PerspectiveCamera(70, 16 / 9, 0.02, 60);
    focus.place(camera, EYE, HEAD, 0.016);
    expect(camera.position.distanceTo(EYE)).toBeLessThan(1e-9);
    expect(focus.settled).toBe(true);

    focus.headFor(SCREEN, camera);
    focus.place(camera, EYE, HEAD, 0.1);
    expect(focus.settled).toBe(false);
    const partWay = camera.position.distanceTo(EYE);
    expect(partWay).toBeGreaterThan(0);
    focus.place(camera, EYE, HEAD, 1);
    expect(focus.settled).toBe(true);
    const there = new THREE.Vector3();
    const facing = new THREE.Quaternion();
    squareOn(SCREEN, camera.fov, camera.aspect, there, facing);
    expect(camera.position.distanceTo(there)).toBeLessThan(1e-9);
    expect(camera.quaternion.angleTo(facing)).toBeLessThan(1e-6);

    const turned = new THREE.Quaternion();
    focus.headFor(null, camera);
    focus.place(camera, EYE, HEAD, 0.1);
    focus.place(camera, EYE, turned, 1);
    expect(camera.position.distanceTo(EYE)).toBeLessThan(1e-9);
    expect(camera.quaternion.angleTo(turned)).toBeLessThan(1e-6);
  });
});
