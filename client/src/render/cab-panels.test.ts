import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { describe, expect, it } from "vite-plus/test";

import tug from "../../public/models/tug.glb?inline";
import { panelsOf } from "./cab-panels";
import { findCabParts } from "./cab-parts";
import { squareOn } from "./screen-plane";

const file = await fetch(tug).then((response) => response.arrayBuffer());
const { scene } = await new GLTFLoader().parseAsync(file, "");
scene.updateMatrixWorld(true);
const eye = (name: string) => scene.getObjectByName(name)!.getWorldPosition(new THREE.Vector3());
const parts = findCabParts(scene);
const panels = panelsOf({ all: parts }, { pilot: eye("EyePilot"), cutter: eye("EyeCutter") });

/** Every corner of the panels' luminous lettering, in the tug's frame. */
const lettering: THREE.Vector3[] = [];
scene.traverse((obj) => {
  if (!(obj instanceof THREE.Mesh) || obj.userData.name !== "Interior · Text") return;
  const position = obj.geometry.getAttribute("position");
  for (let i = 0; i < position.count; i++) {
    lettering.push(new THREE.Vector3().fromBufferAttribute(position, i));
  }
});

/** The head camera's view in a 16:9 window. The square-on distance makes up for any other field of view. */
const VIEW = { fov: 67.7, aspect: 16 / 9 };

describe("panelsOf", () => {
  for (const name of [
    "Screen · Pilot · Jets",
    "Screen · Pilot · Pressure",
    "Screen · Pilot · Bus",
    "Screen · Cutter · Optics",
    "Screen · Cutter · Coolant",
    "Screen · Cutter · Bus",
  ]) {
    it(`takes in all the lettering and controls of ${name}`, () => {
      const { face, whole } = panels.get(name)!;
      const camera = new THREE.PerspectiveCamera(VIEW.fov, VIEW.aspect, 0.02, 60);
      squareOn(whole, camera.fov, camera.aspect, camera.position, camera.quaternion);
      camera.updateMatrixWorld();
      // The panel's plate: a little wider than its display, with the title over it.
      const onPlate = lettering.filter((p) => {
        const from = p.clone().sub(face.center);
        const [x, y] = [from.dot(face.right), from.dot(face.up)];
        return (
          Math.abs(from.dot(face.normal)) < 0.06 &&
          Math.abs(x) < face.width / 2 &&
          y < face.height / 2 + 0.06 &&
          y > -face.height / 2 - 0.13
        );
      });
      expect(onPlate.some((p) => p.clone().sub(face.center).dot(face.up) > face.height / 2)).toBe(
        true, // the title
      );
      for (const p of onPlate) {
        const seen = p.clone().project(camera);
        expect(Math.max(Math.abs(seen.x), Math.abs(seen.y))).toBeLessThan(0.97);
      }
    });
  }
});
