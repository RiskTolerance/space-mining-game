import * as THREE from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";

import type { Seat } from "../net/protocol/Seat";
import type { Model } from "./models";

/**
 * Whitebox stand-ins for the tug, its cab and the Meridian: plain blocks at
 * the sizes the game uses, gridded so scale and motion read in first person.
 * They hold the place of the final models while those are designed
 * (docs/design/craft-concepts.md), and only commit to what gameplay needs:
 * the cab's windows and seats, the anchors, the Meridian's collision hull
 * and cargo bay.
 *
 * Ship frame, as in every model: metres, nose -Z, up +Y, right +X. The tug's
 * origin is the server's ship position; the Meridian's is its hull centre.
 */

type Vec = readonly [number, number, number];

/**
 * The tug's cab, shared by its outside and the cockpit. Outer shell; the
 * walls are WALL thick, so the floor's top is at y 0.
 */
const CAB = { x: 1.8, bottom: -0.2, top: 2.4, front: -9.4, back: -5.8 } as const;
const WALL = 0.15;
const INNER = {
  x: CAB.x - WALL,
  floor: CAB.bottom + 0.2,
  ceiling: CAB.top - WALL,
  front: CAB.front + WALL,
  back: CAB.back - WALL,
} as const;
/** Window openings in the cab's shell. */
const WINDOW = {
  /** In the front wall: half-width, sill and head. */
  front: { x: 1.55, sill: 0.25, head: 2.1 },
  /** In the floor, ahead of the consoles: half-width and the aft edge. */
  chin: { x: 1.4, aft: -8.3 },
  /** In each side wall: aft edge, sill and head. */
  side: { aft: -7.6, sill: 0.7, head: 2.0 },
  /** In the roof: half-width and aft edge. */
  roof: { x: 1.4, aft: -8.5 },
} as const;

/** Each seat's eye, ship-local. Both seats face the nose (-Z). */
const EYES: Record<Seat, THREE.Vector3> = {
  pilot: new THREE.Vector3(-0.7, 1.25, -7.05),
  cutter: new THREE.Vector3(0.7, 1.25, -7.05),
};

// --- Materials --------------------------------------------------------------

/** A one-tile grid: light grey, a fainter half-tile checker and dark edges. */
function gridTexture(): THREE.CanvasTexture {
  const size = 128;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const g = canvas.getContext("2d")!;
  g.fillStyle = "#a3a5a6";
  g.fillRect(0, 0, size, size);
  g.fillStyle = "#97999b";
  g.fillRect(0, 0, size / 2, size / 2);
  g.fillRect(size / 2, size / 2, size / 2, size / 2);
  g.strokeStyle = "#6a6c6f";
  g.lineWidth = 4;
  g.strokeRect(0, 0, size, size);
  const texture = new THREE.CanvasTexture(canvas);
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 8;
  return texture;
}

const GRID = gridTexture();

function gridded(name: string, color: THREE.ColorRepresentation, roughness = 0.85): THREE.Material {
  return new THREE.MeshStandardMaterial({ name, map: GRID, color, roughness, metalness: 0 });
}

const MAT = {
  hull: gridded("Hull", 0xffffff),
  dark: gridded("Dark", 0x55585c),
  radiator: gridded("Radiator", 0xe4e6e8, 0.45),
  /** Repainted per tug by the ship renderer. */
  accent: new THREE.MeshStandardMaterial({ name: "Accent", color: 0xd9531e, roughness: 0.6 }),
  glass: new THREE.MeshStandardMaterial({ name: "Glass", color: 0x0a0d10, roughness: 0.12 }),
  engine: new THREE.MeshStandardMaterial({
    name: "Engine",
    color: 0x3a3733,
    roughness: 0.45,
    metalness: 0.6,
  }),
  light: new THREE.MeshStandardMaterial({
    name: "Light",
    color: 0x000000,
    emissive: 0xffe4ce,
    emissiveIntensity: 2.5,
  }),
  // Cab interior.
  cabin: gridded("Cabin", 0xd8d4cc),
  console: gridded("Console", 0x45484c, 0.7),
  seat: new THREE.MeshStandardMaterial({ name: "Seat", color: 0x2b2d31, roughness: 0.95 }),
  screen: new THREE.MeshStandardMaterial({
    name: "Screen",
    color: 0x050607,
    roughness: 0.3,
    emissive: 0x1b2229,
    emissiveIntensity: 1,
  }),
  cabinGlass: new THREE.MeshStandardMaterial({
    name: "CabinGlass",
    color: 0x0c1014,
    roughness: 0.05,
    transparent: true,
    opacity: 0.08,
    depthWrite: false,
  }),
};

