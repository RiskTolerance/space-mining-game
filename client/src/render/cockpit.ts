import * as THREE from "three";
import type { SunLightShadow } from "three/addons/lights/SunLightShadow.js";

import type { PlayerState } from "../net/protocol/PlayerState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";
import type { BayLights } from "./bay-lights";
import { CabLight } from "./cab-light";
import { CabParts } from "./cab-parts";
import { Crew } from "./crew";
import { FocusCamera } from "./focus-camera";
import { type Model, showTugNumber } from "./models";
import { addGlare, type CabPass, type GlareUniforms } from "./post";
import { Shake } from "./shake";
import {
  distanceTo,
  distanceToFill,
  planeRound,
  type Rect,
  rectOnView,
  type ScreenPlane,
  screenPlane,
} from "./screen-plane";
import { softShadowPars } from "./shadow-filter";
import { Switches } from "./switches";

/** Near and far planes for the tug: it's drawn in its own pass, so it can sit right at the eye. */
const NEAR = 0.02;
const FAR = 60;
const SHADOW_MAP_SIZE = 2048;
/**
 * How far round the seat's eye the fine shadow map reaches (half its width),
 * m. The tug's own map spreads 2048 texels over the whole tug, about 1.4 cm
 * each, which shows as steps along the frames' shadows on the dash; this one
 * is about 3 mm, and the cab's materials read it near the eye.
 */
const NEAR_SHADOW_REACH = 3;
/** Where the fine map hands over to the coarse one: this fraction of the way to its edge. */
const NEAR_SHADOW_FADE = 0.8;
/**
 * A layer only the cab's lights are on. Drawing the scene through a camera
 * that sees just this layer draws no meshes but still updates the sun's
 * shadow map (see updateShadow).
 */
const LIGHTS_ONLY = 31;
/** Until the tug model loads: roughly where the Sidecar's seats are. */
const DEFAULT_EYES: Record<Seat, THREE.Vector3> = {
  pilot: new THREE.Vector3(-5.5, 1.17, -6.1),
  cutter: new THREE.Vector3(-3.6, 1.17, -6.1),
};

/** The cabin light's strength, cd, with the lights up and down, and how fast it changes, cd/s. */
const LIGHTS_UP = 2.2;
const LIGHTS_DOWN = 0.25;
const LIGHTS_FADE = 5;
/** The keys under each Main screen, and the light behind them. */
const SOFTKEY = /^Control · \w+ · Softkey \d$/;
const KEY_GLOW = new THREE.Color(0x9fc4cc).multiplyScalar(0.09);

/** A cab screen the camera is square on, or easing onto. */
export interface FocusedScreen {
  /** The screen's name in the tug model. */
  name: string;
  /** The rectangle the screen covers, in CSS pixels; null while part of the screen is behind the camera. */
  rect: Rect | null;
  /** The same for the screen and the switches round it, which the camera takes in together. */
  frame: Rect | null;
  /** The camera has arrived. */
  settled: boolean;
  /** How far the camera is from the screen once it has arrived, m. */
  distance: number;
}

/** One of the cab's screens and what the camera takes in when it's on that screen. */
interface Panel {
  face: ScreenPlane;
  /** The face and the switches that go with it. */
  whole: ScreenPlane;
}

/** A switch goes with the screen nearest to it, if that's no further off than this, m. */
const BESIDE = 0.25;
/** The lettering round a switch, and how far a thrown lever swings, are within this, m. */
const LETTERING = 0.03;

/**
 * The local player's own tug, drawn over the world with its own camera
 * (render/post.ts) so the cab can sit centimetres from the eye while the
 * world keeps its 1 m near plane, and no rock ever pokes into the cab. It's
 * the whole tug, not just the cab: from the Sidecar's seats you see the
 * forward bumper, the cargo deck and the radiators through the glass.
 *
 * It draws straight onto the screen after the composite, so its materials
 * are its own copies that add the sun's glare themselves.
 *
 * Everything here is ship-local and never moves. The camera sits at the
 * seat's eye, turned by the head, unless it's on a screen (`focusScreen`);
 * the world camera takes the same pose with the ship's attitude applied
 * (`placeWorldCamera`). The sun comes in from
 * wherever it is relative to the ship, so the window frames' shadows sweep
 * across the cab as the tug turns.
 */
