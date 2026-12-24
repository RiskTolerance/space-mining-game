import * as THREE from "three";

import { SUN_DIRECTION } from "./backdrop";
import { bakeBanded, bakeCratered, type BakeFrame, type PlanetPicture } from "./planet-bake";

/**
 * The world in the sky at this level. The page's address can ask for another:
 * `?world=ceres`, or `?world=none` for an empty sky.
 */
const DEFAULT_WORLD: WorldId = "ringedGiant";

export type WorldId = "ceres" | "ringedGiant" | "none";

/** Linear red, green and blue. */
type Rgb = readonly [number, number, number];

/** A world to hang in the sky: how big it is, where, and what covers it. */
export interface World {
  /**
   * The world's width in the sky, degrees. Keep a giant whose rings reach 2.33
   * radii under 50, or the viewer is inside the rings.
   */
  size: number;
  /**
   * Where the world's centre is, degrees: right of the way out from the
   * mothership (+X; toward +Z) and up from the belt's plane. How much of the
   * world is lit follows from its angle to the sun (SUN_DIRECTION).
   */
  bearing: number;
  elevation: number;
  surface: CrateredSurface | BandedSurface;
}

/** Bare rock with no air: craters at every scale. */
export interface CrateredSurface {
  kind: "cratered";
  seed: number;
  /** The ground's colour, on the same scale as the rocks' (rock-material.ts). */
  albedo: Rgb;
  /** How uneven the ground's tone is; 0 is one flat grey. */
  mottle: number;
  /**
   * How the ground dims toward the lit limb: at 0 like a matt ball, at 1 not
   * at all, like the full Moon, which is how dark dusty ground looks.
   */
  flatness: number;
  /** Height of the broad swells and of the hills between craters, in radii. */
  swell: number;
  roughness: number;
  /** Exaggerates the craters' depth; 1 is about right for Ceres. */
  relief: number;
  /** Craters scattered at random, and the biggest one's radius, in radii. */
  craters: number;
  largest: number;
  saltAlbedo: Rgb;
  /** Craters placed by hand, to make the face particular. */
  features: readonly Feature[];
}

export interface Feature {
  /** Where on the disc, as seen: right and up from its middle, the limb at 1. */
  at: readonly [number, number];
  /** The crater's radius, in planet radii. */
  radius: number;
  /** How worn the crater is: 0 is almost flat, 1 is new. */
  freshness: number;
  /** Bright ejecta and rays: how much brighter than the ground. */
  rays?: number;
  /** Small craters dug by what the impact threw out. */
  secondaries?: number;
  /** Bright deposits, placed from the crater's centre by bearing (rad) and distance (crater radii). */
  salt?: readonly { bearing: number; distance: number; radius: number; strength: number }[];
}

/** A giant's cloud tops, with rings. */
export interface BandedSurface {
  kind: "banded";
  /** The brightest and darkest cloud bands, and the haze over them. */
  light: Rgb;
  dark: Rgb;
  haze: Rgb;
  /** How much shorter the giant is pole to pole than across, as a share. */
  flattening: number;
  /**
   * How the giant's axis leans, degrees: to the viewer's left, and toward the
   * viewer (how far the rings open). The sun has to be on the rings' near
   * side: only the rings' lit face is drawn right.
   */
  roll: number;
  opening: number;
  rings: readonly Ring[];
}

export interface Ring {
  /** Inner and outer edge, in planet radii. */
  from: number;
  to: number;
  /** Optical depth: 0.1 is nearly clear, 2 nearly solid. */
  depth: number;
  albedo: number;
  /** The ring's colour: 0 is grey, 1 is tan. */
  warmth: number;
  /** How much the ringlets vary. */
  ripple: number;
}

