import * as THREE from "three";

/**
 * How far from the seat's eye a hand reaches, m: the bands of screens over and
 * under the glass (the side screens' corners are 1.67 m off) and the seat's own
 * repair panels, but not the other seat's nearest screen (1.76 m).
 */
export const REACH = 1.7;

const READY_TINT = 0xe3edf1; // --color-ink
const BLOCKED_TINT = 0xffd34d; // --color-caution
/** How much light goes over an aimed control, and over a screen, which has to stay readable. */
const CONTROL_LIGHT = 0.16;
const SCREEN_LIGHT = 0.035;

/** What a part of the cab is, from its name in the tug model. */
export interface CabPartName {
  kind: "control" | "screen";
  /** The panel a control is on, or the seat a screen faces. */
  group: string;
  title: string;
}

/**
 * Reads `Control · <Panel> · <Name>` or `Screen · <Seat> · <Name>`. Null for
 * any other name: the part isn't interactive.
 */
export function parsePartName(name: string): CabPartName | null {
  const match = /^(Control|Screen) · (.+?) · (.+)$/.exec(name);
  if (!match) return null;
  const [, kind, group, title] = match;
  return { kind: kind === "Control" ? "control" : "screen", group: group!, title: title! };
}

/**
 * The cab's interactive parts, by their full name in the tug model. A part
 * can be several meshes (three splits one with several materials, and the
 * model can repeat a name); Blender's `.001` suffixes are dropped.
 */
export function findCabParts(root: THREE.Object3D): Map<string, THREE.Mesh[]> {
  const parts = new Map<string, THREE.Mesh[]>();
  const visit = (obj: THREE.Object3D, within: THREE.Mesh[] | null): void => {
    // GLTFLoader strips spaces and dots from `name` and keeps the original here.
    const name = String(obj.userData.name ?? obj.name).replace(/\.\d{3}$/, "");
    let meshes = within;
    if (parsePartName(name)) {
      meshes = parts.get(name) ?? [];
      parts.set(name, meshes);
    }
    if (meshes && obj instanceof THREE.Mesh) meshes.push(obj);
    for (const child of obj.children) visit(child, meshes);
  };
  visit(root, null);
  return parts;
}

/**
 * The parts of the local player's cab they can aim at and click: finds the
 * one under the reticle and lights it. Everything here is ship-local.
 */
export class CabParts {
  /** The light over the aimed part; the cab's scene holds it. */
  readonly highlight = new THREE.Group();

  private parts = new Map<string, THREE.Mesh[]>();
  private meshes: THREE.Mesh[] = [];
  private readonly names = new Map<THREE.Object3D, string>();
  private readonly raycaster = new THREE.Raycaster();
  private readonly hits: THREE.Intersection[] = [];
  private lit: string | null = null;
  /**
   * The aimed part is drawn again in one flat, additive material. The part's
   * own materials are shared with the rest of the cab (and a screen's belongs
   * to whoever draws the screen), so lighting those would light the lot.
   */
  private readonly material = new THREE.MeshBasicMaterial({
    color: READY_TINT,
    transparent: true,
    opacity: CONTROL_LIGHT,
    blending: THREE.AdditiveBlending,
    depthWrite: false,
    toneMapped: false,
    // In front of the part it covers, however the depth rounds.
    polygonOffset: true,
    polygonOffsetFactor: -1,
    polygonOffsetUnits: -1,
  });

  constructor() {
    this.raycaster.far = REACH;
    // Drawn from the first frame, as a point of no size until a part is
    // aimed at: its shader is ready before it's needed.
    this.highlight.add(this.lightMesh());
  }

  /** Takes the interactive parts of `tug`, which may have none. */
  setModel(tug: THREE.Object3D): void {
    this.light(null);
    tug.updateMatrixWorld(true);
    this.parts = findCabParts(tug);
    this.names.clear();
    for (const [name, meshes] of this.parts) {
      for (const mesh of meshes) this.names.set(mesh, name);
    }
    this.meshes = [...this.names.keys()] as THREE.Mesh[];
  }

  /** Every part's meshes, by the part's name. */
  get all(): ReadonlyMap<string, readonly THREE.Mesh[]> {
    return this.parts;
  }

  get(name: string): readonly THREE.Mesh[] | undefined {
    return this.parts.get(name);
  }

  /**
   * The nearest part within reach at `at` in `camera`'s view (-1 to 1, right
   * and up; the middle if left out), by name. This casts a ray against the interactive parts only, so the rest of
   * the cab doesn't block it; call it once a frame.
   */
  under(camera: THREE.Camera, at: THREE.Vector2 = CENTRE): string | null {
    if (this.meshes.length === 0) return null;
    this.raycaster.setFromCamera(at, camera);
    this.hits.length = 0;
    const [hit] = this.raycaster.intersectObjects(this.meshes, false, this.hits);
    return hit ? this.names.get(hit.object)! : null;
  }

  /**
   * Lights part `name`, or none: in white, or in the caution colour when
   * `ready` is false. Call it every frame, so the light turns with a lever.
   */
  light(name: string | null, ready = true): void {
    this.material.color.set(ready ? READY_TINT : BLOCKED_TINT);
    const meshes = (name !== null && this.parts.get(name)) || [];
    if (name !== this.lit) {
      this.lit = name;
      const screen = name !== null && parsePartName(name)?.kind === "screen";
      this.material.opacity = screen ? SCREEN_LIGHT : CONTROL_LIGHT;
      while (this.highlight.children.length < meshes.length) this.highlight.add(this.lightMesh());
      this.highlight.children.forEach((child, i) => {
        (child as THREE.Mesh).geometry = meshes[i]?.geometry ?? NOTHING;
      });
    }
    meshes.forEach((mesh, i) => {
      const light = this.highlight.children[i]!;
      light.matrix.copy(mesh.matrixWorld);
      light.matrixWorldNeedsUpdate = true;
    });
  }

  private lightMesh(): THREE.Mesh {
    const mesh = new THREE.Mesh<THREE.BufferGeometry>(NOTHING, this.material);
    mesh.matrixAutoUpdate = false;
    mesh.frustumCulled = false;
    return mesh;
  }
}

const CENTRE = new THREE.Vector2(0, 0);
/** One triangle of no size. */
const NOTHING = new THREE.BufferGeometry().setAttribute(
  "position",
  new THREE.BufferAttribute(new Float32Array(9), 3),
);