export class Cockpit implements CabPass {
  readonly scene = new THREE.Scene();
  readonly camera = new THREE.PerspectiveCamera(60, 1, NEAR, FAR);
  /** The switches and screens the player can aim at. */
  readonly parts = new CabParts();
  /** The cabin light is up. */
  bright = true;

  private moving: Switches | null = null;

  /** The crew's heads swaying after a blow; `View` turns it off for players who ask. */
  readonly shake = new Shake();

  private readonly focus = new FocusCamera();
  /** The name of the screen the camera is on or heading to. */
  private focused: string | null = null;
  /** The cab's screens, by name. */
  private panels = new Map<string, Panel>();
  private tug: THREE.Object3D | null = null;
  /** The tug's materials, copied so they can add the glare; disposed with the tug. */
  private materials: THREE.Material[] = [];
  private readonly glare: GlareUniforms;
  private readonly bay: BayLights;
  private readonly light = new CabLight();
  /** The crew in this tug's seats; null until both models load. */
  private crew: Crew | null = null;
  private crewModel: THREE.Object3D | null = null;
  private tugNumber = 0;
  private eyes = DEFAULT_EYES;
  private readonly sun: THREE.DirectionalLight;
  /**
   * Lights nothing (no intensity) but carries the fine shadow map round the
   * eye, which the cab's materials read in place of the sun's (withSunShadows).
   */
  private readonly nearSun: THREE.DirectionalLight;
  private readonly cabinLight: THREE.PointLight;
  /** The tug's bounding sphere: what the sun's shadows cover. */
  private readonly bounds = new THREE.Sphere(new THREE.Vector3(), 12);
  private readonly inverse = new THREE.Quaternion();
  private readonly toSun = new THREE.Vector3();
  /** The world's shadow over the tug: see shadeFrom. */
  private readonly worldShade: WorldShadeUniforms = {
    uWorldShadow: { value: null },
    uWorldShadowFromView: { value: new THREE.Matrix4() },
  };
  /** Sees only the lights: see updateShadow. */
  private readonly lightsCamera = new THREE.Camera();
  /** Somewhere for that empty draw to go. */
  private readonly lightsTarget = new THREE.WebGLRenderTarget(1, 1, { depthBuffer: false });

