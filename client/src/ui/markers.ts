import type { Vector3 } from "three";

import { tugName } from "../game/crew";
import { formatDistance, formatTonnes, RESOURCE_INFO } from "../game/resources";
import type { Target } from "../game/targeting";
import type { ScreenPoint, View } from "../render/view";
import type { MarkerView } from "./state.svelte";

export interface MarkerInput {
  target: Target | null;
  /** Whether the laser is cutting the target right now. */
  cutting: boolean;
  /** Delivery zone centre (world) and how far the ship is from its edge. */
  dock: { position: Vector3; distance: number } | null;
  /** Make the dock marker loud: hold full, or the crew is recalled. */
  dockUrgent: boolean;
  /** Other tugs out in the belt, to tag. */
  tugs: { tug: number; position: Vector3 }[];
}

/** Keep edge-pinned markers this far in, leaving room for their labels. */
const EDGE_MARGIN_X = 96;
const EDGE_MARGIN_Y = 48;

/**
 * Projects the markers into screen space for the Markers component: the
 * bracket on the targeted rock, the waypoint to the mothership's cargo bay
 * and tags on the other tug.
 */
export function buildMarkers(view: View, input: MarkerInput): MarkerView {
  const { innerWidth: w, innerHeight: h } = window;
  return {
    bracket: bracket(view, input),
    waypoint: input.dock
      ? {
          ...clampToEdge(view.project(input.dock.position), w, h),
          urgent: input.dockUrgent,
          label:
            input.dock.distance <= 0
              ? "Meridian · in bay"
              : `Meridian bay · ${formatDistance(input.dock.distance)}`,
        }
      : null,
    tags: tags(view, input),
  };
}

function bracket(view: View, { target, cutting }: MarkerInput): MarkerView["bracket"] {
  if (!target) return null;
  const rock = view.rock(target.asteroid.id);
  if (!rock) return null;
  const p = view.project(rock.position);
  if (p.behind) return null;
  const info = RESOURCE_INFO[target.asteroid.resource];
  return {
    x: p.x,
    y: p.y,
    size: Math.max(view.projectedRadius(rock.position, rock.radius) * 2.3, 34),
    color: info.color,
    state: cutting ? "cutting" : target.inRange && target.inArc ? "ready" : "far",
    label: `${info.name} · ${formatTonnes(target.asteroid.remaining)} t`,
    hint: cutting
      ? "cutting"
      : target.inRange
        ? `${formatDistance(target.distance)} · ${target.inArc ? "in range" : "turn to cut"}`
        : formatDistance(target.distance),
  };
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
