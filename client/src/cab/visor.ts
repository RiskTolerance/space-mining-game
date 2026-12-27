import * as THREE from "three";

import { INK, Ink } from "./ink";
import type { KerfStretch, Readout, Readouts, Tone } from "./readouts";
import { LINED_UP } from "./readouts";
import {
  type Box,
  CRAZE_TEXT,
  KERF_HALF,
  KERF_TEXT,
  NUMBERS,
  SCALE,
  SCALE_TEXT,
  VISOR_HALF,
  visorScale,
  warningRise,
  WARNINGS,
} from "./visor-layout";

/** Seconds the numbers take to make way for a screen, and to come back. */
const FADE = 0.12;
/** The dark a readout stands on where its own dark edge isn't enough. */
const BACKING = "rgb(8 11 14 / 0.82)";
/** Room between the warnings and the edge of the view, while they keep to it. */
const EDGE = 8;
/** Metres from the middle of the docking scale to its end. */
const SCALE_REACH = 6;

const TONES: Record<Tone, string> = {
  ink: INK.ink,
  dim: INK.dim,
  accent: INK.accent,
  nominal: INK.nominal,
  caution: INK.caution,
};

/**
 * The readouts on the windscreen, as light on the glass round the player's
 * own crosshair. The cab's camera carries them, so they stay round the line
 * of sight wherever the player looks. They're one small canvas, a pixel to a
 * pixel of the view, drawn again only when a readout changes.
 */
export class Visor {
  /** Goes in the cab's scene; its place there doesn't matter. */
  readonly object: THREE.Mesh;

  private readonly canvas = document.createElement("canvas");
  private readonly ctx = this.canvas.getContext("2d")!;
  private readonly texture: THREE.CanvasTexture;
  private readonly material: THREE.ShaderMaterial;
  private shown = "";
  /** How far the canvas goes up while a cab part is looked at, and while a screen fills the view. */
  private rise = 0;
  private toTop = 0;
  private upClose = false;
  private readonly size = new THREE.Vector2();

  constructor() {
    this.texture = new THREE.CanvasTexture(this.canvas);
    this.texture.premultiplyAlpha = true;
    this.texture.generateMipmaps = false;
    this.texture.minFilter = this.texture.magFilter = THREE.LinearFilter;
    this.material = new THREE.ShaderMaterial({
      uniforms: {
        uReadouts: { value: this.texture },
        // The canvas's size as a share of the view's.
        uSize: { value: new THREE.Vector2() },
        // How far up from the crosshair the canvas sits, as a share of half the view's height.
        uUp: { value: 0 },
        // How much of the numbers shows; the warnings above uWarnings always do.
        uNumbers: { value: 1 },
        uWarnings: { value: 0.5 + (0.5 * (KERF_HALF + 12)) / VISOR_HALF },
      },
      vertexShader: /* glsl */ `
        uniform vec2 uSize;
        uniform float uUp;
        varying vec2 vUv;
        void main() {
          vUv = uv;
          gl_Position = vec4(position.xy * uSize + vec2(0.0, uUp), 0.0, 1.0);
        }
      `,
      // The canvas holds finished screen colours, so nothing converts them.
      fragmentShader: /* glsl */ `
        uniform sampler2D uReadouts;
        uniform float uNumbers;
        uniform float uWarnings;
        varying vec2 vUv;
        void main() {
          gl_FragColor = texture2D(uReadouts, vUv) * (vUv.y > uWarnings ? 1.0 : uNumbers);
        }
      `,
      transparent: true,
      blending: THREE.CustomBlending,
      blendSrc: THREE.OneFactor,
      blendDst: THREE.OneMinusSrcAlphaFactor,
      depthTest: false,
      depthWrite: false,
      toneMapped: false,
    });
    this.object = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), this.material);
    this.object.frustumCulled = false;
    this.object.renderOrder = 1000; // over the whole cab, its glass included
    this.object.visible = false;
  }

  /**
   * Shows `readouts`, or nothing. `view` is the picture's size in device
   * pixels, and `fov` its vertical field of view in degrees. With `upClose`, a
   * screen fills the view, and the warnings keep to its top edge. `overCab`
   * says which readouts have a cab part behind them. Returns whether the
   * canvas was drawn again.
   */
  show(
    readouts: Readouts | null,
    view: { width: number; height: number },
    fov: number,
    upClose: boolean,
    overCab: Behind,
  ): boolean {
    this.object.visible = readouts !== null && !isBlank(readouts);
    if (!readouts || !this.object.visible) return false;
    const scale = visorScale(view.height, fov);
    // An even number of pixels, so the canvas's pixels fall on the view's.
    const side = 2 * Math.round(VISOR_HALF * scale);
    this.material.uniforms.uSize!.value.set(side / view.width, side / view.height);
    const top = view.height / 2 + (WARNINGS.at(-1)!.y - EDGE) * scale;
    this.toTop = (2 * top) / view.height;
    this.rise = (2 * warningRise(view.height, fov) * scale) / view.height;
    this.upClose = upClose;
    const key = JSON.stringify([side, readouts, overCab]);
    if (key === this.shown) return false;
    this.shown = key;
    if (side !== this.size.x) {
      this.canvas.width = this.canvas.height = side;
      this.size.setScalar(side);
      this.texture.dispose(); // its storage has a fixed size
    }
    draw(
      new Ink(this.ctx, 2 * VISOR_HALF, 2 * VISOR_HALF, side / (2 * VISOR_HALF)),
      readouts,
      overCab,
    );
    this.texture.needsUpdate = true;
    return true;
  }

  /** Once a frame: the numbers make way while the player looks `onCab` rather than out. */
  update(dt: number, onCab: boolean): void {
    const numbers = this.material.uniforms.uNumbers!;
    const step = dt / FADE;
    numbers.value = THREE.MathUtils.clamp(numbers.value + (onCab ? -step : step), 0, 1);
    this.material.uniforms.uUp!.value = this.upClose ? this.toTop : this.rise * (1 - numbers.value);
  }
}