  constructor(
    environment: THREE.Texture,
    sunColor: THREE.ColorRepresentation,
    sunIntensity: number,
    glare: GlareUniforms,
    bay: BayLights,
  ) {
    this.glare = glare;
    this.bay = bay;
    this.scene.environment = environment;
    this.scene.environmentIntensity = 0.3;
    // As little fill as the world gets, plus a dim cabin light so the
    // shadowed side of the cab isn't black.
    const fill = new THREE.HemisphereLight(0x6f7f9f, 0x15110d, 0.12);
    this.cabinLight = new THREE.PointLight(0xffe8d0, LIGHTS_UP, 8, 2);

    this.sun = new THREE.DirectionalLight(sunColor, sunIntensity);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
    this.sun.shadow.bias = -0.0005;
    this.sun.shadow.normalBias = 0.02;
    // After the sun, so it's the second directional light the materials see.
    this.nearSun = new THREE.DirectionalLight(sunColor, 0);
    this.nearSun.castShadow = true;
    this.nearSun.shadow.mapSize.set(SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
    this.nearSun.shadow.bias = -0.0005;
    this.nearSun.shadow.normalBias = 0.005;
    const near = this.nearSun.shadow.camera;
    near.left = near.bottom = -NEAR_SHADOW_REACH;
    near.right = near.top = NEAR_SHADOW_REACH;
    near.updateProjectionMatrix();
    this.scene.add(
      fill,
      this.cabinLight,
      this.sun,
      this.sun.target,
      this.nearSun,
      this.nearSun.target,
      this.parts.highlight,
    );
    this.fitShadows();

    // See updateShadow. Every light is on the extra layer, so both draws
    // see the same lights and the materials keep their shader programs.
    for (const light of [fill, this.cabinLight, this.sun, this.nearSun]) {
      light.layers.enable(LIGHTS_ONLY);
    }
    this.lightsCamera.layers.set(LIGHTS_ONLY);
    for (const shadow of [this.sun.shadow, this.nearSun.shadow]) {
      shadow.autoUpdate = false;
      // A shadow camera with layers of its own draws what's on them, not
      // what the viewing camera sees: here, the whole tug.
      shadow.camera.layers.enableAll();
    }
  }

  /** Draws `model` as the tug, with the seats' eyes and the cabin light at its anchors. */
  setModel(model: Model): void {
    if (this.tug) this.scene.remove(this.tug);
    for (const material of this.materials) material.dispose();
    this.tug = model.scene.clone();
    lightKeys(this.tug);
    this.materials = withOwnMaterials(this.tug, (material, outside) =>
      outside ? this.dress(material) : this.dressInside(material),
    );
    showTugNumber(this.tug, this.tugNumber);
    this.scene.add(this.tug);
    this.leaveScreen(true); // measured on the model before
    this.parts.setModel(this.tug);
    this.moving = new Switches(this.tug);
    this.eyes = {
      pilot: model.anchors.get("EyePilot") ?? DEFAULT_EYES.pilot,
      cutter: model.anchors.get("EyeCutter") ?? DEFAULT_EYES.cutter,
    };
    this.panels = panelsOf(this.parts, this.eyes);
    this.light.setModel(this.parts, this.eyes);
    const overhead = model.anchors.get("CabinLight");
    if (overhead) this.cabinLight.position.copy(overhead);
    else this.cabinLight.position.copy(this.eyes.pilot).add(new THREE.Vector3(0, 1, 0));
    new THREE.Box3().setFromObject(this.tug).getBoundingSphere(this.bounds);
    this.fitShadows();
    this.seatCrew();
  }

  /** Draws `model` in the tug's taken seats. */
  setCrewModel(model: Model): void {
    this.crewModel = model.scene.clone();
    withOwnMaterials(this.crewModel, (material) => this.dressInside(material));
    this.seatCrew();
  }

  /** Puts the crew of the tug, `ship`, in their seats, with the local player in `seat`. */
  syncCrew(ship: ShipState, players: readonly PlayerState[], seat: Seat, dt: number): void {
    this.crew?.sync(ship, players, true, seat, dt);
  }

  private seatCrew(): void {
    if (this.crew) this.scene.remove(this.crew.group);
    this.crew = null;
    if (!this.crewModel || !this.tug) return;
    this.crew = new Crew(this.crewModel, this.tug, this.eyes);
    this.scene.add(this.crew.group);
  }

  /** The tug's keys, levers and knobs; null until the model loads. */
  get switches(): Switches | null {
    return this.moving;
  }

  /** The tug has screens to read, so what they show needn't be anywhere else. */
  get hasScreens(): boolean {
    return this.parts.get("Screen · Pilot · Main") !== undefined;
  }

  /**
   * The line of sight through a point of the view, ship-local: `x` and `y` go
   * from -1 to 1, right and up. It holds in focus mode too, when the camera
   * is away from the seat.
   */
  sight(x: number, y: number, out: THREE.Vector3): THREE.Vector3 {
    return out.set(x, y, 0.5).unproject(this.camera).sub(this.camera.position).normalize();
  }

  /**
   * Has `material` take the sun's glare, the sun's shadows and the bay's
   * lamps, as the tug's outside does. Anything lit that joins `scene` needs
   * them all.
   */
  dress(material: THREE.MeshStandardMaterial): void {
    addGlare(material, this.glare);
    withSunShadows(material, this.worldShade);
    this.bay.lightMaterial(material, true);
  }

  /** Has `material` take the cab's own light too, as everything in the cabin does. */
  private dressInside(material: THREE.MeshStandardMaterial): void {
    this.dress(material);
    this.light.lightMaterial(material);
  }

  /** Shows tug `tug`'s hull number (tug 0 is 01). */
  setTug(tug: number): void {
    if (tug === this.tugNumber) return;
    this.tugNumber = tug;
    if (this.tug) showTugNumber(this.tug, tug);
  }

  /** The fine map: it's centred on the eye, where the sun is looked for. */
  get sunShadow(): THREE.LightShadow {
    return this.nearSun.shadow;
  }

  /**
   * The shadow map is drawn by an otherwise empty draw of the scene, early
   * in the frame. Left to the cab's own draw, which goes straight onto the
   * screen, it would break that pass in two.
   */
  updateShadow(renderer: THREE.WebGLRenderer): void {
    const target = renderer.getRenderTarget();
    this.sun.shadow.needsUpdate = true;
    this.nearSun.shadow.needsUpdate = true;
    renderer.setRenderTarget(this.lightsTarget);
    renderer.render(this.scene, this.lightsCamera);
    renderer.setRenderTarget(target);
  }

  /**
   * Takes the shadows the Meridian and the rocks cast on the tug from the
   * world's sun `shadow`, as drawn for `camera` this frame. The world doesn't
   * draw this tug, so its shadow map holds only what stands between the tug
   * and the sun. The near cascade covers the whole cab.
   */
  shadeFrom(shadow: SunLightShadow, camera: THREE.Camera): void {
    this.worldShade.uWorldShadow.value = shadow.map?.depthTexture ?? null;
    this.worldShade.uWorldShadowFromView.value.multiplyMatrices(
      shadow.getMatrix(0),
      camera.matrixWorld, // the cab's view space is the world camera's
    );
  }

  /** The seat's eye, ship-local. */
  eye(seat: Seat): THREE.Vector3 {
    return this.eyes[seat];
  }

  /**
   * Eases the camera square onto the screen named `name` and the switches
   * that go with it, from the seat or another screen. Returns false if the
   * tug has no such screen.
   */
  focusScreen(name: string): boolean {
    const panel = this.panels.get(name);
    if (!panel) return false;
    this.focused = name;
    this.focus.headFor(panel.whole, this.camera);
    return true;
  }

  /** Eases the camera back to the seat, or puts it there `atOnce`. */
  leaveScreen(atOnce = false): void {
    this.focused = null;
    if (atOnce) this.focus.reset();
    else this.focus.headFor(null, this.camera);
  }

  /** The screen the camera is on or heading to, over a view of `width` × `height` CSS pixels. */
  focusedScreen(width: number, height: number): FocusedScreen | null {
    const panel = this.focused === null ? undefined : this.panels.get(this.focused);
    if (!panel) return null;
    const { fov, aspect } = this.camera;
    return {
      name: this.focused!,
      rect: rectOnView(panel.face, this.camera, width, height),
      frame: rectOnView(panel.whole, this.camera, width, height),
      settled: this.focus.settled,
      distance: distanceToFill(panel.whole, fov, aspect),
    };
  }

  /**
   * The part within reach under the reticle or, while the camera is on a
   * screen, under the mouse at `cursor` (-1 to 1 across the view, right and up).
   */
  aimedPart(cursor: THREE.Vector2 | null): string | null {
    if (!this.focus.settled) return null;
    if (!this.focus.screen) return this.parts.under(this.camera);
    return cursor && this.parts.under(this.camera, cursor);
  }

  /**
   * Puts the camera at `seat`'s eye looking along `head` (ship-local), or
   * moves it `dt` seconds along its way to or from a screen, and turns the
   * sun and the reflections to match the ship's `attitude`. `sunDirection`
   * points at the sun in world axes.
   */
  update(
    seat: Seat,
    head: THREE.Quaternion,
    attitude: THREE.Quaternion,
    sunDirection: THREE.Vector3,
    dt: number,
  ): void {
    this.focus.place(this.camera, this.eye(seat), head, dt);
    this.camera.updateMatrixWorld();
    this.moving?.update(dt);
    const light = this.bright ? LIGHTS_UP : LIGHTS_DOWN;
    const change = THREE.MathUtils.clamp(light - this.cabinLight.intensity, -1, 1);
    this.cabinLight.intensity += change * Math.min(LIGHTS_FADE * dt, 1);
    this.light.lamps = (this.cabinLight.intensity - LIGHTS_DOWN) / (LIGHTS_UP - LIGHTS_DOWN);
    this.light.sync(this.camera);

    this.inverse.copy(attitude).invert();
    const toSun = this.toSun.copy(sunDirection).applyQuaternion(this.inverse);
    const reach = 2 * this.bounds.radius;
    this.sun.position.copy(toSun).multiplyScalar(reach).add(this.bounds.center);
    // The fine map looks down the sun's rays at the eye, from outside the
    // tug, so whatever of it stands sunward of the cab still casts.
    this.nearSun.target.position.copy(this.camera.position);
    this.nearSun.position.copy(toSun).multiplyScalar(reach).add(this.camera.position);
    this.scene.environmentRotation.setFromQuaternion(this.inverse);

    // Only the eye in its seat sways: a screen being read holds still.
    this.shake.update(dt);
    if (this.focus.screen || !this.focus.settled) return;
    this.camera.position.add(this.shake.offset);
    this.camera.updateMatrixWorld();
  }

  /**
   * Gives the world camera the cockpit camera's pose with `attitude`
   * applied. The own ship is at the scene origin, so no translation is needed.
   */
  placeWorldCamera(camera: THREE.PerspectiveCamera, attitude: THREE.Quaternion): void {
    camera.position.copy(this.camera.position).applyQuaternion(attitude);
    camera.quaternion.copy(attitude).multiply(this.camera.quaternion);
    camera.updateMatrixWorld();
  }

  /** Matches the world camera's field of view and shape. */
  setProjection(fov: number, aspect: number): void {
    this.camera.fov = fov;
    this.camera.aspect = aspect;
    this.camera.updateProjectionMatrix();
  }

  /** Sizes the sun's shadow camera to the whole tug, whichever way the sun comes from. */
  private fitShadows(): void {
    const r = this.bounds.radius;
    const cam = this.sun.shadow.camera;
    cam.left = cam.bottom = -r;
    cam.right = cam.top = r;
    cam.near = 0.1;
    cam.far = 4 * r;
    cam.updateProjectionMatrix();
    this.sun.target.position.copy(this.bounds.center);
    // The fine map reaches as deep: its camera stands as far from the eye.
    const near = this.nearSun.shadow.camera;
    near.near = 0.1;
    near.far = 4 * r;
    near.updateProjectionMatrix();
  }
}

/** Lights the keys under the Main screens from behind, whether or not the cabin's lamps are up. */
function lightKeys(tug: THREE.Object3D): void {
  const lit = new Map<THREE.Material, THREE.Material>();
  tug.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh) || !SOFTKEY.test(obj.userData.name)) return;
    const plain = obj.material as THREE.MeshStandardMaterial;
    let key = lit.get(plain);
    if (!key) {
      key = plain.clone();
      (key as THREE.MeshStandardMaterial).emissive.copy(KEY_GLOW);
      lit.set(plain, key);
    }
    obj.material = key;
  });
}

