import type {
  BayJob,
  Circuit,
  Deposit,
  RepairStock,
  Resource,
  Symptom,
  SystemAction,
  SystemAlert,
  SystemHint,
  SystemRefusal,
  SystemsState,
  SystemStatus,
  TugSystem,
  ThermalPage,
} from "../state.svelte";

/** The systems in the order of their lights and their keys. */
export const SYSTEMS: readonly TugSystem[] = ["optics", "thermal", "power", "hull", "jets"];

export const SYSTEM_NAMES: Record<TugSystem, string> = {
  optics: "Optics",
  thermal: "Thermal",
  power: "Power",
  hull: "Hull",
  jets: "Jets",
};

/** In the order the server's lists use. */
export const CIRCUITS: readonly Circuit[] = ["laser", "pumps", "jets", "sensors", "lifeSupport"];

export const CIRCUIT_NAMES: Record<Circuit, string> = {
  laser: "Laser",
  pumps: "Pumps",
  jets: "Jets",
  sensors: "Scanners",
  lifeSupport: "Life support",
};

/** What the tug goes without while a circuit is dead. */
export const CIRCUIT_LOSS: Record<Circuit, string> = {
  laser: "no beam",
  pumps: "no cooling",
  jets: "half thrust",
  sensors: "scan at a quarter of the range",
  lifeSupport: "no make-up air",
};

export const ZONE_NAMES: readonly string[] = ["Cockpit", "Cabin", "Cargo tunnel"];
export const HATCH_NAMES: readonly string[] = ["Cockpit – cabin", "Cabin – tunnel"];
/** By the way each jet pushes the tug. */
export const JET_NAMES: readonly string[] = ["Starboard", "Port", "Up", "Down", "Aft", "Forward"];

export const DEPOSITS: readonly Deposit[] = ["frost", "film", "grit"];
export const DEPOSIT_INFO: Record<Deposit, { name: string; from: Resource }> = {
  frost: { name: "Frost", from: "ice" },
  film: { name: "Metal film", from: "iron" },
  grit: { name: "Grit", from: "platinum" },
};

/** Worst last. */
const STATUS_ORDER: readonly SystemStatus[] = [
  "nominal",
  "advisory",
  "caution",
  "warning",
  "failed",
];
export const STATUS_WORDS: Record<SystemStatus, string> = {
  nominal: "Normal",
  advisory: "Note",
  caution: "Caution",
  warning: "Warning",
  failed: "Failed",
};

/** Whether `status` asks someone to do something. */
export function urgent(status: SystemStatus): boolean {
  return STATUS_ORDER.indexOf(status) >= STATUS_ORDER.indexOf("caution");
}

/** What the sensors report in a few words, and what that means for the crew. */
const SYMPTOMS: Record<Symptom, { short: string; effect?: string }> = {
  beamDim: { short: "Laser window dirty", effect: "the beam gets through weaker" },
  windowHot: { short: "Laser window overheating" },
  windowCracked: {
    short: "Laser window cracked",
    effect: "no beam until the bay fits a new window",
  },
  windowWork: { short: "Laser window being cleaned" },
  sinkHot: { short: "Heat sink filling up" },
  sinkFull: { short: "Heat sink full", effect: "no beam until the sink cools" },
  coolantLow: { short: "Coolant leaking out" },
  flowLow: { short: "Coolant flow low", effect: "the laser is losing power" },
  noFlow: { short: "Coolant pumps without power", effect: "no beam" },
  panelShut: { short: "Radiator panel shut off" },
  onPumpB: { short: "Coolant on pump B" },
  currentHigh: { short: "Laser current surging", effect: "ease the beam off" },
  mainOpen: { short: "Main breaker open", effect: "the tug has no power" },
  breakerOpen: { short: "Breaker tripped" },
  circuitBurnt: { short: "Circuit burnt out", effect: "the bay fits a new one" },
  onBusB: { short: "Power on bus B", effect: "the laser runs at 70%" },
  onSpareHarness: { short: "Circuit on its spare harness" },
  makeupFlowing: { short: "Cabin losing air" },
  pressureLow: { short: "Cabin pressure falling" },
  helmetsOn: { short: "Helmets on", effect: "the cockpit's pressure is too low to breathe" },
  hatchShut: { short: "Cabin hatch shut" },
  jetHot: { short: "Jets running hot" },
  jetStuck: { short: "Jet stuck on", effect: "the tug is being pushed" },
  jetOut: { short: "A jet is off line" },
};

