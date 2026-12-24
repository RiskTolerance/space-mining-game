import * as THREE from "three";

import type { Seat } from "../net/protocol/Seat";
import type { CabParts } from "../render/cab-parts";
import { type ScreenPlane, screenPlane } from "../render/screen-plane";
import type { CabData } from "./cab-data";
import { type Drawing, INK, Ink, Sketch } from "./ink";
import { drawLights } from "./pages/lights";
import { drawMain } from "./pages/main";
import { drawRepair, REPAIR_PAGES } from "./pages/repair";
import { drawBeam, drawHoldOrCrew, drawCuttersRight, drawTanks } from "./pages/sides";
import { softkeyName } from "./softkeys";

/** A screen is looked over for changes this often, ms; the other seat's, less often. */
const REFRESH = 100;
const REFRESH_FAR = 400;
/** Canvas pixels to a pixel of the view: enough that letters stay sharp at a slant. */
const OVERSAMPLE = 1.7;
/** Screens looked over in one frame at most. At most one of them is drawn. */
const LOOKED_OVER = 3;

type Draw = (d: Drawing, data: CabData) => void;

/**
 * What goes on a screen, laid out on a page `width` units wide: millimetres on
 * the face the page was designed for. The page is scaled to the face the
 * model has, and is as tall as that face's shape makes it.
 */
interface Page {
  width: number;
  draw: Draw;
}

/** The widths the pages are designed for. */
const WIDTH = { main: 660, side: 400, repair: 276 } as const;

/** One of the cab's screens: its canvas, and the page that goes on the canvas. */
interface CabScreen {
  name: string;
  page: Page;
  seat: Seat;
  /** The page's height, and the face's millimetres to a unit of the page. */
  height: number;
  unit: number;
  /** Where the face is, ship-local, and how far from its own seat's eye, m. */
  sphere: THREE.Sphere;
  range: number;
  ctx: CanvasRenderingContext2D;
  texture: THREE.CanvasTexture;
  material: THREE.MeshBasicMaterial;
  /** Canvas pixels to a unit of the page; 0 until the screen is first drawn. */
  scale: number;
  shown: string;
  checkedAt: number;
}

/**
 * Draws the cab's screens. Each is a canvas on the screen's face, drawn again
 * only when what it shows changes, at most `1000 / REFRESH` times a second,
 * and at most one canvas goes to the GPU in a frame.
 */
export class CabScreens {
  private screens: CabScreen[] = [];
  private readonly frustum = new THREE.Frustum();
  private readonly matrix = new THREE.Matrix4();

  /** Puts a canvas on every screen of `parts` that has a page. */
  setModel(parts: CabParts, eyes: Record<Seat, THREE.Vector3>): void {
    for (const { texture, material } of this.screens) {
      texture.dispose();
      material.dispose();
    }
    this.screens = [];
    for (const seat of ["pilot", "cutter"] as const) {
      const eye = eyes[seat];
      const planeOf = (name: string) => screenPlane(parts.get(name) ?? [], eye);
      for (const [name, page] of pagesOf(seat, planeOf)) {
        const plane = planeOf(name);
        if (!plane) continue;
        const screen = makeScreen(name, seat, page, plane, eye);
        for (const mesh of parts.get(name)!) {
          mesh.material = screen.material;
          mesh.castShadow = mesh.receiveShadow = false;
        }
        this.screens.push(screen);
      }
    }
  }

  /**
   * Looks over the screens that `camera` sees and draws at most one of them.
   * `focal` is the view's pixels to a unit of slope, and `focused` the screen
   * the camera is on and how close, m, for a canvas as fine as that needs. Returns whether a canvas was drawn.
   */
  update(
    data: CabData,
    camera: THREE.PerspectiveCamera,
    focal: number,
    focused: { name: string; distance: number } | null,
    now: number,
  ): boolean {
    this.matrix.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
    this.frustum.setFromProjectionMatrix(this.matrix);
    const due = this.screens
      .filter(
        ({ seat, checkedAt, sphere }) =>
          now - checkedAt >= (seat === data.seat ? REFRESH : REFRESH_FAR) &&
          this.frustum.intersectsSphere(sphere),
      )
      .sort((a, b) => a.checkedAt - b.checkedAt)
      .slice(0, LOOKED_OVER);
    for (const screen of due) {
      screen.checkedAt = now;
      const range = screen.name === focused?.name ? focused.distance : screen.range;
      if (this.draw(screen, data, scaleFor(focal, range, screen.unit))) return true;
    }
    return false;
  }

