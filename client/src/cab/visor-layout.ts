/**
 * Where the windscreen's readouts sit round the crosshair, in units of a
 * pixel of the 1920-wide view: x to the right of the crosshair, y down.
 * Everything keeps within 12° of the line of sight at every window size, and
 * clear of the middle, where the pilot looks.
 */

/** Everything fits in a circle of this radius round the crosshair. */
export const VISOR_RADIUS = 146;
/** Half the side of the canvas: the circle, and room for the dark edges. */
export const VISOR_HALF = 152;
/** Nothing is drawn nearer the crosshair than this, except the kerf's outline, which goes round it. */
export const CLEAR_RADIUS = 44;

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The numbers left and right of the crosshair: label, number and foot, each `width` wide at most. */
export const NUMBERS: Record<"left" | "right", Box> = {
  left: { x: -141, y: -34, width: 78, height: 67 },
  right: { x: 63, y: -34, width: 78, height: 67 },
};
/** The warnings over the crosshair, the worst nearest to it. */
export const WARNINGS: readonly Box[] = [
  { x: -108, y: -87, width: 216, height: 22 },
  { x: -92, y: -111, width: 184, height: 22 },
];
/** The docking scale under the crosshair, and its words. */
export const SCALE: Box = { x: -72, y: 82, width: 144, height: 22 };
export const SCALE_TEXT: Box = { x: -82, y: 107, width: 164, height: 12 };
/** The line of words under the crosshair while an ice face is scanned or crazed, where the docking scale is otherwise. */
export const CRAZE_TEXT: Box = { x: -90, y: 84, width: 180, height: 15 };
/** Half the side of the kerf's outline, a square round the crosshair, and its words under it. */
export const KERF_HALF = 50;
export const KERF_TEXT: Box = { x: -60, y: 64, width: 120, height: 13 };
/** The lower side of the kerf's outline, as thick as the head that runs along it. */
const KERF_FOOT: Box = { x: -KERF_HALF, y: KERF_HALF - 5, width: 2 * KERF_HALF, height: 10 };

/**
 * Where words under a mark on the world start, so they don't run into the
 * numbers, or into what is under the crosshair: the kerf while one is cut
 * (`kerf`), otherwise the docking scale. That is at `top`, or further down.
 * The words are `width` × `height`, with their middle at `x`.
 */
export function clearOfReadouts(
  x: number,
  top: number,
  width: number,
  height: number,
  kerf = false,
): number {
  const under = kerf ? [KERF_FOOT, KERF_TEXT] : [SCALE, SCALE_TEXT];
  for (const box of [NUMBERS.left, NUMBERS.right, ...under]) {
    const across = x + width / 2 > box.x && x - width / 2 < box.x + box.width;
    if (across && top + height > box.y && top < box.y + box.height) top = box.y + box.height + 3;
  }
  return top;
}

/** The whole of the kerf's outline. */
const KERF: Box = { ...KERF_FOOT, y: -KERF_HALF - 5, height: 2 * KERF_HALF + 10 };
/** Words keep this far from the readouts. */
const GAP = 3;

/**
 * Where words that may stand over a mark or under it start: at `top`, or the
 * nearest place up or down from there that is clear of every readout, drawn
 * just now or not. The words are as for `clearOfReadouts`.
 */
export function besideReadouts(
  x: number,
  top: number,
  width: number,
  height: number,
  kerf = false,
): number {
  const middle = kerf ? [KERF, KERF_TEXT] : [SCALE, SCALE_TEXT];
  const boxes = [NUMBERS.left, NUMBERS.right, ...WARNINGS, ...middle];
  const hit = (at: number) =>
    boxes.find(
      (box) =>
        x + width / 2 > box.x &&
        x - width / 2 < box.x + box.width &&
        at + height > box.y &&
        at < box.y + box.height,
    );
  let [up, down] = [top, top];
  for (let box = hit(up); box; box = hit(up)) up = box.y - GAP - height;
  for (let box = hit(down); box; box = hit(down)) down = box.y + box.height + GAP;
  return top - up <= down - top ? up : down;
}

/** Pixels to the unit slope of the view at 1920 × 1080: 1 / tan(50°) of half the width. */
const FOCAL_1080 = 960 / Math.tan((50 * Math.PI) / 180);
/** The readouts never get smaller than this, however small the window. */
const SMALLEST = 0.78;

/**
 * Pixels to the unit for a view `height` pixels tall with a vertical field of
 * view of `fov` degrees. Down to a 1500-wide window the readouts keep their
 * size in degrees; below that they keep their size in pixels.
 */
export function visorScale(height: number, fov: number): number {
  const focal = height / 2 / Math.tan((fov * Math.PI) / 360);
  return Math.max(focal / FOCAL_1080, SMALLEST);
}

/**
 * CSS pixels to the unit in a window `height` CSS pixels tall that shows a
 * picture `drawn` pixels tall: the readouts are drawn into the picture, whose
 * size the Resolution setting decides.
 */
export function visorScaleOver(height: number, drawn: number, fov: number): number {
  return (visorScale(drawn, fov) * height) / drawn;
}

/**
 * How far the warnings go up, in units, while the player looks at a cab
 * screen: to 12° above the line of sight, where they clear the screen's edge.
 */
export function warningRise(height: number, fov: number): number {
  const focal = height / 2 / Math.tan((fov * Math.PI) / 360);
  const top = (Math.tan((12 * Math.PI) / 180) * focal) / visorScale(height, fov);
  return top + WARNINGS.at(-1)!.y;
}

/** How far from the line of sight `units` are, in degrees, in the same view. */
export function visorAngle(units: number, height: number, fov: number): number {
  const focal = height / 2 / Math.tan((fov * Math.PI) / 360);
  return (Math.atan((units * visorScale(height, fov)) / focal) * 180) / Math.PI;
}
