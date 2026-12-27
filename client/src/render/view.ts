import * as THREE from "three";
import { SunLight } from "three/addons/lights/SunLight.js";

import type { AsteroidField } from "../game/field";
import { type Impact, impactStrength } from "../game/impact";
import type { JetWorks } from "../game/jets";
import { RESOURCE_INFO } from "../game/resources";
import type { EntityFrame, Frame } from "../game/snapshots";
import type { EntityId } from "../net/protocol/EntityId";
import type { HarvestState } from "../net/protocol/HarvestState";
import type { MiningEvent } from "../net/protocol/MiningEvent";
import type { ShipState } from "../net/protocol/ShipState";
import type { Resource } from "../net/protocol/Resource";
import type { Rules } from "../net/protocol/Rules";
import type { Seat } from "../net/protocol/Seat";
import { AsteroidRenderer } from "./asteroids";
import { BayLights } from "./bay-lights";
import { BlockRenderer } from "./blocks";
import { createDistantBelt, createEnvironment, Dust, Sun, SUN_DIRECTION } from "./backdrop";
import { Cockpit, type FocusedScreen } from "./cockpit";
import { DeckRenderer } from "./deck";
import { FrameTimer, type FrameStats } from "./frame-timer";
import { GravelRenderer } from "./gravel";
import { HarvestRenderer } from "./harvest";
import { JetPuffs } from "./jet-puffs";
import { createOutskirts, type OutskirtRock, planOutskirts } from "./outskirts";
import { LandmarkRenderer } from "./landmarks";
import { MothershipRenderer } from "./mothership";
import { Particles } from "./particles";
import type { CameraAnchor, Model } from "./models";
import { chosenWorld, Planet } from "./planet";
import { type LightingQuality, PostProcess } from "./post";
import { createRockTextures } from "./rock-textures";
import { type ScreenOver, topLineInView } from "./screen-plane";
import { ShipRenderer } from "./ships";
import { Sky } from "./sky";
import type { Switches } from "./switches";

/**
 * Horizontal field of view, the way first-person games quote it. The
 * vertical one follows from the window's shape, within VERTICAL_FOV_LIMITS.
 */
const HORIZONTAL_FOV = 100;
const VERTICAL_FOV_LIMITS = [45, 90] as const;

/** The sun at the belt: one hard light. Shadows reach this far from the camera. */
const SUN_COLOR = 0xfff3ea;
/**
 * Exposed so ships and rocks share one exposure (visual-references.md):
 * sunlit C-type rock (albedo about 0.05) reads about #3F3E3B and white hull
 * stays just short of clipping.
 */
const SUN_INTENSITY = 3.5;
const SHADOW_DISTANCE = 1800;

/**
 * By default, render no more pixels than 1080p (1920 × 1080), however big or
 * dense the screen, so frame cost doesn't depend on the monitor. It's what
 * development and performance numbers assume; players can change it in
 * settings (`setMaxRenderPixels`).
 */
const DEFAULT_RENDER_PIXELS = 1920 * 1080;

/**
 * What flies off a struck hull or a caught block. Particles add their light together, so grit is
 * dark enough that a dense cloud of it stays dust instead of glowing.
 */
const STONE_GRIT = 0x4d463f;
const ICE_GRIT = 0x47545c;
const SPARK = 0xffb066;
/** Softer blows than this strike no sparks, 0–1 (`impactStrength`). */
const SPARKS_FROM = 0.3;

export interface ViewState {
  frame: Frame | null;
  /** The tug the local player is aboard: the floating origin follows it. */
  ownShip: EntityId | null;
  /**
   * Where the local player sits and looks: the seat, the head's turn from
   * straight ahead, and the tug's attitude (its `frame` entity should
   * already carry the same). Null when not aboard a tug: then `gaze` is
   * where the camera looks, from the delivery zone.
   */
  seat: { seat: Seat; head: THREE.Quaternion; attitude: THREE.Quaternion } | null;
  gaze: THREE.Quaternion;
  /** Every tug's manoeuvring jets as they fire. */
  jets: JetWorks;
  field: AsteroidField;
  /** The cracked ice faces and the Meridian's drones; null before the server has said. */
  harvest: HarvestState | null;
  /** Seconds per server tick: rocks spin on the server's clock. */
  tickSeconds: number;
  /** Emphasise the delivery zone (0..1). */
  dockEmphasis: number;
}

