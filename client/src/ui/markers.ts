import type { Vector3 } from "three";

import { tugName } from "../game/crew";
import { dockReadout } from "../game/dock";
import { droneName, type FaceView, formatIce } from "../game/harvest";
import { formatDistance, formatTonnes, RESOURCE_INFO } from "../game/resources";
import type { Target } from "../game/targeting";
import type { DockPhase } from "../net/protocol/DockPhase";
import type { EntityId } from "../net/protocol/EntityId";
import type { Resource } from "../net/protocol/Resource";
import type { ScreenPoint, View } from "../render/view";
import type { CatchCheck, MarkerView } from "./state.svelte";

/** A cracked ice face to mark: its middle, and the middle of its rock (world). */
export interface FaceMark {
  face: FaceView;
  position: Vector3;
  rock: Vector3;
}

export interface MarkerInput {
  target: Target | null;
  /** The rock our tug last scanned. */
  scanned: EntityId | null;
  /** The cut or crazing under way: which rock, and how far along (0–1). */
  cut: { rock: EntityId; progress: number; crazing: boolean } | null;
  /** The free block nearest the deck, or the one being despun. */
  block: {
    position: Vector3;
    /** Its bounding radius, m. */
    radius: number;
    resource: Resource;
    mass: number;
    /** Relative to our tug, m/s. */
    speed: number;
    /** From the deck's catch point, m, and whether it would be caught. */
    distance: number | null;
    check: CatchCheck | null;
    despinning: boolean;
  } | null;
  /** Where the deck catches a block (world), while one is near. */
  capture: { position: Vector3; ready: boolean } | null;
  /** Where the beam's spot sits on the cut (world, on the rock's bounding sphere). */
  spot: { position: Vector3; rock: EntityId | null; live: boolean } | null;
  /** Where despin pulses should land (world). */
  despinAim: Vector3 | null;
  /**
   * Where to go to dock (world): the delivery zone's centre, or our tug's own
   * berth once it's in front of the bay. `distance` is to the zone's edge, m.
   */
  dock: { phase: DockPhase; position: Vector3; distance: number } | null;
  /** Make the dock marker loud: hold full, or the crew is recalled. */
  dockUrgent: boolean;
  faces: readonly FaceMark[];
  /** Other tugs out in the belt, to tag. */
  tugs: { tug: number; position: Vector3 }[];
}

/** A face this near the middle of the view tells how it is doing, CSS pixels. */
const FACE_DETAIL = 130;

/** Keep edge-pinned markers this far in, leaving room for their labels. */
const EDGE_MARGIN_X = 96;
const EDGE_MARGIN_Y = 48;

/**
 * Projects the markers into screen space for the Markers component: the
 * bracket on the targeted rock, the cutter's marks (the spot, a free block,
 * the deck's catch point, the despin aim), the waypoint to the mothership's
 * cargo bay and tags on the other tug.
 */
export function buildMarkers(view: View, input: MarkerInput): MarkerView {
  const { innerWidth: w, innerHeight: h } = window;
  return {
    bracket: bracket(view, input),
    block: block(view, input),
    capture: input.capture
      ? { ...clampToEdge(view.project(input.capture.position), w, h), ready: input.capture.ready }
      : null,
    spot: spot(view, input),
    despinAim: onScreen(view, input.despinAim),
    waypoint: input.dock
      ? {
          ...clampToEdge(view.project(input.dock.position), w, h),
          urgent: input.dockUrgent,
          label:
            input.dock.phase === "out"
              ? `Meridian bay · ${formatDistance(input.dock.distance)}`
              : `Meridian · ${dockReadout(input.dock.phase, null)}`,
        }
      : null,
    faces: faces(view, input, w, h),
    tags: tags(view, input),
  };
}

function faces(view: View, input: MarkerInput, w: number, h: number): MarkerView["faces"] {
  const camera = view.cameraWorld();
  return input.faces.flatMap(({ face, position, rock }) => {
    const p = view.project(position);
    if (p.behind || p.x < 0 || p.y < 0 || p.x > w || p.y > h) return [];
    const out = position.clone().sub(rock);
    const near = Math.hypot(p.x - w / 2, p.y - h / 2) < FACE_DETAIL;
    const drones = face.drones.length > 0 ? face.drones.map(droneName).join(" ") : "no drones";
    return [
      {
        number: face.number,
        x: p.x,
        y: p.y,
        hidden: camera.clone().sub(position).dot(out) < 0,
        label: `F${face.number} · ${formatIce(face.left)}`,
        detail: near ? `${Math.round(face.loose * 100)}% loose · ${drones}` : null,
      },
    ];
  });
}

