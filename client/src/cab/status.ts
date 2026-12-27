import { voteCall } from "../game/board";
import { fits, holdRoom, workedOut } from "../game/errand";
import { dronesIdle } from "../game/harvest";
import { formatDistance, formatTonnes, RESOURCE_INFO } from "../game/resources";
import type { WayRound } from "../game/way-round";
import { keyLabel } from "../input/key-map";
import type { Blocked } from "../net/protocol/Blocked";
import type { CutterState } from "../net/protocol/CutterState";
import type { Seat } from "../net/protocol/Seat";
import { BLOCKED, CATCH_NEAR, CRAZE_CHECK, mustMoveRound, REGIME } from "../ui/cutting";
import { hintSystem, hintText, SYSTEM_NAMES, SYSTEMS, systemWarnings } from "../ui/systems/words";
import type { CabData } from "./cab-data";
import { holdBand, inBeam, moveInto, onScanned, ROOF_LINED_UP, type Tone } from "./readouts";

export interface Status {
  text: string;
  tone: Tone;
}

/** The keys that pick a block. */
const BLOCKS = `${keyLabel("block1")}, ${keyLabel("block2")} or ${keyLabel("block3")}`;

const SWITCH = keyLabel("switchSeat");

/** The way round a rock to ice that can be crazed, for whoever flies there. */
function roundText({ way, degrees }: WayRound, flies: boolean, alone: boolean): string {
  if (degrees === 0) return `Clear of the cracked face · ${keyLabel("scan")} scans this side`;
  const who = flies ? "fly" : alone ? `${SWITCH}, fly` : "pilot flies";
  return `Too near a cracked face · ${who} ${degrees}° ${way}`;
}

/** Where to look when one of the tug's systems wants a hand. */
function repairOf({ s: { systems } }: CabData): Status | null {
  const worst = systemWarnings(systems)[0];
  if (systems?.hint) {
    const key = SYSTEMS.indexOf(hintSystem(systems.hint)) + 1;
    return {
      text: `Take a look at ${hintText(systems.hint)} · ${keyLabel("systems")}, then ${key}`,
      tone: "accent",
    };
  }
  if (!worst) return null;
  const name = SYSTEM_NAMES[worst.system];
  return {
    text: `${name} trouble · ${keyLabel("systems")}, then ${SYSTEMS.indexOf(worst.system) + 1}`,
    tone: "caution",
  };
}

/** Why the beam is paused, and what whoever reads it can do. */
function blockedText(blocked: Blocked, flies: boolean, alone: boolean): string {
  const words = BLOCKED[blocked];
  if (flies) return words.pilot;
  return alone ? (words.alone ?? words.cutter) : words.cutter;
}

/**
 * What to do about a beam that is too weak because its spot is out of focus:
 * the tug moves the way the windscreen says, or a hand in the cutter's seat
 * (`focuses`) brings the focus to the tug. Null while the standoff is right.
 */
function refocus(c: CutterState, focuses: boolean): string | null {
  const move = moveInto(holdBand(c), c.standoff);
  if (!move || (c.regime !== "dross" && c.regime !== "soak")) return null;
  const wrong = c.regime === "dross" ? "Melt refreezes" : "Too cold";
  const [way, focus] =
    move.way === "back" ? ["back off", "focus nearer"] : ["close in", "focus further"];
  // Past the material's own band no focus is tight enough.
  const either = focuses && moveInto(c.band, c.standoff) === null;
  return `${wrong} · ${either ? `${focus} or ` : ""}${way} ${move.metres} m`;
}

