import * as THREE from "three";

import { mulberry32 } from "./noise";
import type { LandmarkShape } from "../net/protocol/LandmarkShape";
import { landmarkExtent, randomLandmarkShape, rockGeometry } from "./rock-geometry";
import { rockMaterial, rockTint } from "./rock-material";
import { loadLandmarkShapes } from "./rock-shapes";
import type { RockTextures } from "./rock-textures";

/**
 * Direction toward the sun. The belt is far out, so it's small and harsh.
 * It sits high off to the side of the mothership-to-belt axis (+X), a little
 * ahead: rocks are half lit, and shadows fall across the lanes tugs fly.
 */
export const SUN_DIRECTION = new THREE.Vector3(0.32, 0.4, 0.86).normalize();

/** The sun's angular radius from the belt (2.7 AU): 0.1°. */
const SUN_RADIUS = THREE.MathUtils.degToRad(0.1);
const SUN_DISTANCE = 40_000;
/**
 * Peak radiance of the disc, where a sunlit white rock is about 1. The real
 * ratio is nearer 10⁵; this stays inside half-float range, and the bloom
 * spreads it into glare.
 */
const SUN_RADIANCE = 20_000;
/** The quad around the disc, in disc radii: room for the antialiased edge. */
const SUN_QUAD = 1.6;

const sunVertex = /* glsl */ `
  uniform float uSize;
  varying vec2 vUv;
  void main() {
    vUv = position.xy * 2.0;
    // A billboard: offset the corners in view space.
    vec4 centre = modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0);
    centre.xy += position.xy * 2.0 * uSize;
    gl_Position = projectionMatrix * centre;
  }
`;

