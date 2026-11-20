import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { SunLight } from "three/addons/lights/SunLight.js";

import type { AsteroidField } from "../game/field";
import { RESOURCE_INFO } from "../game/resources";
import type { EntityFrame, Frame } from "../game/snapshots";
import type { EntityId } from "../net/protocol/EntityId";
import type { ShipState } from "../net/protocol/ShipState";
import type { Resource } from "../net/protocol/Resource";
import type { Rules } from "../net/protocol/Rules";
import { AsteroidRenderer } from "./asteroids";
import { createDistantBelt, createEnvironment, Dust, Sun, SUN_DIRECTION } from "./backdrop";
import { FrameTimer, type FrameStats } from "./frame-timer";
import { GravelRenderer } from "./gravel";
import { createOutskirts, type OutskirtRock, planOutskirts } from "./outskirts";
import { LandmarkRenderer } from "./landmarks";
import { loadModels } from "./models";
import { MothershipRenderer } from "./mothership";
import { Particles } from "./particles";
import { type LightingQuality, PostProcess } from "./post";
import { createRockTextures } from "./rock-textures";
import { ShipRenderer } from "./ships";
import { Sky } from "./sky";

/** Chase-camera distance in normal flight, and when watching the departure. */
const FLIGHT_DISTANCE = 48;
const CINEMATIC_DISTANCE = 720;
/**
 * The camera orbits a point this far above the ship, so the ship sits low in
 * frame and the line of sight (which is also "forward" for thrust) runs past
 * it rather than down at it.
 */
const LOOK_ABOVE = 7;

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

export interface ViewState {
  frame: Frame | null;
  /** The tug the local player is aboard: the floating origin follows it. */
  ownShip: EntityId | null;
  field: AsteroidField;
  /** Emphasise the delivery zone (0..1). */
  dockEmphasis: number;
  /** Pull the camera out to watch the mothership leave. */
  cinematic: boolean;
}

export interface DrawnRock {
  /** World coordinates (the world group's frame). */
  position: THREE.Vector3;
  radius: number;
  resource: Resource;
  /** Where a line from `from` toward the centre meets the rock's surface. */
  surface(from: THREE.Vector3): THREE.Vector3 | undefined;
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
 * Floating origin: everything is drawn relative to the local player's ship,
 * which sits at the scene origin. World coordinates can grow huge in a space
 * game; this keeps the numbers that reach the GPU small. The orbit camera
 * targets the origin, so it follows the ship for free.
 */
export class View {
  readonly camera: THREE.PerspectiveCamera;
  /** World position drawn at the scene origin (the local ship, usually). */
  readonly origin = new THREE.Vector3();

  private readonly renderer: THREE.WebGLRenderer;
  private readonly post: PostProcess;
  private readonly frameTimer: FrameTimer;
  private readonly scene = new THREE.Scene();
  private readonly controls: OrbitControls;
  private readonly timer = new THREE.Timer();
  private readonly sky: Sky;
  private readonly sun: Sun;
  private readonly sunLight: SunLight;
  private lighting: LightingQuality = "high";
  private readonly dust = new Dust();
  /** Holds everything placed in world coordinates; offset by -origin each frame. */
  private readonly world = new THREE.Group();
  private readonly particles = new Particles();
  private readonly asteroids: AsteroidRenderer;
  private readonly gravel: GravelRenderer;
  private readonly landmarks: LandmarkRenderer;
  private readonly ships: ShipRenderer;
  private readonly mothership = new MothershipRenderer();
  /** The belt's rocks round the field: scenery, but they shed dust too. */
  private readonly outskirts: OutskirtRock[] = planOutskirts();
  private placedCamera = false;
  private wasCinematic = false;
  /** Orbit distance to restore after the cinematic. */
  private flightDistance = FLIGHT_DISTANCE;
  /** Orbit distance being eased toward, if any. */
  private easeTarget: number | null = null;
  /** The field layout the dust was gathered for. */
  private dustGeneration = -1;
  private maxRenderPixels = DEFAULT_RENDER_PIXELS;

  constructor(container: HTMLElement) {
    // Antialiasing happens in the post-process's multisampled scene target.
    this.renderer = new THREE.WebGLRenderer({
      antialias: false,
      powerPreference: "high-performance",
    });
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.0;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    container.appendChild(this.renderer.domElement);
    this.frameTimer = new FrameTimer(this.renderer.getContext());

    this.camera = new THREE.PerspectiveCamera(60, 1, 1, 200_000);
    this.camera.position.set(-FLIGHT_DISTANCE, LOOK_ABOVE + 5, 0);

    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.enablePan = false;
    this.controls.minDistance = 18;
    this.controls.maxDistance = 1600;
    this.controls.target.set(0, LOOK_ABOVE, 0);

    this.timer.connect(document); // pauses delta accumulation while the tab is hidden

    this.scene.background = new THREE.Color(0x010207);
    this.scene.environment = createEnvironment(this.renderer);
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

    this.sunLight = sun;
    this.sky = new Sky(rockTextures.noise);
    this.sun = new Sun(SUN_COLOR);
    this.scene.add(this.sky.object, this.sun.object, this.dust.points);

    this.asteroids = new AsteroidRenderer(rockTextures, {
      onDepleted: ({ position, radius, resource }) => this.debrisBurst(position, radius, resource),
    });
    this.gravel = new GravelRenderer(rockTextures);
    this.landmarks = new LandmarkRenderer(rockTextures);
    this.ships = new ShipRenderer(this.particles);
    this.world.add(
      createDistantBelt(rockTextures),
      createOutskirts(rockTextures, this.outskirts),
      this.landmarks.group,
      this.asteroids.group,
      this.gravel.group,
      this.mothership.root,
      this.ships.group,
      this.particles.points,
    );
    this.scene.add(this.world);

    window.addEventListener("resize", () => this.resize());
    this.resize();

    void loadModels().then((models) => {
      if (models.prospector) this.ships.setModel(models.prospector);
      if (models.mothership) this.mothership.setModel(models.mothership);
    });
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
      // Both infinitely far away: they follow the camera.
      const renderHeight = this.renderer.domElement.height;
      this.sky.update(this.camera, renderHeight);
      this.sun.update(this.camera, renderHeight);
      this.dust.update(
        this.cameraWorld(new THREE.Vector3()),
        this.camera.position,
        this.renderer.getPixelRatio(),
      );
      this.frameTimer.beginGpu();
      this.post.render(this.scene, this.camera, this.origin, now / 1000);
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
  }

