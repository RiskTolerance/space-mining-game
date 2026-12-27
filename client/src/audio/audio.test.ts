import { describe, expect, it, vi } from "vite-plus/test";

import { SETTLE_TIME } from "../game/deck";
import { TugJets } from "../game/jets";
import { Session } from "../game/session";
import type { InboundMsg } from "../net/connection";
import type { BoardState } from "../net/protocol/BoardState";
import type { CampaignState } from "../net/protocol/CampaignState";
import type { HarvestState } from "../net/protocol/HarvestState";
import type { LeaveReason } from "../net/protocol/LeaveReason";
import type { MiningEvent } from "../net/protocol/MiningEvent";
import type { MissionState } from "../net/protocol/MissionState";
import { PROTOCOL_VERSION } from "../net/protocol/ProtocolVersion";
import type { Rules } from "../net/protocol/Rules";
import type { ScanState } from "../net/protocol/ScanState";
import type { ShipState } from "../net/protocol/ShipState";
import { Ears } from "./ears";
import { type Heard, hear } from "./heard";
import { LOOP_NAMES } from "./loops";
import { PLACES, panOf } from "./pan";
import { makeShot, SHOT_NAMES, type ShotName } from "./shots";
import { loopNoise, SAMPLE_RATE } from "./synth";

const RULES = {
  cargoCapacity: 60,
  propellantCapacity: 30,
  cutter: { power: 10 },
} as Rules;

type Change = Partial<Omit<Heard, "ship">> & { ship?: Partial<ShipState> };

const SHIP = {
  id: 1,
  cargo: { ice: 0, iron: 0, platinum: 0 },
  stowed: [],
  propellant: 20,
  propellantHome: 2,
  dock: "out",
  cutting: { firing: false, regime: "off", charge: 0, window: [100, 200], power: 10 },
} as unknown as ShipState;

const MISSION = {
  phase: "onStation",
  board: { wait: null, waitVotes: [], leaveVotes: [] },
  lastWait: null,
  departure: null,
} as unknown as MissionState;

/** A docked tug at a stop where `change` holds, with `votes` on the board. */
function docked(change: Partial<MissionState> = {}, votes: Partial<BoardState> = {}): Heard {
  const board = { ...MISSION.board, ...votes };
  return tug({ ship: { dock: "docked" }, mission: { ...MISSION, board, ...change } });
}
const WAITED = { lastWait: { tick: 900, days: 9 } } as unknown as Partial<MissionState>;
const LEAVING = (reason: LeaveReason) =>
  ({ phase: "departing", departure: { reason } }) as unknown as Partial<MissionState>;

/** A tug coasting in the belt, but for `change`. */
function tug({ ship, ...rest }: Change = {}): Heard {
  return {
    ship: { ...SHIP, ...ship },
    seat: "pilot",
    rules: RULES,
    mission: MISSION,
    campaign: null,
    harvest: null,
    meridianDrive: 0,
    throttle: 0,
    jets: undefined,
    yaw: 0,
    lock: false,
    scan: null,
    systems: null,
    log: [],
    probes: [],
    ...rest,
  };
}

const firing = (change: Partial<ShipState["cutting"]> = {}) =>
  tug({
    ship: { cutting: { ...SHIP.cutting, firing: true, regime: "window", charge: 150, ...change } },
  });

/** Never creaks, so that tests hear only what they set off. */
const still = () => new Ears(() => 1);

/** Plays each frame for a tenth of a second and gives what each set off. */
function heardIn(ears: Ears, frames: (Heard | null)[], events: MiningEvent[] = []): ShotName[][] {
  return frames.map((f, i) =>
    ears.listen(f, i === frames.length - 1 ? events : [], 0.1).map((cue) => cue.shot),
  );
}