function bracket(view: View, { target, scanned, cut }: MarkerInput): MarkerView["bracket"] {
  if (!target) return null;
  const rock = view.rock(target.asteroid.id);
  if (!rock) return null;
  const p = view.project(rock.position);
  if (p.behind) return null;
  const info = RESOURCE_INFO[target.asteroid.resource];
  const cutting = cut?.rock === target.asteroid.id;
  const ready = target.inRange && target.inArc;
  const where = target.inRange
    ? `${formatDistance(target.distance)} · ${target.inArc ? "in range" : "turn to cut"}`
    : formatDistance(target.distance);
  return {
    x: p.x,
    y: p.y,
    size: Math.max(view.projectedRadius(rock.position, rock.radius) * 2.3, 34),
    color: info.color,
    state: cutting
      ? "cutting"
      : ready
        ? scanned === target.asteroid.id
          ? "scanned"
          : "ready"
        : "far",
    label: `${info.name} · ${formatTonnes(target.asteroid.remaining)} t`,
    hint: cutting
      ? `${cut.crazing ? "crazing" : "cutting"} · ${Math.round(cut.progress * 100)}%`
      : ready && scanned === target.asteroid.id
        ? `${formatDistance(target.distance)} · scanned`
        : where,
  };
}

function block(view: View, { block: b }: MarkerInput): MarkerView["block"] {
  if (!b) return null;
  const p = view.project(b.position);
  if (p.behind) return null;
  const info = RESOURCE_INFO[b.resource];
  return {
    x: p.x,
    y: p.y,
    size: Math.max(view.projectedRadius(b.position, b.radius) * 2.2, 26),
    color: info.color,
    state: b.despinning ? "despin" : b.check === "ready" ? "ready" : "free",
    label: `${info.name} block · ${formatTonnes(b.mass)} t`,
    hint:
      b.distance === null
        ? `${b.speed.toFixed(2)} m/s`
        : `${b.speed.toFixed(2)} m/s · ${formatDistance(b.distance)}`,
  };
}

/** The aiming dot: the cutting laser itself is invisible, so this is where it lands. */
function spot(view: View, { spot: s }: MarkerInput): MarkerView["spot"] {
  if (!s) return null;
  // The server's spot is on the rock's bounding sphere; draw it where that
  // radial line meets the rock as drawn.
  let at = s.position;
  const rock = s.rock !== null ? view.rock(s.rock) : undefined;
  if (rock) {
    const out = s.position.clone().sub(rock.position).normalize();
    at = rock.surface(s.position.clone().addScaledVector(out, 10)) ?? at;
  }
  const p = onScreen(view, at);
  return p ? { ...p, live: s.live } : null;
}

function onScreen(view: View, world: Vector3 | null): { x: number; y: number } | null {
  if (!world) return null;
  const p = view.project(world);
  return p.behind ? null : { x: p.x, y: p.y };
}

function tags(view: View, { tugs }: MarkerInput): MarkerView["tags"] {
  const camera = view.cameraWorld();
  return tugs.flatMap((t) => {
    const p = view.project(t.position);
    if (p.behind) return [];
    return [
      {
        tug: t.tug,
        x: p.x,
        y: p.y - 26,
        label: `${tugName(t.tug)} · ${formatDistance(camera.distanceTo(t.position))}`,
      },
    ];
  });
}

/** Keeps an off-screen (or behind-camera) point on the screen edge, pointing the right way. */
function clampToEdge(p: ScreenPoint, w: number, h: number): { x: number; y: number } {
  const inside =
    !p.behind &&
    p.x >= EDGE_MARGIN_X &&
    p.x <= w - EDGE_MARGIN_X &&
    p.y >= EDGE_MARGIN_Y &&
    p.y <= h - EDGE_MARGIN_Y;
  if (inside) return { x: p.x, y: p.y };
  const cx = w / 2;
  const cy = h / 2;
  let dx = p.x - cx;
  let dy = p.y - cy;
  if (dx === 0 && dy === 0) dy = 1;
  const scale = Math.min(
    (cx - EDGE_MARGIN_X) / Math.abs(dx || 1e-6),
    (cy - EDGE_MARGIN_Y) / Math.abs(dy || 1e-6),
  );
  dx *= scale;
  dy *= scale;
  return { x: cx + dx, y: cy + dy };
}