export interface DrawnRock {
  /** World coordinates (the world group's frame). */
  position: THREE.Vector3;
  radius: number;
  resource: Resource;
  /** Where a line from `from` toward the centre meets the rock's surface. */
  surface(from: THREE.Vector3): THREE.Vector3 | undefined;
  /** Calls `visit` with each corner of the rock's surface, which `visit` must not keep. */
  eachCorner(visit: (at: THREE.Vector3) => void): void;
}

/** A picture for the cab's Camera screens: what a camera on a tug or the Meridian sees. */
export interface Shot {
  /** The camera's anchor in the model (`Cam…`). */
  anchor: string;
  on: "tug" | "meridian";
  /** How wide the picture is, in degrees, and its width ÷ height. */
  width: number;
  aspect: number;
  /** How far the picture is turned up from where the anchor points, in degrees. */
  tilt: number;
  /** Where the picture goes, in linear light. */
  target: THREE.WebGLRenderTarget;
}

export interface ScreenPoint {
  x: number;
  y: number;
  /** Behind the camera: x/y are mirrored and need clamping to an edge. */
  behind: boolean;
}

/**
 * Owns the three.js renderer, camera and scene graph, and mirrors game state
 * into it.
 *
 * First person only: the camera is the local player's eye in their seat,
 * and their own tug is drawn over the world in a second pass (Cockpit).
 *
 * Floating origin: everything is drawn relative to the local player's ship,
 * which sits at the scene origin. World coordinates can grow huge in a space
 * game; this keeps the numbers that reach the GPU small, and puts the eye
 * within a few metres of the origin.
 */
export class View {
  readonly camera: THREE.PerspectiveCamera;
  /** World position drawn at the scene origin (the local ship, usually). */
  readonly origin = new THREE.Vector3();

  private readonly renderer: THREE.WebGLRenderer;
  private readonly post: PostProcess;
  private readonly frameTimer: FrameTimer;
  private readonly scene = new THREE.Scene();
  /** The local player's own cab: its screens, switches and light. */
  readonly cab: Cockpit;
  /** Whether the own tug is drawn this frame: the local player is aboard it. */
  private seated = false;
  /** Where the local player looks from, in scene coordinates: their seat, wherever the camera is. */
  private readonly eye = new THREE.Vector3();
  private readonly timer = new THREE.Timer();
  private readonly sky: Sky;
  /** The world hanging in the sky, if this level has one. */
  private readonly planet: Planet | null;
  private readonly sun: Sun;
  private readonly sunLight: SunLight;
  private lighting: LightingQuality = "high";
  private shakes = true;
  /** The own tug's attitude, while the player is in a seat. */
  private readonly attitude = new THREE.Quaternion();
  private ownShip: EntityId | null = null;
  private readonly dust = new Dust();
  /** Holds everything placed in world coordinates; offset by -origin each frame. */
  private readonly world = new THREE.Group();
  private readonly particles = new Particles();
  private readonly asteroids: AsteroidRenderer;
  private readonly blocks: BlockRenderer;
  private readonly gravel: GravelRenderer;
  private readonly landmarks: LandmarkRenderer;
  private readonly ships: ShipRenderer;
  private readonly jetPuffs = new JetPuffs();
  private readonly decks: DeckRenderer;
  private readonly mothership = new MothershipRenderer();
  private readonly harvest: HarvestRenderer;
  private readonly bay = new BayLights();
  /** The belt's rocks round the field: scenery, but they shed dust too. */
  private readonly outskirts: OutskirtRock[] = planOutskirts();
  /** The field layout the dust was gathered for. */
  private dustGeneration = -1;
  private maxRenderPixels = DEFAULT_RENDER_PIXELS;
  /** The shot to take after this frame. */
  private shot: Shot | null = null;
  private readonly shotCamera = new THREE.PerspectiveCamera(60, 1, 0.1, 200_000);
  /** The cameras each model carries. */
  private tugCameras: Model["cameras"] = new Map();
  private meridianCameras: Model["cameras"] = new Map();
  /** This frame's tugs, the local player's own and the Meridian. */
  private tugs: readonly EntityFrame[] = [];
  private ownTug: EntityFrame | undefined;
  private meridian: EntityFrame | undefined;