// --- Builder ----------------------------------------------------------------

/**
 * Collects primitives and merges them into one mesh per material, with UVs
 * projected in metres (one grid tile per `tile` metres) so the grid runs on
 * unbroken across parts.
 */
class Builder {
  private readonly parts = new Map<THREE.Material, THREE.BufferGeometry[]>();

  constructor(private readonly tile: number) {}

  /** Axis-aligned box between two opposite corners. */
  box(material: THREE.Material, a: Vec, b: Vec): this {
    const geometry = new THREE.BoxGeometry(
      Math.abs(b[0] - a[0]),
      Math.abs(b[1] - a[1]),
      Math.abs(b[2] - a[2]),
    );
    geometry.translate((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2);
    return this.add(material, geometry);
  }

  /** Cylinder from `a` (radius `ra`) to `b` (radius `rb`). */
  tube(
    material: THREE.Material,
    a: Vec,
    b: Vec,
    ra: number,
    rb = ra,
    segments = 24,
    open = false,
  ): this {
    const from = new THREE.Vector3(...a);
    const to = new THREE.Vector3(...b);
    const axis = to.clone().sub(from);
    const geometry = new THREE.CylinderGeometry(rb, ra, axis.length(), segments, 1, open);
    geometry.applyQuaternion(
      new THREE.Quaternion().setFromUnitVectors(UP, axis.clone().normalize()),
    );
    const mid = from.add(to).multiplyScalar(0.5);
    geometry.translate(mid.x, mid.y, mid.z);
    return this.add(material, geometry);
  }

  sphere(material: THREE.Material, at: Vec, r: number, segments = 24): this {
    const geometry = new THREE.SphereGeometry(r, segments, Math.max(8, segments / 2));
    geometry.translate(...at);
    return this.add(material, geometry);
  }

  add(material: THREE.Material, geometry: THREE.BufferGeometry): this {
    const list = this.parts.get(material) ?? [];
    list.push(geometry);
    this.parts.set(material, list);
    return this;
  }

  /** One mesh per material. */
  build(shadows = true): THREE.Group {
    const group = new THREE.Group();
    for (const [material, geometries] of this.parts) {
      const geometry = mergeGeometries(geometries, false);
      if (!geometry) throw new Error(`whitebox: couldn't merge ${material.name}`);
      projectUvs(geometry, this.tile);
      for (const g of geometries) g.dispose();
      const mesh = new THREE.Mesh(geometry, material);
      const transparent = material.transparent;
      mesh.castShadow = shadows && !transparent;
      mesh.receiveShadow = shadows && !transparent;
      mesh.name = material.name;
      group.add(mesh);
    }
    return group;
  }
}

const UP = new THREE.Vector3(0, 1, 0);

/** Box-projects UVs from each vertex's position along its normal's main axis. */
function projectUvs(geometry: THREE.BufferGeometry, tile: number): void {
  const position = geometry.getAttribute("position");
  const normal = geometry.getAttribute("normal");
  const uv = new Float32Array(position.count * 2);
  for (let i = 0; i < position.count; i++) {
    const x = position.getX(i);
    const y = position.getY(i);
    const z = position.getZ(i);
    const nx = Math.abs(normal.getX(i));
    const ny = Math.abs(normal.getY(i));
    const nz = Math.abs(normal.getZ(i));
    const [u, v] = nx >= ny && nx >= nz ? [z, y] : ny >= nz ? [x, z] : [x, y];
    uv[i * 2] = u / tile;
    uv[i * 2 + 1] = v / tile;
  }
  geometry.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
}

// --- Tug --------------------------------------------------------------------

/** Where the tug's main engine and beam director are; plume and beam start there. */
const TUG_DRIVE = new THREE.Vector3(0, -0.3, 8.6);
const TUG_LASER = new THREE.Vector3(0, -0.75, -9.9);

/**
 * The tug from outside, as the other crew see it: about 18.5 m long. Cab at
 * the nose over the beam director, a 140 m³ hold on the thrust axis,
 * hydrogen and oxygen tanks, one engine.
 */
export function whiteboxTug(): Model {
  const b = new Builder(1);
  const { x, bottom, top, front, back } = CAB;

  // Cab, with its windows as dark glass on the shell.
  b.box(MAT.hull, [-x, bottom, front], [x, top, back]);
  const f = WINDOW.front;
  b.box(MAT.glass, [-f.x, f.sill, front - 0.02], [-0.05, f.head, front]);
  b.box(MAT.glass, [0.05, f.sill, front - 0.02], [f.x, f.head, front]);
  b.box(
    MAT.glass,
    [-WINDOW.chin.x, bottom - 0.02, INNER.front],
    [WINDOW.chin.x, bottom, WINDOW.chin.aft],
  );
  b.box(
    MAT.glass,
    [-WINDOW.roof.x, top, INNER.front],
    [WINDOW.roof.x, top + 0.02, WINDOW.roof.aft],
  );
  for (const sx of [1, -1]) {
    const s = WINDOW.side;
    b.box(MAT.glass, [sx * x, s.sill, INNER.front], [sx * (x + 0.02), s.head, s.aft]);
  }
  // Floods on the cab's lower corners.
  for (const sx of [1, -1]) {
    b.box(MAT.light, [sx * 1.2, 0.0, front - 0.03], [sx * 1.6, 0.12, front]);
  }

  // Beam director under the chin, and two arms folded under the cab.
  b.tube(MAT.dark, [0, bottom, -8.8], [0, -0.55, -8.8], 0.4, 0.4, 16);
  b.sphere(MAT.dark, [0, -0.75, -8.9], 0.45, 16);
  b.tube(MAT.engine, [0, -0.75, -9.2], [0, -0.75, TUG_LASER.z], 0.16, 0.16, 12);
  for (const sx of [1, -1]) {
    b.box(MAT.dark, [sx * 1.25, -0.6, -9.1], [sx * 1.6, bottom, -6.2]);
  }

  // Hold, banded in the tug's colour near the front.
  b.box(MAT.hull, [-2.4, -2.6, back], [2.4, 2.0, 0.8]);
  b.box(MAT.accent, [-2.45, -2.65, -5.3], [2.45, 2.05, -4.7]);
  for (const sx of [1, -1]) {
    b.box(MAT.radiator, [sx * 2.4, -2.2, -4.3], [sx * 2.5, 1.6, 0.4]);
  }
  b.tube(MAT.dark, [0, 2.0, -2.0], [0, 2.4, -2.0], 0.6, 0.6, 20); // docking port
  b.box(MAT.dark, [-0.3, 2.0, -0.3], [0.3, 2.3, 0.3]); // grapple fixture

  // Tanks and engine.
  b.tube(MAT.hull, [0, -0.3, 0.8], [0, -0.3, 4.6], 2.0, 2.0, 24);
  b.sphere(MAT.hull, [0, -0.3, 5.8], 1.4, 20);
  b.tube(MAT.dark, [0, -0.3, 6.8], [0, -0.3, 7.2], 0.75, 0.75, 16);
  b.tube(MAT.engine, [0, -0.3, 7.0], [0, TUG_DRIVE.y, TUG_DRIVE.z], 0.35, 0.85, 24, true);

  // RCS blocks on short outriggers, nose and tail.
  for (const sx of [1, -1]) {
    b.box(MAT.dark, [sx * 1.8, 1.9, -8.9], [sx * 2.3, 2.4, -8.4]);
    b.box(MAT.dark, [sx * 2.0, -0.55, 4.0], [sx * 2.9, -0.05, 4.5]);
  }

  return {
    scene: b.build(),
    anchors: new Map([
      ["Drive", TUG_DRIVE.clone()],
      ["Laser", TUG_LASER.clone()],
    ]),
  };
}

/** The cab from inside, in ship coordinates, and where each seat's eye is. */
export interface CabInterior {
  group: THREE.Group;
  eyes: Record<Seat, THREE.Vector3>;
}

/**
 * The inside of the cab: shell with the same window openings as the
 * outside, two seats facing the nose, a centre pedestal and side consoles
 * kept low so both seats see down through the chin window.
 */
export function whiteboxCab(): CabInterior {
  const b = new Builder(0.5);
  const { x, bottom, top, front, back } = CAB;
  const i = INNER;
  const w = WINDOW;
  const m = MAT.cabin;

  // Floor, around the chin window.
  b.box(m, [-x, bottom, w.chin.aft], [x, i.floor, back]);
  b.box(m, [-x, bottom, front], [x, i.floor, i.front]);
  for (const sx of [1, -1])
    b.box(m, [sx * w.chin.x, bottom, i.front], [sx * x, i.floor, w.chin.aft]);
  // Ceiling, around the roof window.
  b.box(m, [-x, i.ceiling, w.roof.aft], [x, top, back]);
  b.box(m, [-x, i.ceiling, front], [x, top, i.front]);
  for (const sx of [1, -1])
    b.box(m, [sx * w.roof.x, i.ceiling, i.front], [sx * x, top, w.roof.aft]);
  // Front wall, around the windscreen and its centre post.
  b.box(m, [-x, i.floor, front], [x, w.front.sill, i.front]);
  b.box(m, [-x, w.front.head, front], [x, i.ceiling, i.front]);
  for (const sx of [1, -1]) {
    b.box(m, [sx * w.front.x, w.front.sill, front], [sx * x, w.front.head, i.front]);
  }
  b.box(m, [-0.05, w.front.sill, front], [0.05, w.front.head, i.front]);
  // Side walls, around the side windows.
  for (const sx of [1, -1]) {
    b.box(m, [sx * i.x, i.floor, i.front], [sx * x, w.side.sill, i.back]);
    b.box(m, [sx * i.x, w.side.head, i.front], [sx * x, i.ceiling, i.back]);
    b.box(m, [sx * i.x, w.side.sill, w.side.aft], [sx * x, w.side.head, i.back]);
  }
  // Back wall, with the hatch to the hold.
  b.box(m, [-x, i.floor, i.back], [x, i.ceiling, back]);
  b.box(MAT.console, [-0.45, 0.2, i.back + 0.03], [0.45, 1.85, i.back]);

  // Seats.
  for (const sx of [1, -1]) {
    const cx = sx * 0.7;
    b.box(MAT.console, [cx - 0.1, i.floor, -7.15], [cx + 0.1, 0.2, -6.85]);
    b.box(MAT.seat, [cx - 0.28, 0.2, -7.3], [cx + 0.28, 0.48, -6.75]);
    b.box(MAT.seat, [cx - 0.27, 0.48, -6.8], [cx + 0.27, 1.3, -6.66]);
    b.box(MAT.seat, [cx - 0.15, 1.3, -6.79], [cx + 0.15, 1.55, -6.67]);
    b.box(MAT.seat, [cx + sx * 0.28, 0.5, -7.25], [cx + sx * 0.36, 0.62, -6.8]); // outboard armrest
  }
  // Centre pedestal and side consoles, with screens; an overhead panel.
  b.box(MAT.console, [-0.22, i.floor, -8.0], [0.22, 0.72, -7.4]);
  b.box(MAT.screen, [-0.19, 0.72, -7.95], [0.19, 0.735, -7.45]);
  for (const sx of [1, -1]) {
    b.box(MAT.console, [sx * 1.12, i.floor, -8.6], [sx * i.x, 0.82, -6.9]);
    b.box(MAT.screen, [sx * 1.17, 0.82, -8.5], [sx * 1.6, 0.835, -7.0]);
  }
  b.box(MAT.console, [-0.7, i.ceiling - 0.2, -8.35], [0.7, i.ceiling, -7.35]);
  b.box(MAT.screen, [-0.6, i.ceiling - 0.215, -8.25], [0.6, i.ceiling - 0.2, -7.45]);
  // A cabin light strip overhead, aft.
  b.box(MAT.light, [-0.5, i.ceiling - 0.02, -6.5], [0.5, i.ceiling, -6.35]);

  // Glass in every opening.
  const g = MAT.cabinGlass;
  b.box(g, [-w.front.x, w.front.sill, front + 0.06], [w.front.x, w.front.head, front + 0.08]);
  b.box(g, [-w.chin.x, bottom + 0.08, i.front], [w.chin.x, bottom + 0.1, w.chin.aft]);
  b.box(g, [-w.roof.x, top - 0.1, i.front], [w.roof.x, top - 0.08, w.roof.aft]);
  for (const sx of [1, -1]) {
    b.box(g, [sx * (x - 0.08), w.side.sill, i.front], [sx * (x - 0.06), w.side.head, w.side.aft]);
  }

  const eyes = { pilot: EYES.pilot.clone(), cutter: EYES.cutter.clone() };
  return { group: b.build(), eyes };
}

// --- Meridian ---------------------------------------------------------------

/** The server's collision capsule for the hull (world.rs: HULL_RADIUS, HULL_HALF_SEGMENT). */
const HULL_RADIUS = 32;
const HULL_HALF = 168;
/** The cargo bay: open to starboard round the stowed tugs' berths (STOWED_OFFSET). */
const BAY = { inner: 4, x: 30, y: 15, fore: -5, aft: 45 } as const;
const MERIDIAN_DRIVE = new THREE.Vector3(0, 0, 235);

/**
 * The Meridian: the server's collision capsule (radius 32 m, 400 m end to
 * end) with the cargo bay cut into its starboard side where the tugs stow,
 * a few bands for scale, a light strip along its back (up), and the drive.
 * Everything stays inside the capsule, so what you see is what you hit.
 */
export function whiteboxMeridian(): Model {
  const b = new Builder(10);
  const r = HULL_RADIUS;

  // Hull either side of the bay, and the round ends.
  b.tube(MAT.hull, [0, 0, -HULL_HALF], [0, 0, BAY.fore], r, r, 64, true);
  b.tube(MAT.hull, [0, 0, BAY.aft], [0, 0, HULL_HALF], r, r, 64, true);
  for (const end of [-1, 1]) {
    const cap = new THREE.SphereGeometry(r, 64, 16, 0, Math.PI * 2, 0, Math.PI / 2);
    cap.rotateX((end * Math.PI) / 2);
    cap.translate(0, 0, end * HULL_HALF);
    b.add(MAT.hull, cap);
  }
  // Round the bay: the hull's arc, open across the bay's mouth.
  const mouth = Math.asin(BAY.y / r);
  const arc = new THREE.CylinderGeometry(
    r,
    r,
    BAY.aft - BAY.fore,
    64,
    1,
    true,
    Math.PI / 2 + mouth,
    Math.PI * 2 - 2 * mouth,
  );
  arc.rotateX(Math.PI / 2);
  arc.translate(0, 0, (BAY.fore + BAY.aft) / 2);
  b.add(MAT.hull, arc);
  // The bay: floor, ceiling, back and end walls, berth markings and lights.
  const reach = Math.sqrt(r * r - BAY.y * BAY.y);
  b.box(MAT.dark, [BAY.inner, -BAY.y - 1, BAY.fore], [reach, -BAY.y, BAY.aft]);
  b.box(MAT.dark, [BAY.inner, BAY.y, BAY.fore], [reach, BAY.y + 1, BAY.aft]);
  b.box(MAT.dark, [BAY.inner - 1, -BAY.y, BAY.fore], [BAY.inner, BAY.y, BAY.aft]);
  for (const z of [BAY.fore, BAY.aft]) {
    // End walls face into the bay: the fore one aft (+Z, as made), the aft one forward.
    const disc = new THREE.CircleGeometry(r, 64);
    if (z === BAY.aft) disc.rotateY(Math.PI);
    disc.translate(0, 0, z);
    b.add(MAT.hull, disc);
  }
  for (const z of [10, 30]) {
    b.box(MAT.accent, [12, -BAY.y + 0.01, z - 9], [28, -BAY.y + 0.05, z - 8.5]);
    b.box(MAT.accent, [12, -BAY.y + 0.01, z + 8.5], [28, -BAY.y + 0.05, z + 9]);
    b.box(MAT.light, [14, BAY.y - 0.05, z - 0.5], [26, BAY.y, z + 0.5]);
  }

  // Bands every so often, and a light strip along the back so "up" reads.
  for (const z of [-140, -90, -40, 80, 130]) {
    b.tube(MAT.dark, [0, 0, z - 2], [0, 0, z + 2], r + 0.6, r + 0.6, 64);
  }
  b.box(MAT.light, [-0.6, r - 0.05, -150], [0.6, r + 0.15, -60]);
  b.box(MAT.light, [-0.6, r - 0.05, 60], [0.6, r + 0.15, 150]);

  // Drive at the stern.
  b.tube(MAT.dark, [0, 0, HULL_HALF + r - 4], [0, 0, 205], 12, 12, 32);
  b.tube(MAT.engine, [0, 0, 205], [0, 0, MERIDIAN_DRIVE.z], 9, 20, 48, true);

  return {
    scene: b.build(),
    anchors: new Map([["Drive", MERIDIAN_DRIVE.clone()]]),
  };
}
