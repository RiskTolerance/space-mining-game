import { Vector3 } from "three";

import { besideReadouts, clearOfReadouts, visorScaleOver } from "../cab/visor-layout";
import { tugName } from "../game/crew";
import { dockReadout } from "../game/dock";
import { droneName, type FaceView, formatIce } from "../game/harvest";
import { formatDistance, formatTonnes, RESOURCE_INFO } from "../game/resources";
import type { Target } from "../game/targeting";
import type { DockPhase } from "../net/protocol/DockPhase";
import type { EntityId } from "../net/protocol/EntityId";
import type { Resource } from "../net/protocol/Resource";
import type { ScreenPoint, View } from "../render/view";
import { FACE, PROSPECT, URGENT, WAYPOINT } from "./marks";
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
    /** Whether the deck would catch the block. */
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
   * berth once it's in front of the bay. `distance` is to the berth, m.
   */
  dock: { phase: DockPhase; position: Vector3; distance: number } | null;
  /** Make the dock marker loud: the hold is full, or home is the nearest place worth flying to. */
  dockUrgent: boolean;
  /** The nearest rock worth cutting, while the crew has nothing at hand. */
  prospect: Target | null;
  faces: readonly FaceMark[];
  /** Other tugs out in the belt, to tag. */
  tugs: {
    tug: number;
    position: Vector3;
    /** Who flies the tug, as the crew list names them; null with nobody aboard. */
    pilot: string | null;
    /** From the middle of our tug to the middle of this one, so both crews read the same, m; null without a tug. */
    distance: number | null;
  }[];
}

/** A face this near the middle of the view tells how it is doing, CSS pixels. */
const FACE_DETAIL = 130;

/** Keep edge-pinned markers this far in, leaving room for their labels. */
const EDGE_MARGIN_X = 96;
const EDGE_MARGIN_Y = 48;
/** Marks slid off the cab stop this far from its edge, px. */
const GLASS_MARGIN = 20;
/** A mark's words reach this far under it, px. */
const WORDS = 34;
/** The size of a mark's words, px: a letter's width on average, and a line's height. */
const LETTER = 6.6;
const LINE = 16;
/** The top of the other tug's tag is this far over the tug's middle, px. */
const TAG_RISE = 26;
/** The bracket goes once it's this share of the view's height. */
const BRACKET_MOST = 0.45;

/**
 * Projects the markers into screen space for the Markers component: the
 * bracket on the targeted rock, the cutter's marks (the spot, a free block,
 * the deck's catch point, the despin aim), the waypoint to the mothership's
 * cargo bay and tags on the other tug.
 */
export function buildMarkers(view: View, input: MarkerInput, onCab: OnCab): MarkerView {
  const pin = (at: Vector3) =>
    ontoGlass(clampToEdge(view.project(at), window.innerWidth, window.innerHeight), onCab);
  const home = input.dock
    ? waypoint(view, input.dock, input.dockUrgent, pin, onCab, kerfOn(input))
    : null;
  return {
    bracket: bracket(view, input, onCab),
    block: block(view, input),
    capture: input.capture ? { ...pin(input.capture.position), ready: input.capture.ready } : null,
    spot: spot(view, input),
    despinAim: onScreen(view, input.despinAim),
    waypoint: home,
    prospect: input.prospect && prospect(view, input.prospect, home, pin, onCab),
    faces: faces(view, input, onCab),
    tags: tags(view, input, onCab),
  };
}

function waypoint(
  view: View,
  dock: NonNullable<MarkerInput["dock"]>,
  urgent: boolean,
  pin: (at: Vector3) => { x: number; y: number },
  onCab: OnCab,
  kerf: boolean,
): MarkerView["waypoint"] {
  const at = pin(dock.position);
  const label =
    dock.phase === "out"
      ? `Meridian bay · ${formatDistance(dock.distance)}`
      : `Meridian · ${dockReadout(dock.phase, null)}`;
  const words = wordsUnder(view, at, (urgent ? URGENT : WAYPOINT) + 6, [label], kerf);
  return { ...at, urgent, label: onGlass(onCab, at.x, at.y + words, [label])[0] ?? "", words };
}

/**
 * The way to the nearest rock worth cutting. Its words go over the mark where
 * they would run into the words of the way `home`.
 */
