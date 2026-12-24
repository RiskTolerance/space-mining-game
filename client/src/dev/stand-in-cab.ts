import * as THREE from "three";

import type { Seat } from "../net/protocol/Seat";
import type { Model } from "../render/models";

/**
 * Stand-in screens and switches for a tug model that doesn't have the banded
 * cab yet (docs/design/concepts/cab-bands.jpg): grey bands with the named
 * parts of the finished cab, at the places assets/concepts/cab-layouts/bands.py
 * gives them. Development only, and only while the model lacks the parts.
 */
export function addStandInCab(model: Model): void {
  const has = (name: string) => {
    let found = false;
    model.scene.traverse((obj) => (found ||= obj.userData.name === name));
    return found;
  };
  if (has("Screen · Pilot · Main")) return;
  clearOldCab(model.scene);
  const parts = new THREE.Group();
  for (const side of [-1, 1] as const) {
    parts.add(slab(side));
    for (const seat of ["pilot", "cutter"] as const) parts.add(...bandScreens(seat, side));
  }
  for (const seat of ["pilot", "cutter"] as const) parts.add(...sill(seat));
  model.scene.add(...parts.children);
  model.scene.updateMatrixWorld(true);
  for (const [name, [at, to]] of Object.entries(CAMERAS)) {
    const camera = new THREE.PerspectiveCamera();
    camera.position.fromArray(at);
    camera.lookAt(new THREE.Vector3().fromArray(to));
    model.anchors.set(name, camera.position.clone());
    model.cameras.set(name, { position: camera.position, quaternion: camera.quaternion });
  }
}

/** Where the cameras stand and what each looks at, ship-local, until the model carries them. */
const CAMERAS: Record<string, [THREE.Vector3Tuple, THREE.Vector3Tuple]> = {
  CamDock: [
    [-4.6, 2.3, -7.6],
    [-4.6, 2.0, -40],
  ],
  CamDeck: [
    [1.2, 5.2, 5.2],
    [1.6, -1, -1.6],
  ],
  CamHead: [
    [-4.53, -0.75, -9.2],
    [-4.53, -0.75, -40],
  ],
};

// The cab's coordinates in bands.py: u to the right of the cab's middle, d
// ahead of the seats, w above the deck, all in metres.
const X0 = -4.58;
const DECK = -0.11;
const SEAT_Y = 6.12;
const EYE_W = 1.28;
const SEAT_U: Record<Seat, number> = { pilot: -0.95, cutter: 0.95 };
const point = (u: number, d: number, w: number) => new THREE.Vector3(X0 + u, DECK + w, -SEAT_Y - d);

const PITCH = THREE.MathUtils.degToRad(26);
const RANGE = 1.5;
const TILT = THREE.MathUtils.degToRad(10);
const LIP = -0.19;
const HEEL = 0.2;
const SCREEN = [-0.176, 0.169] as const;
const CAMERA = [-0.176, 0.119] as const;
const STRIP = [0.129, 0.169] as const;
const MAIN = 0.33;
const FLANK = [0.347, 0.747] as const;

/** A point on a band: `side` 1 above the glass and -1 below, `s` away from the crosshair. */
function onBand(side: 1 | -1, u: number, s: number): THREE.Vector3 {
  return point(
    u,
    RANGE * Math.cos(PITCH) - s * Math.sin(TILT),
    EYE_W + side * (RANGE * Math.sin(PITCH) + s * Math.cos(TILT)),
  );
}

/** The band's own front, a couple of millimetres behind the screens. */
function slab(side: 1 | -1): THREE.Mesh {
  const at = (u: number, s: number) => onBand(side, u, s).add(new THREE.Vector3(0, 0, -0.012));
  const [near, far] = [at(-1.85, LIP), at(1.85, HEEL)];
  const mesh = new THREE.Mesh(
    quad(
      at(-1.85, side * HEEL),
      at(1.85, side * HEEL),
      at(1.85, side * LIP),
      at(-1.85, side * LIP),
    ),
    new THREE.MeshStandardMaterial({ color: 0x9a9c9c, roughness: 0.7, side: THREE.DoubleSide }),
  );
  mesh.name = `Interior ${near.y < far.y ? "lower" : "upper"} band`;
  return mesh;
}

function bandScreens(seat: Seat, side: 1 | -1): THREE.Object3D[] {
  const u = SEAT_U[seat];
  const Seat = seat === "pilot" ? "Pilot" : "Cutter";
  const screen = (name: string, u0: number, u1: number, [s0, s1]: readonly [number, number]) => {
    const [top, foot] = side > 0 ? [s1, s0] : [s0, s1];
    return named(
      new THREE.Mesh(
        quad(
          onBand(side, u + u0, top),
          onBand(side, u + u1, top),
          onBand(side, u + u1, foot),
          onBand(side, u + u0, foot),
        ),
        new THREE.MeshBasicMaterial({ color: 0x0a0e11 }),
      ),
      `Screen · ${Seat} · ${name}`,
    );
  };
  if (side > 0)
    return [screen("Camera", -MAIN, MAIN, CAMERA), screen("Lights", -MAIN, MAIN, STRIP)];
  const keys = [0, 1, 2, 3].map((i) => {
    const key = new THREE.Mesh(
      new THREE.BoxGeometry(0.05, 0.016, 0.016),
      new THREE.MeshStandardMaterial({ color: 0x2b3036, roughness: 0.6 }),
    );
    key.position.copy(onBand(side, u + (i - 1.5) * 0.165, 0.185));
    key.rotation.x = -TILT;
    return named(key, `Control · ${Seat} · Softkey ${i + 1}`);
  });
  return [
    screen("Main", -MAIN, MAIN, SCREEN),
    screen("Left", -FLANK[1], -FLANK[0], SCREEN),
    screen("Right", FLANK[0], FLANK[1], SCREEN),
    ...keys,
  ];
}