  constructor(container: HTMLElement) {
    // The world is antialiased in the post-process's multisampled scene
    // target; the cab, drawn straight onto the canvas, by the canvas's own
    // multisampling (it measured as free at 1080p on an M3 Pro).
    this.renderer = new THREE.WebGLRenderer({
      antialias: true,
      powerPreference: "high-performance",
    });
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.0;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    container.appendChild(this.renderer.domElement);
    this.frameTimer = new FrameTimer(this.renderer.getContext());

    this.camera = new THREE.PerspectiveCamera(60, 1, 1, 200_000);

    this.timer.connect(document); // pauses delta accumulation while the tab is hidden

    this.scene.background = new THREE.Color(0x010207);
    const world = chosenWorld();
    this.planet = world && new Planet(this.renderer, world, SUN_COLOR, SUN_INTENSITY);
    const environment = createEnvironment(this.renderer, this.planet?.reflection);
    this.scene.environment = environment;
    this.scene.environmentIntensity = 0.3;
    // Almost no fill: the shadow side of a rock should read as nearly black.
    this.scene.add(new THREE.HemisphereLight(0x6f7f9f, 0x15110d, 0.12));
    const sun = new SunLight(SUN_COLOR, SUN_INTENSITY);
    sun.position.copy(SUN_DIRECTION);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    sun.shadow.camera.far = SHADOW_DISTANCE;
    sun.shadow.bias = -0.0002;
    sun.shadow.normalBias = 0.3;
    sun.shadow.radius = 2;
    this.scene.add(sun);

    const rockTextures = createRockTextures(this.renderer);
    this.post = new PostProcess(this.renderer, sun, rockTextures.noise);
    this.cab = new Cockpit(environment, SUN_COLOR, SUN_INTENSITY, this.post.glare, this.bay);

    this.sunLight = sun;
    this.sky = new Sky(rockTextures.noise);
    this.sun = new Sun(SUN_COLOR);
    this.scene.add(this.sky.object, this.sun.object, this.dust.points);
    if (this.planet) this.scene.add(this.planet.object);

    this.asteroids = new AsteroidRenderer(rockTextures);
    this.blocks = new BlockRenderer(this.asteroids, this.bay);
    this.decks = new DeckRenderer(this.asteroids, this.blocks, this.cab, this.bay);
    this.gravel = new GravelRenderer(rockTextures);
    this.landmarks = new LandmarkRenderer(rockTextures);
    this.ships = new ShipRenderer(this.particles);
    this.harvest = new HarvestRenderer(this.asteroids, this.particles);
    this.world.add(
      createDistantBelt(rockTextures),
      createOutskirts(rockTextures, this.outskirts),
      this.landmarks.group,
      this.asteroids.group,
      this.blocks.group,
      this.gravel.group,
      this.mothership.root,
      this.ships.group,
      this.harvest.group,
      this.decks.group,
      this.jetPuffs.mesh,
      this.particles.points,
    );
    this.scene.add(this.world);

    window.addEventListener("resize", () => this.resize());
    this.resize();
  }

  /** The canvas the 3D view draws into; clicking it takes the mouse. */
  get canvas(): HTMLCanvasElement {
    return this.renderer.domElement;
  }

