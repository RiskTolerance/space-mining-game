import * as THREE from "three";

import type { Seat } from "../net/protocol/Seat";
import type { CabParts } from "../render/cab-parts";
import { screenPlane } from "../render/screen-plane";
import { FEEDS, type FeedName } from "./feeds";
import { INK, Ink, WEIGHT } from "./ink";
import { canvasTexture } from "./screens";

/** The lettering over the picture is laid out this many units wide, at `SCALE` pixels to a unit. */
const WIDTH = 660;
const SCALE = 1.25;

/**
 * The Camera screens over both seats' glass: one picture, which `target`
 * holds, and the camera's name lettered over the picture.
 */
export class CameraScreen {
  /** Where the picture is drawn, in linear light like the world itself. */
  readonly target = new THREE.WebGLRenderTarget(1, 1, {
    type: THREE.HalfFloatType,
    generateMipmaps: false,
  });
  /** Width ÷ height of the screen's face. */
  aspect = 2.24;

  /** Tone-mapped like the cab round it, so the picture matches the view through the glass. */
  private readonly picture = new THREE.MeshBasicMaterial({ color: 0x000000 });
  private readonly canvas = document.createElement("canvas");
  private readonly letters = canvasTexture(this.canvas);
  private readonly lettering = new THREE.MeshBasicMaterial({
    map: this.letters,
    transparent: true,
    toneMapped: false,
    polygonOffset: true,
    polygonOffsetFactor: -1,
    polygonOffsetUnits: -1,
  });
  /** Each seat's screen: where the screen is, how wide it is and how far from the seat's eye, m. */
  private faces: { name: string; sphere: THREE.Sphere; width: number; range: number }[] = [];
  private shown = "";

  constructor() {
    // A drawn picture has its first row at the foot, and the face counts from the top.
    this.target.texture.repeat.y = -1;
    this.target.texture.offset.y = 1;
  }

  setModel(parts: CabParts, eyes: Record<Seat, THREE.Vector3>): void {
    this.faces = [];
    for (const [name, eye] of [
      ["Screen · Pilot · Camera", eyes.pilot],
      ["Screen · Cutter · Camera", eyes.cutter],
    ] as const) {
      const meshes = parts.get(name) ?? [];
      const plane = screenPlane(meshes, eye);
      if (!plane) continue;
      this.aspect = plane.width / plane.height;
      const reach = Math.hypot(plane.width, plane.height) / 2;
      this.faces.push({
        name,
        sphere: new THREE.Sphere(plane.center.clone(), reach),
        width: plane.width,
        range: plane.center.distanceTo(eye),
      });
      for (const mesh of meshes) {
        mesh.material = this.picture;
        mesh.castShadow = mesh.receiveShadow = false;
        const over = new THREE.Mesh(mesh.geometry, this.lettering);
        over.renderOrder = 1;
        mesh.add(over);
      }
    }
  }

  /** Whether `frustum` holds any part of a Camera screen. */
  inView(frustum: THREE.Frustum): boolean {
    return this.faces.some(({ sphere }) => frustum.intersectsSphere(sphere));
  }

  /**
   * Sizes the picture to the pixels its screen covers in a view with `focal`
   * pixels to a unit of slope, and lights the screen. `focused` is the screen
   * the view is on and how close, m.
   */
  prepare(focal: number, focused: { name: string; distance: number } | null): void {
    const close = this.faces.find(({ name }) => name === focused?.name);
    const face = close ?? this.faces[0];
    if (!face) return;
    const slope = face.width / (close ? focused!.distance : face.range);
    const width = Math.min(Math.ceil((slope * focal * 1.1) / 16) * 16, 1024);
    const height = Math.round(width / this.aspect);
    if (this.target.width !== width) this.target.setSize(width, height);
    if (this.picture.map) return;
    this.picture.map = this.target.texture;
    this.picture.color.set(0xffffff);
    this.picture.needsUpdate = true;
  }

  /** Letters the camera's name over the picture. Returns whether the canvas was drawn again. */
  label(feed: FeedName, byHand: boolean): boolean {
    const key = `${feed} ${byHand}`;
    if (key === this.shown) return false;
    this.shown = key;
    const [width, height] = [WIDTH, WIDTH / this.aspect];
    this.canvas.width = Math.round(width * SCALE);
    this.canvas.height = Math.round(height * SCALE);
    this.letters.dispose();
    const ink = new Ink(this.canvas.getContext("2d")!, width, height, SCALE);
    ink.clear();
    ink.halo = 2.5;
    ink.text(FEEDS[feed].title, 20, height - 18, { cap: 16, font: "title", spacing: 1.4 });
    if (byHand) {
      ink.text("PICKED BY HAND", width - 20, height - 18, {
        cap: 14,
        font: "title",
        spacing: 1.2,
        align: "right",
        color: INK.accent,
      });
    }
    const [x, y, arm] = [width / 2, height / 2, 16];
    if (feed === "CamDock" || feed === "CamHead" || feed === "CamDeck") {
      for (const side of [-1, 1]) {
        ink.line([x + side * 8, y, x + side * (8 + arm), y], INK.ink, WEIGHT.thin);
        ink.line([x, y + side * 8, x, y + side * (8 + arm)], INK.ink, WEIGHT.thin);
      }
    }
    this.letters.needsUpdate = true;
    return true;
  }
}