const WORLDS: Record<Exclude<WorldId, "none">, World> = {
  /**
   * Ceres, the belt's one dwarf planet, 940 km across, as if from about
   * 260 km up. Dark grey, no air, salt in Occator crater. From a tug facing the
   * belt, the rocks skim the horizon of Ceres; from one leaving the Meridian's
   * bay nose down, Ceres rises into the top of the windscreen.
   */
  ceres: {
    size: 80,
    bearing: -26,
    elevation: -40,
    surface: {
      kind: "cratered",
      seed: 1801,
      albedo: [0.0405, 0.041, 0.0415],
      mottle: 0.75,
      flatness: 0.8,
      swell: 0.004,
      roughness: 0.0065,
      relief: 1.5,
      craters: 10_000,
      largest: 0.12,
      saltAlbedo: [0.3, 0.3, 0.3],
      features: [
        // Occator: 92 km across, one bright dome and a scatter of spots east of it.
        {
          at: [0.5, 0.06],
          radius: 0.095,
          freshness: 0.92,
          rays: 0.12,
          secondaries: 90,
          salt: [
            { bearing: 0.4, distance: 0.05, radius: 0.016, strength: 1 },
            { bearing: 0.25, distance: 0.55, radius: 0.011, strength: 0.6 },
            { bearing: 0.05, distance: 0.66, radius: 0.007, strength: 0.7 },
            { bearing: 0.5, distance: 0.68, radius: 0.006, strength: 0.5 },
          ],
        },
        // An old basin across the terminator, its floor in shadow.
        { at: [-0.02, -0.3], radius: 0.24, freshness: 0.35 },
        { at: [0.16, 0.56], radius: 0.1, freshness: 0.55 },
        { at: [0.62, -0.45], radius: 0.08, freshness: 0.75, secondaries: 80 },
        // Young, small and rayed, like Haulani and Oxo.
        { at: [0.3, 0.4], radius: 0.026, freshness: 1, rays: 1.3, secondaries: 40 },
        { at: [0.3, -0.14], radius: 0.014, freshness: 1, rays: 0.9 },
        { at: [0.76, -0.2], radius: 0.02, freshness: 1, rays: 1 },
      ],
    },
  },
  /**
   * A ringed gas giant after Saturn, seen from just outside its rings. Real
   * clouds are five times brighter than belt rock; these are held to about
   * twice, so rocks in front of the giant stay readable. On launch, a tug
   * looks down on the rings' near edge; facing the belt, its crew sees the
   * rocks drift across the rings, with the giant's edge just below them.
   */
  ringedGiant: {
    size: 48,
    bearing: 0,
    elevation: -30,
    surface: {
      kind: "banded",
      light: [0.138, 0.129, 0.114],
      dark: [0.086, 0.077, 0.066],
      haze: [0.11, 0.111, 0.11],
      flattening: 0.098,
      roll: -46,
      opening: 24,
      // Saturn's C, B and A rings, with the Cassini Division, Encke's gap and the F ring.
      rings: [
        { from: 1.239, to: 1.527, depth: 0.12, albedo: 0.07, warmth: 0.4, ripple: 0.9 },
        { from: 1.527, to: 1.951, depth: 1.7, albedo: 0.185, warmth: 0.5, ripple: 0.6 },
        { from: 1.951, to: 2.027, depth: 0.1, albedo: 0.08, warmth: 0.3, ripple: 0.8 },
        { from: 2.027, to: 2.212, depth: 0.6, albedo: 0.15, warmth: 0.25, ripple: 0.25 },
        { from: 2.218, to: 2.269, depth: 0.5, albedo: 0.14, warmth: 0.25, ripple: 0.25 },
        { from: 2.324, to: 2.33, depth: 0.12, albedo: 0.12, warmth: 0.2, ripple: 0 },
      ],
    },
  },
};

/** The level's world, or the one the page's address asks for. */
export function chosenWorld(): World | null {
  const asked = new URLSearchParams(location.search).get("world");
  const id =
    asked === "none" || (asked && Object.hasOwn(WORLDS, asked))
      ? (asked as WorldId)
      : DEFAULT_WORLD;
  return id === "none" ? null : WORLDS[id];
}

/**
 * How far out the planet is drawn, metres: beyond every rock (the distant belt
 * ends about 41 km from the furthest tug), inside the camera's reach.
 */
const DISTANCE = 60_000;

const planetVertex = /* glsl */ `
  varying vec3 vRay;
  void main() {
    vRay = position;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

const planetFragment = /* glsl */ `
  uniform sampler2D uPicture;
  uniform vec2 uExtent;
  uniform float uSin;
  varying vec3 vRay;
  void main() {
    vec2 disc = normalize(vRay).xy / uSin;
    vec4 colour = texture(uPicture, disc / uExtent * 0.5 + 0.5);
    // Noise of about one step of the screen's 8 bits, so the long, dark run
    // into the terminator doesn't band.
    float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    colour.rgb = max(colour.rgb + noise * 0.007 * sqrt(colour.rgb), 0.0);
    gl_FragColor = colour;
  }
