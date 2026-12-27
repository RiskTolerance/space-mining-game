import * as THREE from "three";
import { describe, expect, it } from "vite-plus/test";

import {
  planeRound,
  rectOnView,
  type ScreenPlane,
  screenPlane,
  squareOn,
  topLineInView,
} from "./screen-plane";

/** A pilot's eye behind a dash screen, as in the tug: -Z is forward. */
const EYE = new THREE.Vector3(0, 1.3, 0);
const AT = new THREE.Vector3(0.3, 0.8, -0.8);

/** A screen of `width` × `height` m baked in the tug's frame, leaning back by `tilt` radians. */
function dashScreen(width: number, height: number, tilt: number, yaw = 0): THREE.Mesh {
  const geometry = new THREE.PlaneGeometry(width, height);
  geometry.applyMatrix4(new THREE.Matrix4().makeRotationFromEuler(new THREE.Euler(-tilt, yaw, 0)));
  return new THREE.Mesh(geometry.translate(...AT.toArray()));
}

function near(a: THREE.Vector3, b: THREE.Vector3): void {
  expect(a.distanceTo(b)).toBeLessThan(1e-6);
}

/** A 16:9 camera square on `plane`. */
function cameraOn(plane: ScreenPlane, aspect = 16 / 9): THREE.PerspectiveCamera {
  const camera = new THREE.PerspectiveCamera(70, aspect, 0.02, 60);
  squareOn(plane, camera.fov, camera.aspect, camera.position, camera.quaternion);
  camera.updateMatrixWorld();
  return camera;
}

describe("screenPlane", () => {
  it("measures a tilted screen, with its bottom edge level", () => {
    const plane = screenPlane([dashScreen(0.5, 0.33, 1.1)], EYE)!;
    near(plane.center, AT);
    expect(plane.width).toBeCloseTo(0.5);
    expect(plane.height).toBeCloseTo(0.33);
    near(plane.right, new THREE.Vector3(1, 0, 0));
    expect(plane.up.y).toBeGreaterThan(0);
    near(plane.right.clone().cross(plane.up), plane.normal);
  });

  it("takes the front of a slab, not its back or sides", () => {
    const slab = new THREE.BoxGeometry(0.5, 0.33, 0.04).translate(0, 1.3, -1);
    const plane = screenPlane([new THREE.Mesh(slab)], EYE)!;
    near(plane.normal, new THREE.Vector3(0, 0, 1));
    near(plane.center, new THREE.Vector3(0, 1.3, -0.98));
    expect(plane.width).toBeCloseTo(0.5);
    expect(plane.height).toBeCloseTo(0.33);
  });

  it("reads a mesh through its own transform", () => {
    const mesh = new THREE.Mesh(new THREE.PlaneGeometry(1, 1));
    mesh.position.set(0, 1.3, -1);
    mesh.scale.set(0.4, 0.2, 1);
    mesh.updateMatrixWorld();
    const plane = screenPlane([mesh], EYE)!;
    expect(plane.width).toBeCloseTo(0.4);
    expect(plane.height).toBeCloseTo(0.2);
  });

  it("puts a flat-lying screen's top edge forward", () => {
    const flat = new THREE.PlaneGeometry(0.5, 0.3).rotateX(-Math.PI / 2).translate(0, 0.5, -0.5);
    const plane = screenPlane([new THREE.Mesh(flat)], EYE)!;
    near(plane.up, new THREE.Vector3(0, 0, -1));
    expect(plane.width).toBeCloseTo(0.5);
  });

  it("finds nothing in meshes with no face toward the eye", () => {
    expect(screenPlane([], EYE)).toBeNull();
    const away = new THREE.PlaneGeometry(1, 1).rotateY(Math.PI).translate(0, 1.3, -1);
    expect(screenPlane([new THREE.Mesh(away)], EYE)).toBeNull();
  });
});

describe("squareOn and rectOnView", () => {
  it("fills most of the view's height with the screen, centred, at the screen's own shape", () => {
    const plane = screenPlane([dashScreen(0.5, 0.33, 1.1, 0.4)], EYE)!;
    const rect = rectOnView(plane, cameraOn(plane), 1600, 900)!;
    expect(rect.height).toBeCloseTo(0.76 * 900, 3);
    expect(rect.width / rect.height).toBeCloseTo(plane.width / plane.height, 5);
    expect(rect.x + rect.width / 2).toBeCloseTo(800, 3);
    expect(rect.y + rect.height / 2).toBeCloseTo(450, 3);
  });

  it("fits a screen wider than the view by its width", () => {
    const plane = screenPlane([dashScreen(1, 0.2, 0.5)], EYE)!;
    const rect = rectOnView(plane, cameraOn(plane, 1), 800, 800)!;
    expect(rect.width).toBeCloseTo(0.9 * 800, 3);
  });

  it("moves with the camera", () => {
    const plane = screenPlane([dashScreen(0.5, 0.33, 0)], EYE)!;
    const camera = new THREE.PerspectiveCamera(90, 1, 0.02, 60);
    camera.position.copy(AT).add(new THREE.Vector3(-0.5, 0, 1));
    camera.updateMatrixWorld();
    // 0.5 m right of the axis at 1 m, where a 90° view is 1 m to each edge.
    const rect = rectOnView(plane, camera, 1000, 1000)!;
    expect(rect.x).toBeCloseTo(625);
    expect(rect.width).toBeCloseTo(250);
    expect(rect.y + rect.height / 2).toBeCloseTo(500);
    expect(rect.height).toBeCloseTo(165);
  });

  it("gives no rectangle while part of the screen is behind the camera", () => {
    const plane = screenPlane([dashScreen(0.5, 0.33, 1.1)], EYE)!;
    const camera = new THREE.PerspectiveCamera(70, 1, 0.02, 60);
    camera.position.copy(EYE);
    camera.rotation.y = Math.PI;
    camera.updateMatrixWorld();
    expect(rectOnView(plane, camera, 800, 600)).toBeNull();
  });
});

describe("topLineInView", () => {
  it("needs the whole line, but not the rest of the screen", () => {
    const inView = (x: number, y: number) =>
      topLineInView({ x, y, width: 290, height: 170 }, 1280, 720);
    expect(inView(500, 535)).toBe(true);
    expect(inView(500, 680)).toBe(true); // the screen's foot is off the page
    expect(inView(500, 700)).toBe(false);
    expect(inView(500, -20)).toBe(false);
    expect(inView(-40, 535)).toBe(false);
    expect(inView(1100, 535)).toBe(false);
  });
});

describe("planeRound", () => {
  it("takes in the switches beside a screen, with their margin, at the height of their tops", () => {
    const eye = new THREE.Vector3(0, 0, 1);
    const screen = screenPlane([new THREE.Mesh(new THREE.PlaneGeometry(0.4, 0.2))], eye)!;
    const lever = new THREE.Mesh(new THREE.BoxGeometry(0.02, 0.04, 0.06).translate(0.1, -0.17, 0));
    const whole = planeRound(screen, [lever], 0.03);
    expect(whole.width).toBeCloseTo(0.4);
    expect(whole.height).toBeCloseTo(0.32); // from 0.1 down to -0.22
    expect(whole.center.toArray()).toEqual([
      expect.closeTo(0),
      expect.closeTo(-0.06),
      expect.closeTo(0.03),
    ]);
    expect(planeRound(screen, [], 0.03).height).toBeCloseTo(0.2);
  });
});
