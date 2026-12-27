import { describe, expect, it } from "vite-plus/test";

import { labelBeside } from "./aim-label";

describe("the label of the screen under the crosshair", () => {
  const main = (y: number, height = 260) => ({
    rect: { x: 420, y, width: 440, height },
    overhead: false,
  });

  it("stays off the page, on the side of the glass", () => {
    expect(labelBeside(main(230), 720)).toEqual({ x: 640, y: 220, over: true });
    const camera = { rect: { x: 420, y: 230, width: 440, height: 260 }, overhead: true };
    expect(labelBeside(camera, 720)).toEqual({ x: 640, y: 500, over: false });
  });

  it("goes to the page's other side where the view ends first, or is left out", () => {
    expect(labelBeside(main(12), 720)).toEqual({ x: 640, y: 282, over: false });
    expect(labelBeside(main(-40, 800), 720)).toBeNull();
  });
});
