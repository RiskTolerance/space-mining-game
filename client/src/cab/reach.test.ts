import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { describe, expect, it } from "vite-plus/test";

import tug from "../../public/models/tug.glb?inline";
import { findCabParts, REACH } from "../render/cab-parts";

const file = await fetch(tug).then((response) => response.arrayBuffer());
const { scene } = await new GLTFLoader().parseAsync(file, "");
scene.updateMatrixWorld(true);
const parts = findCabParts(scene);

/** What each seat works, by the parts' names. */
const OWN = {
  pilot: /^(Screen · Pilot|Control · Pilot|Control · Pressure|Control · Bus · Breaker A)/,
  cutter: /^(Screen · Cutter|Control · Cutter|Control · Coolant|Control · Bus · Breaker B)/,
};

/** The nearest and the furthest a part's surface comes to `eye`, m. */
function range(meshes: readonly THREE.Mesh[], eye: THREE.Vector3): [near: number, far: number] {
  let [near, far] = [Infinity, 0];
  const triangle = new THREE.Triangle();
  const at = new THREE.Vector3();
  for (const mesh of meshes) {
    const position = mesh.geometry.getAttribute("position");
    const { index } = mesh.geometry;
    const corner = (i: number) =>
      new THREE.Vector3()
        .fromBufferAttribute(position, index ? index.getX(i) : i)
        .applyMatrix4(mesh.matrixWorld);
    for (let i = 0; i < (index ?? position).count; i += 3) {
      triangle.set(corner(i), corner(i + 1), corner(i + 2));
      near = Math.min(near, triangle.closestPointToPoint(eye, at).distanceTo(eye));
      for (const p of [triangle.a, triangle.b, triangle.c]) far = Math.max(far, p.distanceTo(eye));
    }
  }
  return [near, far];
}

describe("REACH", () => {
  for (const seat of ["pilot", "cutter"] as const) {
    it(`takes in every screen and control of the ${seat}'s, and nothing of the other seat's`, () => {
      const eye = scene
        .getObjectByName(seat === "pilot" ? "EyePilot" : "EyeCutter")!
        .getWorldPosition(new THREE.Vector3());
      const own = [...parts].filter(([name]) => OWN[seat].test(name));
      const others = [...parts].filter(([name]) => !OWN[seat].test(name));
      expect(own.length).toBeGreaterThan(15);
      expect(others.length).toBeGreaterThan(15);
      for (const [name, meshes] of own) expect(range(meshes, eye)[1], name).toBeLessThan(REACH);
      for (const [name, meshes] of others) {
        expect(range(meshes, eye)[0], name).toBeGreaterThan(REACH);
      }
    });
  }
});
