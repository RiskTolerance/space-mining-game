import * as THREE from "three";
import { describe, expect, it, vi } from "vite-plus/test";

import { situation } from "../cab/testing";
import type { EntityFrame } from "../game/snapshots";
import type { Model } from "./models";
import type { Particles } from "./particles";
import { ShipRenderer } from "./ships";

// The glow's texture is painted on a canvas, which Node lacks.
vi.mock("./glow", async (original) => ({
  ...(await original<typeof import("./glow")>()),
  glowSprite: () => new THREE.Sprite(),
}));

const HARNESSES = ["Harness · Pilot", "Harness · Cutter"];

function named(name: string): THREE.Object3D {
  const part = new THREE.Object3D();
  part.name = name;
  part.userData.name = name;
  return part;
}

/** Whether each harness of a tug `metres` off is drawn, with player 11 in the pilot's seat. */
function harnesses(metres: number): boolean[] {
  const ships = new ShipRenderer({} as Particles);
  const eyes = { EyePilot: new THREE.Vector3(), EyeCutter: new THREE.Vector3(2, 0, 0) };
  const model = (scene: THREE.Object3D, anchors = {}) =>
    ({ scene, anchors: new Map(Object.entries(anchors)) }) as unknown as Model;
  ships.setModel(model(new THREE.Group().add(...HARNESSES.map(named)), eyes));
  ships.setCrewModel(model(new THREE.Group().add(named("Crew low"), named("Crew · Head"))));
  const { myShip, players } = situation();
  const frame = {
    id: 1,
    position: new THREE.Vector3(0, 0, -metres),
    orientation: new THREE.Quaternion(),
    throttle: 0,
  } as unknown as EntityFrame;
  const states = new Map([[1, myShip!]]);
  // The second frame has the body that the first one made.
  for (let i = 0; i < 2; i++) {
    ships.sync([frame], states, players, () => undefined, 0, 0.1, null, new THREE.Vector3());
  }
  const parts = ships.body(1)!.children;
  return HARNESSES.map((name) => parts.find((part) => part.name === name)!.visible);
}

describe("the harnesses of a tug seen from outside", () => {
  it("lie on the empty seats up close, and go with the rest of the cabin far off", () => {
    expect(harnesses(20)).toEqual([false, true]);
    expect(harnesses(299)).toEqual([false, true]);
    expect(harnesses(301)).toEqual([false, false]);
  });
});
