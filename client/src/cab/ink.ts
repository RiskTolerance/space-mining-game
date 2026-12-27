/**
 * The drawing library for everything the cab shows: its screens (cab/pages)
 * and the windscreen's readouts (cab/visor.ts). It keeps to the visual
 * identity (docs/design/visual-identity.md): the identity's typefaces,
 * colours and four line weights, square shapes with corners cut at 45°.
 */

/** The identity's colours for screens. */
export const INK = {
  ground: "#080b0e",
  panel: "#0e1419",
  ink: "#e3edf1",
  dim: "#9aabb5",
  faint: "#71848f",
  line: "#5b6f7c",
  /** An empty bar or cell. */
  cell: "#1d262c",
  /** The part of a scale to stay in. */
  band: "#1f5a4b",
  accent: "#ff7a2e",
  nominal: "#5fe0b4",
  caution: "#ffd34d",
  warning: "#d42a36",
  crew: "#9eb0ff",
} as const;

/**
 * The typefaces, each as a CSS weight and family: `text` for words, `number`
 * for every number, `title` for titles and markings. B612's digits are all as
 * wide as B612 Mono's, so numbers hold still as they change, and its point
 * leaves no gap in 18.0.
 */
export const FONTS = {
  text: { weight: 400, family: '"B612"' },
  number: { weight: 700, family: '"B612"' },
  title: { weight: 600, family: '"Sofia Sans Extra Condensed"' },
} as const;
export type Font = keyof typeof FONTS;

/** Line weights. On a cab screen they're about millimetres: 1, 1.5, 2 and 3 pixels at 1080p. */
export const WEIGHT = { hair: 1.5, thin: 2.5, mid: 3.5, bold: 5 } as const;

/** Heights of capitals: of a number the crew flies, cuts or docks by, and of every other word. */
export interface Caps {
  number: number;
  text: number;
}

/**
 * The least heights of capitals on each kind of page, in the page's own units.
 * On Main, the side screens and the lamps, a number stands 11 pixels tall and
 * a word 7 to an eye in the seat that looks right at the screen in a 1280×720
 * window: Main is 1.5 m away at a millimetre to the unit, and a side screen
 * 1.6 m away at 0.93 mm. A repair panel is an arm's length away, and a click
 * brings its screen up close.
 */
export const LEAST = {
  main: { number: 31, text: 20 },
  side: { number: 36, text: 23 },
  repair: { number: 12, text: 12 },
} as const satisfies Record<string, Caps>;

/** What a page draws with: an `Ink`, or a `Sketch` that remembers the strokes. */
export type Drawing = Pick<
  Ink,
  | "width"
  | "height"
  | "text"
  | "number"
  | "measure"
  | "fill"
  | "line"
  | "shape"
  | "solid"
  | "circle"
  | "diamond"
  | "bar"
>;

export type Align = "left" | "center" | "right";

export interface TextStyle {
  /** Height of the capitals. */
  cap?: number;
  color?: string;
  font?: Font;
  align?: Align;
  /** Extra space between letters. */
  spacing?: number;
  /** Text or a number wider than this is drawn smaller, down to three quarters, then squeezed. */
  maxWidth?: number;
}

/** Height of a unit's capitals after a number whose digits stand `cap` tall. */
function unitCapOf(cap: number): number {
  return Math.max(cap * 0.55, Math.min(cap, 11));
}

/** Capitals' height as a share of the font size, once measured. */
const capRatios = new Map<Font, number>();

/**
 * A canvas to draw on in units of its owner's choosing, with the origin at
 * the top left, x to the right and y down. Text is placed by its baseline and
 * sized by the height of its capitals, which is what legibility is judged by.
 */
export class Ink implements Drawing {
  readonly width: number;
  readonly height: number;
  readonly ctx: CanvasRenderingContext2D;
  /**
   * Width of a dark edge drawn round every stroke and letter, for ink with no
   * background of its own. 0 draws none.
   */
  halo = 0;
  haloColor = "rgb(4 7 10 / 0.78)";

  private readonly scale: number;

  /** Draws `width` × `height` units on `ctx`'s canvas, at `scale` pixels to the unit. */
  constructor(ctx: CanvasRenderingContext2D, width: number, height: number, scale: number) {
    this.ctx = ctx;
    this.width = width;
    this.height = height;
    this.scale = scale;
  }

  /** Clears the canvas, to `color` or to nothing. */
  clear(color?: string): void {
    const { ctx } = this;
    ctx.setTransform(this.scale, 0, 0, this.scale, 0, 0);
    ctx.clearRect(0, 0, this.width, this.height);
    if (color) this.fill(0, 0, this.width, this.height, color);
  }