/** The repair panels on the canopy sill outboard of a seat, fore to aft. */
function sill(seat: Seat): THREE.Object3D[] {
  const out = seat === "pilot" ? -1 : 1;
  const Seat = seat === "pilot" ? "Pilot" : "Cutter";
  const names = seat === "pilot" ? ["Bus", "Pressure", "Jets"] : ["Bus", "Coolant", "Optics"];
  const near = [0.705, 0.6] as const;
  const far = [0.925, 0.78] as const;
  return names.flatMap((name, i) => {
    const d = -0.12 + i * 0.32;
    const at = (along: number, across: number) =>
      point(
        SEAT_U[seat] + out * THREE.MathUtils.lerp(near[0], far[0], across),
        d + out * along * 0.1525,
        THREE.MathUtils.lerp(near[1], far[1], across),
      );
    // Facing outboard, fore is on the pilot's right and on the cutter's left.
    const corners = (lo: number, hi: number) =>
      [at(1, hi), at(-1, hi), at(-1, lo), at(1, lo)] as [
        THREE.Vector3,
        THREE.Vector3,
        THREE.Vector3,
        THREE.Vector3,
      ];
    const back = new THREE.Mesh(
      quad(...corners(-0.1, 1.05)).translate(0, -0.012, 0),
      new THREE.MeshStandardMaterial({ color: 0x9a9c9c, roughness: 0.7, side: THREE.DoubleSide }),
    );
    back.name = `Interior sill ${Seat} ${name}`;
    return [
      back,
      named(
        new THREE.Mesh(quad(...corners(0.3, 1)), new THREE.MeshBasicMaterial({ color: 0x0a0e11 })),
        `Screen · ${Seat} · ${name}`,
      ),
    ];
  });
}

/** Two triangles over the corners top left, top right, bottom right, bottom left, with v from the top. */
function quad(
  tl: THREE.Vector3,
  tr: THREE.Vector3,
  br: THREE.Vector3,
  bl: THREE.Vector3,
): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry().setFromPoints([tl, tr, br, bl]);
  geometry.setAttribute("uv", new THREE.Float32BufferAttribute([0, 0, 1, 0, 1, 1, 0, 1], 2));
  geometry.setIndex([0, 3, 2, 0, 2, 1]);
  geometry.computeVertexNormals();
  return geometry;
}

/** Takes out the old cab's named parts and whatever stands where the bands go. */
function clearOldCab(scene: THREE.Object3D): void {
  const gone: THREE.Object3D[] = [];
  scene.traverse((obj) => {
    const name = String(obj.userData.name ?? obj.name);
    if (/^(Control|Screen|Trim) · /.test(name)) gone.push(obj);
    else if (name.startsWith("Interior · ") && obj instanceof THREE.Mesh) dropDash(obj);
  });
  for (const obj of gone) obj.removeFromParent();
}

/** Drops an interior mesh's triangles in the box where the old dash stood. */
function dropDash(mesh: THREE.Mesh): void {
  const geometry = (mesh.geometry = mesh.geometry.clone() as THREE.BufferGeometry);
  const position = geometry.getAttribute("position");
  const index = geometry.index;
  if (!index) return;
  const kept: number[] = [];
  const middle = new THREE.Vector3();
  const corner = new THREE.Vector3();
  for (let i = 0; i < index.count; i += 3) {
    middle.set(0, 0, 0);
    for (let k = 0; k < 3; k++) {
      middle.add(
        corner.fromBufferAttribute(position, index.getX(i + k)).applyMatrix4(mesh.matrixWorld),
      );
    }
    middle.divideScalar(3);
    const [u, w, d] = [middle.x - X0, middle.y - DECK, -middle.z - SEAT_Y];
    const dash = Math.abs(u) < 1.75 && d > 0.3 && d < 2.4 && w > 0.25 && w < 1.05;
    if (!dash) kept.push(index.getX(i), index.getX(i + 1), index.getX(i + 2));
  }
  geometry.setIndex(kept);
}

/** Names `obj` as GLTFLoader does: the model's name in `userData`, and one without spaces on the object. */
function named<T extends THREE.Object3D>(obj: T, name: string): T {
  obj.userData.name = name;
  obj.name = THREE.PropertyBinding.sanitizeNodeName(name);
  return obj;
}
