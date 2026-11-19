import * as THREE from "three";

import { RUBBLE_LOOK, rockGeometry } from "./asteroids";
import { glowSprite } from "./glow";
import { mulberry32 } from "./noise";

/** Direction toward the sun. The belt is far out, so it's small and harsh. */
export const SUN_DIRECTION = new THREE.Vector3(-0.55, 0.32, -0.77).normalize();

/**
 * The sun as seen from the belt: a small hot disc with a wide halo. Lives in
 * scene space and is re-centred on the camera each frame, like the stars.
 */
export function createSun(): THREE.Group {
  const sun = new THREE.Group();
  const distance = 40_000;
  const core = glowSprite(0xfff6e8);
  core.scale.setScalar(1400);
  const halo = glowSprite(0xffd9a8, 0.35);
  halo.scale.setScalar(9000);
  for (const s of [core, halo]) {
    s.position.copy(SUN_DIRECTION).multiplyScalar(distance);
    s.renderOrder = -1;
    (s.material as THREE.SpriteMaterial).fog = false;
    sun.add(s);
  }
  return sun;
}

/**
 * A darkened copy of the scene's lighting for reflections: black space, a
 * bright sun, and a faint glow from the belt plane. Without it metal reads
 * as flat black.
 */
export function createEnvironment(renderer: THREE.WebGLRenderer): THREE.Texture {
  const env = new THREE.Scene();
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

/**
 * The rest of the belt: thousands of rocks kilometres away in a band across
 * the sky. Purely scenery (one instanced draw call); they parallax slowly
 * as you fly, which sells the scale. Lives in world space.
 */
export function createDistantBelt(count = 1400): THREE.InstancedMesh {
  const random = mulberry32(90210);
  const geometry = rockGeometry(4242, RUBBLE_LOOK, 1);
  const material = new THREE.MeshStandardMaterial({
    vertexColors: true,
    flatShading: true,
    roughness: 0.95,
  });
  const mesh = new THREE.InstancedMesh(geometry, material, count);
  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const s = new THREE.Vector3();
  const p = new THREE.Vector3();
  const e = new THREE.Euler();
  for (let i = 0; i < count; i++) {
    // Denser toward +X, where the playable field is.
    const angle = (random() - 0.5) * Math.PI * 2 * (random() < 0.6 ? 0.35 : 1);
    const radius = 5000 + random() ** 0.7 * 28_000;
    const thickness = (random() + random() + random() - 1.5) * radius * 0.05;
    p.set(Math.cos(angle) * radius + 1500, thickness, Math.sin(angle) * radius);
    q.setFromEuler(e.set(random() * 6.3, random() * 6.3, random() * 6.3));
    const size = 25 + random() ** 3 * 380;
    s.set(size, size * (0.6 + random() * 0.4), size * (0.6 + random() * 0.4));
    mesh.setMatrixAt(i, m.compose(p, q, s));
  }
  mesh.frustumCulled = false;
  return mesh;
}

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
