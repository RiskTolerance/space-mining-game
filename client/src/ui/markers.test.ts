import { Vector3 } from "three";
import { afterEach, describe, expect, it, vi } from "vite-plus/test";

import { rock } from "../cab/testing";
import { KERF_TEXT, NUMBERS, SCALE, SCALE_TEXT, visorScale, WARNINGS } from "../cab/visor-layout";
import type { View } from "../render/view";
import { buildMarkers, type MarkerInput, onGlass } from "./markers";

const NOTHING: MarkerInput = {
  target: null,
  scanned: null,
  cut: null,
  block: null,
  capture: null,
  spot: null,
  despinAim: null,
  dock: null,
  dockUrgent: false,
  prospect: null,
  faces: [],
  tugs: [],
};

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
        const dock = { phase: "alongside", position: new Vector3(), distance: 40 } as const;
        const input = { ...NOTHING, dock };
        const { waypoint } = buildMarkers(view, input, () => false);
        const top = waypoint!.y + waypoint!.words;
        expect(top, `${w}×${h} drawn ${drawn} tall`).toBeGreaterThanOrEqual(bottom);
        expect(top - bottom).toBeLessThan(6);
      }
    }
  });
});

describe("the tag on the other tug", () => {
  afterEach(() => vi.unstubAllGlobals());

  /** The tag on a tug drawn `right` and `down` of the crosshair, px, in a 1600 × 900 window. */
  const tag = (
    right: number,
    down: number,
    tug: Partial<MarkerInput["tugs"][number]> = {},
    cut: MarkerInput["cut"] = null,
  ) => {
    vi.stubGlobal("window", { innerWidth: 1600, innerHeight: 900 });
    const view = {
      project: () => ({ x: 800 + right, y: 450 + down, behind: false }),
      renderSize: { width: 1600, height: 900 },
      camera: { fov: 70 },
      // The seat isn't in the middle of the tug.
      cameraWorld: () => new Vector3(0, 0, 5),
    } as unknown as View;
    const other = { tug: 1, position: new Vector3(0, 0, 22), pilot: "P2", distance: 22, ...tug };
    const input = { ...NOTHING, cut, tugs: [other] };
    return buildMarkers(view, input, () => false).tags[0]!;
  };

  it("names who flies the tug, and gives the distance from tug to tug", () => {
    expect(tag(300, 0).label).toBe("Tug 2 · P2 · 22 m");
    expect(tag(300, 0, { pilot: null }).label).toBe("Tug 2 · 22 m");
  });

  it("keeps clear of the readouts wherever the tug is, and near the tug", () => {
    const scale = visorScale(900, 70);
    const half = (tag(300, 0).label.length * 6.6) / 2 / scale;
    for (const cut of [null, { rock: 5, progress: 0.5, crazing: false }]) {
      const under = cut ? [KERF_TEXT] : [SCALE, SCALE_TEXT];
      const boxes = [NUMBERS.left, NUMBERS.right, ...WARNINGS, ...under];
      for (let right = -260; right <= 260; right += 20) {
        for (let down = -200; down <= 200; down += 10) {
          const { x, y } = tag(right, down, {}, cut);
          expect(x).toBe(800 + right);
          const [middle, top] = [right / scale, (y - 450) / scale];
          for (const box of boxes) {
            const across = middle + half > box.x && middle - half < box.x + box.width;
            const over = top + 16 / scale > box.y && top < box.y + box.height;
            expect(across && over, `${right}, ${down} px`).toBe(false);
          }
          expect(Math.abs(y - (450 + down - 26))).toBeLessThan(110);
        }
      }
    }
    expect(tag(300, 40).y).toBe(450 + 40 - 26);
  });
});

describe("the label of a freed block", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("keeps clear of the readouts and the warnings, however large the block looks", () => {
    vi.stubGlobal("window", { innerWidth: 1280, innerHeight: 720 });
    const scale = visorScale(720, 70);
    const block = {
      position: new Vector3(),
      radius: 2,
      resource: "iron",
      mass: 31,
      check: null,
      despinning: true,
    } as const;
    for (let radius = 10; radius <= 120; radius += 5) {
      const view = {
        project: () => ({ x: 640, y: 360, behind: false }),
        projectedRadius: () => radius,
        renderSize: { width: 1280, height: 720 },
        camera: { fov: 70 },
        cameraWorld: () => new Vector3(),
      } as unknown as View;
      const { label, top } = buildMarkers(view, { ...NOTHING, block }, () => false).block!;
      const half = (label.length * 6.6) / 2 / scale;
      const at = (top - 360) / scale;
      for (const box of [NUMBERS.left, NUMBERS.right, ...WARNINGS, SCALE, SCALE_TEXT]) {
        const across = half > box.x && -half < box.x + box.width;
        const over = at + 16 / scale > box.y && at < box.y + box.height;
        expect(across && over, `${radius} px`).toBe(false);
      }
    }
  });
});

describe("the mark on the nearest rock", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("stays on the glass wherever the rock is, its words apart from the way home's", () => {
    vi.stubGlobal("window", { innerWidth: 1280, innerHeight: 720 });
    const berth = new Vector3(1, 0, 0);
    const input = {
      ...NOTHING,
      prospect: rock(640),
      dock: { phase: "out", position: berth, distance: 1240 },
    } satisfies MarkerInput;
    for (const behind of [false, true]) {
      for (const [x, y] of [
        [2400, 400],
        [-900, 90],
        [640, -500],
        [640, 5000],
        [900, 300],
      ] as const) {
        const view = {
          // The way home lies a little under the way to the rock.
          project: (at: Vector3) => ({ x, y: at === berth ? y + 9 : y, behind }),
          renderSize: { width: 1280, height: 720 },
          camera: { fov: 70 },
          cameraWorld: () => new Vector3(),
        } as unknown as View;
        const { prospect, waypoint } = buildMarkers(view, input, () => false);
        expect(prospect!.label).toBe("Nearest rock · 640 m");
        expect(prospect!.x).toBeGreaterThanOrEqual(0);
        expect(prospect!.x).toBeLessThanOrEqual(1280);
        expect(prospect!.y).toBeGreaterThanOrEqual(0);
        expect(prospect!.y).toBeLessThanOrEqual(720);
        const [mine, home] = [prospect!.y + prospect!.words, waypoint!.y + waypoint!.words];
        expect(Math.abs(mine - home), `${x}, ${y}`).toBeGreaterThanOrEqual(14);
      }
    }
  });
});