  /** Mirrors game state into the scene. */
  sync(state: ViewState, dt: number, now: number): void {
    const time = now / 1000;
    const frame = state.frame;
    const ships: EntityFrame[] = [];
    let mothership: EntityFrame | undefined;
    const states = new Map<EntityId, ShipState>();
    for (const s of frame?.ships ?? []) states.set(s.id, s);
    for (const e of frame?.entities ?? []) {
      if (e.kind === "mothership") mothership = e;
      else ships.push(e);
    }

    const own = ships.find((e) => e.id === state.ownShip);
    if (own) this.origin.copy(own.position);
    else if (mothership) this.origin.copy(mothership.position).add(this.mothership.dockOffset);
    this.world.position.copy(this.origin).negate();

    if (own && !this.placedCamera) {
      // Start behind the ship, looking past it toward the belt.
      const back = new THREE.Vector3(0, 0, 1).applyQuaternion(own.orientation);
      this.camera.position
        .copy(back.multiplyScalar(FLIGHT_DISTANCE))
        .add(new THREE.Vector3(0, 14, 0));
      this.placedCamera = true;
    }
    this.easeCameraDistance(state.cinematic, dt);
    // Settle this frame's camera now, before anything is projected through it
    // (markers, targeting). Left to the renderer, it would lag by a frame.
    this.controls.update();
    this.camera.updateMatrixWorld();

    this.mothership.sync(
      mothership,
      time,
      state.dockEmphasis,
      this.cameraWorld(new THREE.Vector3()),
    );
    this.asteroids.sync(state.field, dt, time);
    this.gravel.sync(state.field);
    this.landmarks.sync(state.field);
    if (state.field.generation !== this.dustGeneration && state.field.asteroids.size > 0) {
      this.dustGeneration = state.field.generation;
      this.post.setDustSources([
        ...state.field.asteroids.values(),
        ...state.field.landmarks,
        ...this.outskirts,
      ]);
    }
    this.ships.sync(ships, states, (id) => this.rock(id), time, dt);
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

  /** A drawn rock: where it is, how big it currently looks, and where its surface is. */
  rock(id: EntityId): DrawnRock | undefined {
    const object = this.asteroids.object(id);
    if (!object) return undefined;
    return {
      position: object.position,
      radius: object.scale.x,
      resource: object.userData.resource as Resource,
      surface: (from) => this.asteroids.surfacePoint(id, from),
    };
  }

  private debrisBurst(position: THREE.Vector3, radius: number, resource: Resource): void {
    const color = RESOURCE_INFO[resource].color;
    this.particles.burst(position, {
      count: 160,
      color,
      speed: 18,
      life: 3,
      size: radius * 0.18,
      radius: radius * 0.6,
    });
    this.particles.burst(position, {
      count: 60,
      color: 0xffd2a0,
      speed: 35,
      life: 1.2,
      size: 1.5,
      radius: radius * 0.3,
    });
  }

  /** Pulls the camera out for the cinematic and back in afterwards; otherwise leaves zoom to the player. */
  private easeCameraDistance(cinematic: boolean, dt: number): void {
    const offset = this.camera.position.clone().sub(this.controls.target);
    const current = offset.length();
    if (cinematic !== this.wasCinematic) {
      this.wasCinematic = cinematic;
      if (cinematic) this.flightDistance = current;
      this.easeTarget = cinematic ? CINEMATIC_DISTANCE : this.flightDistance;
      this.controls.autoRotate = cinematic;
      this.controls.autoRotateSpeed = 0.35;
    }
    if (this.easeTarget === null) return;
    const next = current + (this.easeTarget - current) * (1 - Math.exp(-1.2 * dt));
    this.camera.position.copy(this.controls.target).addScaledVector(offset, next / current);
    if (Math.abs(next - this.easeTarget) < 0.5) this.easeTarget = null;
  }

  private resize(): void {
    const { innerWidth: width, innerHeight: height } = window;
    const pixelRatio = Math.min(
      window.devicePixelRatio,
      Math.sqrt(this.maxRenderPixels / Math.max(width * height, 1)),
    );
    this.renderer.setPixelRatio(pixelRatio);
    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(width, height);
    this.post.setSize(width, height, pixelRatio);
    this.particles.setViewport(height * pixelRatio, this.camera.fov);
  }
}