function wording({ symptom, status }: SystemAlert): { short: string; effect?: string } {
  if (symptom === "coolantLow" && status === "advisory") {
    return { short: "Coolant low but holding" };
  }
  if (symptom === "breakerOpen" && status === "advisory") {
    return { short: "Breaker opened by hand" };
  }
  if (symptom === "sinkHot" && status === "warning") {
    return { short: "Heat sink nearly full", effect: "the laser is losing power" };
  }
  if (symptom === "pressureLow" && status === "advisory") {
    return { short: "A closed-off zone is losing air" };
  }
  return SYMPTOMS[symptom];
}

/** What an alert says in a few words. */
export function alertShort(alert: SystemAlert): string {
  return wording(alert).short;
}

/** What an alert says, as far as the sensors know. */
export function alertText(alert: SystemAlert): string {
  const { short, effect } = wording(alert);
  return effect ? `${short} · ${effect}` : short;
}

/** One thing about the tug's systems that someone should deal with. */
export interface SystemWarning {
  system: TugSystem;
  /** Act soon, or act now. */
  severity: "caution" | "warning";
  /** A few words, short enough to stand beside the crosshair. */
  text: string;
}

/** Everything about our tug's systems that asks for a hand, worst first. */
export function systemWarnings(tug: SystemsState | null): readonly SystemWarning[] {
  return (tug?.alerts ?? [])
    .filter((alert) => urgent(alert.status))
    .map((alert) => ({
      system: alert.system,
      severity: alert.status === "caution" ? "caution" : "warning",
      text: alertShort(alert),
    }));
}

const FIND_SHORT = [
  "Open every breaker, then close the main breaker.",
  "Close the breakers one at a time. The circuit that trips the main has the short: open its breaker again.",
  "Reroute that circuit onto its spare harness, then close its breaker.",
  "If the first two circuits both trip the main, bus A is at fault: switch to bus B and test again.",
];
const FIND_HOLE = [
  "Shut both hatches and watch the three zones: the pressure falls in the zone with the hole. If make-up air keeps flowing, the hole is in the cockpit.",
  "Probe that zone's panels. The loudest panel has the hole.",
  "Patch the panel: Kapton slows the leak to a fifth at once, epoxy seals the hole after 30 s.",
  "Open the hatches again.",
];
const COOL_SINK = [
  "Open the vent: it boils feedwater off to space and cools the sink fast.",
  "Or hold fire and let the radiators catch up.",
];

/** How to find the cause of what the sensors report, and what to do about it. */
const PROCEDURES: Partial<Record<Symptom, readonly string[]>> = {
  beamDim: [
    "See what covers most of the window, and use the remedy beside it.",
    "The slide changes only while the laser is off: hold fire first. If your crewmate has the beam and is away, open the laser's breaker instead.",
  ],
  windowHot: [
    "Hold fire if the window is near its cracking point.",
    "See what covers most of the window, and use the remedy beside it.",
  ],
  sinkHot: COOL_SINK,
  sinkFull: COOL_SINK,
  coolantLow: [
    "Shut one radiator panel and watch for a few seconds how fast the coolant falls.",
    "If the coolant still falls, open that panel again and shut the next one.",
    "Leave the leaking panel shut. The bay fits a new panel.",
  ],
  flowLow: [
    "Check the coolant. If the coolant is falling, a radiator panel leaks: find that panel first.",
    "If the coolant is steady, pump A is wearing out: switch to pump B.",
  ],
  noFlow: ["Close the pumps' breaker, or the main breaker, on the Power panel."],
  currentHigh: ["Hold fire for a few seconds, before the laser's breaker trips.", "Then cut on."],
  mainOpen: FIND_SHORT,
  breakerOpen: ["Close the tripped breaker."],
  makeupFlowing: FIND_HOLE,
  pressureLow: FIND_HOLE,
  helmetsOn: FIND_HOLE,
  jetHot: ["Let the tug coast for a while, or switch the hottest jet off to cool."],
  jetStuck: [
    "Switch the hottest jet off: a jet that never stops firing runs hotter than the rest.",
  ],
};

/**
 * The rest of a search whose first step has quietened its own alert: with the
 * loads shed the main breaker holds, and with the hatches shut the make-up
 * air may stop.
 */
