import { Vector3 } from "three";
import { afterEach, describe, expect, it, vi } from "vite-plus/test";

import { SCALE, SCALE_TEXT, visorScale } from "../cab/visor-layout";
import type { View } from "../render/view";
import { buildMarkers, type MarkerInput, onGlass } from "./markers";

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

describe("the words of the way home", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("clear the docking scale as it's drawn, at any Resolution setting", () => {
    const fov = 70;
    for (const [w, h] of [
      [1280, 720],
      [1600, 900],
      [2560, 1440],
    ] as const) {
      vi.stubGlobal("window", { innerWidth: w, innerHeight: h });
      for (const drawn of [720, 1080, 1440, 2 * h]) {
        // The picture is stretched over the window, the readouts in it with it.
        const scale = (visorScale(drawn, fov) * h) / drawn;
        const bottom = h / 2 + (SCALE_TEXT.y + SCALE_TEXT.height) * scale;
        const view = {
          project: () => ({ x: w / 2, y: h / 2 + SCALE.y * scale, behind: false }),
          renderSize: { width: (drawn * w) / h, height: drawn },
          camera: { fov },
          cameraWorld: () => new Vector3(),
        } as unknown as View;
        const input = {
          target: null,
          scanned: null,
          cut: null,
          block: null,
          capture: null,
          spot: null,
          despinAim: null,
          dock: { phase: "alongside", position: new Vector3(), distance: 40 },
          dockUrgent: false,
          faces: [],
          tugs: [],
        } satisfies MarkerInput;
        const { waypoint } = buildMarkers(view, input, () => false);
        const top = waypoint!.y + waypoint!.words;
        expect(top, `${w}×${h} drawn ${drawn} tall`).toBeGreaterThanOrEqual(bottom);
        expect(top - bottom).toBeLessThan(6);
      }
    }
  });
});
