import * as THREE from "three";

import type { HarvestView } from "../game/harvest";
import type { Situation } from "../game/session";
import { screenSystem } from "../game/system-controls";
import type { Rocks } from "../game/targeting";
import type { WayRound } from "../game/way-round";
import type { Seat } from "../net/protocol/Seat";
import type { View } from "../render/view";
import { type CabData, cabDataOf } from "./cab-data";
import { CameraScreen } from "./camera-screen";
import { FeedPicker, FEEDS } from "./feeds";
import { loadCabFonts } from "./fonts";
import { readoutsOf } from "./readouts";
import { CabScreens } from "./screens";
import { type Behind, MIDDLES, Visor } from "./visor";
import { visorScale } from "./visor-layout";
import { type CabZone, cabZones, zoneAt } from "./zones";

/** The readouts' numbers change this often at most, ms: any faster and they can't be read. */
const REFRESH = 100;

/**
 * Everything the local player's cab shows them: the readouts round the
 * crosshair, the screens and the cameras' pictures. Works out what the cab
 * shows ten times a second, and spreads the drawing so that a frame draws one
 * canvas or one camera's picture, never two.
 */
export class CabDisplay {
  /** What the cab shows; null while the player isn't aboard a tug. */
  data: CabData | null = null;
  /** The player looks at part of the cab, not out of the window. */
  onCab = false;
  /** The part they look at is their seat's repair panels. */
  onRepair = false;

  private readonly view: View;
  private readonly visor = new Visor();
  private readonly screens = new CabScreens();
  private readonly camera = new CameraScreen();
  private readonly feeds = new FeedPicker();
  private zones: Record<Seat, CabZone[]> = { pilot: [], cutter: [] };
  /** Nothing can be drawn until the typefaces have loaded. */
  private ready = false;
  private refreshedAt = -Infinity;
  private picturedAt = -Infinity;
  private pictured = "";
  private readonly frustum = new THREE.Frustum();
  private readonly matrix = new THREE.Matrix4();

  constructor(view: View) {
    this.view = view;
    view.cab.scene.add(this.visor.object);
    loadCabFonts()
      .catch((err: unknown) => console.error("Couldn't load the cab's typefaces", err))
      .finally(() => (this.ready = true));
  }

  /** Takes the screens of the tug model that `view` has just been given. */
  setModel(): void {
    const { parts } = this.view.cab;
    const eyes = { pilot: this.view.cab.eye("pilot"), cutter: this.view.cab.eye("cutter") };
    this.screens.setModel(parts, eyes);
    this.camera.setModel(parts, eyes);
    this.zones = {
      pilot: cabZones(parts.all, eyes.pilot),
      cutter: cabZones(parts.all, eyes.cutter),
    };
  }

  /** Once a frame: takes the way the player looks from `seat`, ship-local; null aboard no tug. */
  look(seat: Seat | null, direction: THREE.Vector3): void {
    const zone = seat && zoneAt(this.zones[seat], direction);
    this.onCab = zone !== null;
    this.onRepair = zone?.repair ?? false;
  }

  /** Whether a line of sight from `seat`'s eye, ship-local, meets part of the cab. */
  meetsCab(seat: Seat, direction: THREE.Vector3): boolean {
    return zoneAt(this.zones[seat], direction) !== null;
  }

  /** Puts the next camera on the player's Camera screen. */
  nextCamera(): void {
    if (this.data) this.feeds.next(this.data);
    this.picturedAt = -Infinity;
  }

  /**
   * Once a frame, after `View.sync`. `course` is the way the pilot means to go
   * (game/course.ts): directions such as right and up are the thrust keys' own.
   */
  update(
    s: Situation,
    rocks: Rocks,
    round: WayRound | null,
    harvest: HarvestView | null,
    course: THREE.Quaternion,
    dt: number,
    now: number,
  ): void {
    const { view } = this;
    const { camera } = view.cab;
    const focused = view.focusedScreen();
    this.visor.update(dt, this.onCab || focused !== null);
    if (!this.ready) return;
    let drawn = false;
    if (now - this.refreshedAt >= REFRESH) {
      this.refreshedAt = now;
      this.data = cabDataOf(s, rocks, round, harvest, course, view.cab.bright, this.data);
      const system = focused && screenSystem(focused.name);
      const readouts = this.data && view.cab.hasScreens ? readoutsOf(this.data, system) : null;
      drawn = this.visor.show(
        readouts,
        view.renderSize,
        camera.fov,
        focused !== null,
        this.behind(this.data?.seat ?? "pilot"),
      );
    }
    if (!this.data || drawn) return;
    const focal = view.renderSize.height / 2 / Math.tan((camera.fov * Math.PI) / 360);
    if (this.film(focal, focused, now)) return;
    this.screens.update(this.data, camera, focal, focused, now);
  }

  /** Which of the readouts round the crosshair have part of the cab behind them. */
  private behind(seat: Seat): Behind {
    const { width, height } = this.view.renderSize;
    const scale = visorScale(height, this.view.cab.camera.fov);
    const meets = ([x, y]: [number, number]) => {
      const at = this.view.cab.sight((2 * x * scale) / width, (-2 * y * scale) / height, _sight);
      return this.meetsCab(seat, at);
    };
    return { left: meets(MIDDLES.left), right: meets(MIDDLES.right), under: meets(MIDDLES.under) };
  }

  /** Has the view draw the chosen camera's picture when the next one is due. */
  private film(
    focal: number,
    focused: { name: string; distance: number } | null,
    now: number,
  ): boolean {
    const { camera } = this.view.cab;
    this.matrix.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
    if (!this.camera.inView(this.frustum.setFromProjectionMatrix(this.matrix))) return false;
    const { feed, rate, byHand } = this.feeds.pick(this.data!);
    if (this.camera.label(feed, byHand)) return true;
    const due = feed !== this.pictured || now - this.picturedAt >= 1000 / rate;
    if (!due) return false;
    const { on, width, tilt = 0 } = FEEDS[feed];
    this.camera.prepare(focal, focused);
    const { target, aspect } = this.camera;
    if (!this.view.film({ anchor: feed, on, width, tilt, aspect, target })) return false;
    this.pictured = feed;
    this.picturedAt = now;
    return true;
  }
}

const _sight = new THREE.Vector3();
