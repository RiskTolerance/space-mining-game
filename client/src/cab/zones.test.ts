import * as THREE from "three";
import { describe, expect, it } from "vite-plus/test";

import { addStandInCab } from "../dev/stand-in-cab";
import { findCabParts } from "../render/cab-parts";
import { cabZones, zoneAt } from "./zones";

const model = { scene: new THREE.Group(), anchors: new Map(), cameras: new Map() };
addStandInCab(model);
const parts = findCabParts(model.scene);
const EYES = {
  pilot: new THREE.Vector3(-5.53, 1.17, -6.12),
  cutter: new THREE.Vector3(-3.63, 1.17, -6.12),
};

/** The zone a head turned `yaw` degrees right and `pitch` up looks at. */
function at(seat: "pilot" | "cutter", yaw: number, pitch: number): string | null {
  const turn = new THREE.Euler(
    THREE.MathUtils.degToRad(pitch),
    THREE.MathUtils.degToRad(-yaw),
    0,
    "YXZ",
  );
  const direction = new THREE.Vector3(0, 0, -1).applyEuler(turn);
  return zoneAt(cabZones(parts, EYES[seat]), direction)?.name ?? null;
}

describe("cabZones", () => {
  it("leaves the glass round the crosshair to the window", () => {
    for (const seat of ["pilot", "cutter"] as const) {
      for (const pitch of [-18, 0, 18]) expect(at(seat, 0, pitch)).toBeNull();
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

  it("has nothing to find in a cab without the parts", () => {
    expect(cabZones(new Map(), EYES.pilot)).toEqual([]);
  });
});