/** The parts of the tug outside the cabin, and the glass, by their names in the model. */
const OUTSIDE = /^(Exterior|Glass|Numeral)/;

/**
 * Gives `root`'s meshes their own copies of their materials, with `dress` run
 * on the lit ones. Meshes that share a material share the copy, but the tug's
 * `outside` has copies of its own. The originals are the world's tugs' too,
 * which mustn't change with them.
 */
function withOwnMaterials(
  root: THREE.Object3D,
  dress: (material: THREE.MeshStandardMaterial, outside: boolean) => void,
): THREE.Material[] {
  const inside = new Map<THREE.Material, THREE.Material>();
  const outside = new Map<THREE.Material, THREE.Material>();
  root.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh)) return;
    const original = obj.material as THREE.Material;
    const out = OUTSIDE.test(obj.userData.name);
    const copies = out ? outside : inside;
    let copy = copies.get(original);
    if (!copy) {
      copy = original.clone();
      if (copy instanceof THREE.MeshStandardMaterial) dress(copy, out);
      copies.set(original, copy);
    }
    obj.material = copy;
  });
  return [...inside.values(), ...outside.values()];
}

/**
 * The sun's shadow line in three's light loop, as of three r187. The cab's
 * materials swap it for the fine map near the eye (withSunShadows).
 */
