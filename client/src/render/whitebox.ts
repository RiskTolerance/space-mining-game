import * as THREE from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";

import type { Model } from "./models";

/**
 * The whitebox Meridian: plain blocks at the sizes the game uses, gridded so
 * scale and motion read in first person. It holds the place of the final
 * model, and only commits to what gameplay needs: the collision hull, the
 * cargo bay and the drive. (The tug is the Sidecar model, tug.glb.)
 *
 * Ship frame, as in every model: metres, nose -Z, up +Y, right +X. The
 * Meridian's origin is its hull centre.
 */

type Vec = readonly [number, number, number];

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
  /** Berth markings in the bay, in the crew's safety orange. */
  accent: new THREE.MeshStandardMaterial({ name: "Accent", color: 0xd9531e, roughness: 0.6 }),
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

// --- Meridian ---------------------------------------------------------------

/** The server's collision capsule for the hull (world.rs: HULL_RADIUS, HULL_HALF_SEGMENT). */
const HULL_RADIUS = 32;
const HULL_HALF = 168;
/** The cargo bay: open to starboard round the stowed tugs' berths (STOWED_OFFSET). */
const BAY = { inner: 4, x: 30, y: 15, fore: -5, aft: 45 } as const;
/**
 * The stowed tugs' origins along the bay (world.rs: STOWED_OFFSET and
 * BERTH_SPACING), and how far a tug reaches fore and aft of its origin.
 */
const BERTHS = [7.5, 32.5] as const;
const TUG_REACH = { fore: 9.2, aft: 11.6 } as const;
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
  for (const z of BERTHS) {
    const [fore, aft] = [z - TUG_REACH.fore, z + TUG_REACH.aft];
    b.box(MAT.accent, [12, -BAY.y + 0.01, fore - 0.5], [28, -BAY.y + 0.05, fore]);
    b.box(MAT.accent, [12, -BAY.y + 0.01, aft], [28, -BAY.y + 0.05, aft + 0.5]);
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
