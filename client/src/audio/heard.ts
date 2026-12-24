import type { TugJets } from "../game/jets";
import type { Situation } from "../game/session";
import type { Target } from "../game/targeting";
import type { CampaignState } from "../net/protocol/CampaignState";
import type { HarvestState } from "../net/protocol/HarvestState";
import type { MissionState } from "../net/protocol/MissionState";
import type { Rules } from "../net/protocol/Rules";
import type { ScanState } from "../net/protocol/ScanState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";
import type { SystemsState } from "../net/protocol/SystemsState";
import type { SystemsView } from "../ui/systems/view";

/**
 * Everything the sounds are made from: one frame of the player's own tug.
 * Vacuum carries no sound, so nothing about the other tug or the rocks is here
 * unless it touches the hull. The Meridian's drive is heard only through her
 * clamps (`meridianBurn` in loops.ts).
 */
export interface Heard {
  /** The player's tug. */
  ship: ShipState;
  seat: Seat;
  rules: Rules;
  /** The stop and its departure board. */
  mission: MissionState | null;
  /** What the expedition owns and researches. */
  campaign: CampaignState | null;
  /** The Meridian's ice drones: a docked tug feels one land on her. */
  harvest: HarvestState | null;
  /** The Meridian's drive: 0 is off, 1 lit, 2 full thrust. */
  meridianDrive: number;
  /** Main drive output: 1 is full thrust, more while boosting. */
  throttle: number;
  /** The tug's manoeuvring jets as they fire. */
  jets: TugJets | undefined;
  /** How far the head is turned to port, radians. */
  yaw: number;
  /** A rock the player's cutter can reach is in the sights. */
  lock: boolean;
  scan: ScanState | null;
  /** The tug's systems, as far as the player knows them. */
  systems: SystemsState | null;
  /** What the crew did to the systems and what tripped, and what the player's hull probe read. */
  log: SystemsView["log"];
  probes: SystemsView["probes"];
}

/** What the player hears this frame, or null while they aren't aboard a tug. */
export function hear(
  s: Situation,
  jets: TugJets | undefined,
  yaw: number,
  target: Target | null,
  harvest: HarvestState | null,
  { log, probes }: SystemsView,
): Heard | null {
  const { me, myShip, ownShip, rules } = s;
  if (!me || !myShip || !ownShip || !rules) return null;
  return {
    ship: myShip,
    seat: me.seat,
    rules,
    mission: s.mission,
    campaign: s.campaign,
    harvest,
    meridianDrive: s.mothership?.throttle ?? 0,
    throttle: ownShip.throttle,
    jets,
    yaw,
    lock: s.canCut && target !== null && target.inRange && target.inArc,
    scan: s.scan,
    systems: s.systems,
    log,
    probes,
  };
}
