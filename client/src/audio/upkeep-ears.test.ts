import { describe, expect, it } from "vite-plus/test";

import type { SystemAction } from "../net/protocol/SystemAction";
import type { SystemAlert } from "../net/protocol/SystemAlert";
import type { SystemEvent } from "../net/protocol/SystemEvent";
import type { SystemsState } from "../net/protocol/SystemsState";
import type { SystemStatus } from "../net/protocol/SystemStatus";
import type { TugSystem } from "../net/protocol/TugSystem";
import { SYSTEMS } from "../ui/systems/words";
import type { Heard } from "./heard";
import { LOOPS, type LoopInput } from "./loops";
import { UpkeepEars } from "./upkeep-ears";

type Lights = Partial<Record<TugSystem, SystemStatus>>;

/** The tug's systems with `lights` lit, and the crew at the panels of `open`. */
function systems(lights: Lights = {}, open: TugSystem[] = [], alerts: SystemAlert[] = []) {
  return {
    ship: 1,
    lights: SYSTEMS.map((system) => lights[system] ?? "nominal"),
    alerts,
    switches: { main: true, breakers: [true, true, true, true, true] },
    panels: open.map((system) => ({ player: 1, system })),
  } as unknown as SystemsState;
}

function tug(change: Partial<Heard> = {}, dock = "out"): Heard {
  return {
    ship: { id: 1, dock },
    systems: systems(),
    log: [],
    probes: [],
    ...change,
  } as unknown as Heard;
}

/** One player's ears over time, a tenth of a second a frame. */
class Crew {
  readonly ears = new UpkeepEars();
  private last: Heard | null = null;
  private clock = 0;
  /** Lets `seconds` pass with things as in `now`, and gives what sounded and when. */
  hear(now: Heard, seconds = 0.1): string[] {
    const heard: string[] = [];
    for (let t = 0; t < seconds - 1e-6; t += 0.1) {
      this.clock += 0.1;
      for (const cue of this.ears.listen(this.last, now, this.clock)) {
        heard.push(seconds > 0.1 ? `${cue.shot}@${Math.round(t)}` : cue.shot);
      }
      this.last = now;
    }
    return heard;
  }
}

const lit = (lights: Lights, open: TugSystem[] = []) => tug({ systems: systems(lights, open) });
const did = (...actions: SystemAction[]) =>
  tug({ log: actions.map((action, id) => entry(id, { kind: "acted", player: 1, action })) });
const entry = (id: number, event: SystemEvent, ship = 1) => ({ id, at: 0, ship, event });

describe("the systems' alarms", () => {
  it("sound different for a caution, a warning and a failure", () => {
    const crew = new Crew();
    crew.hear(tug(), 1);
    expect(crew.hear(lit({ thermal: "caution" }), 3)).toEqual(["toneCaution@0"]);
    expect(crew.hear(lit({ thermal: "warning" }), 3)).toEqual(["toneWarning@0"]);
    expect(crew.hear(lit({ thermal: "failed" }), 3)).toEqual(["toneFailure@0"]);
    expect(crew.hear(lit({ thermal: "failed", hull: "advisory" }), 3)).toEqual([]);
  });

  it("come again until someone opens that system's panel, then stay quiet unless things get worse", () => {
    const crew = new Crew();
    crew.hear(tug(), 1);
    expect(crew.hear(lit({ hull: "warning" }), 30)).toEqual([
      "toneWarning@0",
      "toneWarning@12",
      "toneWarning@24",
    ]);
    expect(crew.hear(lit({ hull: "warning" }, ["thermal"]), 20)).toHaveLength(2);
    expect(crew.hear(lit({ hull: "warning" }, ["hull"]), 60)).toEqual([]);
    expect(crew.hear(lit({ hull: "warning" }), 60)).toEqual([]);
    expect(crew.hear(lit({ hull: "failed" }), 3)).toEqual(["toneFailure@0"]);
  });

  it("sound the worst of several at once", () => {
    const crew = new Crew();
    crew.hear(tug(), 1);
    const dark = lit({ optics: "caution", power: "failed", thermal: "warning" });
    expect(crew.hear(dark, 5)).toEqual(["toneFailure@0"]);
  });

  it("aren't set off again by a gauge hovering at its limit", () => {
    const crew = new Crew();
    crew.hear(tug(), 1);
    const [on, off] = [lit({ optics: "caution" }), tug()];
    const heard = Array.from({ length: 10 }, () => [...crew.hear(on, 1), ...crew.hear(off, 1)]);
    expect(heard.flat()).toEqual(["toneCaution@0"]);
    crew.hear(off, 12);
    expect(crew.hear(on)).toEqual(["toneCaution"]);
  });

  it("wait their turn for what was wrong before the player came aboard, and rest at the Meridian", () => {
    expect(new Crew().hear(lit({ jets: "warning" }), 20)).toEqual(["toneWarning@12"]);
    const docked = tug({ systems: systems({ jets: "warning" }) }, "docked");
    expect(new Crew().hear(docked, 60)).toEqual([]);
  });
});

