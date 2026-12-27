import { describe, expect, it } from "vite-plus/test";

import { newsLines, repairLine, seatRefusalLine } from "../../game/news";
import type { Situation } from "../../game/session";
import type { Catalogue } from "../../net/protocol/Catalogue";
import type { News } from "../../net/protocol/News";
import type { SystemPage } from "../../net/protocol/SystemPage";
import type { CabData } from "../cab-data";
import { type Caps, LEAST, Sketch, type TextStyle } from "../ink";
import {
  BLOCK,
  cab,
  CRAZE,
  HARVEST,
  HEALTHY,
  ICE,
  iceRock,
  inbound,
  rock,
  SCAN,
  situation,
  type TugLike,
} from "../testing";
import { drawLights } from "./lights";
import { drawMain } from "./main";
import { drawRepair, REPAIR_PAGES } from "./repair";
import { drawBeam, drawHoldOrCrew, drawCuttersRight, drawTanks } from "./sides";

type Draw = (d: Sketch, data: CabData) => void;

const BOARD = {
  phase: "onStation",
  votes: { start: [], newExpedition: [], countHeld: null },
  board: {
    day: 3.2,
    daysLeft: 41,
    lines: [
      { line: "water", floor: 9600, target: 19_601, held: 3000, standing: "belowFloor" },
      { line: "nickelIron", floor: 40, target: 118.4, held: 0, standing: "belowFloor" },
      { line: "pgmOre", floor: 4, target: 12, held: 13, standing: "metTarget" },
    ],
    waitVotes: [],
    leaveVotes: [],
    waitHolds: [],
    leaveHolds: [],
    notes: [],
    wait: null,
    countHeld: null,
  },
} as unknown as Situation["mission"];

/** The shop's stop, with the longest names and numbers the voyage has. */
const SHOP: Partial<Situation> = {
  mission: { ...BOARD!, phase: "shop", votes: { start: [], newExpedition: [], countHeld: null } },
  campaign: {
    stop: 5,
    briefing: {
      name: "Jupiter Trojans",
      daysLeft: 117.5,
      lateDays: 0,
      lines: BOARD!.board.lines.map((line) => ({ ...line, owed: 0 })),
    },
  } as unknown as Situation["campaign"],
};
const CREW = [11, 12, 13, 14].map((id, slot) => ({
  id,
  slot,
  ship: 1,
  seat: "pilot",
  idle: false,
}));
/** The whole crew but one has voted, which makes the longest lines. */
function voting(phase: "onStation" | "shop", votes: object, board: object = {}): TugLike {
  const none = { start: [], newExpedition: [], countHeld: null };
  const mission = {
    ...BOARD!,
    phase,
    votes: { ...none, ...votes },
    board: { ...BOARD!.board, ...board },
  };
  return {
    ship: { dock: "docked" },
    s: {
      ...(phase === "shop" ? SHOP : {}),
      mission,
      players: CREW,
    } as unknown as Partial<Situation>,
  };
}