/** The one line on `seat`'s Main screen that tells its crew what to do next. */
export function statusOf(data: CabData, seat: Seat): Status {
  const { s, ship, target, approach, tasks } = data;
  const { rules, scan, load } = s;
  const c = ship.cutting;
  const lone = s.canPilot && s.canCut;
  const flies = seat === "pilot";
  const pilot = flies || lone;
  const cutter = !flies || lone;
  /** The cutter's Main with one player aboard: the line can't send a pilot who isn't there. */
  const alone = lone && !flies;
  // What a crewmate just did takes the line for a few seconds.
  if (s.news) return { text: s.news.text, tone: s.news.answers ? "caution" : "accent" };
  if (ship.dock === "docked") {
    const phase = s.mission?.phase;
    if (phase === "departing" || phase === "complete") {
      return { text: "The Meridian is leaving · the tug rides along", tone: "accent" };
    }
    if (s.launchHeld) {
      return { text: "Can't launch · the other tug is crossing ahead", tone: "caution" };
    }
    const call = s.mission && voteCall(s.mission, s.players, s.me?.id ?? null);
    if (call) return { text: call, tone: "accent" };
    if (phase === "shop") {
      return {
        text: `Between stops · ${keyLabel("shop")} for the shop and its vote`,
        tone: "accent",
      };
    }
    return {
      text: pilot
        ? `Docked · ${keyLabel("launch")} to launch · ${keyLabel("board")} for the departure board`
        : `Docked · your pilot launches · ${keyLabel("board")} for the departure board`,
      tone: "nominal",
    };
  }
  if (ship.dock === "berthing") {
    return { text: "Berthing · the Meridian draws the tug in", tone: "accent" };
  }
  if (tasks[seat] === "docking" && approach) {
    const limit = rules?.berthSpeed ?? 5;
    const { closing, across, roll } = approach;
    if (across === "nose") {
      const text = `Point the nose up the bay · look up it, hold ${keyLabel("turn")}`;
      return { text, tone: "ink" };
    }
    // The berth takes a tug at any roll, so its speed comes first.
    if (closing <= limit && roll !== null && Math.abs(roll) > ROOF_LINED_UP) {
      const keys = `${keyLabel("rollLeft")} or ${keyLabel("rollRight")}`;
      return { text: `Fly up the bay · ${keys} brings the roof in line`, tone: "ink" };
    }
    return { text: `Fly up the bay · the berth catches under ${limit} m/s`, tone: "ink" };
  }
  const repair = repairOf(data);
  // Whoever has the beam on a job keeps that job's line.
  if (repair && (c.mode === "idle" || !cutter)) return repair;
  if (c.mode === "kerf") {
    if (c.blocked) return { text: blockedText(c.blocked, flies, alone), tone: "caution" };
    if (!cutter) return { text: "Your cutter is cutting · hold the tug here", tone: "ink" };
    const cue = refocus(c, !flies) ?? REGIME[c.regime].cue;
    const text = c.auto ? "The auto-cutter holds the window" : cue;
    return { text, tone: c.regime === "window" ? "ink" : "caution" };
  }
  if (c.mode === "crazing") {
    if (c.blocked) return { text: blockedText(c.blocked, flies, alone), tone: "caution" };
    if (!cutter) return { text: "Your cutter crazes the face · hold the tug here", tone: "ink" };
    if (c.progress >= (rules?.minLoose ?? 1)) {
      return {
        text: `${keyLabel("craze")} calls the face done · more loose, more water`,
        tone: "nominal",
      };
    }
    if (c.auto) return { text: "The auto-cutter crazes every other cell", tone: "ink" };
    return {
      text: c.firing
        ? "Heat every other cell · hot by cold cracks ice"
        : `Hold ${keyLabel("fire")} to fire · heat every other cell`,
      tone: "ink",
    };
  }
  if (c.mode === "despin") {
    if (mustMoveRound(c)) {
      return {
        text: flies
          ? "Block spins along the beam · fly round it"
          : alone
            ? `Block spins along the beam · ${keyLabel("switchSeat")} to fly round`
            : "Block spins along the beam · your pilot moves",
        tone: "caution",
      };
    }
    return {
      text: c.auto
        ? "The auto-cutter stops the block's spin"
        : `Aim at the mark · ${keyLabel("fire")} fires a pulse`,
      tone: "ink",
    };
  }
  const block = ship.catch;
  if (block && block.distance <= CATCH_NEAR) {
    const text = {
      ready: "Catching the block",
      noRoom: "The block doesn't fit · take the load home",
      outOfReach: `Bring the deck under the block · ${formatDistance(block.distance)} to go`,
      tooFast: `Match the block's drift · under ${rules?.catchSpeed ?? 0.5} m/s`,
      tumbling: cutter
        ? `The block tumbles · ${keyLabel("despin")} to stop its spin`
        : "The block tumbles · your cutter stops its spin",
    }[block.check];
    return { text, tone: block.check === "ready" ? "nominal" : "ink" };
  }
  if (ship.dock === "alongside" && load > 0) {
    return { text: "Alongside · unloading into the Meridian", tone: "accent" };
  }
  if (s.hauling)
    return { text: "Hold full · take the load to the Meridian's bay", tone: "caution" };
  // A crew's cutter picks the next block meanwhile.
  if (block && block.check !== "noRoom" && (pilot || !scan)) {
    const act = flies
      ? "bring the deck to it"
      : pilot
        ? `${SWITCH} to fly there`
        : "your pilot flies there";
    return { text: `Freed block ${formatDistance(block.distance)} off · ${act}`, tone: "accent" };
  }
  if (tasks[seat] === "blocks" && data.scanned && !onScanned(data)) {
    // The page lists the scanned rock's blocks, whatever is at the crosshair.
    const reach = target?.inRange && target.inArc;
    const next = reach
      ? `${keyLabel("scan")} scans this rock`
      : `that rock is ${formatDistance(data.scanned.distance)} away`;
    return { text: `The last scan's list · ${next}`, tone: "ink" };
  }
  if (scan && target?.asteroid.id === scan.rock) {
    const name = RESOURCE_INFO[scan.resource].name;
    const ice = c.crazeCheck === "ready";
    const room = holdRoom(s);
    if (!ice && load > 0 && scan.blocks.length > 0 && scan.blocks.every((b) => b.tonnes > room)) {
      return { text: "No block here fits · take the load home", tone: "ink" };
    }
    if (scan.blocks.length > 0 || ice) {
      if (rules && !inBeam(target, s)) {
        const range = `${rules.beamRange} m`;
        const move = pilot ? `close to ${range} to cut` : `your pilot closes to ${range}`;
        return { text: `${name} scanned · ${move}`, tone: "ink" };
      }
      if (!cutter) {
        const picks = ice ? "your cutter picks the job" : "your cutter picks a block";
        return { text: `${name} scanned · ${picks}`, tone: "ink" };
      }
      const keys = !ice
        ? `face scanned · ${BLOCKS} cuts a block`
        : scan.blocks.length > 0
          ? `· ${BLOCKS} cuts a block · ${keyLabel("craze")} crazes`
          : `· ${keyLabel("craze")} crazes the face for the drones`;
      return { text: `${name} ${keys}`, tone: "nominal" };
    }
    if (data.round) return { text: roundText(data.round, flies, alone), tone: "ink" };
    if (c.crazeCheck && !workedOut(target.asteroid)) {
      return { text: CRAZE_CHECK[c.crazeCheck], tone: "ink" };
    }
  }
  if (target && !workedOut(target.asteroid) && data.errand === null) {
    const name = RESOURCE_INFO[target.asteroid.resource].name;
    if (target.inRange && target.inArc) {
      return cutter
        ? { text: `${name} in reach · ${keyLabel("scan")} scans the face`, tone: "nominal" }
        : { text: `${name} in reach · hold here for the scan`, tone: "ink" };
    }
    if (target.inRange) {
      return {
        text: flies
          ? `Out of the beam's arc · look at the rock, hold ${keyLabel("turn")}`
          : alone
            ? `Out of the beam's arc · ${keyLabel("switchSeat")} to fly`
            : `Out of the beam's arc · your pilot turns to it`,
        tone: "ink",
      };
    }
    const left = `${name} · ${formatTonnes(target.asteroid.remaining)} t`;
    const range = `${Math.round(target.reach)} m`;
    return {
      text: pilot
        ? `${left} · close to ${range} to scan`
        : `${left} · your pilot closes to ${range}`,
      tone: "ink",
    };
  }
  if (data.errand === "home") {
    const rock = target ?? data.prospect;
    const why =
      rock && !fits(holdRoom(s), rock.asteroid) ? "No more blocks fit" : "Nothing near to cut";
    const act = pilot ? `take the ${formatTonnes(load)} t home` : "your pilot takes it home";
    return { text: `${why} · ${act}`, tone: "accent" };
  }
  if (data.errand === "rock" && data.prospect) {
    const metres = formatDistance(data.prospect.distance);
    if (target) {
      const why = workedOut(target.asteroid) ? "Worked out" : "No block here fits";
      return { text: `${why} · the next rock is ${metres} off`, tone: "ink" };
    }
    const act = flies
      ? `look to its mark, hold ${keyLabel("ahead")}`
      : pilot
        ? `${SWITCH} to fly there`
        : "your pilot flies there";
    return { text: `Nearest rock ${metres} · ${act}`, tone: "ink" };
  }
  if (ship.dock === "alongside" && flies) {
    return {
      text: `Alongside · look where you want to go and hold ${keyLabel("ahead")}`,
      tone: "ink",
    };
  }
  if (data.harvest && dronesIdle(data.harvest)) {
    return { text: "The drones are idle · craze an ice face", tone: "ink" };
  }
  return { text: "Look at a rock to pick it out", tone: "ink" };
}