const SUN_SHADOW_LINE =
  "directLight.color *= ( directLight.visible && receiveShadow ) ? getShadow( directionalShadowMap[ i ], directionalLightShadow.shadowMapSize, directionalLightShadow.shadowIntensity, directionalLightShadow.shadowBias, directionalLightShadow.shadowRadius, vDirectionalShadowCoord[ i ] ) : 1.0;";

/**
 * The light loop with the sun (directional light 0) shadowed by the fine map
 * (light 1, the near sun) where that covers, fading to the tug's own map
 * towards its edge. Light 1 adds nothing: it only carries the map.
 */
const NEAR_SHADOW_LIGHTS = THREE.ShaderChunk.lights_fragment_begin.replace(
  SUN_SHADOW_LINE,
  /* glsl */ `
  #if UNROLLED_LOOP_INDEX == 0 && NUM_DIR_LIGHT_SHADOWS > 1
  float shade = worldShade( geometryPosition );
  directLight.color *= shade;
  if ( shade > 0.0 && receiveShadow ) {
    vec4 nearCoord = vDirectionalShadowCoord[ 1 ];
    vec2 fromCentre = abs( nearCoord.xy / nearCoord.w - 0.5 ) * 2.0;
    float coarse = smoothstep( ${NEAR_SHADOW_FADE.toFixed(2)}, 1.0, max( fromCentre.x, fromCentre.y ) );
    float lit = 1.0;
    if ( coarse < 1.0 ) {
      DirectionalLightShadow fine = directionalLightShadows[ 1 ];
      lit = getShadow( directionalShadowMap[ 1 ], fine.shadowMapSize, fine.shadowIntensity, fine.shadowBias, fine.shadowRadius, nearCoord );
    }
    if ( coarse > 0.0 ) {
      DirectionalLightShadow whole = directionalLightShadows[ 0 ];
      lit = mix( lit, getShadow( directionalShadowMap[ 0 ], whole.shadowMapSize, whole.shadowIntensity, whole.shadowBias, whole.shadowRadius, vDirectionalShadowCoord[ 0 ] ), coarse );
    }
    directLight.color *= lit;
  }
  #elif UNROLLED_LOOP_INDEX == 1 && NUM_DIR_LIGHT_SHADOWS > 1
  directLight.color = vec3( 0.0 );
  #else
  ${SUN_SHADOW_LINE}
  #endif`,
);
if (NEAR_SHADOW_LIGHTS === THREE.ShaderChunk.lights_fragment_begin) {
  console.error("cockpit: three's light loop changed; the cab falls back to the coarse shadow");
}