`;

/**
 * A world filling part of the sky: scenery, infinitely far away and out of
 * reach. Nothing about the world changes while you play (the same face, the
 * same sun, no parallax), so the world is lit and drawn once into a picture as
 * the game loads, and each frame lays that picture on the sky: one texture
 * read a pixel.
 *
 * The planet is drawn over the stars and behind everything else. The planet
 * leaves the depth buffer alone, so the dust pass takes the planet for sky and
 * hangs the belt's whole haze in front, as over the most distant rocks.
 */
export class Planet {
  readonly object = new THREE.Group();
  /** A plain stand-in for the reflections' environment (createEnvironment). */
  readonly reflection: THREE.Object3D;

  constructor(
    renderer: THREE.WebGLRenderer,
    world: World,
    sunColor: THREE.ColorRepresentation,
    sunIntensity: number,
  ) {
    const bearing = THREE.MathUtils.degToRad(world.bearing);
    const elevation = THREE.MathUtils.degToRad(world.elevation);
    const direction = new THREE.Vector3(
      Math.cos(elevation) * Math.cos(bearing),
      Math.sin(elevation),
      Math.cos(elevation) * Math.sin(bearing),
    );
    const right = new THREE.Vector3()
      .crossVectors(direction, THREE.Object3D.DEFAULT_UP)
      .normalize();
    const up = new THREE.Vector3().crossVectors(right, direction);
    this.object.quaternion.setFromRotationMatrix(
      new THREE.Matrix4().makeBasis(right, up, direction.clone().negate()),
    );

    const frame: BakeFrame = {
      angularRadius: THREE.MathUtils.degToRad(world.size / 2),
      sun: SUN_DIRECTION.clone().applyQuaternion(this.object.quaternion.clone().invert()),
      sunlight: new THREE.Color(sunColor).multiplyScalar(sunIntensity),
    };
    const { surface } = world;
    const picture =
      surface.kind === "cratered"
        ? bakeCratered(renderer, frame, surface)
        : bakeBanded(renderer, frame, surface, axis(surface));
    picture
      .then((baked) => this.object.add(planetMesh(baked, frame.angularRadius)))
      .catch((err: unknown) => console.error("Couldn't draw the planet", err));

    this.reflection = reflection(world, direction, frame);
  }

  /** Keeps the planet centred on the camera, so it never parallaxes. */
  update(camera: THREE.Camera): void {
    this.object.position.copy(camera.position);
  }
}

/**
 * What a hull or a window reflects of a world: a black ball with a flat grey
 * day side, about as bright as the picture. Plain materials, which the
 * environment already uses, so nothing new has to compile.
 */
function reflection(world: World, direction: THREE.Vector3, frame: BakeFrame): THREE.Object3D {
  const { surface } = world;
  const AWAY = 60;
  const radius = AWAY * Math.sin(frame.angularRadius);
  const night = new THREE.Mesh(
    new THREE.SphereGeometry(radius * 0.99, 32, 16),
    new THREE.MeshBasicMaterial({ color: 0x000000 }),
  );
  const ground = surface.kind === "cratered" ? surface.albedo : surface.light;
  const day = new THREE.Mesh(
    new THREE.SphereGeometry(radius, 32, 8, 0, Math.PI * 2, 0, Math.PI / 2),
    new THREE.MeshBasicMaterial({
      // Averaged over the day side, a surface gets about half the light it would face on.
      color: new THREE.Color(...ground).multiply(frame.sunlight).multiplyScalar(0.5 / Math.PI),
    }),
  );
  day.quaternion.setFromUnitVectors(THREE.Object3D.DEFAULT_UP, SUN_DIRECTION);
  const ball = new THREE.Group();
  ball.add(night, day);
  ball.position.copy(direction).multiplyScalar(AWAY);
  return ball;
}

/** A giant's axis in the bake's frame (right, up, toward the viewer). */
function axis({ roll, opening }: BandedSurface): THREE.Vector3 {
  const lean = THREE.MathUtils.degToRad(roll);
  const toward = THREE.MathUtils.degToRad(opening);
  return new THREE.Vector3(
    -Math.sin(lean) * Math.cos(toward),
    Math.cos(lean) * Math.cos(toward),
    Math.sin(toward),
  );
}

function planetMesh({ texture, extent }: PlanetPicture, angularRadius: number): THREE.Mesh {
  const sin = Math.sin(angularRadius);
  const half = (reach: number) => DISTANCE * Math.tan(Math.asin(Math.min(reach * sin, 0.98)));
  const geometry = new THREE.PlaneGeometry(2 * half(extent.x), 2 * half(extent.y));
  geometry.translate(0, 0, -DISTANCE);
  const mesh = new THREE.Mesh(
    geometry,
    new THREE.ShaderMaterial({
      vertexShader: planetVertex,
      fragmentShader: planetFragment,
      uniforms: {
        uPicture: { value: texture },
        uExtent: { value: extent },
        uSin: { value: sin },
      },
      transparent: true,
      premultipliedAlpha: true,
      depthWrite: false,
    }),
  );
  // The planet goes over the stars (-2, sky.ts), under every other transparent thing.
  mesh.renderOrder = -1;
  return mesh;
}