function isBlank({ left, right, alignment, kerf, craze, warnings }: Readouts): boolean {
  return !left && !right && !alignment && !kerf && !craze && warnings.length === 0;
}

/** Which readouts cross a part of the cab, whose own lettering would run into theirs. */
export type Behind = Record<"left" | "right" | "under", boolean>;
/** Where each of them is, for finding out: the middle of its box. */
export const MIDDLES: Record<keyof Behind, [number, number]> = {
  left: middleOf(NUMBERS.left),
  right: middleOf(NUMBERS.right),
  under: middleOf(SCALE_TEXT),
};

function middleOf({ x, y, width, height }: Box): [number, number] {
  return [x + width / 2, y + height / 2];
}

/** Draws every readout; `ink` spans the canvas, with the crosshair in its middle. */
export function draw(ink: Ink, readouts: Readouts, overCab: Behind): void {
  ink.clear();
  ink.ctx.save();
  ink.ctx.translate(VISOR_HALF, VISOR_HALF);
  if (readouts.left && overCab.left) back(ink, NUMBERS.left);
  if (readouts.right && overCab.right) back(ink, NUMBERS.right);
  if (readouts.alignment && overCab.under) {
    back(ink, { ...SCALE_TEXT, y: SCALE.y, height: SCALE_TEXT.y + SCALE_TEXT.height - SCALE.y });
  }
  if (readouts.craze && overCab.under) back(ink, CRAZE_TEXT);
  ink.halo = 2;
  if (readouts.left) number(ink, readouts.left, NUMBERS.left, "right");
  if (readouts.right) number(ink, readouts.right, NUMBERS.right, "left");
  if (readouts.alignment) scale(ink, readouts.alignment);
  if (readouts.kerf) kerf(ink, readouts.kerf);
  if (readouts.craze) craze(ink, readouts.craze);
  readouts.warnings.forEach((warning, i) => {
    const last = i === readouts.warnings.length - 1;
    const more = last && readouts.more > 0 ? ` +${readouts.more}` : "";
    warn(ink, WARNINGS[i]!, warning.level === "warning", warning.text + more);
  });
  ink.ctx.restore();
}

function back(ink: Ink, { x, y, width, height }: Box): void {
  ink.solid(Ink.cut(x - 6, y - 5, width + 12, height + 10, 6), BACKING);
}

function number(ink: Ink, r: Readout, box: Box, align: "left" | "right"): void {
  const x = align === "left" ? box.x : box.x + box.width;
  const tone = TONES[r.tone];
  ink.text(r.label, x, box.y + 11, { cap: 10, align, maxWidth: box.width });
  ink.number(r.value, r.unit, x, box.y + 43, { cap: 20, align, maxWidth: box.width });
  const caution = r.tone === "caution" && r.foot !== "";
  const room = box.width - (caution ? 13 : 0);
  const foot = { cap: 10, color: tone, align, maxWidth: room } as const;
  const inward = align === "left" ? x + (caution ? 13 : 0) : x;
  const width = ink.text(r.foot, inward, box.y + 65, foot);
  if (caution) ink.diamond(align === "left" ? x + 5 : x - width - 8, box.y + 60, 4.5, tone);
}

