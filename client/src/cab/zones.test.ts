import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { describe, expect, it } from "vite-plus/test";

import tug from "../../public/models/tug.glb?inline";
import { findCabParts } from "../render/cab-parts";
import { screenPlane } from "../render/screen-plane";
import { cabZones, zoneAt } from "./zones";

const file = await fetch(tug).then((response) => response.arrayBuffer());
const { scene } = await new GLTFLoader().parseAsync(file, "");
scene.updateMatrixWorld(true);
const parts = findCabParts(scene);
const EYES = { pilot: anchor("EyePilot"), cutter: anchor("EyeCutter") };

function anchor(name: string): THREE.Vector3 {
  const at = scene.getObjectByName(name);
  if (!at) throw new Error(`The tug model has no ${name}`);
  return at.getWorldPosition(new THREE.Vector3());
}

/** The zone a head turned `yaw` degrees right and `pitch` up looks at. */
function at(seat: "pilot" | "cutter", yaw: number, pitch: number, cab = parts): string | null {
  const turn = new THREE.Euler(
    THREE.MathUtils.degToRad(pitch),
    THREE.MathUtils.degToRad(-yaw),
    0,
    "YXZ",
  );
  const direction = new THREE.Vector3(0, 0, -1).applyEuler(turn);
  return zoneAt(cabZones(cab, EYES[seat]), direction)?.name ?? null;
}

describe("cabZones", () => {
  it("leaves the glass round the crosshair to the window", () => {
    for (const seat of ["pilot", "cutter"] as const) {
      for (const pitch of [-17, 0, 17]) expect(at(seat, 0, pitch)).toBeNull();
      for (const yaw of [-40, 40]) expect(at(seat, yaw, 0)).toBeNull();
    }
  });

  it("finds both bands, across both seats' screens and the panel between", () => {
    for (const [seat, inboard] of [
      ["pilot", 1],
      ["cutter", -1],
    ] as const) {
      for (const yaw of [0, 25, 40, 55]) expect(at(seat, yaw * inboard, -24)).toBe("lower band");
      expect(at(seat, 0, 26)).toBe("upper band");
    }
  });

  it("counts the floor as the lower band and the roof as the window", () => {
    expect(at("pilot", 0, -55)).toBe("lower band");
    expect(at("pilot", 0, 50)).toBeNull();
  });

  it("finds each seat's repair panels outboard", () => {
    expect(at("pilot", -76, -35)).toBe("pilot's repair panels");
    expect(at("cutter", 76, -35)).toBe("cutter's repair panels");
    expect(at("pilot", -76, 0)).toBeNull();
  });

  it("follows each screen's own angle and depth", () => {
    // The pilot's left screen, turned 35° in to the seat and brought 0.2 m nearer.
    const turned = new Map(parts);
    const [screen] = parts.get("Screen · Pilot · Left")!;
    const { center } = screenPlane([screen!], EYES.pilot)!;
    const moved = screen!.clone();
    moved.matrixWorld = new THREE.Matrix4()
      .makeTranslation(center.x, center.y, center.z + 0.2)
      .multiply(new THREE.Matrix4().makeRotationY(THREE.MathUtils.degToRad(35)))
      .multiply(new THREE.Matrix4().makeTranslation(center.clone().negate()))
      .multiply(screen!.matrixWorld);
    turned.set("Screen · Pilot · Left", [moved]);
    const plane = screenPlane([moved], EYES.pilot)!;
    for (const x of [-0.45, 0, 0.45]) {
      const sight = plane.center.clone().addScaledVector(plane.right, x * plane.width);
      sight.sub(EYES.pilot);
      expect(zoneAt(cabZones(turned, EYES.pilot), sight)?.name).toBe("lower band");
    }
    expect(at("pilot", 0, 0, turned)).toBeNull();
    expect(at("pilot", 0, -24, turned)).toBe("lower band");
  });

  it("has nothing to find in a cab without the parts", () => {
    expect(cabZones(new Map(), EYES.pilot)).toEqual([]);
  });
});