const sunFragment = /* glsl */ `
  uniform vec3 uColor;
  uniform float uIntensity;
  varying vec2 vUv;
  void main() {
    float r = length(vUv) * ${SUN_QUAD.toFixed(2)}; // 1 at the limb
    float aa = fwidth(r);
    float disc = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, r);
    // Limb darkening: the edge of the disc is dimmer than its middle.
    float mu = sqrt(max(1.0 - r * r, 0.0));
    gl_FragColor = vec4(uColor * uIntensity * disc * (0.4 + 0.6 * mu), 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

/**
 * The sun as seen from the belt: a tiny, fierce disc 0.2° across. Its glare
 * is drawn by the post-process, which dims it as rocks cover the disc.
 * Lives in scene space and follows the camera, like the sky.
 */
export class Sun {
  readonly object = new THREE.Group();
  private readonly disc: THREE.ShaderMaterial;

  constructor(color: THREE.ColorRepresentation) {
    this.disc = new THREE.ShaderMaterial({
      vertexShader: sunVertex,
      fragmentShader: sunFragment,
      uniforms: {
        uColor: { value: new THREE.Color(color) },
        uIntensity: { value: SUN_RADIANCE },
        uSize: { value: 1 },
      },
      blending: THREE.AdditiveBlending,
      transparent: true,
      depthWrite: false,
    });
    const disc = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), this.disc);
    disc.frustumCulled = false;
    disc.position.copy(SUN_DIRECTION).multiplyScalar(SUN_DISTANCE);
    this.object.add(disc);
  }

  /** Re-centres on the camera and keeps the disc at least a pixel or so across. */
  update(camera: THREE.PerspectiveCamera, renderHeight: number): void {
    this.object.position.copy(camera.position);
    const pixel = (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2)) / renderHeight;
    // Too small to draw, it's drawn bigger and dimmer, with the same total light.
    const radius = Math.max(SUN_RADIUS, 1.2 * pixel);
    this.disc.uniforms.uIntensity!.value = SUN_RADIANCE * (SUN_RADIUS / radius) ** 2;
    this.disc.uniforms.uSize!.value = SUN_DISTANCE * Math.tan(radius) * SUN_QUAD;
  }
}

/**
 * A darkened copy of the scene's lighting for reflections: black space, a
 * bright sun, a faint glow from the belt plane, and the planet, if there is
 * one (`Planet.reflection`). Without it metal reads as flat black.
 */
export function createEnvironment(
  renderer: THREE.WebGLRenderer,
  planet?: THREE.Object3D,
): THREE.Texture {
  const env = new THREE.Scene();
  if (planet) env.add(planet);
  env.background = new THREE.Color(0x010103);
  const sun = new THREE.Mesh(
    new THREE.SphereGeometry(6, 16, 8),
    new THREE.MeshBasicMaterial({ color: 0xffffff }),
  );
  (sun.material as THREE.MeshBasicMaterial).color.multiplyScalar(12);
  sun.position.copy(SUN_DIRECTION).multiplyScalar(80);
  env.add(sun);
  const band = new THREE.Mesh(
    new THREE.CylinderGeometry(90, 90, 14, 32, 1, true),
    new THREE.MeshBasicMaterial({ color: 0x2a2724, side: THREE.BackSide }),
  );
  env.add(band);
  const pmrem = new THREE.PMREMGenerator(renderer);
  const texture = pmrem.fromScene(env, 0.02).texture;
  pmrem.dispose();
  return texture;
}

interface Giant {
  seed: number;
  shape: LandmarkShape;
  position: THREE.Vector3;
  radius: number;
  /** How far any of it reaches from `position`, m. */
  reach: number;
  rotation: THREE.Euler;
}

/** Where the distant giants go: 1–3.6 km rocks among the distant belt. */
function planGiants(count = 7): Giant[] {
  const random = mulberry32(31337);
  return Array.from({ length: count }, () => {
    // Most where the distant belt bunches up (toward +X), like its rocks.
    const angle = (random() - 0.5) * Math.PI * 2 * (random() < 0.6 ? 0.35 : 1);
    const distance = 7000 + random() * 17_000;
    const shape = randomLandmarkShape(random);
    const radius = 500 + random() ** 2 * 1300;
    return {
      seed: Math.floor(random() * 2 ** 31),
      shape,
      position: new THREE.Vector3(
        Math.cos(angle) * distance + 1500,
        (random() - 0.5) * distance * 0.04,
        Math.sin(angle) * distance,
      ),
      radius,
      reach: radius * landmarkExtent(shape),
      rotation: new THREE.Euler(random() * 0.8 - 0.4, random() * Math.PI * 2, random() * 0.8 - 0.4),
    };
  });
}

/**
 * A few giants in the distant belt, so the far band isn't all one size.
 * Rubble piles like the landmarks, built in a worker and added when ready.
 * Scenery: no collisions, too far out to cast shadows.
 */
function createGiants(textures: RockTextures, giants: Giant[]): THREE.Group {
  const group = new THREE.Group();
  const material = rockMaterial("landmark", textures, 1000);
  void loadLandmarkShapes(giants, [40]).then((shapes) => {
    giants.forEach((giant, i) => {
      const mesh = new THREE.Mesh(shapes[i]![0]!, material);
      mesh.position.copy(giant.position);
      mesh.rotation.copy(giant.rotation);
      mesh.scale.setScalar(giant.radius);
      group.add(mesh);
    });
  });
  return group;
}

/**
 * The rest of the belt: thousands of rocks kilometres away in a band across
 * the sky, with a few giants among them. Purely scenery (a few instanced
 * draws); they parallax slowly as you fly, which sells the scale. Lives in
 * world space.
 */
export function createDistantBelt(textures: RockTextures, count = 1400): THREE.Group {
  const random = mulberry32(90210);
  const material = rockMaterial("rubble", textures);
  // Several shapes, one instanced draw each, so the band isn't one rock repeated.
  const meshes = Array.from({ length: BELT_SHAPES }, (_, i) => {
    const mesh = new THREE.InstancedMesh(rockGeometry(4242 + i * 977, 3), material, count);
    mesh.count = 0;
    mesh.frustumCulled = false;
    return mesh;
  });
  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const s = new THREE.Vector3();
  const p = new THREE.Vector3();
  const e = new THREE.Euler();
  const tint = new THREE.Color();
  const giants = planGiants();
  for (let i = 0; i < count; i++) {
    // Denser toward +X, where the playable field is.
    const angle = (random() - 0.5) * Math.PI * 2 * (random() < 0.6 ? 0.35 : 1);
    const radius = 5000 + random() ** 0.7 * 28_000;
    const thickness = (random() + random() + random() - 1.5) * radius * 0.05;
    p.set(Math.cos(angle) * radius + 1500, thickness, Math.sin(angle) * radius);
    q.setFromEuler(e.set(random() * 6.3, random() * 6.3, random() * 6.3));
    // Mostly rubble, now and then a big one.
    const size = 15 + random() ** 4 * 520;
    // Nothing buried in a giant.
    if (giants.some((g) => g.position.distanceTo(p) < g.reach + size * 1.1)) continue;
    s.set(size, size * (0.55 + random() * 0.45), size * (0.5 + random() * 0.5));
    const mesh = meshes[Math.floor(random() * BELT_SHAPES)]!;
    mesh.setMatrixAt(mesh.count, m.compose(p, q, s));
    mesh.setColorAt(mesh.count, rockTint(random, tint));
    mesh.count++;
  }
  const group = new THREE.Group();
  group.add(createGiants(textures, giants));
  for (const mesh of meshes) {
    mesh.instanceMatrix.needsUpdate = true;
    if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    group.add(mesh);
  }
  return group;
}

/** Distinct shapes in the distant belt. */
const BELT_SHAPES = 6;

const dustVertex = /* glsl */ `
  uniform vec3 uOrigin;
  uniform float uBox;
  uniform float uPixelRatio;
  varying float vFade;
  void main() {
    // Wrap each mote into a box around the camera's world position, so the
    // dust is everywhere without being infinite.
    vec3 p = mod(position - uOrigin, uBox) - 0.5 * uBox;
    vec4 viewPos = modelViewMatrix * vec4(p, 1.0);
    float d = length(viewPos.xyz);
    vFade = (1.0 - smoothstep(0.25 * uBox, 0.5 * uBox, d)) * smoothstep(2.0, 12.0, d);
    gl_PointSize = uPixelRatio * clamp(90.0 / d, 1.0, 3.0);
    gl_Position = projectionMatrix * viewPos;
  }
