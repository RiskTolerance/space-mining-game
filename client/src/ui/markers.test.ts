import { describe, expect, it } from "vite-plus/test";

import { onGlass } from "./markers";

describe("a mark's words", () => {
  it("leave out every line that would lie across part of the cab", () => {
    // A screen's hood fills the view from 540 down, and a post stands at 700 to 720.
    const onCab = (x: number, y: number) => y >= 540 || (x >= 700 && x <= 720);
    const lines = ["Water ice · 58.0 t", "scanned"];
    expect(onGlass(onCab, 640, 480, lines)).toEqual(lines);
    expect(onGlass(onCab, 640, 515, lines)).toEqual(["Water ice · 58.0 t"]);
    expect(onGlass(onCab, 640, 530, lines)).toEqual([]);
    expect(onGlass(onCab, 660, 400, lines)).toEqual([]);
  });
});