/** The docking scale and its words: the pointer is where the way in lies, sideways, from the crosshair. */
function scale(ink: Ink, { off, lined, text }: NonNullable<Readouts["alignment"]>): void {
  const color = lined ? INK.nominal : INK.ink;
  if (off) {
    const half = SCALE.width / 2;
    for (let i = -3; i <= 3; i++) {
      const x = (i / 3) * half;
      ink.line([x, SCALE.y, x, SCALE.y + (i === 0 ? 11 : 6)], INK.ink, 1.5);
    }
    const x = Math.min(Math.max(off.right / SCALE_REACH, -1), 1) * half;
    const y = SCALE.y + 13;
    ink.solid(
      [x, y, x + 6, y + 9, x - 6, y + 9],
      Math.abs(off.right) <= LINED_UP ? INK.nominal : INK.accent,
    );
  }
  ink.text(text, 0, SCALE_TEXT.y + SCALE_TEXT.height, {
    cap: 11,
    color,
    align: "center",
    font: "title",
    spacing: 0.6,
    maxWidth: SCALE_TEXT.width,
  });
}

/** The cut line as a square round the crosshair, clockwise from its top left corner. */
function kerf(ink: Ink, { stretches, at, text }: NonNullable<Readouts["kerf"]>): void {
  for (const stretch of stretches) {
    const cutTo = Math.min(Math.max(at, stretch.from), stretch.to);
    if (stretch.state === "left") {
      const left = square(cutTo, stretch.to);
      ink.line(left, stretch.kind === "vein" ? "#b39a74" : INK.ink, 2, DASHES[stretch.kind]);
      if (cutTo > stretch.from) ink.line(square(stretch.from, cutTo), INK.accent, 3);
    } else {
      ink.line(
        square(stretch.from, stretch.to),
        stretch.state === "glazed" ? INK.caution : INK.accent,
        3,
      );
    }
    if (stretch.pocket && stretch.to > at) {
      const [x, y] = onSquare((Math.max(stretch.from, at) + stretch.to) / 2);
      ink.diamond(x, y, 4, INK.caution);
    }
  }
  const [x, y] = onSquare(at);
  ink.fill(x - 5, y - 5, 10, 10, ink.haloColor);
  ink.fill(x - 3, y - 3, 6, 6, INK.ink);
  ink.text(text, 0, KERF_TEXT.y + 12, { cap: 11, align: "center", maxWidth: KERF_TEXT.width });
}

/** What an ice face gives the drones, in one line under the crosshair. */
function craze(ink: Ink, { text, tone }: NonNullable<Readouts["craze"]>): void {
  ink.text(text, 0, CRAZE_TEXT.y + CRAZE_TEXT.height, {
    cap: CRAZE_TEXT.height,
    color: TONES[tone],
    align: "center",
    font: "title",
    spacing: 0.8,
    maxWidth: CRAZE_TEXT.width,
  });
}

/** Stone and veins dash long, cracks short. */
const DASHES: Record<KerfStretch["kind"], readonly number[]> = {
  stone: [7, 4],
  vein: [7, 2],
  crack: [2, 4],
};

function warn(ink: Ink, box: Box, now: boolean, text: string): void {
  const style = { cap: 13, font: "title", spacing: 0.7 } as const;
  const room = box.width - 30;
  const width = Math.min(ink.measure(text, style.cap, style.font, style.spacing), room);
  const [x, w] = [-(width + 30) / 2, width + 30];
  const outline = Ink.cut(x, box.y + 1, w, box.height - 2, 4);
  const color = now ? "#ffffff" : INK.caution;
  const halo = ink.halo;
  ink.solid(outline, now ? INK.warning : BACKING);
  ink.halo = 0;
  if (!now) ink.shape(outline, INK.caution, 1.5);
  const middle = box.y + box.height / 2;
  ink.diamond(x + 12, middle, 4.5, color);
  ink.text(text, x + 22, middle + 6.5, { ...style, color, maxWidth: room });
  ink.halo = halo;
}

/** The point a share of the way round the square. */
function onSquare(share: number): [number, number] {
  const along = Math.min(Math.max(share, 0), 1) * 4;
  const side = Math.min(Math.floor(along), 3);
  const t = (along - side) * 2 * KERF_HALF - KERF_HALF;
  const h = KERF_HALF;
  return (
    [
      [t, -h],
      [h, t],
      [-t, h],
      [-h, -t],
    ] as [number, number][]
  )[side]!;
}

/** The line round the square between two shares, through its corners. */
function square(from: number, to: number): number[] {
  const points = [...onSquare(from)];
  for (let corner = 1; corner < 4; corner++) {
    if (corner / 4 > from && corner / 4 < to) points.push(...onSquare(corner / 4));
  }
  points.push(...onSquare(to));
  return points;
}
