import { describe, expect, it } from "vite-plus/test";

import type { SystemPage } from "../../net/protocol/SystemPage";
import type { CabData } from "../cab-data";
import { LEAST_CAP, Sketch, type TextStyle } from "../ink";
import { BLOCK, cab, HEALTHY, rock, SCAN, type TugLike } from "../testing";
import { drawLights } from "./lights";
import { drawMain } from "./main";
import { drawRepair, REPAIR_PAGES } from "./repair";
import { drawBeam, drawHoldAndCrew, drawHoldAndScan, drawTanks } from "./sides";

type Draw = (d: Sketch, data: CabData) => void;

const KEYS = [100, 250, 410, 560];
/** Every screen with its page's size on the tug model's faces. */
const SCREENS: Record<string, [number, number, Draw]> = {
  "pilot's Main": [660, 341, (d, data) => drawMain(d, data, "pilot", KEYS)],
  "cutter's Main": [660, 341, (d, data) => drawMain(d, data, "cutter", KEYS)],
  Tanks: [400, 341, drawTanks],
  "Hold and crew": [400, 341, drawHoldAndCrew],
  Beam: [400, 341, drawBeam],
  "Hold and scan": [400, 341, drawHoldAndScan],
  Lights: [660, 40, drawLights],
  ...Object.fromEntries(
    Object.entries(REPAIR_PAGES).map(([name, page]) => {
      const tall = /Jets|Optics/.test(name) ? 226 : 106;
      return [name, [276, tall, (d: Sketch, data: CabData) => drawRepair(d, page, data)]];
    }),
  ),
};

const PAGES: SystemPage[] = [
  { system: "hull", pressures: [101.3, 88.4, 101.3], makeup: 40, makeupFlow: 12.4 },
  { system: "power", busVoltage: 800, busNominal: 800, currents: [1, 2, 3, 4, 5] },
  { system: "jets", temps: [300, 1200, 310, 300, 300, 300], safeTemp: 900, duty: 1 },
  { system: "thermal", coolant: 23.4, coolantFull: 40, coolantTrend: [31, 28, 26, 23.4], flow: 1 },
  {
    system: "optics",
    transmission: 0.61,
    windowTemp: 1340,
    windowLimits: [900, 1300],
    deposits: [0.31, 0.22, 0.14],
  },
] as unknown as SystemPage[];

/** One of everything a tug does, and a bad day. */
const SCENES: Record<string, TugLike> = {
  docked: { ship: { dock: "docked" } },
  flying: { target: rock(1240) },
  "flying without assist": { ship: { assist: false, speedLimit: null } },
  "over a scanned face": { s: { scan: SCAN }, target: rock(48) },
  cutting: {
    s: { scan: SCAN },
    target: rock(48),
    cutting: {
      mode: "kerf",
      firing: true,
      block: 1,
      target: 5,
      progress: 0.62,
      segment: [2, 4],
      glazed: [0],
      regime: "window",
      standoff: 48.2,
      power: 9.8,
      lineEnergy: 1.4e5,
    },
  },
  "paused by a turned face": { cutting: { mode: "kerf", blocked: "faceTurnedAway" } },
  despinning: { ship: { catch: BLOCK }, cutting: { mode: "despin", spin: 0.42 } },
  catching: { ship: { catch: BLOCK } },
  "home with a full hold and dry tanks": {
    s: { load: 60, hauling: true },
    ship: { cargo: { ice: 40.2, iron: 10.4, platinum: 9.4 }, propellant: 0 },
  },
  ...Object.fromEntries(
    PAGES.map((page) => [
      `trouble with ${page.system}`,
      {
        systems: {
          page,
          lights: ["failed", "warning", "caution", "caution", "advisory"],
          alerts: (
            ["windowCracked", "noFlow", "circuitBurnt", "pressureLow", "jetStuck"] as const
          ).map((symptom, i) => ({
            system: (["optics", "thermal", "power", "hull", "jets"] as const)[i]!,
            status: i === 0 ? ("failed" as const) : ("warning" as const),
            symptom,
          })),
          switches: {
            ...HEALTHY.switches,
            main: false,
            breakers: [false, false, true, false, true],
            hatches: [false, false],
            panels: [false, true, false],
            jets: [false, true, true, false, true, true],
          },
        },
      } satisfies TugLike,
    ]),
  ),
};

/** Everything written on a page: how tall, and from where to where. */
function writing(d: Sketch) {
  return d.strokes
    .filter(({ stroke }) => stroke === "text" || stroke === "number")
    .map(({ stroke, args }) => {
      const number = stroke === "number";
      const [x, y, style = {}] = args.slice(number ? 2 : 1) as [number, number, TextStyle?];
      const { cap = number ? 24 : 12, font, spacing, align = "left", maxWidth } = style;
      const body = String(args[0]);
      const text = number ? `${body} ${String(args[1])}` : body;
      const full = d.measure(text, cap, number ? "number" : font, spacing);
      const width = Math.min(full, maxWidth ?? Infinity);
      const left = align === "left" ? x : align === "right" ? x - width : x - width / 2;
      return {
        text,
        cap,
        squeeze: width / full,
        left,
        right: left + width,
        top: y - cap,
        bottom: y,
      };
    })
    .filter(({ text }) => text.trim() !== "");
}

describe("the cab's pages", () => {
  for (const [scene, like] of Object.entries(SCENES)) {
    for (const seat of ["pilot", "cutter"] as const) {
      it(`fit their screens and can be read, ${scene}, from the ${seat}'s seat`, () => {
        const data = cab({ ...like, seat });
        for (const [name, [width, height, draw]] of Object.entries(SCREENS)) {
          const d = new Sketch(width, height);
          draw(d, data);
          expect(d.strokes.length, name).toBeGreaterThan(0);
          for (const w of writing(d)) {
            const what = `${name}: ${w.text}`;
            expect(w.cap, what).toBeGreaterThanOrEqual(LEAST_CAP);
            // Text too wide for its place is drawn smaller, but not past reading.
            expect(w.squeeze, what).toBeGreaterThanOrEqual(0.7);
            expect(w.left, what).toBeGreaterThanOrEqual(0);
            expect(w.right, what).toBeLessThanOrEqual(width);
            expect(w.top, what).toBeGreaterThanOrEqual(0);
            expect(w.bottom, what).toBeLessThanOrEqual(height);
          }
        }
      });
    }
  }

  it("look the same for the same state, so a screen that shows nothing new isn't drawn", () => {
    for (const [width, height, draw] of Object.values(SCREENS)) {
      const [a, b] = [new Sketch(width, height), new Sketch(width, height)];
      draw(a, cab());
      draw(b, cab());
      expect(a.key).toBe(b.key);
    }
  });
});