function prospect(
  view: View,
  { asteroid, distance }: Target,
  home: MarkerView["waypoint"],
  pin: (at: Vector3) => { x: number; y: number },
  onCab: OnCab,
): MarkerView["prospect"] {
  const at = pin(new Vector3().fromArray(asteroid.position));
  const label = `Nearest rock · ${formatDistance(distance)}`;
  const under = wordsUnder(view, at, PROSPECT + 6, [label], false);
  const apart =
    home && Math.abs(home.x - at.x) >= ((home.label.length + label.length) * LETTER) / 2;
  const meets = home && !apart && Math.abs(home.y + home.words - at.y - under) < LINE;
  const words = meets ? -PROSPECT - 6 - LINE : under;
  return {
    ...at,
    color: RESOURCE_INFO[asteroid.resource].color,
    label: onGlass(onCab, at.x, at.y + words, [label])[0] ?? "",
    words,
  };
}

/** Whether a kerf is under way, so its outline is round the crosshair. */
function kerfOn({ cut }: MarkerInput): boolean {
  return cut !== null && !cut.crazing;
}

/**
 * How far under a mark `at` its `lines` start, px: `gap`, or enough to clear
 * the readouts by the crosshair, with the kerf's among them or not.
 */
function wordsUnder(
  view: View,
  at: { x: number; y: number },
  gap: number,
  lines: readonly string[],
  kerf: boolean,
): number {
  return placeWords(view, at.x, at.y + gap, lines, kerf, clearOfReadouts) - at.y;
}

/** Where the top of `lines` goes, px, when `place` moves them from `top` out of the readouts' way. */
function placeWords(
  view: View,
  x: number,
  top: number,
  lines: readonly string[],
  kerf: boolean,
  place: typeof clearOfReadouts,
): number {
  const scale = visorScaleOver(window.innerHeight, view.renderSize.height, view.camera.fov);
  const middle = window.innerHeight / 2;
  const width = Math.max(...lines.map((line) => line.length)) * LETTER;
  const placed = place(
    (x - window.innerWidth / 2) / scale,
    (top - middle) / scale,
    width / scale,
    (lines.length * LINE) / scale,
    kerf,
  );
  return placed * scale + middle;
}

/**
 * The first of a mark's `lines` that stand clear of the cab, with their top at
 * `top` and their middle at `x`. Words across a screen would spoil both, and
 * Main says what a mark does.
 */
export function onGlass(
  onCab: OnCab,
  x: number,
  top: number,
  lines: readonly string[],
): readonly string[] {
  const covers = (line: string, i: number) =>
    [-0.5, 0, 0.5].some((share) => onCab(x + share * line.length * LETTER, top + (i + 1) * LINE));
  const first = lines.findIndex(covers);
  return first < 0 ? lines : lines.slice(0, first);
}

/** The cracked ice faces, but for the ones behind part of the cab, whose words would cover a screen. */
function faces(view: View, input: MarkerInput, onCab: OnCab): MarkerView["faces"] {
  const camera = view.cameraWorld();
  const [w, h] = [window.innerWidth, window.innerHeight];
  return input.faces.flatMap(({ face, position, rock }) => {
    const p = view.project(position);
    if (p.behind || p.x < 0 || p.y < 0 || p.x > w || p.y > h || onCab(p.x, p.y)) return [];
    const out = position.clone().sub(rock);
    const near = Math.hypot(p.x - w / 2, p.y - h / 2) < FACE_DETAIL;
    const drones = dronesOn(face);
    const label = `F${face.number} · ${formatIce(face.left)}`;
    const detail = near ? `${Math.round(face.loose * 100)}% loose · ${drones}` : "";
    const lines = detail ? [label, detail] : [label];
    const words = wordsUnder(view, p, FACE + 6, lines, kerfOn(input));
    const [shown = "", more = ""] = onGlass(onCab, p.x, p.y + words, lines);
    return [
      {
        number: face.number,
        x: p.x,
        y: p.y,
        hidden: camera.clone().sub(position).dot(out) < 0,
        label: shown,
        detail: more,
        words,
      },
    ];
  });
}