  /**
   * Starts the render loop. `onFrame` runs before each render. An exception
   * in it is logged and the loop carries on: three.js stops the loop for good
   * if a frame throws, which would also stop input reaching the server.
   */
  start(onFrame: (dt: number, now: number) => void): void {
    let lastError = -Infinity;
    this.renderer.setAnimationLoop((now: number) => {
      this.frameTimer.beginFrame();
      this.timer.update(now);
      try {
        onFrame(Math.min(this.timer.getDelta(), 0.1), now);
      } catch (err) {
        if (now - lastError > 1000) console.error("frame update failed", err);
        lastError = now;
      }
      // The sky, planet and sun are infinitely far away, so they follow the camera.
      const renderHeight = this.renderer.domElement.height;
      this.sky.update(this.camera, renderHeight);
      this.planet?.update(this.camera);
      this.sun.update(this.camera, renderHeight);
      this.dust.update(
        this.cameraWorld(new THREE.Vector3()),
        this.camera.position,
        this.renderer.getPixelRatio(),
      );
      this.frameTimer.beginGpu();
      this.bay.drawShadows(this.renderer);
      this.post.render(
        this.scene,
        this.camera,
        this.origin,
        now / 1000,
        this.seated ? this.cab : null,
      );
      if (this.shot) this.takeShot(this.shot);
      this.shot = null;
      this.frameTimer.endGpu();
      this.frameTimer.endFrame();
    });
  }

  /** What frames are costing; see FrameTimer. */
  get frameStats(): FrameStats {
    return this.frameTimer.stats;
  }

  /**
   * Caps the 3D view's pixel count; Infinity renders every pixel of the
   * screen. A 16:9 window at 1920 × 1080 pixels gets exactly 1080p; other
   * shapes get the same count. The view never renders more pixels than the
   * screen has, and the HTML HUD always renders at the screen's own resolution.
   */
  setMaxRenderPixels(pixels: number): void {
    if (pixels === this.maxRenderPixels) return;
    this.maxRenderPixels = pixels;
    this.resize();
  }

  /**
   * How strongly bright light blooms (0 turns bloom off), and how far the
   * sun's glare reaches (1 is the default look).
   */
  setBloom(strength: number, glare: number): void {
    this.post.setBloom(strength, glare);
  }

  /** Whether blows to the hull shake the cab. */
  setShake(on: boolean): void {
    this.shakes = on;
    if (!on) this.cab.shake.still();
  }

  /** Shadow resolution and the light shafts' detail. */
  setLighting(quality: LightingQuality): void {
    if (quality === this.lighting) return;
    this.lighting = quality;
    this.post.setLighting(quality);
    const size = quality === "high" ? 2048 : 1024;
    const shadow = this.sunLight.shadow;
    shadow.mapSize.set(size, size);
    shadow.map?.dispose();
    shadow.map = null; // three makes a new one at the new size
  }

  /** The 3D view's size in device pixels, as rendered. */
  get renderSize(): { width: number; height: number } {
    const canvas = this.renderer.domElement;
    return { width: canvas.width, height: canvas.height };
  }

  /** The screen's own resolution for this window, in device pixels. */
  get nativeSize(): { width: number; height: number } {
    const ratio = window.devicePixelRatio;
    return {
      width: Math.round(window.innerWidth * ratio),
      height: Math.round(window.innerHeight * ratio),
    };
  }

  setRules(rules: Rules): void {
    this.mothership.setRules(rules);
    this.harvest.setRules(rules);
  }

  /** The tug the crew fly, for every tug and the local player's cockpit. */
  setTugModel(model: Model): void {
    this.bay.light(model.scene);
    this.bay.setTugModel(model);
    this.ships.setModel(model);
    this.tugCameras = model.cameras;
    this.cab.setModel(model);
  }

  /** The figure strapped into every seat that's taken. */
  setCrewModel(model: Model): void {
    this.bay.light(model.scene);
    this.ships.setCrewModel(model);
    this.cab.setCrewModel(model);
  }

  /** The EEV Meridian. */
  setMeridianModel(model: Model): void {
    this.bay.light(model.scene);
    this.bay.setMeridianModel(model);
    this.mothership.setModel(model);
    this.meridianCameras = model.cameras;
  }

