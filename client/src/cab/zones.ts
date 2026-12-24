import * as THREE from "three";

import { screenPlane } from "../render/screen-plane";

/**
 * A stretch of the cab a crew member looks at rather than out past: a cone
 * from the seat's eye, bounded by planes through the eye. `edges` are those
 * planes' normals, pointing into the cone.
 */
export interface CabZone {
  name: string;
  edges: THREE.Vector3[];
}

/**
 * What makes up each zone, by the parts' names in the tug model. A zone with
 * `open` reaches down past its lower edge, to the floor or the wall: there's
 * no glass below the lower band or the sills. Over the upper band the roof
 * counts as the window, so a pilot can still turn the nose far up.
 */
const ZONES: readonly { name: string; parts: RegExp; open: boolean }[] = [
  {
    name: "lower band",
    parts: /^(Screen · (Pilot|Cutter) · (Main|Left|Right)|Control · (Pilot|Cutter) · Softkey \d+)$/,
    open: true,
  },
  { name: "upper band", parts: /^Screen · (Pilot|Cutter) · (Camera|Lights)$/, open: false },
  {
    name: "pilot's repair panels",
    parts:
      /^(Screen · Pilot · (Jets|Pressure|Bus)|Control · Bus · Breaker A\d+|Control · Pressure · .+)$/,
    open: true,
  },
  {
    name: "cutter's repair panels",
    parts:
      /^(Screen · Cutter · (Optics|Coolant|Bus)|Control · Bus · Breaker B\d+|Control · Coolant · .+)$/,
    open: true,
  },
];

/** The panels' frames round the named parts, m. */
const FRAME = 0.02;

/** Measures the zones of a cab's `parts` as `eye` sees them; zones without parts are left out. */
export function cabZones(
  parts: ReadonlyMap<string, readonly THREE.Mesh[]>,
  eye: THREE.Vector3,
): CabZone[] {
  return ZONES.flatMap(({ name, parts: belongs, open }) => {
    const meshes = [...parts].flatMap(([part, meshes]) => (belongs.test(part) ? meshes : []));
    const plane = screenPlane(meshes, eye);
    if (!plane) return [];
    const middle = plane.center.clone().sub(eye);
    const corner = (x: number, y: number) =>
      middle
        .clone()
        .addScaledVector(plane.right, x * (plane.width / 2 + FRAME))
        .addScaledVector(plane.up, y * (plane.height / 2 + FRAME));
    const [tl, tr, br, bl] = [corner(-1, 1), corner(1, 1), corner(1, -1), corner(-1, -1)];
    const sides = open
      ? ([
          [bl, tl],
          [tl, tr],
          [tr, br],
        ] as const)
      : ([
          [bl, tl],
          [tl, tr],
          [tr, br],
          [br, bl],
        ] as const);
    const edges = sides.map(([a, b]) => {
      const normal = a.clone().cross(b).normalize();
      return normal.dot(middle) < 0 ? normal.negate() : normal;
    });
    return [{ name, edges }];
  });
}

/** The zone that `direction` (from the eye, in the tug's frame) looks at, or null for the window. */
export function zoneAt(zones: readonly CabZone[], direction: THREE.Vector3): CabZone | null {
  return zones.find((zone) => zone.edges.every((edge) => edge.dot(direction) >= 0)) ?? null;
}