`;

const dustFragment = /* glsl */ `
  varying float vFade;
  void main() {
    vec2 c = gl_PointCoord - 0.5;
    float a = smoothstep(0.5, 0.0, length(c)) * vFade * 0.55;
    gl_FragColor = vec4(vec3(0.75, 0.78, 0.85) * a, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

/**
 * Drifting dust motes around the camera. Without a nearby reference you can't
 * feel speed in space; these streak past as you fly. Lives in scene space,
 * centred on the camera; `update` feeds it the camera's world position.
 */
export class Dust {
  readonly points: THREE.Points;
  private readonly material: THREE.ShaderMaterial;

  constructor(count = 900, box = 260) {
    const random = mulberry32(777);
    const positions = new Float32Array(count * 3);
    for (let i = 0; i < positions.length; i++) positions[i] = random() * box;
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    this.material = new THREE.ShaderMaterial({
      vertexShader: dustVertex,
      fragmentShader: dustFragment,
      uniforms: {
        uOrigin: { value: new THREE.Vector3() },
        uBox: { value: box },
        uPixelRatio: { value: 1 },
      },
      blending: THREE.AdditiveBlending,
      transparent: true,
      depthWrite: false,
    });
    this.points = new THREE.Points(geometry, this.material);
    this.points.frustumCulled = false;
  }

  /** `cameraWorld` is the camera's position in world coordinates. */
  update(cameraWorld: THREE.Vector3, cameraScene: THREE.Vector3, pixelRatio: number): void {
    this.material.uniforms.uOrigin!.value.copy(cameraWorld);
    this.material.uniforms.uPixelRatio!.value = pixelRatio;
    this.points.position.copy(cameraScene);
  }
}