describe("the systems' switches", () => {
  it("sound once each as the crew work them, and a breaker that trips cracks", () => {
    const crew = new Crew();
    crew.hear(tug());
    const heard = did(
      { kind: "setBreaker", circuit: "laser", closed: true },
      { kind: "setPanel", panel: 1, open: false },
      { kind: "setHatch", hatch: 0, open: false },
      { kind: "setPump", pump: "b" },
      { kind: "purge" },
      { kind: "warmWindow" },
    );
    expect(crew.hear(heard)).toEqual(["breaker", "valve", "hatch", "pumpOver", "purge"]);
    expect(crew.hear(heard)).toEqual([]);
    const tripped = tug({ log: [entry(6, { kind: "tripped", circuit: null })] });
    expect(crew.hear(tripped)).toEqual(["breakerTrip"]);
  });

  it("are silent on the other tug, and for what happened before the player came aboard", () => {
    const log = [entry(3, { kind: "tripped", circuit: null }, 2)];
    const crew = new Crew();
    crew.hear(tug());
    expect(crew.hear(tug({ log }))).toEqual([]);
    expect(new Crew().hear(did({ kind: "purge" }))).toEqual([]);
  });

  it("turn the carousel until the new slide is in", () => {
    const crew = new Crew();
    crew.hear(tug());
    const { log } = did({ kind: "indexSlide" });
    const work = { system: "optics", status: "advisory", symptom: "windowWork" } as const;
    expect(crew.hear(tug({ log, systems: systems({}, [], [work]) }), 3)).toEqual(["slideTurn@0"]);
    expect(crew.hear(tug({ log }))).toEqual(["slideIn"]);
    expect(crew.hear(tug({ log }), 5)).toEqual([]);
  });

  it("stop the cab's fans when the main breaker or life support's is open", () => {
    const level = (main: boolean, fans: boolean) => {
      const switches = { main, breakers: [true, true, true, true, fans] };
      const state = { ...systems(), switches } as unknown as SystemsState;
      return LOOPS.lifeSupport.drive({ ...tug({ systems: state }), waiting: false } as LoopInput)
        .level;
    };
    expect(level(true, true)).toBe(1);
    expect(level(false, true)).toBeLessThan(0.2);
    expect(level(true, false)).toBeLessThan(0.2);
  });
});

describe("the hull probe", () => {
  it("hisses louder nearer the hole, and only touches a sound panel", () => {
    const crew = new Crew();
    crew.hear(tug());
    const read = (signal: number) => {
      const cues = crew.ears.listen(tug(), tug({ probes: [{ zone: 1, panel: 0, signal }] }), 9);
      expect(cues[0]?.shot).toBe("probeTouch");
      return cues.find((cue) => cue.shot === "probeHiss")?.strength ?? 0;
    };
    expect(read(0)).toBe(0);
    expect(read(0.1)).toBeGreaterThan(0.1);
    // One panel nearer has to be plainly louder: 4 dB or more.
    expect(read(0.4) / read(0.2)).toBeGreaterThan(1.58);
    expect(read(1)).toBe(1);
  });
});