/** The drones at work on a face: by name while the names fit on one short line. */
function dronesOn({ drones }: FaceView): string {
  if (drones.length === 0) return "no drones";
  return drones.length > 4 ? `${drones.length} drones` : drones.map(droneName).join(" ");
}

function bracket(view: View, input: MarkerInput, onCab: OnCab): MarkerView["bracket"] {
  const { target, scanned, cut } = input;
  if (!target) return null;
  const rock = view.rock(target.asteroid.id);
  if (!rock) return null;
  const p = view.project(rock.position);
  if (p.behind) return null;
  const size = Math.max(view.projectedRadius(rock.position, rock.radius) * 2.3, 34);
  // Up close the rock is all there is to see, and its corners are behind the cab.
  if (size > window.innerHeight * BRACKET_MOST) return null;
  const info = RESOURCE_INFO[target.asteroid.resource];
  const cutting = cut?.rock === target.asteroid.id;
  const ready = target.inRange && target.inArc;
  const label = `${info.name} · ${formatTonnes(target.asteroid.remaining)} t`;
  // The distance is by the crosshair, with the other numbers.
  const hint = !cutting && ready && scanned === target.asteroid.id ? "scanned" : "";
  const lines = hint ? [label, hint] : [label];
  const words = wordsUnder(view, p, size / 2 + 8, lines, kerfOn(input));
  const [shown = "", more = ""] = onGlass(onCab, p.x, p.y + words, lines);
  return {
    x: p.x,
    y: p.y,
    size,
    color: info.color,
    state: cutting
      ? "cutting"
      : ready
        ? scanned === target.asteroid.id
          ? "scanned"
          : "ready"
        : "far",
    label: shown,
    hint: more,
    words,
  };
}

function block(view: View, input: MarkerInput): MarkerView["block"] {
  const { block: b } = input;
  if (!b) return null;
  const p = view.project(b.position);
  if (p.behind) return null;
  const info = RESOURCE_INFO[b.resource];
  const size = Math.max(view.projectedRadius(b.position, b.radius) * 2.2, 26);
  const label = `${info.name} block · ${formatTonnes(b.mass)} t`;
  const over = p.y - size / 2 - 6 - LINE;
  return {
    x: p.x,
    y: p.y,
    size,
    color: info.color,
    state: b.despinning ? "despin" : b.check === "ready" ? "ready" : "free",
    label,
    top: placeWords(view, p.x, over, [label], kerfOn(input), besideReadouts),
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

/** The other tugs' tags, clear of the readouts by the crosshair, but for the ones across the cab. */
function tags(view: View, input: MarkerInput, onCab: OnCab): MarkerView["tags"] {
  return input.tugs.flatMap((t) => {
    const p = view.project(t.position);
    if (p.behind) return [];
    const distance = t.distance === null ? null : formatDistance(t.distance);
    const label = [tugName(t.tug), t.pilot, distance].filter((part) => part !== null).join(" · ");
    const y = placeWords(view, p.x, p.y - TAG_RISE, [label], kerfOn(input), besideReadouts);
    if (onGlass(onCab, p.x, y, [label]).length === 0) return [];
    return [{ tug: t.tug, x: p.x, y, label }];
  });
}

/** Whether a point of the view, in CSS pixels, is on part of the cab. */
export type OnCab = (x: number, y: number) => boolean;

/** Slides a mark that would cover the cab's screens toward the middle of the view, onto the glass. */
function ontoGlass({ x, y }: { x: number; y: number }, onCab: OnCab): { x: number; y: number } {
  const [cx, cy] = [window.innerWidth / 2, window.innerHeight / 2];
  const at = (share: number) => ({ x: cx + (x - cx) * share, y: cy + (y - cy) * share });
  let [out, clear] = [1, 0];
  const covers = (p: { x: number; y: number }) => onCab(p.x, p.y) || onCab(p.x, p.y + WORDS);
  if (!covers({ x, y })) return { x, y };
  // The cab's edge along the way, to a pixel or so.
  for (let i = 0; i < 10; i++) {
    const middle = (out + clear) / 2;
    if (covers(at(middle))) out = middle;
    else clear = middle;
  }
  const edge = Math.hypot(x - cx, y - cy) * clear;
  return at(edge > GLASS_MARGIN ? (clear * (edge - GLASS_MARGIN)) / edge : 0);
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