  /** Draws `body` with its baseline at `y`, and returns its width. */
  text(body: string, x: number, y: number, style: TextStyle = {}): number {
    const { font = "text", color = INK.ink, align = "left", spacing = 0, maxWidth } = style;
    if (body === "") return 0;
    let cap = style.cap ?? 12;
    let width = this.measure(body, cap, font, spacing);
    let squeeze = 1;
    if (maxWidth && width > maxWidth) {
      const smaller = Math.max(maxWidth / width, 0.75);
      cap *= smaller;
      width = this.measure(body, cap, font, spacing);
      squeeze = Math.min(maxWidth / width, 1);
      width *= squeeze;
    }
    const { ctx } = this;
    ctx.textAlign = "left";
    ctx.textBaseline = "alphabetic";
    const left = align === "left" ? x : align === "right" ? x - width : x - width / 2;
    ctx.save();
    ctx.translate(left, y);
    if (squeeze < 1) ctx.scale(squeeze, 1);
    if (this.halo > 0) {
      ctx.lineJoin = "round";
      ctx.lineWidth = this.halo * 2;
      ctx.strokeStyle = this.haloColor;
      ctx.strokeText(body, 0, 0);
    }
    ctx.fillStyle = color;
    ctx.fillText(body, 0, 0);
    ctx.restore();
    return width;
  }

  /** How wide `body` is with capitals `cap` tall; leaves the font set. */
  measure(body: string, cap: number, font: Font = "text", spacing = 0): number {
    const { ctx } = this;
    const { weight, family } = FONTS[font];
    let ratio = capRatios.get(font);
    if (ratio === undefined) {
      ctx.font = `${weight} 100px ${family}`;
      ratio = ctx.measureText("H").actualBoundingBoxAscent / 100 || 0.7;
      capRatios.set(font, ratio);
    }
    ctx.letterSpacing = `${spacing}px`;
    ctx.font = `${weight} ${cap / ratio}px ${family}`;
    return ctx.measureText(body).width;
  }

  /**
   * A number with its unit after it in smaller letters. `x` is the left edge,
   * or with `align` "right" the right edge. Returns the width of both.
   */
  number(value: string, unit: string, x: number, y: number, style: TextStyle = {}): number {
    const { cap = 24, color, align = "left", maxWidth = Infinity } = style;
    const unitCap = unitCapOf(cap);
    const unitWidth = unit ? this.measure(unit, unitCap) : 0;
    const full = this.measure(value, cap, "number") + (unit ? cap * 0.22 : 0) + unitWidth;
    const fit = Math.min(maxWidth / full, 1);
    const width = full * fit;
    const left = align === "left" ? x : align === "right" ? x - width : x - width / 2;
    const { ctx } = this;
    ctx.save();
    ctx.translate(left, y);
    ctx.scale(fit, Math.max(fit, 0.75));
    this.text(value, 0, 0, { cap, font: "number", color });
    if (unit) this.text(unit, full - unitWidth, 0, { cap: unitCap, color: INK.dim });
    ctx.restore();
    return width;
  }

  fill(x: number, y: number, width: number, height: number, color: string): void {
    this.ctx.fillStyle = color;
    this.ctx.fillRect(x, y, width, height);
  }

  /** Lines through `points` (x and y in turn); `dash` gives the lengths of dashes and gaps. */
  line(points: readonly number[], color: string, weight: number, dash?: readonly number[]): void {
    this.stroke(() => this.trace(points), color, weight, dash);
  }

  /** A closed outline through `points`. */
  shape(points: readonly number[], color: string, weight: number): void {
    this.stroke(
      () => {
        this.trace(points);
        this.ctx.closePath();
      },
      color,
      weight,
    );
  }

  solid(points: readonly number[], color: string): void {
    this.trace(points);
    this.ctx.closePath();
    if (this.halo > 0) this.edge(this.halo * 2);
    this.ctx.fillStyle = color;
    this.ctx.fill();
  }

  circle(x: number, y: number, radius: number, color: string, weight: number): void {
    this.stroke(
      () => {
        this.ctx.beginPath();
        this.ctx.arc(x, y, radius, 0, Math.PI * 2);
      },
      color,
      weight,
    );
  }

  /** The caution sign: a filled diamond with its middle at `x`, `y`. */
  diamond(x: number, y: number, radius: number, color: string): void {
    this.solid([x, y - radius, x + radius, y, x, y + radius, x - radius, y], color);
  }

  /** The points of a box with its corners cut at 45°. */
  static cut(x: number, y: number, width: number, height: number, cut: number): number[] {
    const [r, b] = [x + width, y + height];
    // prettier-ignore
    return [x + cut, y, r - cut, y, r, y + cut, r, b - cut, r - cut, b, x + cut, b, x, b - cut, x, y + cut];
  }