  private draw(screen: CabScreen, data: CabData, scale: number): boolean {
    const { width } = screen.page;
    const sketch = new Sketch(width, screen.height);
    screen.page.draw(sketch, data);
    const { key } = sketch;
    if (key === screen.shown && scale === screen.scale) return false;
    const { ctx, texture } = screen;
    if (scale !== screen.scale) {
      ctx.canvas.width = Math.round(width * scale);
      ctx.canvas.height = Math.round(screen.height * scale);
      texture.dispose(); // its storage has a fixed size
      screen.scale = scale;
    }
    screen.shown = key;
    const ink = new Ink(ctx, width, screen.height, scale);
    ink.clear(INK.ground);
    sketch.drawOn(ink);
    texture.needsUpdate = true;
    return true;
  }
}

/**
 * Canvas pixels to a page's unit of `unit` mm on a face `range` metres off, in
 * steps so a resize seldom changes the canvas.
 */
function scaleFor(focal: number, range: number, unit: number): number {
  const fine = (OVERSAMPLE * focal * unit) / (range * 1000);
  return THREE.MathUtils.clamp(Math.ceil(fine * 5) / 5, 0.8, 5);
}

function pagesOf(seat: Seat, planeOf: (name: string) => ScreenPlane | null): [string, Page][] {
  const side = seat === "pilot" ? "Pilot" : "Cutter";
  const main = planeOf(`Screen · ${side} · Main`);
  // Where each softkey stands along Main's page: the labels go right over the keys.
  const keys = [0, 1, 2, 3].map((i) => {
    const key = planeOf(softkeyName(seat, i));
    if (!main || !key) return ((i + 0.5) / 4) * WIDTH.main;
    const along = key.center.clone().sub(main.center).dot(main.right);
    return (0.5 + along / main.width) * WIDTH.main;
  });
  const page = (width: number, draw: Draw): Page => ({ width, draw });
  const repair = Object.entries(REPAIR_PAGES)
    .filter(([name]) => name.includes(` ${side} `))
    .map(([name, panel]): [string, Page] => [
      name,
      page(WIDTH.repair, (d, data) => drawRepair(d, panel, data)),
    ]);
  return [
    [`Screen · ${side} · Main`, page(WIDTH.main, (d, data) => drawMain(d, data, seat, keys))],
    [`Screen · ${side} · Left`, page(WIDTH.side, seat === "pilot" ? drawTanks : drawBeam)],
    [
      `Screen · ${side} · Right`,
      page(WIDTH.side, seat === "pilot" ? drawHoldOrCrew : drawCuttersRight),
    ],
    [`Screen · ${side} · Lights`, page(WIDTH.main, drawLights)],
    ...repair,
  ];
}

function makeScreen(
  name: string,
  seat: Seat,
  page: Page,
  plane: ScreenPlane,
  eye: THREE.Vector3,
): CabScreen {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 1;
  const texture = canvasTexture(canvas);
  return {
    name,
    page,
    seat,
    height: (page.width * plane.height) / plane.width,
    unit: (plane.width * 1000) / page.width,
    sphere: new THREE.Sphere(plane.center.clone(), Math.hypot(plane.width, plane.height) / 2),
    range: plane.center.distanceTo(eye),
    ctx: canvas.getContext("2d", { alpha: false })!,
    texture,
    material: new THREE.MeshBasicMaterial({ map: texture, toneMapped: false }),
    scale: 0,
    shown: "",
    checkedAt: -Infinity,
  };
}

/** A texture for a screen's face, whose texture coordinates count down from the top. */
export function canvasTexture(canvas: HTMLCanvasElement): THREE.CanvasTexture {
  const texture = new THREE.CanvasTexture(canvas);
  texture.flipY = false;
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 4;
  return texture;
}
