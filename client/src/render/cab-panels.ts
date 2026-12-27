import * as THREE from "three";

import type { Seat } from "../net/protocol/Seat";
import type { CabParts } from "./cab-parts";
import { distanceTo, planeRound, type ScreenPlane, screenPlane } from "./screen-plane";

/** One of the cab's screens and what the camera takes in when it's on that screen. */
export interface Panel {
  face: ScreenPlane;
  /** The face and the switches that go with it. */
  whole: ScreenPlane;
}

/** A switch goes with the screen nearest to it, if that's no further off than this, m. */
const BESIDE = 0.25;
/** The lettering round a switch, and how far a thrown lever swings, are within this, m. */
const LETTERING = 0.03;

/** Measures the screens among `parts`, and gives each the switches it's nearest to. */
export function panelsOf(
  parts: Pick<CabParts, "all">,
  eyes: Record<Seat, THREE.Vector3>,
): Map<string, Panel> {
  const faces = new Map<string, ScreenPlane>();
  const switches = new Map<string, THREE.Mesh[]>();
  for (const [name, meshes] of parts.all) {
    if (!name.startsWith("Screen")) continue;
    // Whichever seat a screen is for, both eyes are in front of it.
    const face = screenPlane(meshes, eyes.pilot) ?? screenPlane(meshes, eyes.cutter);
    if (!face) continue;
    faces.set(name, face);
    switches.set(name, []);
  }
  for (const [name, meshes] of parts.all) {
    if (!name.startsWith("Control")) continue;
    const at = new THREE.Box3();
    for (const mesh of meshes) at.expandByObject(mesh);
    const middle = at.getCenter(new THREE.Vector3());
    let [nearest, off] = ["", BESIDE];
    for (const [screen, face] of faces) {
      const d = distanceTo(face, middle);
      if (d < off) [nearest, off] = [screen, d];
    }
    switches.get(nearest)?.push(...meshes);
  }
  return new Map(
    [...faces].map(([name, face]) => [
      name,
      { face, whole: planeRound(face, switches.get(name)!, LETTERING) },
    ]),
  );
}
