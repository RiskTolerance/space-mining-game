import * as THREE from "three";

/** Triangles within about 25° of each other belong to one face: a slightly curved screen is still one. */
const SAME_FACE = 0.9;
/**
 * A focused screen fills this much of the view's height, which leaves room for
 * its title plate, or of its width if that's the tighter fit.
 */
const FILL_HEIGHT = 0.76;
const FILL_WIDTH = 0.9;

/**
 * The flat rectangle a screen fills, in the tug's frame, m. `right`, `up` and
 * `normal` are unit vectors, and `normal` points out of the screen at the viewer.
 */
export interface ScreenPlane {
  center: THREE.Vector3;
  right: THREE.Vector3;
  up: THREE.Vector3;
  normal: THREE.Vector3;
  width: number;
  height: number;
}

/** A rectangle over the 3D view, in CSS pixels from its top left corner. */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Where a screen is over the view from the seat, and whether it hangs over the seat's eye. */
export interface ScreenOver {
  rect: Rect;
  overhead: boolean;
}

interface Face {
  /** Sum of the triangles' normals, each as long as twice its area. */
  normal: THREE.Vector3;
  corners: THREE.Vector3[];
}

/**
 * Measures the screen that `meshes` make up: its largest face turned toward
 * `eye`, so a screen with sides and a back works too. The model's vertices
 * are baked in the tug's frame, with no axes of the screen's own, so the
 * screen's bottom edge is taken to be level: one laid flat has its top edge
 * forward, and one rolled in its plane gets a rectangle round it. Null if
 * the meshes have no area.
 */
export function screenPlane(meshes: readonly THREE.Mesh[], eye: THREE.Vector3): ScreenPlane | null {
  const faces: Face[] = [];
  for (const mesh of meshes) {
    const position = mesh.geometry.getAttribute("position");
    const index = mesh.geometry.index;
    const count = index ? index.count : position.count;
    const corner = (i: number) =>
      new THREE.Vector3()
        .fromBufferAttribute(position, index ? index.getX(i) : i)
        .applyMatrix4(mesh.matrixWorld);
    for (let i = 0; i + 2 < count; i += 3) {
      const corners = [corner(i), corner(i + 1), corner(i + 2)] as const;
      const [a, b, c] = corners;
      const normal = b.clone().sub(a).cross(c.clone().sub(a));
      if (normal.lengthSq() < 1e-16) continue;
      if (normal.dot(eye.clone().sub(a)) <= 0) continue; // turned away
      const face = faces.find(
        (f) => f.normal.dot(normal) > SAME_FACE * f.normal.length() * normal.length(),
      );
      if (face) {
        face.normal.add(normal);
        face.corners.push(...corners);
      } else {
        faces.push({ normal, corners: [...corners] });
      }
    }
  }
  if (faces.length === 0) return null;
  const { normal, corners } = faces.reduce((best, face) =>
    face.normal.lengthSq() > best.normal.lengthSq() ? face : best,
  );
  normal.normalize();
  const level = Math.abs(normal.y) > 0.98 ? FORWARD : UP;
  const right = level.clone().cross(normal).normalize();
  const up = normal.clone().cross(right);

  const min = new THREE.Vector3(Infinity, Infinity, Infinity);
  const max = min.clone().negate();
  const across = new THREE.Vector3();
  for (const p of corners) {
    across.set(p.dot(right), p.dot(up), p.dot(normal));
    min.min(across);
    max.max(across);
  }
  const mid = min.clone().add(max).multiplyScalar(0.5);
  return {
    center: new THREE.Vector3()
      .addScaledVector(right, mid.x)
      .addScaledVector(up, mid.y)
      .addScaledVector(normal, mid.z),
    right,
    up,
    normal,
    width: max.x - min.x,
    height: max.y - min.y,
  };
}

/**
 * `plane` grown to take in `meshes`, such as the switches round a screen, with
 * `margin` metres round each for its travel and lettering, and moved out to
 * the nearest of them, so a camera square on it has all of them in the picture.
 */
