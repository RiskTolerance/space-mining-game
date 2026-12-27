import * as THREE from "three";

import { screenPlane } from "../render/screen-plane";

/**
 * A stretch of the cab a crew member looks at rather than out past, measured
 * from the parts that make up the stretch: `low` and `high` are its edges in
 * every slice of yaw (`SLICE` wide, from `from`), as pitches in radians.
 */
export interface CabZone {
  name: string;
  /** The zone holds a seat's repair panels, off to the side, not the bands round the glass. */
  repair: boolean;
  /** Yaw of the first slice's left edge, clockwise from straight ahead. */
  from: number;
  low: Float32Array;
  high: Float32Array;
}

/**
 * What makes up each zone, by the parts' names in the tug model. A zone with
 * `open` reaches down past its lower edge, to the floor or the wall: there's
 * no glass below the lower band or the sills. Over the upper band the roof
 * counts as the window, so a pilot can still turn the nose far up.
 */
const ZONES: readonly { name: string; repair?: true; parts: RegExp; open: boolean }[] = [
  {
    name: "lower band",
    parts: /^(Screen · (Pilot|Cutter) · (Main|Left|Right)|Control · (Pilot|Cutter) · Softkey \d+)$/,
    open: true,
  },
  { name: "upper band", parts: /^Screen · (Pilot|Cutter) · (Camera|Lights)$/, open: false },
  {
    name: "pilot's repair panels",
    repair: true,
    parts:
      /^(Screen · Pilot · (Jets|Pressure|Bus)|Control · Bus · Breaker A\d+|Control · Pressure · .+)$/,
    open: true,
  },
  {
    name: "cutter's repair panels",
    repair: true,
    parts:
      /^(Screen · Cutter · (Optics|Coolant|Bus)|Control · Bus · Breaker B\d+|Control · Coolant · .+)$/,
    open: true,
  },
];

/** The panels' frames round the named parts, m. */
const FRAME = 0.02;
const SLICE = THREE.MathUtils.degToRad(1);
/** Points along each edge of a part, close enough together that no slice is missed. */
const POINTS = 48;

/**
 * Measures the zones of a cab's `parts` as `eye` sees them; zones without
 * parts are left out. Every part counts with its own place and angle, so a
 * zone follows screens that stand at different depths or turn to their seat.
 * Between two parts, a zone's edges run straight from one to the other.
 */
export function cabZones(
  parts: ReadonlyMap<string, readonly THREE.Mesh[]>,
  eye: THREE.Vector3,
): CabZone[] {
  return ZONES.flatMap(({ name, repair = false, parts: belongs, open }) => {
    const outline = [...parts].flatMap(([part, meshes]) =>
      belongs.test(part) ? outlineOf(meshes, eye) : [],
    );
    if (outline.length === 0) return [];
    // Yaws are taken from the zone's middle, so a zone behind the seat has no seam in it.
    const middle = outline.reduce((sum, p) => sum.add(p), new THREE.Vector3());
    const ahead = yawOf(middle);
    const sights = outline.map((p) => ({ yaw: ahead + turn(yawOf(p) - ahead), pitch: pitchOf(p) }));
    const from = Math.min(...sights.map(({ yaw }) => yaw));
    const slices = Math.floor((Math.max(...sights.map(({ yaw }) => yaw)) - from) / SLICE) + 1;
    const low = new Float32Array(slices).fill(Infinity);
    const high = new Float32Array(slices).fill(-Infinity);
    for (const { yaw, pitch } of sights) {
      const i = Math.floor((yaw - from) / SLICE);
      low[i] = Math.min(low[i]!, pitch);
      high[i] = Math.max(high[i]!, pitch);
    }
    bridge(low);
    bridge(high);
    if (open) low.fill(-Infinity);
    return [{ name, repair, from, low, high }];
  });
}

/** The zone that `direction` (from the eye, in the tug's frame) looks at, or null for the window. */
export function zoneAt(zones: readonly CabZone[], direction: THREE.Vector3): CabZone | null {
  const pitch = pitchOf(direction);
  const yaw = yawOf(direction);
  return (
    zones.find(({ from, low, high }) => {
      const across = THREE.MathUtils.euclideanModulo(yaw - from, 2 * Math.PI);
      const i = Math.floor(across / SLICE);
      return i < high.length && pitch >= low[i]! && pitch <= high[i]!;
    }) ?? null
  );
}

/** Points from `eye` along the edges of the face that `meshes` turn to `eye`, frame included. */
function outlineOf(meshes: readonly THREE.Mesh[], eye: THREE.Vector3): THREE.Vector3[] {
  const plane = screenPlane(meshes, eye);
  if (!plane) return [];
  const corners = CORNERS.map(([x, y]) =>
    plane.center
      .clone()
      .sub(eye)
      .addScaledVector(plane.right, x * (plane.width / 2 + FRAME))
      .addScaledVector(plane.up, y * (plane.height / 2 + FRAME)),
  );
  return corners.flatMap((corner, i) =>
    Array.from({ length: POINTS }, (_, k) =>
      corner.clone().lerp(corners[(i + 1) % corners.length]!, k / POINTS),
    ),
  );
}

/** Fills the slices that hold no part, in a straight run between their neighbours. */
function bridge(edge: Float32Array): void {
  let last = 0; // the first slice always holds a point
  for (let i = 1; i < edge.length; i++) {
    if (!Number.isFinite(edge[i])) continue;
    for (let k = last + 1; k < i; k++) {
      edge[k] = THREE.MathUtils.lerp(edge[last]!, edge[i]!, (k - last) / (i - last));
    }
    last = i;
  }
}

/** Clockwise from straight ahead (-Z), as seen from above. */
function yawOf({ x, z }: THREE.Vector3): number {
  return Math.atan2(x, -z);
}

function pitchOf({ x, y, z }: THREE.Vector3): number {
  return Math.atan2(y, Math.hypot(x, z));
}

/** `angle` as a turn of at most half a circle either way. */
function turn(angle: number): number {
  return THREE.MathUtils.euclideanModulo(angle + Math.PI, 2 * Math.PI) - Math.PI;
}

const CORNERS = [
  [-1, -1],
  [-1, 1],
  [1, 1],
  [1, -1],
] as const;