  /**
   * A bar filled to `share`, with ticks at `marks` (shares too). A fill that
   * isn't there yet still shows the empty bar.
   */
  bar(
    x: number,
    y: number,
    width: number,
    height: number,
    share: number,
    color: string,
    marks: readonly number[] = [],
  ): void {
    this.fill(x, y, width, height, INK.cell);
    this.fill(x, y, width * Math.min(Math.max(share, 0), 1), height, color);
    for (const mark of marks) {
      if (mark <= 0 || mark > 1) continue;
      this.fill(x + width * mark - 1.5, y - 3, 3, height + 6, INK.ink);
    }
  }

  private trace(points: readonly number[]): void {
    const { ctx } = this;
    ctx.beginPath();
    for (let i = 0; i < points.length; i += 2) {
      if (i === 0) ctx.moveTo(points[0]!, points[1]!);
      else ctx.lineTo(points[i]!, points[i + 1]!);
    }
  }

  private stroke(path: () => void, color: string, weight: number, dash?: readonly number[]): void {
    const { ctx } = this;
    path();
    ctx.lineJoin = "miter";
    ctx.lineCap = "butt";
    ctx.setLineDash(dash ? [...dash] : []);
    if (this.halo > 0) this.edge(weight + this.halo * 2);
    ctx.strokeStyle = color;
    ctx.lineWidth = weight;
    ctx.stroke();
    ctx.setLineDash([]);
  }

  /** The dark edge under the current path. */
  private edge(width: number): void {
    const { ctx } = this;
    const cap = ctx.lineCap;
    ctx.lineCap = "square";
    ctx.strokeStyle = this.haloColor;
    ctx.lineWidth = width;
    ctx.stroke();
    ctx.lineCap = cap;
  }
}

type Stroke =
  | "text"
  | "number"
  | "fill"
  | "line"
  | "shape"
  | "solid"
  | "circle"
  | "diamond"
  | "bar";

/**
 * Remembers a page's strokes rather than drawing them. A screen compares the
 * strokes with the last ones it drew, so it draws, and uploads its canvas to
 * the GPU, only when something on the page has changed.
 */
export class Sketch implements Drawing {
  readonly width: number;
  readonly height: number;
  readonly strokes: { stroke: Stroke; args: unknown[] }[] = [];

  constructor(width: number, height: number) {
    this.width = width;
    this.height = height;
  }

  /** The same for two sketches that look the same. */
  get key(): string {
    return JSON.stringify(this.strokes);
  }

  drawOn(ink: Ink): void {
    for (const { stroke, args } of this.strokes) {
      (ink[stroke] as (...args: unknown[]) => unknown)(...args);
    }
  }

  text(...args: Parameters<Ink["text"]>): number {
    this.add("text", args);
    const [body, , , { cap = 12, font, spacing, maxWidth = Infinity } = {}] = args;
    return Math.min(this.measure(body, cap, font, spacing), maxWidth);
  }

  number(...args: Parameters<Ink["number"]>): number {
    this.add("number", args);
    const [value, unit, , , { cap = 24, maxWidth = Infinity } = {}] = args;
    const small = unit ? cap * 0.22 + this.measure(unit, unitCapOf(cap)) : 0;
    return Math.min(this.measure(value, cap, "number") + small, maxWidth);
  }

  measure(body: string, cap: number, font: Font = "text", spacing = 0): number {
    ruler ??= typeof document === "undefined" ? null : newRuler();
    // Without a canvas, as in tests: about what the typefaces come to.
    if (!ruler) return body.length * (cap * (font === "title" ? 0.55 : 0.88) + spacing);
    return ruler.measure(body, cap, font, spacing);
  }

  fill(...args: Parameters<Ink["fill"]>): void {
    this.add("fill", args);
  }
  line(...args: Parameters<Ink["line"]>): void {
    this.add("line", args);
  }
  shape(...args: Parameters<Ink["shape"]>): void {
    this.add("shape", args);
  }
  solid(...args: Parameters<Ink["solid"]>): void {
    this.add("solid", args);
  }
  circle(...args: Parameters<Ink["circle"]>): void {
    this.add("circle", args);
  }
  diamond(...args: Parameters<Ink["diamond"]>): void {
    this.add("diamond", args);
  }
  bar(...args: Parameters<Ink["bar"]>): void {
    this.add("bar", args);
  }

  private add(stroke: Stroke, args: unknown[]): void {
    this.strokes.push({ stroke, args });
  }
}

/** Measures text for sketches, which have no canvas of their own. */
let ruler: Ink | null | undefined;
function newRuler(): Ink {
  return new Ink(document.createElement("canvas").getContext("2d")!, 1, 1, 1);
}