describe("Ears", () => {
  it("sets nothing off for a state that was already so", () => {
    const busy = tug({
      throttle: 1,
      lock: true,
      scan: { rock: 4, blocks: [] } as unknown as ScanState,
      ship: { dock: "docked", propellant: 0, cutting: { ...SHIP.cutting, firing: true } },
    });
    expect(heardIn(still(), [busy, busy])).toEqual([[], []]);
    // Nor for changing to another tug, or coming back after a lost connection.
    const other = tug({ ship: { id: 2 } });
    expect(heardIn(still(), [busy, other, null, busy])).toEqual([[], [], [], []]);
  });

  it("marks a bought upgrade and a started stop, and no other change in the shop", () => {
    const shop = (bought: (number | null)[], votes: number[] = []) => ({
      ...docked({
        phase: "shop",
        votes: { start: votes, newExpedition: [], countHeld: null },
      }),
      campaign: {
        upgrades: bought.map((boughtBy) => ({ boughtBy })),
      } as unknown as CampaignState,
    });
    const next = { ...shop([null, 0]), mission: docked().mission };
    const ears = still();
    // Joining a crew that owns an upgrade is no purchase.
    expect(heardIn(ears, [shop([null, 1]), shop([null, 1], [1])])).toEqual([[], []]);
    expect(heardIn(ears, [shop([0, 1]), shop([0, 1])])).toEqual([["toneBought"], []]);
    // A new expedition owns nothing, which isn't a purchase either.
    expect(heardIn(ears, [next, next])).toEqual([["toneStop"], []]);
  });

  it("falls silent when nobody is aboard", () => {
    const ears = still();
    ears.listen(tug({ throttle: 1 }), [], 0.1);
    expect(ears.drives.mainDrive.level).toBeGreaterThan(0.5);
    ears.listen(null, [], 0.1);
    for (const name of LOOP_NAMES) expect(ears.drives[name].level).toBe(0);
  });

  it("follows the berth from catching the tug to launching it", () => {
    const at = (dock: ShipState["dock"]) => tug({ ship: { dock } });
    const ears = still();
    expect(heardIn(ears, [at("alongside"), at("berthing"), at("docked"), at("alongside")])).toEqual(
      [[], ["berthCatch"], ["clampsClose"], ["clampsOpen"]],
    );
    ears.listen(at("berthing"), [], 0.1);
    expect(ears.drives.berth.level).toBe(1);
  });

  it("raises the drive's rumble with thrust, and further with boost", () => {
    const ears = still();
    const level = (throttle: number) => {
      ears.listen(tug({ throttle }), [], 0.1);
      return ears.drives.mainDrive.level;
    };
    const [off, half, full, boost] = [level(0), level(0.5), level(1), level(3)];
    expect(off).toBe(0);
    expect(half).toBeLessThan(full);
    expect(full).toBeLessThan(boost);
    expect(boost).toBeLessThanOrEqual(1);
  });

  it("hums while the beam fires, rougher out of the window and higher with heat", () => {
    const ears = still();
    expect(heardIn(ears, [tug(), firing()])).toEqual([[], ["beamOn"]]);
    const clean = ears.drives.cutter;
    ears.listen(firing({ regime: "spatter", charge: 290 }), [], 0.1);
    const over = ears.drives.cutter;
    expect(clean.level).toBeGreaterThan(0.9);
    expect(over.rough!).toBeGreaterThan(clean.rough! * 3);
    expect(over.tone!).toBeGreaterThan(clean.tone!);
    ears.listen(tug(), [], 0.1);
    expect(ears.drives.cutter.level).toBe(0);
  });

  it("doesn't rattle the beam's contactor when the beam flickers", () => {
    const flicker = [tug(), firing(), tug(), firing(), tug(), firing()];
    expect(heardIn(still(), flicker).flat()).toEqual(["beamOn"]);
  });

  it("pumps while the tanks or the hold change, and stops soon after", () => {
    const ears = still();
    const load = (iron: number, propellant: number) =>
      tug({ ship: { dock: "docked", cargo: { ice: 0, iron, platinum: 0 }, propellant } });
    ears.listen(load(20, 10), [], 0.03);
    expect(ears.drives.unload.level + ears.drives.refuel.level).toBe(0);
    ears.listen(load(19, 10.1), [], 0.03);
    // Frames come faster than ticks: one with no change isn't a stop.
    ears.listen(load(19, 10.1), [], 0.01);
    expect([ears.drives.unload.level, ears.drives.refuel.level]).toEqual([1, 1]);
    for (let i = 0; i < 5; i++) ears.listen(load(19, 10.1), [], 0.1);
    expect(ears.drives.unload.level + ears.drives.refuel.level).toBe(0);
  });

  it("hears its own tug's events and not the other's", () => {
    const caught = (ship: number): MiningEvent => ({
      kind: "caught",
      ship,
      block: 9,
      at: [0, 0, 0],
    });
    expect(heardIn(still(), [tug(), tug()], [caught(1)])[1]).toEqual(["toneCatch"]);
    expect(heardIn(still(), [tug(), tug()], [caught(2)])[1]).toEqual([]);
  });

  it("sets a caught block down when it reaches the deck, and hears it lifted off", () => {
    const ears = still();
    const stowed = [
      {
        id: 9,
        resource: "iron" as const,
        mass: 20,
        halfExtents: [1, 1, 1] as [number, number, number],
      },
    ];
    const aboard = tug({ ship: { stowed } });
    ears.listen(tug(), [], 0.1);
    ears.listen(aboard, [{ kind: "caught", ship: 1, block: 9, at: [0, 0, 0] }], 0.1);
    const settling = Array.from({ length: 20 }, () => ears.listen(aboard, [], 0.1));
    const landed = settling.findIndex((cues) => cues.some((c) => c.shot === "blockDown"));
    expect((landed + 1) * 0.1).toBeCloseTo(SETTLE_TIME);
    expect(settling.flat()).toHaveLength(1);
    expect(ears.listen(tug(), [], 0.1).map((c) => c.shot)).toEqual(["blockOff"]);
    // The burn empties the deck at a stroke; nobody lifts anything.
    ears.listen(aboard, [], 0.1);
    const burning = tug({ mission: { ...MISSION, ...LEAVING("windowClosed") } });
    expect(ears.listen(burning, [], 0.1).map((c) => c.shot)).toEqual(["toneRecall"]);
  });

  it("knocks, hits or crashes by how hard the blow is, from where the hull was struck", () => {
    const struck = (jolt: number, x: number): MiningEvent => ({
      kind: "impact",
      ship: 1,
      with: "rock",
      other: 5,
      at: [900, 0, 0],
      hull: [x, 0, 0],
      push: [1, 0, 0],
      speed: jolt,
      impulse: jolt * 60,
    });
    const ears = still();
    ears.listen(tug(), [], 0.1);
    const cues = [0.6, 5, 40].map((jolt) => ears.listen(tug(), [struck(jolt, 6)], 0.1)[0]!);
    expect(cues.map((c) => c.shot)).toEqual(["knock", "hit", "crash"]);
    expect(cues.every((c) => c.strength! > 0.4 && c.strength! <= 1)).toBe(true);
    expect(panOf(cues[0]!.from!, "pilot", 0)).toBeGreaterThan(0.3);
    const port = ears.listen(tug(), [struck(5, -20)], 0.1)[0]!;
    expect(panOf(port.from!, "pilot", 0)).toBeLessThan(-0.3);
  });

  it("snaps as ice comes loose under its own beam, and lets go once for the face", () => {
    const crazing = (loose: number[]) => firing({ craze: { loose } } as never);
    const faces = [crazing([0, 0]), crazing([1, 0]), crazing([1, 0]), crazing([3, 5])];
    expect(
      heardIn(still(), faces).map((cues) => cues.filter((c) => c === "iceCrack").length),
    ).toEqual([0, 1, 0, 1]);

    const cracked = (ship: number): MiningEvent => ({
      kind: "faceCracked",
      ship,
      rock: 9,
      at: [0, 0, 0],
      water: 3500,
    });
    expect(heardIn(still(), [tug(), tug()], [cracked(1)])[1]).toEqual(["faceCrack", "toneFree"]);
    expect(heardIn(still(), [tug(), tug()], [cracked(2)])[1]).toEqual([]);
  });

  it("feels a drone land on the Meridian only while clamped to her, and not over a wait", () => {
    const line = (...phases: string[]) =>
      ({ drones: phases.map((phase) => ({ phase })) }) as unknown as HarvestState;
    const [flying, landed] = [line("inbound", "holding"), line("unloading", "holding")];
    const at = (harvest: HarvestState, dock: ShipState["dock"], mission = MISSION) =>
      tug({ ship: { dock }, harvest, mission });
    const lands = (...heard: Heard[]) =>
      heardIn(still(), heard)
        .flat()
        .filter((c) => c === "droneLands").length;
    expect(lands(at(flying, "docked"), at(landed, "docked"), at(landed, "docked"))).toBe(1);
    expect(lands(at(flying, "out"), at(landed, "out"))).toBe(0);
    expect(lands(at(flying, "docked"), at(landed, "docked", { ...MISSION, ...WAITED }))).toBe(0);
  });

  it("hears a drone land on the frame that shows the landing, and none as a wait begins", () => {
    /** What a docked player hears when a drone's landing and `lastWait` come with tick 10. */
    const played = (lastWait: MissionState["lastWait"]) => {
      let clock = 0;
      const time = vi.spyOn(performance, "now").mockImplementation(() => clock);
      const session = new Session("", () => {});
      const receive = (msg: object) => session["receive"](msg as InboundMsg);
      const step = (tick: number) => {
        const phase = tick < 10 ? "inbound" : "unloading";
        if (tick === 1 || tick === 10)
          receive({ type: "harvest", tick, sites: [], drones: [{ phase }] });
        const still = { position: [0, 0, 0], velocity: [0, 0, 0], orientation: [0, 0, 0, 1] };
        receive({
          type: "snapshot",
          tick,
          entities: [{ id: 1, kind: "ship", throttle: 0, spin: null, ...still }],
          players: [{ id: 1, ship: 1, seat: "pilot" }],
          ships: [{ ...SHIP, dock: "docked", pilot: 1, cutter: null }],
          mission: { ...MISSION, lastWait: tick < 10 ? null : lastWait },
          asteroids: [],
          blocks: [],
          events: [],
        });
      };
      receive({
        type: "welcome",
        protocolVersion: PROTOCOL_VERSION,
        playerId: 1,
        tickRate: 30,
        rules: RULES,
      });
      const ears = still();
      const shots: [ShotName, number][] = [];
      for (let ticks = 0; clock < 800; clock += 8) {
        while ((ticks + 1) * (1000 / 30) <= clock) step(++ticks);
        const s = session.situation(clock);
        const heard = hear(s, undefined, 0, null, session.upkeep.at(clock));
        for (const { shot } of ears.listen(heard, [], 0.008)) shots.push([shot, s.frame!.tick]);
      }
      time.mockRestore();
      return shots;
    };
    const landings = played(null);
    expect(landings.map(([shot]) => shot)).toEqual(["droneLands"]);
    expect(landings[0]![1]).toBeGreaterThan(9);
    expect(played(WAITED.lastWait!).map(([shot]) => shot)).not.toContain("droneLands");
  });

  it("announces a rock in reach once, not each time the sights cross one", () => {
    const [on, off] = [tug({ lock: true }), tug()];
    expect(heardIn(still(), [off, on, off, on, off, on]).flat()).toEqual(["toneLock"]);
  });

  it("warns about propellant when it runs short, and again only after a while", () => {
    const short = tug({ ship: { propellant: 2.2 } });
    const dry = tug({ ship: { propellant: 0 } });
    expect(heardIn(still(), [tug(), short, tug(), short, dry]).flat()).toEqual([
      "toneCaution",
      "toneWarning",
    ]);
  });

  it("ticks a jet's valve once for each bank that opens, and hisses from its side", () => {
    const jets = new TugJets();
    const ears = still();
    ears.listen(tug({ jets }), [], 0.1);
    jets.update({ push: [-1350, 0, 0], turn: [0, 0, 0] }, 0.02);
    const cues = ears.listen(tug({ jets }), [], 0.02);
    expect(cues.map((c) => c.shot)).toEqual(["jetValve", "jetValve"]);
    // A push to port comes out of the starboard banks, on the pilot's right.
    expect(ears.drives.jets.level).toBeGreaterThan(0.2);
    expect(ears.drives.jets.pan!).toBeGreaterThan(0.2);
  });

  it("sounds each vote as it's cast, and not one that's taken back", () => {
    const frames = [
      docked(),
      docked({}, { wait: 9, waitVotes: [1] }),
      docked({}, { wait: 9, waitVotes: [1] }),
      docked({}, { wait: 9, waitVotes: [1, 2] }),
      docked({}, { wait: 9, waitVotes: [2] }),
      docked({}, { leaveVotes: [2] }),
    ];
    expect(heardIn(still(), frames).map((cues) => cues.join())).toEqual([
      "",
      "toneVote",
      "",
      "toneVote",
      "",
      "toneVote",
    ]);
  });

  it("shuts the tug down for an agreed wait and wakes it after, pumping nothing", () => {
    const ears = still();
    ears.listen({ ...docked(), ship: { ...SHIP, dock: "docked", propellant: 4 } }, [], 0.1);
    expect(ears.drives.lifeSupport.level).toBe(1);
    const cues = [];
    for (let t = 0; t < 5; t += 0.1) {
      for (const { shot } of ears.listen(docked(WAITED), [], 0.1)) cues.push([shot, +t.toFixed(1)]);
      expect(ears.drives.refuel.level).toBe(0);
      expect(ears.drives.lifeSupport.level).toBe(t < 2.75 ? 0.3 : 1);
    }
    expect(cues).toEqual([
      ["toneCarried", 0],
      ["powerDown", 0.5],
      ["powerUp", 2.8],
    ]);
  });

  it("calls all hands when the Meridian leaves: after a vote's tone, and only once the crew is awake", () => {
    const after = (frames: Heard[]) => {
      const ears = still();
      const cues = frames.slice(0, -1).flatMap((f) => ears.listen(f, [], 0.1));
      for (let t = 0; t < 5; t += 0.1) cues.push(...ears.listen(frames.at(-1)!, [], 0.1));
      return cues.map((c) => c.shot).join(" ");
    };
    const [voted, closed] = [docked(LEAVING("voted")), docked(LEAVING("windowClosed"))];
    expect(after([docked(), voted])).toBe("toneCarried toneRecall");
    expect(after([docked(), closed])).toBe("toneRecall");
    const waitedOut = docked({ ...WAITED, ...LEAVING("windowClosed") });
    expect(after([docked(), docked(WAITED), waitedOut])).toBe(
      "toneCarried powerDown powerUp toneRecall",
    );
  });

  it("feels the Meridian's burn through her clamps, and not from outside", () => {
    const ears = still();
    const level = (heard: Heard, meridianDrive: number) => {
      ears.listen({ ...heard, meridianDrive }, [], 0.1);
      return ears.drives.meridianBurn.level;
    };
    expect(level(docked(), 0)).toBe(0);
    expect(level(docked(), 1)).toBeCloseTo(0.3);
    expect(level(docked(), 2)).toBeCloseTo(1);
    expect(level(tug(), 2)).toBe(0);
  });

  it("creaks now and then in a still tug, more when the load comes on and off", () => {
    let seed = 1;
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const creaks = (throttle: (i: number) => number) => {
      const ears = new Ears(random);
      let count = 0;
      for (let i = 0; i < 60 * 600; i++) {
        const cues = ears.listen(tug({ throttle: throttle(i) }), [], 1 / 60);
        count += cues.filter((c) => c.shot === "creak").length;
      }
      return count / 10; // a minute
    };
    const quiet = creaks(() => 0);
    const busy = creaks((i) => (i % 240 < 120 ? 1 : 0));
    expect(quiet).toBeGreaterThan(0.2);
    expect(quiet).toBeLessThan(1.6);
    expect(busy).toBeGreaterThan(quiet * 2);
    expect(busy).toBeLessThan(10);
  });
});