export function planeRound(
  plane: ScreenPlane,
  meshes: readonly THREE.Mesh[],
  margin: number,
): ScreenPlane {
  const { right, up, normal, width, height } = plane;
  const box = new THREE.Box3(
    new THREE.Vector3(-width / 2, -height / 2, 0),
    new THREE.Vector3(width / 2, height / 2, 0),
  );
  const p = new THREE.Vector3();
  for (const mesh of meshes) {
    const position = mesh.geometry.getAttribute("position");
    for (let i = 0; i < position.count; i++) {
      p.fromBufferAttribute(position, i).applyMatrix4(mesh.matrixWorld).sub(plane.center);
      p.set(p.dot(right), p.dot(up), p.dot(normal));
      box.expandByPoint(p.set(p.x - margin, p.y - margin, p.z));
      box.expandByPoint(p.set(p.x + 2 * margin, p.y + 2 * margin, p.z));
    }
  }
  const middle = box.getCenter(new THREE.Vector3());
  return {
    center: plane.center
      .clone()
      .addScaledVector(right, middle.x)
      .addScaledVector(up, middle.y)
      .addScaledVector(normal, box.max.z),
    right,
    up,
    normal,
    width: box.max.x - box.min.x,
    height: box.max.y - box.min.y,
  };
}

/** How far `point` is from the rectangle `plane` fills, m. */
export function distanceTo(plane: ScreenPlane, point: THREE.Vector3): number {
  const p = point.clone().sub(plane.center);
  const over = (along: THREE.Vector3, size: number) =>
    Math.max(Math.abs(p.dot(along)) - size / 2, 0);
  return Math.hypot(
    over(plane.right, plane.width),
    over(plane.up, plane.height),
    p.dot(plane.normal),
  );
}

/**
 * Where a camera with a vertical field of view of `fov` degrees sees `plane`
 * square on, filling most of the view: written to `position` and `quaternion`.
 */
export function squareOn(
  plane: ScreenPlane,
  fov: number,
  aspect: number,
  position: THREE.Vector3,
  quaternion: THREE.Quaternion,
): void {
  position.copy(plane.center).addScaledVector(plane.normal, distanceToFill(plane, fov, aspect));
  quaternion.setFromRotationMatrix(_basis.makeBasis(plane.right, plane.up, plane.normal));
}

/** How far off a camera like `squareOn`'s is from `plane`, m. */
export function distanceToFill(plane: ScreenPlane, fov: number, aspect: number): number {
  const halfHeight = Math.tan(THREE.MathUtils.degToRad(fov) / 2); // at 1 m
  return Math.max(
    plane.height / (2 * halfHeight * FILL_HEIGHT),
    plane.width / (2 * halfHeight * aspect * FILL_WIDTH),
  );
}

/**
 * The rectangle round `plane` as `camera` sees it (exactly the screen, when
 * square on), in a view of `width` × `height` CSS pixels. Null while part of
 * the screen is behind the camera. `camera`'s matrices must be current.
 */
export function rectOnView(
  plane: ScreenPlane,
  camera: THREE.PerspectiveCamera,
  width: number,
  height: number,
): Rect | null {
  let [left, right, bottom, top] = [Infinity, -Infinity, Infinity, -Infinity];
  for (const [x, y] of CORNERS) {
    _corner
      .copy(plane.center)
      .addScaledVector(plane.right, x * plane.width)
      .addScaledVector(plane.up, y * plane.height)
      .applyMatrix4(camera.matrixWorldInverse);
    if (_corner.z >= -camera.near) return null;
    _corner.applyMatrix4(camera.projectionMatrix);
    left = Math.min(left, _corner.x);
    right = Math.max(right, _corner.x);
    bottom = Math.min(bottom, _corner.y);
    top = Math.max(top, _corner.y);
  }
  return {
    x: (left * 0.5 + 0.5) * width,
    y: (-top * 0.5 + 0.5) * height,
    width: ((right - left) / 2) * width,
    height: ((top - bottom) / 2) * height,
  };
}

/** The line on top of a cab screen takes up this much of the screen's height. */
const TOP_LINE = 0.17;

/** Whether the line on top of the screen at `rect` is in a view of `width` × `height` CSS pixels, end to end. */
export function topLineInView(rect: Rect, width: number, height: number): boolean {
  return (
    rect.x >= 0 &&
    rect.x + rect.width <= width &&
    rect.y >= 0 &&
    rect.y + rect.height * TOP_LINE <= height
  );
}

const UP = new THREE.Vector3(0, 1, 0);
const FORWARD = new THREE.Vector3(0, 0, -1);
const CORNERS = [
  [-0.5, -0.5],
  [0.5, -0.5],
  [0.5, 0.5],
  [-0.5, 0.5],
] as const;
const _basis = new THREE.Matrix4();
const _corner = new THREE.Vector3();
