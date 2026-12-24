import { Vector3 } from "three";

import type { DockPhase } from "../net/protocol/DockPhase";
import type { Vec3 } from "../net/protocol/Vec3";
import type { View } from "../render/view";
import { CATCH_NEAR } from "../ui/cutting";
import type { MarkerInput } from "../ui/markers";
import type { HudState } from "../ui/state.svelte";
import { held } from "./dock";
import type { Session, Situation } from "./session";
import type { Target } from "./targeting";

/**
 * Where our tug goes to dock (world): the delivery zone's centre, or the
 * tug's own berth once it's alongside. `distance` is to the berth, m, as the
 * cab's readouts give it.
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
  return {
    phase: myShip.dock,
    position: myShip.dock === "out" ? zone : berth,
    distance: berth.distanceTo(ownShip.position),
  };
}

/** How strongly to draw the delivery zone (0..1). */
export function dockEmphasis({ hauling, load }: Situation): number {
  if (hauling) return 1;
  return load > 0 ? 0.5 : 0;
}

/** What the marker layer points at this frame, in world coordinates (`buildMarkers` projects it). */
export function markerInput(
  s: Situation,
  target: Target | null,
  dock: DockPoint | null,
): MarkerInput {
  const { frame, flying, myShip, ownShip, ownShipId, rules, ships } = s;
  // The cutter's marks: the free block nearest the deck (or the one being
  // despun), the deck's catch point while it's near, the spot and the despin aim.
  const cutting = flying ? (myShip?.cutting ?? null) : null;
  const near = flying ? (myShip?.catch ?? null) : null;
  const blockId = cutting?.mode === "despin" ? cutting.target : (near?.block ?? null);
  const blockEntity = blockId !== null ? frame?.entities.find((e) => e.id === blockId) : undefined;
  const blockState = blockId !== null ? frame?.blocks.find((b) => b.id === blockId) : undefined;
  const watched = near?.block === blockId ? near : null;
  return {
    target,
    scanned: s.scan?.rock ?? null,
    cut:
      cutting?.mode === "kerf" && cutting.target !== null
        ? { rock: cutting.target, progress: cutting.progress }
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
      cutting?.mode === "kerf" && cutting.spotAt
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
    dockUrgent: s.hauling,
    tugs: ships
      .filter((ship) => ship.id !== ownShipId && !held(ship.dock))
      .flatMap((ship) => {
        const entity = frame?.entities.find((e) => e.id === ship.id);
        return entity ? [{ tug: ship.tug, position: entity.position }] : [];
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
