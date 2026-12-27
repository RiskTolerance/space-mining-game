import { Vector3 } from "three";

import type { DockPhase } from "../net/protocol/DockPhase";
import type { Vec3 } from "../net/protocol/Vec3";
import type { View } from "../render/view";
import { CATCH_NEAR } from "../ui/cutting";
import type { FaceMark, MarkerInput } from "../ui/markers";
import type { HudState } from "../ui/state.svelte";
import { crewLabel } from "./crew";
import { held } from "./dock";
import { facePoint, harvestView } from "./harvest";
import type { Session, Situation } from "./session";
import { errandOf } from "./errand";
import type { Rocks } from "./targeting";

/**
 * How squarely a tug has to be in front of the bay for its berth to be the
 * thing to fly at: within 30° of the line from the berth to the delivery
 * zone's centre (the cosine). From further round, the bay's walls are in the way.
 */
const IN_FRONT_OF_BAY = Math.cos(Math.PI / 6);

/**
 * Where our tug goes to dock (world): the delivery zone's centre, or the
 * tug's own berth once it's alongside and in front of the bay. `distance` is
 * to the berth, m, as the cab's readouts give it.
 */
export interface DockPoint {
  phase: DockPhase;
  position: Vector3;
  distance: number;
}

export function dockPoint({ mothership, rules, myShip, ownShip }: Situation): DockPoint | null {
  if (!mothership || !rules || !myShip || !ownShip) return null;
  const inWorld = (local: Vec3) =>
    new Vector3().fromArray(local).applyQuaternion(mothership.orientation).add(mothership.position);
  const zone = inWorld(rules.dockOffset);
  const local = rules.berths[myShip.tug];
  const berth = local ? inWorld(local) : zone;
  const inFront = () => {
    const [out, tug] = [zone.clone().sub(berth), ownShip.position.clone().sub(berth)];
    return tug.dot(out) > IN_FRONT_OF_BAY * tug.length() * out.length();
  };
  const toBerth = held(myShip.dock) || (myShip.dock === "alongside" && inFront());
  return {
    phase: myShip.dock,
    position: toBerth ? berth : zone,
    distance: berth.distanceTo(ownShip.position),
  };
}

/** How strongly to draw the delivery zone (0..1). */
export function dockEmphasis({ hauling, load }: Situation): number {
  if (hauling) return 1;
  return load > 0 ? 0.5 : 0;
}

/** Every cracked ice face with ice still on it, for a marker each while the player flies. */
export function faceMarks({ frame, flying }: Situation, session: Session): FaceMark[] {
  const { harvest, field, tickSeconds } = session;
  if (!flying || !harvest || !frame || harvest.sites.length === 0) return [];
  const { faces } = harvestView(harvest, null, frame.tick, tickSeconds);
  return faces.flatMap((face, i) => {
    const rock = field.asteroids.get(face.rock);
    if (!rock || face.left < 0.5) return [];
    const position = facePoint(harvest.sites[i]!, rock, frame.tick, tickSeconds);
    return [{ face, position, rock: new Vector3().fromArray(rock.state.position) }];
  });
}

/** What the marker layer points at this frame, in world coordinates (`buildMarkers` projects it). */
export function markerInput(
  s: Situation,
  { target, prospect }: Pick<Rocks, "target" | "prospect">,
  dock: DockPoint | null,
  faces: readonly FaceMark[],
): MarkerInput {
  const { frame, flying, myShip, ownShip, ownShipId, players, rules, ships } = s;
  // The cutter's marks: the free block nearest the deck (or the one being
  // despun), the deck's catch point while it's near, the spot and the despin aim.
  const cutting = flying ? (myShip?.cutting ?? null) : null;
  const near = flying ? (myShip?.catch ?? null) : null;
  const blockId = cutting?.mode === "despin" ? cutting.target : (near?.block ?? null);
  const blockEntity = blockId !== null ? frame?.entities.find((e) => e.id === blockId) : undefined;
  const blockState = blockId !== null ? frame?.blocks.find((b) => b.id === blockId) : undefined;
  const watched = near?.block === blockId ? near : null;
  const working = cutting?.mode === "kerf" || cutting?.mode === "crazing";
  const errand = errandOf(s, { target, prospect }, dock?.distance ?? null);
  return {
    target,
    scanned: s.scan?.rock ?? null,
    cut:
      working && cutting.target !== null
        ? {
            rock: cutting.target,
            progress: cutting.progress,
            crazing: cutting.mode === "crazing",
          }
        : null,
    block:
      blockEntity && blockState && ownShip
        ? {
            position: blockEntity.position,
            radius: Math.hypot(...blockState.halfExtents),
            resource: blockState.resource,
            mass: blockState.mass,
            check: watched?.check ?? null,
            despinning: cutting?.mode === "despin",
          }
        : null,
    capture:
      near && near.distance <= CATCH_NEAR && ownShip && rules
        ? {
            position: new Vector3()
              .fromArray(rules.catchPoint)
              .applyQuaternion(ownShip.orientation)
              .add(ownShip.position),
            ready: near.check === "ready",
          }
        : null,
    spot:
      working && cutting.spotAt
        ? {
            position: new Vector3().fromArray(cutting.spotAt),
            rock: cutting.target,
            live: cutting.firing,
          }
        : null,
    despinAim:
      cutting?.mode === "despin" && cutting.aim && blockEntity
        ? new Vector3().fromArray(cutting.aim).add(blockEntity.position)
        : null,
    dock: flying ? dock : null,
    dockUrgent: s.hauling || errand === "home",
    prospect: errand === "rock" ? prospect : null,
    faces: flying ? faces : [],
    tugs: ships
      .filter((ship) => ship.id !== ownShipId && !held(ship.dock))
      .flatMap((ship) => {
        const entity = frame?.entities.find((e) => e.id === ship.id);
        if (!entity) return [];
        const pilot = ship.pilot ?? ship.cutter;
        return [
          {
            tug: ship.tug,
            position: entity.position,
            pilot: pilot === null ? null : crewLabel(pilot, players, null),
            distance: ownShip ? ownShip.position.distanceTo(entity.position) : null,
          },
        ];
      }),
  };
}

/** What the page's menus and messages show. */
export function hudState(s: Situation, session: Session, view: View): HudState {
  return {
    status: session.status,
    full: session.full,
    mismatch: session.mismatch,
    rules: s.rules,
    playerId: session.playerId,
    players: s.players,
    ships: s.ships,
    mission: s.mission,
    outlook: session.outlook,
    catalogue: session.catalogue,
    campaign: s.campaign,
    harvest: session.harvest
      ? harvestView(
          session.harvest,
          session.outlook?.harvest ?? null,
          s.frame?.tick ?? session.harvest.tick,
          session.tickSeconds,
        )
      : null,
    missedVote: session.missedVote,
    news: s.news,
    seat: s.me?.seat ?? null,
    renderSize: view.renderSize,
    nativeSize: view.nativeSize,
    debug: {
      rttMs: session.rttMs,
      tick: session.snapshots.latestTick,
      frame: { ...view.frameStats },
      entities: s.frame?.entities.length ?? 0,
      asteroids: session.field.asteroids.size,
    },
  };
}