  /** The Clamshell, the Meridian's harvester drone. */
  setDroneModel(model: Model): void {
    this.bay.light(model.scene);
    this.harvest.setModel(model);
  }

  /** Mirrors game state into the scene. */
  sync(state: ViewState, dt: number, now: number): void {
    const time = now / 1000;
    const frame = state.frame;
    const ships: EntityFrame[] = [];
    const blocks: EntityFrame[] = [];
    let mothership: EntityFrame | undefined;
    const states = new Map<EntityId, ShipState>();
    for (const s of frame?.ships ?? []) states.set(s.id, s);
    for (const e of frame?.entities ?? []) {
      if (e.kind === "mothership") mothership = e;
      else if (e.kind === "block") blocks.push(e);
      else ships.push(e);
    }

    const own = ships.find((e) => e.id === state.ownShip);
    this.tugs = ships;
    this.ownTug = own;
    this.meridian = mothership;
    if (own) this.origin.copy(own.position);
    else if (mothership) this.origin.copy(mothership.position).add(this.mothership.dockOffset);
    this.world.position.copy(this.origin).negate();

    // Settle this frame's camera now, before anything is projected through it
    // (markers, targeting). Left to the renderer, it would lag by a frame.
    this.seated = own !== undefined && state.seat !== null;
    this.ownShip = state.ownShip;
    if (this.seated && state.seat && own) {
      const { seat, head, attitude } = state.seat;
      const ship = states.get(own.id);
      this.cab.setTug(ship?.tug ?? 0);
      if (ship) this.cab.syncCrew(ship, frame?.players ?? [], seat, dt);
      this.cab.update(seat, head, attitude, SUN_DIRECTION, dt);
      this.cab.placeWorldCamera(this.camera, attitude);
      this.eye.copy(this.cab.eye(seat)).applyQuaternion(attitude);
      this.attitude.copy(attitude);
    } else {
      this.cab.leaveScreen(true);
      this.cab.shake.still();
      this.camera.position.set(0, 0, 0);
      this.camera.quaternion.copy(state.gaze);
      this.camera.updateMatrixWorld();
      this.eye.copy(this.camera.position);
    }

    this.mothership.sync(
      mothership,
      time,
      state.dockEmphasis,
      this.cameraWorld(new THREE.Vector3()),
    );
    this.bay.sync(mothership, ships, this.camera, this.origin);
    this.asteroids.sync(state.field, frame?.tick ?? 0, state.tickSeconds);
    const eye = this.cameraWorld(new THREE.Vector3());
    this.decks.sync(this.renderer, ships, states, own ? own.id : null, eye, dt);
    this.blocks.sync(blocks, frame?.blocks ?? []);
    this.harvest.sync({
      harvest: state.harvest,
      field: state.field,
      ships: frame?.ships ?? [],
      ownShip: state.ownShip,
      meridian: mothership,
      tick: frame?.tick ?? 0,
      tickSeconds: state.tickSeconds,
      viewer: this.cameraWorld(new THREE.Vector3()),
      time,
    });
    this.gravel.sync(state.field);
    this.landmarks.sync(state.field);
    if (state.field.generation !== this.dustGeneration && state.field.asteroids.size > 0) {
      this.dustGeneration = state.field.generation;
      this.post.setDustSources([
        ...[...state.field.asteroids.values()].map((r) => r.state),
        ...state.field.landmarks,
        ...this.outskirts,
      ]);
    }
    const blockInfo = new Map((frame?.blocks ?? []).map((b) => [b.id, b]));
    this.ships.sync(
      ships,
      states,
      frame?.players ?? [],
      (id) => {
        const rock = this.rock(id);
        if (rock) return rock;
        const block = this.blocks.object(id);
        const info = blockInfo.get(id);
        return block && info ? { position: block.position, resource: info.resource } : undefined;
      },
      time,
      dt,
      own ? own.id : null,
      this.cameraWorld(new THREE.Vector3()),
    );
    this.jetPuffs.sync(ships, state.jets, dt);
    this.particles.update(dt);
  }