const UNDER_WAY: Partial<Record<Symptom, readonly string[]>> = {
  breakerOpen: [
    "To trace a short, close the breakers one at a time. The circuit that trips the main has the short: open its breaker again.",
    ...FIND_SHORT.slice(2),
  ],
  hatchShut: [
    "To find a leak, watch the three zones: the pressure falls in the zone with the hole. If make-up air keeps flowing, the hole is in the cockpit.",
    ...FIND_HOLE.slice(1),
  ],
};

/** What to do about `alert`, step by step, if there is something to do. */
export function stepsFor(alert: SystemAlert): readonly string[] | undefined {
  return (urgent(alert.status) ? PROCEDURES : UNDER_WAY)[alert.symptom];
}

export function hintText(hint: SystemHint): string {
  switch (hint.kind) {
    case "window":
      return "the laser window";
    case "circuit":
      return `the ${CIRCUIT_NAMES[hint.circuit].toLowerCase()} circuit`;
    case "busA":
      return "bus A";
    case "radiatorPanel":
      return `radiator panel ${hint.panel + 1}`;
    case "pumpA":
      return "pump A";
    case "zone":
      return `the hull around the ${ZONE_NAMES[hint.zone]?.toLowerCase()}`;
    case "jet":
      return `the ${JET_NAMES[hint.jet]?.toLowerCase()} jet`;
  }
}

export function hintSystem(hint: SystemHint): TugSystem {
  switch (hint.kind) {
    case "window":
      return "optics";
    case "circuit":
    case "busA":
      return "power";
    case "radiatorPanel":
    case "pumpA":
      return "thermal";
    case "zone":
      return "hull";
    case "jet":
      return "jets";
  }
}

/** The system that `action` is about. */
export function actionSystem(action: SystemAction): TugSystem {
  switch (action.kind) {
    case "purge":
    case "warmWindow":
    case "indexSlide":
      return "optics";
    case "setPanel":
    case "setPump":
    case "setVent":
      return "thermal";
    case "setMain":
    case "setBreaker":
    case "setBus":
    case "reroute":
      return "power";
    case "setHatch":
    case "probe":
    case "patch":
      return "hull";
    case "setJet":
      return "jets";
  }
}

/** What a crew member did, to follow their name: "P2 purged the laser window". */
export function actionText(action: SystemAction): string {
  switch (action.kind) {
    case "purge":
      return "purged the laser window";
    case "warmWindow":
      return "is warming the laser window";
    case "indexSlide":
      return "changed the laser's cover slide";
    case "setPanel":
      return `${action.open ? "opened" : "shut"} radiator panel ${action.panel + 1}`;
    case "setPump":
      return `switched to coolant pump ${action.pump.toUpperCase()}`;
    case "setVent":
      return `${action.open ? "opened" : "shut"} the heat vent`;
    case "setMain":
      return `${action.closed ? "closed" : "opened"} the main breaker`;
    case "setBreaker":
      return `${action.closed ? "closed" : "opened"} the ${CIRCUIT_NAMES[action.circuit].toLowerCase()} breaker`;
    case "setBus":
      return `switched to bus ${action.bus.toUpperCase()}`;
    case "reroute":
      return `rerouted the ${CIRCUIT_NAMES[action.circuit].toLowerCase()} circuit`;
    case "setHatch":
      return `${action.open ? "opened" : "shut"} the ${HATCH_NAMES[action.hatch]?.toLowerCase()} hatch`;
    case "probe":
      return `probed ${panelName(action.zone, action.panel)}`;
    case "patch":
      return `put ${action.patch === "epoxy" ? "epoxy" : "Kapton"} on ${panelName(action.zone, action.panel)}`;
    case "setJet":
      return `switched the ${JET_NAMES[action.jet]?.toLowerCase()} jet ${action.enabled ? "on" : "off"}`;
  }
}

/** A hull panel, as the crew calls it: "cabin panel 4". */
export function panelName(zone: number, panel: number): string {
  return `${ZONE_NAMES[zone]?.toLowerCase()} panel ${panel + 1}`;
}