describe("panOf", () => {
  it("puts the deck on the pilot's right, and on the left once they look aft", () => {
    expect(panOf(PLACES.deck, "pilot", 0)).toBeGreaterThan(0.2);
    expect(panOf(PLACES.deck, "pilot", Math.PI)).toBeLessThan(-0.2);
  });

  it("follows the head: turned to starboard, a sound on that side is ahead", () => {
    const right = panOf([20, 1.17, -6.1], "pilot", 0);
    expect(right).toBeGreaterThan(0.5);
    expect(Math.abs(panOf([20, 1.17, -6.1], "pilot", -Math.PI / 2))).toBeLessThan(0.01);
  });
});

describe("the sounds' samples", () => {
  it.each(SHOT_NAMES)("%s starts and ends at zero, peaks at 1 and has no jumps", (name) => {
    for (const samples of makeShot(name)) {
      const jump = samples.reduce(
        (most, v, i) => (i ? Math.max(most, Math.abs(v - samples[i - 1]!)) : 0),
        0,
      );
      const peak = samples.reduce((most, v) => Math.max(most, Math.abs(v)), 0);
      expect(peak).toBeCloseTo(1, 5);
      expect(Math.abs(samples[0]!)).toBeLessThan(1e-3);
      expect(Math.abs(samples.at(-1)!)).toBeLessThan(1e-3);
      expect(jump).toBeLessThan(0.8);
      expect(samples.length / SAMPLE_RATE).toBeLessThan(2);
    }
  });

  it("loops noise with no seam", () => {
    for (const kind of ["white", "brown"] as const) {
      const noise = loopNoise(kind, 1);
      const steps = noise.map((v, i) =>
        Math.abs(v - noise[(i + noise.length - 1) % noise.length]!),
      );
      const usual = Math.sqrt(steps.reduce((sum, v) => sum + v * v, 0) / steps.length);
      expect(steps[0]!).toBeLessThan(usual * 5);
    }
  });
});