  /** Where `world` (world coordinates) lands on screen, in CSS pixels. */
  project(world: THREE.Vector3): ScreenPoint {
    const p = world.clone().sub(this.origin);
    const viewSpace = p.clone().applyMatrix4(this.camera.matrixWorldInverse);
    p.project(this.camera);
    const behind = viewSpace.z > 0;
    const { clientWidth: w, clientHeight: h } = this.renderer.domElement;
    let x = (p.x * 0.5 + 0.5) * w;
    let y = (-p.y * 0.5 + 0.5) * h;
    if (behind) {
      x = w - x;
      y = h - y;
    }
    return { x, y, behind };
  }

  /** Screen-space radius in CSS pixels of a sphere at `world`. */
  projectedRadius(world: THREE.Vector3, radius: number): number {
    const distance = Math.max(world.clone().sub(this.origin).distanceTo(this.camera.position), 1);
    const h = this.renderer.domElement.clientHeight;
    return (
      (radius / distance) * (h / (2 * Math.tan(THREE.MathUtils.degToRad(this.camera.fov) / 2)))
    );
  }

  /** Unit vector along the camera's line of sight, in world axes. */
  aim(out = new THREE.Vector3()): THREE.Vector3 {
    return this.camera.getWorldDirection(out);
  }

  /** The camera's position in world coordinates. */
  cameraWorld(out = new THREE.Vector3()): THREE.Vector3 {
    return out.copy(this.camera.position).add(this.origin);
  }

  /**
   * Where the local player looks from, in world coordinates. This is the seat's
   * eye even while the camera is on a screen, so it goes with the gaze.
   */
  eyeWorld(out = new THREE.Vector3()): THREE.Vector3 {
    return out.copy(this.eye).add(this.origin);
  }

  /**
   * The cab's interactive part under the reticle and within reach, by its name
   * in the tug model. Casts a ray, so call it once a frame, after `sync`.
   */
  aimedPart(cursor: THREE.Vector2 | null): string | null {
    return this.seated ? this.cab.aimedPart(cursor) : null;
  }

  /** Where the screen named `name` is over the view; null for any other part. */
  screenOver(name: string, seat: Seat): ScreenOver | null {
    const { clientWidth, clientHeight } = this.renderer.domElement;
    return this.seated ? this.cab.screenOver(name, seat, clientWidth, clientHeight) : null;
  }

  /** Whether the line on top of `seat`'s Main screen is in view from the seat. */
  seesMainLine(seat: Seat): boolean {
    const { clientWidth, clientHeight } = this.renderer.domElement;
    const main = this.screenOver(`Screen · ${seat === "pilot" ? "Pilot" : "Cutter"} · Main`, seat);
    return main !== null && topLineInView(main.rect, clientWidth, clientHeight);
  }

  /** Lights the cab part named `name`, or none; `ready` is whether it can be used. */
  lightPart(name: string | null, ready = true): void {
    this.cab.parts.light(name, ready);
  }

  /**
   * Eases the camera square onto a cab screen, by its name in the tug model,
   * until the screen and the switches round it fill most of the view. False if there's no such screen
   * or the player isn't in a seat. The player's gaze doesn't move.
   */
  focusScreen(name: string): boolean {
    return this.seated && this.cab.focusScreen(name);
  }

  /** Eases the camera back to the seat. */
  leaveScreen(): void {
    this.cab.leaveScreen();
  }

  /** The screen `focusScreen` put the camera on, and where the screen is over the view. */
  focusedScreen(): FocusedScreen | null {
    const { clientWidth, clientHeight } = this.renderer.domElement;
    return this.cab.focusedScreen(clientWidth, clientHeight);
  }