/** The world's sun shadow map and the way to it from the cab's view space (see Cockpit.shadeFrom). */
interface WorldShadeUniforms {
  [name: string]: THREE.IUniform;
  uWorldShadow: THREE.IUniform<THREE.Texture | null>;
  uWorldShadowFromView: THREE.IUniform<THREE.Matrix4>;
}

/**
 * How much of the sun gets past the Meridian and the rocks to a point on the
 * tug. The map's texels are about half a metre there, so the shadow's edge is
 * a couple of metres wide, and slides across the cab.
 */
const worldShadePars = /* glsl */ `
  ${softShadowPars}
  uniform highp sampler2DShadow uWorldShadow;
  uniform mat4 uWorldShadowFromView;
  float worldShade( vec3 at ) {
    return softShadow( uWorldShadow, ( uWorldShadowFromView * vec4( at, 1.0 ) ).xyz ); // an orthographic camera: no division
  }
`;

/**
 * Has `material` shadow the sun with the fine map near the eye (see
 * NEAR_SHADOW_LIGHTS), and with whatever of the world stands in the way.
 */
function withSunShadows(material: THREE.MeshStandardMaterial, shade: WorldShadeUniforms): void {
  const before = material.onBeforeCompile.bind(material);
  const key = material.customProgramCacheKey();
  material.onBeforeCompile = (shader, renderer) => {
    before(shader, renderer);
    Object.assign(shader.uniforms, shade);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <lights_pars_begin>", `#include <lights_pars_begin>\n${worldShadePars}`)
      .replace("#include <lights_fragment_begin>", NEAR_SHADOW_LIGHTS);
  };
  material.customProgramCacheKey = () => `${key}+sun-shadows`;
}

/** Measures the screens among `parts`, and gives each the switches it's nearest to. */
function panelsOf(parts: CabParts, eyes: Record<Seat, THREE.Vector3>): Map<string, Panel> {
  const faces = new Map<string, ScreenPlane>();
  const switches = new Map<string, THREE.Mesh[]>();
  for (const [name, meshes] of parts.all) {
    if (!name.startsWith("Screen")) continue;
    // Whichever seat a screen is for, both eyes are in front of it.
    const face = screenPlane(meshes, eyes.pilot) ?? screenPlane(meshes, eyes.cutter);
    if (!face) continue;
    faces.set(name, face);
    switches.set(name, []);
  }
  for (const [name, meshes] of parts.all) {
    if (!name.startsWith("Control")) continue;
    const at = new THREE.Box3();
    for (const mesh of meshes) at.expandByObject(mesh);
    const middle = at.getCenter(new THREE.Vector3());
    let [nearest, off] = ["", BESIDE];
    for (const [screen, face] of faces) {
      const d = distanceTo(face, middle);
      if (d < off) [nearest, off] = [screen, d];
    }
    switches.get(nearest)?.push(...meshes);
  }
  return new Map(
    [...faces].map(([name, face]) => [
      name,
      { face, whole: planeRound(face, switches.get(name)!, LETTERING) },
    ]),
  );
}