const KEYS = [100, 250, 410, 560];
/** Every screen with its page's size on the tug model's faces, and how tall its text has to be. */
const SCREENS: Record<string, [number, number, Caps, Draw]> = {
  "pilot's Main": [660, 341, LEAST.main, (d, data) => drawMain(d, data, "pilot", KEYS)],
  "cutter's Main": [660, 341, LEAST.main, (d, data) => drawMain(d, data, "cutter", KEYS)],
  "pilot's Left": [400, 341, LEAST.side, drawTanks],
  "pilot's Right": [400, 341, LEAST.side, drawHoldOrCrew],
  "cutter's Left": [400, 341, LEAST.side, drawBeam],
  "cutter's Right": [400, 341, LEAST.side, drawCuttersRight],
  Lights: [660, 40, LEAST.main, drawLights],
  ...Object.fromEntries(
    Object.entries(REPAIR_PAGES).map(([name, page]) => {
      const tall = /Jets|Optics/.test(name) ? 226 : 106;
      return [
        name,
        [276, tall, LEAST.repair, (d: Sketch, data: CabData) => drawRepair(d, page, data)],
      ];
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

const IDLE_DRONES = {
  ...HARVEST,
  limit: "faces" as const,
  faces: [],
  drones: HARVEST.drones.map((drone) => ({ ...drone, phase: "idle" as const })),
};

/** The longest lines of crew news of each kind. */
const LONG_NEWS = [
  ...(
    [
      { kind: "left", who: 1, tug: 0, seat: "cutter", empty: false },
      { kind: "swapped", who: 1, seat: "cutter" },
      { kind: "moved", who: 1, from: 0, left: "cutter", empty: false, tug: 1, seat: "cutter" },
      { kind: "boughtUpgrade", who: 1, upgrade: "heatSink" },
      { kind: "boughtSpare", who: 1, spare: "superconductor" },
      { kind: "reseated", by: 1, tug: 0, seat: "cutter" },
      { kind: "restarted" },
      { kind: "delivered", tug: 0, counted: { ice: 19.7, iron: 18.6, platinum: 21.7 } },
      {
        kind: "repaired",
        tug: 0,
        job: { kind: "replaceJet", jet: 0 },
        spent: { nickelIron: 5, laserCrystals: 0, electronics: 0 },
      },
      {
        kind: "repaired",
        tug: 0,
        job: { kind: "replaceCircuit", circuit: "lifeSupport" },
        spent: { nickelIron: 0, laserCrystals: 0, electronics: 1 },
      },
      { kind: "overhauled", spent: { nickelIron: 23, laserCrystals: 1, electronics: 2 } },
    ] satisfies News[]
  ).flatMap((news) =>
    newsLines(news, {
      tug: 0,
      catalogue: {
        upgrades: [{ id: "heatSink", name: "Heat sink and radiators" }],
      } as unknown as Catalogue,
    }),
  ),
  seatRefusalLine({ kind: "seatTaken", tug: 1, seat: "cutter" }),
  repairLine(1, { kind: "reroute", circuit: "lifeSupport" }),
];

/** On the way into the berth as `inbound` says, with the pilot looking along the nose. */
function homeward(...way: Parameters<typeof inbound>): TugLike {
  const s = { load: 40, ...inbound(...way) };
  return { s, view: s.ownShip!.orientation, target: null, ship: { dock: "out" } };
}

/** Our tug level, 57 m under its berth. */
function under(): Partial<Situation> {
  const { ownShip } = situation();
  ownShip!.position.set(4.4, -57, 0);
  return { ownShip };
}

/** One of everything a tug does, and a bad day. */
const SCENES: Record<string, TugLike> = {
  docked: { ship: { dock: "docked" }, s: { mission: BOARD } },
  "refused a launch": { ship: { dock: "docked" }, s: { mission: BOARD, launchHeld: true } },
  "unloading in the berth": {
    ship: { dock: "docked", cargo: { ice: 29.7, iron: 0, platinum: 4 } },
    s: { mission: BOARD, load: 33.7 },
  },
  "between stops": { ship: { dock: "docked" }, s: SHOP },
  "between stops and late": {
    ship: { dock: "docked" },
    s: {
      ...SHOP,
      campaign: { stop: 5, briefing: { ...SHOP.campaign!.briefing!, lateDays: 32.5 } } as never,
    },
  },
  "voting to start the next stop": voting("shop", { start: [11, 12, 13] }),
  "voting for a new expedition": voting("shop", { newExpedition: [11, 12, 13] }),
  "voting to wait": voting("onStation", {}, { wait: 12.6, waitVotes: [11, 12, 13] }),
  "voting to leave": voting("onStation", {}, { leaveVotes: [11, 12, 13] }),
  "voting on everything": voting(
    "onStation",
    { newExpedition: [14] },
    { wait: 12.6, waitVotes: [11, 12], leaveVotes: [13] },
  ),
  "with a vote that counts down without idle players": {
    ship: { dock: "docked" },
    s: {
      players: CREW as unknown as Situation["players"],
      mission: {
        ...BOARD!,
        count: { vote: { kind: "newExpedition" }, seconds: 10, idle: [12, 13, 14] },
      },
    },
  },
  ...Object.fromEntries(
    LONG_NEWS.map((line) => [
      `with the news "${line.text}"`,
      { ship: { dock: "docked" as const }, s: { mission: BOARD, news: line } } satisfies TugLike,
    ]),
  ),
  "riding along as the Meridian leaves": {
    ship: { dock: "docked" },
    s: { mission: { ...BOARD!, phase: "departing" } },
  },
  "coming home from far off": { s: { load: 40 }, target: null, ship: { dock: "out" } },
  ...Object.fromEntries(
    [0, 4, 38, -90, 178, -178].map((roll) => [
      `coming into the berth with the roof ${roll}° off the berth's`,
      homeward(roll),
    ]),
  ),
  "coming into the berth too fast": {
    ...homeward(-120, 240, 14),
    ship: { dock: "alongside" },
  },
  "level under the bay": { s: { load: 40, ...under() } },
  "going up the bay with a look aside": { ...homeward(38), view: undefined },
  flying: { target: rock(1240) },
  ...Object.fromEntries(
    [true, false].flatMap((lone) => {
      const s = { canPilot: true, canCut: lone, load: 58.8 };
      const crew = lone ? "alone" : "with a pilot and a cutter";
      const spent = { ...rock(48), asteroid: { ...rock(48).asteroid, remaining: 0 } };
      return Object.entries({
        "the nearest rock far off": { s: { ...s, load: 0 }, prospect: rock(1240) },
        "a worked-out rock and another far off": {
          s: { ...s, load: 0 },
          target: spent,
          prospect: rock(1240),
        },
        "a rock whose blocks don't fit, and another far off": {
          s: { ...s, load: 58.8 },
          target: rock(48),
          prospect: { ...rock(1240), asteroid: { ...rock(1240).asteroid, remaining: 1.2 } },
        },
        "a load and nothing near to cut": { s, target: spent },
        "a hold that takes no more blocks": { s, target: rock(48) },
        "a freed block adrift": {
          s: { ...s, load: 0 },
          ship: { catch: { ...BLOCK, distance: 64 } },
        },
        ...Object.fromEntries(
          ([80, 0] as const).map((degrees) => [
            `a face cracked before, ${degrees}° from the next`,
            {
              s: { ...s, scan: { ...ICE, blocks: [] } },
              target: iceRock(48),
              cutting: { crazeCheck: "alreadyCracked" },
              round: { way: "right", degrees },
            } satisfies TugLike,
          ]),
        ),
      } satisfies Record<string, TugLike>).map(([scene, like]) => [`${scene}, ${crew}`, like]);
    }),
  ),
  "flying without assist": { ship: { assist: false, speedLimit: null } },
  "over a scanned face": { s: { scan: SCAN }, target: rock(48) },
  "over a scanned face, looking at the next rock": {
    s: { scan: SCAN },
    scanned: rock(72),
    target: { ...rock(45), asteroid: { ...rock(45).asteroid, id: 6 } },
  },
  "over a scanned face, with the next rock far off": {
    s: { scan: SCAN },
    scanned: rock(1240),
    target: { ...rock(480), asteroid: { ...rock(480).asteroid, id: 6 } },
  },
  "over a scanned face, with a pilot and a cutter": {
    s: { scan: SCAN, canCut: false },
    target: rock(48),
  },
  "over a scanned ice face, with a pilot and a cutter": {
    s: { scan: ICE, canCut: false },
    target: iceRock(48),
    cutting: { crazeCheck: "ready" },
  },
  "a rock in reach": { target: rock(45) },
  "a rock in reach, with a pilot and a cutter": { s: { canCut: false }, target: rock(45) },
  "a rock behind the beam's arc": { target: rock(45, false) },
  "a rock behind the beam's arc, with a pilot and a cutter": {
    s: { canPilot: false },
    target: rock(45, false),
  },
  "a rock out of reach, with a pilot and a cutter": { s: { canCut: false }, target: rock(240) },
  "over a face too hard for the head": {
    s: { scan: { ...SCAN, ready: false, resistance: 26_857, instability: 0.72 } },
    target: rock(48),
  },
  "a rock that only the lidar reaches": { target: rock(480, true, 600) },
  "over a face that the lidar scanned from far off": {
    s: { scan: SCAN },
    target: rock(480, true, 600),
  },
  "the same, with a pilot and a cutter": {
    s: { scan: SCAN, canPilot: false },
    target: rock(480, true, 600),
  },
  "looking at a rock from far off": { target: rock(3120, false) },
  "beam at the strongest cutter's power": { cutting: { auto: false, power: 1 } },
  "beam by hand": { cutting: { auto: false, power: 9.87, sweep: 0.34, spotSetting: 0.045 } },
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
  ...Object.fromEntries(
    [12, 55].flatMap((standoff) =>
      (["dross", "soak"] as const).map((regime) => [
        `a ${regime} beam by hand, ${standoff} m from the spot`,
        {
          s: { scan: SCAN },
          target: rock(standoff),
          cutting: {
            mode: "kerf",
            auto: false,
            firing: true,
            block: 0,
            target: 5,
            regime,
            standoff,
            focalBand: [33, 37],
            band: [10, 60],
          },
        } satisfies TugLike,
      ]),
    ),
  ),
  "paused by a turned face": { cutting: { mode: "kerf", blocked: "faceTurnedAway" } },
  "stopped by the other tug's crazing": { cutting: { mode: "kerf", blocked: "faceCracked" } },
  "docked with the drones out": {
    ship: { dock: "docked" },
    s: { mission: BOARD },
    harvest: HARVEST,
  },
  "docked with the drones idle": {
    ship: { dock: "docked" },
    s: { mission: BOARD },
    harvest: IDLE_DRONES,
  },
  "flying with ice in the hold and more loose": {
    s: { mission: BOARD, load: 33.7 },
    ship: { cargo: { ice: 29.7, iron: 0, platinum: 4 } },
    harvest: HARVEST,
  },
  "flying with the drones idle": { s: { mission: BOARD }, harvest: IDLE_DRONES },
  "over an ice face to cut or craze": {
    s: { scan: ICE },
    target: iceRock(48),
    cutting: { crazeCheck: "ready" },
    harvest: HARVEST,
  },
  ...Object.fromEntries(
    (["ready", "noDrones", "noFacesLeft", "alreadyCracked", "taken"] as const).map((crazeCheck) => [
      `over an ice face without blocks, ${crazeCheck}`,
      {
        s: { scan: { ...ICE, blocks: [] } },
        target: iceRock(48),
        cutting: { crazeCheck },
        harvest: HARVEST,
      },
    ]),
  ),
  "crazing by hand": {
    s: { scan: ICE },
    target: iceRock(48),
    cutting: { mode: "crazing", auto: false, progress: 0.43, standoff: 48, craze: CRAZE },
    harvest: HARVEST,
  },
  "crazing with enough loose": {
    s: { scan: ICE },
    target: iceRock(48),
    cutting: {
      mode: "crazing",
      firing: true,
      progress: 0.97,
      standoff: 28,
      craze: { ...CRAZE, water: 4234, bursts: 12 },
    },
    harvest: HARVEST,
  },
  "crazing with a hot heat sink": {
    s: { scan: ICE },
    target: iceRock(48),
    cutting: { mode: "crazing", blocked: "cooling", progress: 0.43, standoff: 48, craze: CRAZE },
  },
  "cutting with a hot heat sink": {
    cutting: { mode: "kerf", blocked: "cooling", timeLeft: 1235 },
  },
  "a face whose blocks take a hot tug most of an hour": {
    s: { scan: { ...SCAN, blocks: SCAN.blocks.map((block) => ({ ...block, time: 3595 })) } },
    target: rock(48),
  },
  "a face with a block that the beam can't finish": {
    s: { scan: { ...SCAN, blocks: SCAN.blocks.map((block) => ({ ...block, time: null })) } },
    target: rock(48),
  },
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

/** Everything written on a page: how tall, whether as a number, and from where to where. */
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
        number: number || font === "number",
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
        for (const [name, [width, height, least, draw]] of Object.entries(SCREENS)) {
          const d = new Sketch(width, height);
          draw(d, data);
          expect(d.strokes.length, name).toBeGreaterThan(0);
          for (const w of writing(d)) {
            const what = `${name}: ${w.text}`;
            expect(w.cap, what).toBeGreaterThanOrEqual(w.number ? least.number : least.text);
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
    for (const [width, height, , draw] of Object.values(SCREENS)) {
      const [a, b] = [new Sketch(width, height), new Sketch(width, height)];
      draw(a, cab());
      draw(b, cab());
      expect(a.key).toBe(b.key);
    }
  });
});