  /** The keys, levers and knobs of tug `ship`: in the player's own cab, and as the world draws them. */
  switches(ship: EntityId): Switches[] {
    const own = ship === this.ownTug?.id ? this.cab.switches : null;
    const seen = this.ships.switches(ship);
    return [own, seen].filter((s) => s !== null && s !== undefined);
  }

  /**
   * Takes `shot` once this frame is drawn. False if there's no such camera
   * now, such as one on a Meridian that has left.
   */
  film(shot: Shot): boolean {
    if (!this.cameraOf(shot)) return false;
    this.shot = shot;
    return true;
  }

  private cameraOf({ on, anchor }: Shot): { from: EntityFrame; at: CameraAnchor } | null {
    const from = on === "tug" ? this.ownTug : this.meridian;
    const at = (on === "tug" ? this.tugCameras : this.meridianCameras).get(anchor);
    return from && at ? { from, at } : null;
  }

  /**
   * Draws the world as a camera on a tug or the Meridian sees it. The picture
   * makes do with the sun's shadows as drawn for the player's own view, and
   * goes without the drifting dust, which is made for the player's eye.
   */
  private takeShot(shot: Shot): void {
    const found = this.cameraOf(shot);
    if (!found) return;
    const { from, at } = found;
    const camera = this.shotCamera;
    camera.aspect = shot.aspect;
    const half = Math.tan(THREE.MathUtils.degToRad(shot.width) / 2);
    camera.fov = THREE.MathUtils.radToDeg(2 * Math.atan(half / shot.aspect));
    camera.updateProjectionMatrix();
    camera.position.copy(at.position).applyQuaternion(from.orientation);
    camera.position.add(from.position).sub(this.origin);
    camera.quaternion.copy(from.orientation).multiply(at.quaternion);
    camera.rotateX(THREE.MathUtils.degToRad(shot.tilt));
    camera.updateMatrixWorld();

    const body = this.ownTug && this.ships.body(this.ownTug.id);
    const hidden = body && !body.visible;
    if (hidden) body.visible = true;
    this.decks.film(this.ownTug ?? null);
    this.dust.points.visible = false;
    const { shadow } = this.sunLight;
    shadow.autoUpdate = false;
    this.scene.matrixWorldAutoUpdate = false;
    this.bay.sync(this.meridian, this.tugs, camera, this.origin);

    this.renderer.setRenderTarget(shot.target);
    this.renderer.render(this.scene, camera);
    this.renderer.setRenderTarget(null);

    this.scene.matrixWorldAutoUpdate = true;
    shadow.autoUpdate = true;
    this.dust.points.visible = true;
    if (hidden) body.visible = false;
    this.decks.film(null);
  }

  /** A drawn rock: where it is, how big it is, and where its surface is. */
  rock(id: EntityId): DrawnRock | undefined {
    const object = this.asteroids.object(id);
    if (!object) return undefined;
    return {
      position: object.position,
      radius: object.scale.x,
      resource: object.userData.resource as Resource,
      surface: (from) => this.asteroids.surfacePoint(id, from),
      eachCorner: (visit) => this.asteroids.eachCorner(id, visit),
    };
  }