/** Why the tug didn't do `action`. */
export function refusalText(action: SystemAction, reason: SystemRefusal): string {
  switch (reason) {
    case "noSuchPart":
      return "The tug has no such part.";
    case "laserOn":
      return "The slide changes only while the laser is off. Hold fire, or open the laser's breaker.";
    case "noPower":
      return "The laser has no power, so its beam can't warm the window.";
    case "busy":
      if (action.kind === "probe") return "The probe is still listening at the last panel.";
      if (action.kind === "reroute") {
        return "The Meridian's bay has the tug, and that circuit needs no new harness.";
      }
      return "The window is still busy with the last job.";
    case "live":
      return "The breaker must be open before its circuit is rerouted.";
    case "burnt":
      return "The circuit is burnt out. The Meridian's bay fits a new one.";
    case "alreadyPatched":
      return "That panel already has a patch.";
    case "noneLeft":
      return NONE_LEFT[action.kind] ?? "None left.";
  }
}

const NONE_LEFT: Partial<Record<SystemAction["kind"], string>> = {
  purge: "No purge gas left. The Meridian restocks it.",
  indexSlide: "No cover slides left. The Meridian restocks them.",
  setVent: "No feedwater left for the vent. The Meridian restocks it.",
  reroute: "The circuit is already on its spare harness.",
  patch: "None of those patches left. The Meridian restocks them.",
};

export function bayJobText(job: BayJob): string {
  switch (job.kind) {
    case "topUpLoop":
      return "Top up coolant and feedwater";
    case "restockHull":
      return "Restock air and patches";
    case "restockOptics":
      return "Restock purge gas and slides";
    case "cleanWindow":
      return "Clean the laser window";
    case "rewire":
      return `Re-wrap the ${CIRCUIT_NAMES[job.circuit].toLowerCase()} harness`;
    case "replaceWindow":
      return "Fit a new laser window";
    case "replaceCircuit":
      return `Replace the ${CIRCUIT_NAMES[job.circuit].toLowerCase()} circuit`;
    case "replaceHarness":
      return `New spare harness for the ${CIRCUIT_NAMES[job.circuit].toLowerCase()} circuit`;
    case "replacePanel":
      return `Replace radiator panel ${job.panel + 1}`;
    case "replacePump":
      return "Replace coolant pump A";
    case "replaceJet":
      return `Replace the ${JET_NAMES[job.jet]?.toLowerCase()} jet`;
    case "plateHole":
      return `Plate over ${panelName(job.zone, job.panel)}`;
    case "repairBus":
      return "Repair bus A";
    case "lineup":
      return "Set every switch back to normal";
  }
}

/** Parts, in words: "8 t nickel-iron", "1 laser crystal". */
export function stockParts(stock: RepairStock): string[] {
  return [
    stock.nickelIron > 0 && `${stock.nickelIron} t nickel-iron`,
    stock.laserCrystals > 0 &&
      `${stock.laserCrystals} laser crystal${stock.laserCrystals === 1 ? "" : "s"}`,
    stock.electronics > 0 &&
      `${stock.electronics} set${stock.electronics === 1 ? "" : "s"} of electronics`,
  ].filter((part) => part !== false);
}

export function stockText(stock: RepairStock): string {
  return stockParts(stock).join(" · ") || "nothing";
}

/** Seconds between two samples of a trend; the server's `TREND_INTERVAL`. */
const TREND_INTERVAL = 2;
/** Seconds a rate is taken over: long enough to steady, short enough to answer a switch. */
const RATE_OVER = 6;

/** How fast the newest end of a trend moves, per minute; null until there's enough of the trend. */
export function ratePerMinute(trend: readonly number[]): number | null {
  const steps = Math.min(RATE_OVER / TREND_INTERVAL, trend.length - 1);
  if (steps < 1) return null;
  return ((trend.at(-1)! - trend.at(-1 - steps)!) / (steps * TREND_INTERVAL)) * 60;
}

/** What the heat sink holds the beam to, in a line: how long it can fire, or how long it must wait. */
export function heatOutlook(page: ThermalPage): { text: string; caution: boolean } {
  const { restIn, readyIn, sink, derateFrom } = page;
  if (restIn !== null) {
    return { text: `The beam must rest in ${span(restIn)} at this rate.`, caution: false };
  }
  if (readyIn !== null) {
    return { text: `The heat sink's caution light goes out in ${span(readyIn)}.`, caution: true };
  }
  if (sink >= derateFrom) {
    return { text: "The heat sink is nearly full, so the laser loses power.", caution: true };
  }
  return { text: "The heat sink isn't filling.", caution: false };
}

/** Seconds in words: "42 s", "2 min 5 s". */
function span(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  const rest = Math.round(seconds % 60);
  if (minutes === 0) return `${rest} s`;
  return rest === 0 ? `${minutes} min` : `${minutes} min ${rest} s`;
}