  /**
   * Plays what happened at the rocks, as the delayed render clock reaches it
   * (`SnapshotBuffer.takeEvents`). Purely for show.
   */
  playEvents(events: readonly MiningEvent[], blocks: ReadonlyMap<EntityId, Resource>): void {
    for (const event of events) {
      switch (event.kind) {
        case "blockFreed": {
          // The block cracks off: a puff of its stone and a hot rim.
          const rock = this.rock(event.rock);
          if (!rock) break;
          const at = new THREE.Vector3().fromArray(event.at);
          const out = at.clone().sub(rock.position).normalize();
          this.particles.burst(at, {
            count: 90,
            color: RESOURCE_INFO[rock.resource].color,
            speed: 3,
            life: 3,
            size: 1.2,
            direction: out,
            spread: 1,
            radius: 1.5,
          });
          this.particles.burst(at, {
            count: 30,
            color: 0xffd2a0,
            speed: 8,
            life: 0.8,
            size: 0.6,
            direction: out,
            spread: 1.2,
          });
          break;
        }
        case "segmentCut":
        case "glazed": {
          const at = new THREE.Vector3().fromArray(event.at);
          const hot = event.kind === "glazed" ? 0xfff6c8 : 0xffc890;
          this.particles.burst(at, { count: 12, color: hot, speed: 5, life: 0.6, size: 0.8 });
          break;
        }
        case "faceCracked": {
          // The whole face lets go: a slow bloom of vapour, and chips of ice.
          const rock = this.rock(event.rock);
          if (!rock) break;
          const at = new THREE.Vector3().fromArray(event.at);
          const out = at.clone().sub(rock.position).normalize();
          const ice = { color: RESOURCE_INFO.ice.color, direction: out, spread: 1, radius: 9 };
          this.particles.burst(at, { ...ice, count: 160, speed: 2.5, life: 5, size: 2.6 });
          this.particles.burst(at, { ...ice, count: 90, speed: 7, life: 2.5, size: 0.7 });
          break;
        }
        case "caught": {
          // Grit shaken loose as the net takes the block's weight.
          const resource = blocks.get(event.block);
          if (!resource) break;
          this.particles.burst(new THREE.Vector3().fromArray(event.at), {
            count: 40,
            color: resource === "ice" ? ICE_GRIT : STONE_GRIT,
            speed: 0.8,
            life: 2,
            size: 0.4,
            radius: 1.5,
          });
          break;
        }
        case "impact":
          this.playImpact(event);
          break;
        default:
          break;
      }
    }
  }

  /** Dust and sparks where a tug struck something, and a shake in the player's own cab. */
  private playImpact(impact: Impact): void {
    const strength = impactStrength(impact);
    const at = new THREE.Vector3().fromArray(impact.at);
    const push = new THREE.Vector3().fromArray(impact.push);
    const rock = impact.with === "rock" && impact.other !== null ? this.rock(impact.other) : null;
    // Grit off whatever was struck; the Meridian's hull has none to give.
    if (impact.with !== "meridian") {
      this.particles.burst(at, {
        count: Math.round(12 + 70 * strength),
        color: rock?.resource === "ice" ? ICE_GRIT : STONE_GRIT,
        speed: 0.8 + 4 * strength,
        life: 2.5,
        size: 0.35 + 0.35 * strength,
        direction: push,
        spread: 1,
        radius: 0.8,
      });
    }
    // Steel strikes sparks from stone and from steel, never from ice.
    if (strength > SPARKS_FROM && rock?.resource !== "ice") {
      this.particles.burst(at, {
        count: Math.round(70 * strength),
        color: SPARK,
        speed: 6 + 16 * strength,
        life: 0.45,
        size: 0.13,
        direction: push,
        spread: 1,
        radius: 0.15,
      });
    }
    if (this.shakes && this.seated && impact.ship === this.ownShip) {
      push.applyQuaternion(this.attitude.clone().invert());
      this.cab.shake.hit(push, strength);
    }
  }

  private resize(): void {
    const { innerWidth: width, innerHeight: height } = window;
    const pixelRatio = Math.min(
      window.devicePixelRatio,
      Math.sqrt(this.maxRenderPixels / Math.max(width * height, 1)),
    );
    this.renderer.setPixelRatio(pixelRatio);
    const aspect = width / Math.max(height, 1);
    const halfWidth = Math.tan(THREE.MathUtils.degToRad(HORIZONTAL_FOV) / 2);
    this.camera.fov = THREE.MathUtils.clamp(
      THREE.MathUtils.radToDeg(2 * Math.atan(halfWidth / aspect)),
      ...VERTICAL_FOV_LIMITS,
    );
    this.camera.aspect = aspect;
    this.camera.updateProjectionMatrix();
    this.cab.setProjection(this.camera.fov, aspect);
    this.renderer.setSize(width, height);
    this.post.setSize(width, height, pixelRatio);
    this.particles.setViewport(height * pixelRatio, this.camera.fov);
  }
}
