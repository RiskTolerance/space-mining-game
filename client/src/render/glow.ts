import * as THREE from "three";

/**
 * Additive, unlit "light-emitting" meshes: drive plumes, mining beams and the
 * delivery-zone shell. They write no depth. Being ShaderMaterials, each
 * fragment shader ends with three's tone-mapping and colour-space chunks so
 * it matches the built-in materials on screen.
 */

const glowVertex = /* glsl */ `
  varying vec2 vUv;
  varying float vFacing;
  void main() {
    vUv = uv;
    vec4 viewPos = modelViewMatrix * vec4(position, 1.0);
    vec3 n = normalize(normalMatrix * normal);
    vFacing = clamp(abs(dot(n, normalize(-viewPos.xyz))), 0.0, 1.0);
    gl_Position = projectionMatrix * viewPos;
  }
`;

const plumeFragment = /* glsl */ `
  uniform vec3 uCore;
  uniform vec3 uEdge;
  uniform float uIntensity;
  uniform float uTime;
  varying vec2 vUv;
  varying float vFacing;
  void main() {
    // Interpolation can nudge these just outside 0..1, and pow() of a
    // negative is NaN (a black or flickering pixel).
    float facing = clamp(vFacing, 0.0, 1.0);
    float t = clamp(vUv.y, 0.0, 1.0); // 0 at the nozzle, 1 at the tail
    float body = pow(facing, 2.2) * pow(1.0 - t, 1.6);
    // Standing shock diamonds near the nozzle, and a little flicker.
    float shocks = 0.8 + 0.2 * sin(t * 42.0) * (1.0 - t);
    float flicker = 0.92 + 0.08 * sin(uTime * 53.0 + t * 9.0);
    vec3 color = mix(uEdge, uCore, pow(facing, 5.0) * (1.0 - t * 0.7));
    gl_FragColor = vec4(color * body * shocks * flicker * uIntensity, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

const beamFragment = /* glsl */ `
  uniform vec3 uCore;
  uniform vec3 uEdge;
  uniform float uIntensity;
  uniform float uTime;
  varying vec2 vUv;
  varying float vFacing;
  void main() {
    float facing = clamp(vFacing, 0.0, 1.0);
    float pulse = 0.85 + 0.15 * sin(uTime * 70.0 - vUv.y * 40.0);
    vec3 color = mix(uEdge, uCore, pow(facing, 6.0));
    gl_FragColor = vec4(color * pow(facing, 1.5) * pulse * uIntensity, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

const shellFragment = /* glsl */ `
  uniform vec3 uEdge;
  uniform float uIntensity;
  varying vec2 vUv;
  varying float vFacing;
  void main() {
    float rim = pow(1.0 - clamp(vFacing, 0.0, 1.0), 3.0);
    // Faint latitude bands so it reads as a volume, not a flat disc.
    float bands = 0.55 + 0.45 * smoothstep(0.92, 1.0, sin(vUv.y * 3.14159 * 14.0));
    gl_FragColor = vec4(uEdge * rim * bands * uIntensity, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

export type GlowMaterial = THREE.ShaderMaterial & {
  uniforms: {
    uCore: { value: THREE.Color };
    uEdge: { value: THREE.Color };
    uIntensity: { value: number };
    uTime: { value: number };
  };
};

function glowMaterial(
  fragmentShader: string,
  core: THREE.ColorRepresentation,
  edge: THREE.ColorRepresentation,
): GlowMaterial {
  return new THREE.ShaderMaterial({
    vertexShader: glowVertex,
    fragmentShader,
    uniforms: {
      uCore: { value: new THREE.Color(core) },
      uEdge: { value: new THREE.Color(edge) },
      uIntensity: { value: 1 },
      uTime: { value: 0 },
    },
    blending: THREE.AdditiveBlending,
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
  }) as GlowMaterial;
}

/** Epstein-style drive: a hot white core inside a blue sheath. */
export function plumeMaterial(): GlowMaterial {
  return glowMaterial(plumeFragment, 0xf4f8ff, 0x3d7dff);
}

export function beamMaterial(
  core: THREE.ColorRepresentation,
  edge: THREE.ColorRepresentation,
): GlowMaterial {
  return glowMaterial(beamFragment, core, edge);
}

export function shellMaterial(color: THREE.ColorRepresentation): GlowMaterial {
  return glowMaterial(shellFragment, color, color);
}

/**
 * Unit plume: starts at the local origin and runs 1 m along +Z, widening
 * from radius 1 to 1.6. Scale it to the drive's size and throttle.
 */
export const plumeGeometry = new THREE.CylinderGeometry(1.6, 1, 1, 24, 12, true)
  .rotateX(Math.PI / 2)
  .translate(0, 0, 0.5);

/** Unit beam: radius 1, runs 1 m along +Z from the origin. */
export const beamGeometry = new THREE.CylinderGeometry(1, 1, 1, 10, 1, true)
  .rotateX(Math.PI / 2)
  .translate(0, 0, 0.5);

let glowTexture: THREE.Texture | null = null;

/** Soft round sprite texture, shared by every glow sprite. */
export function softDotTexture(): THREE.Texture {
  if (glowTexture) return glowTexture;
  const size = 128;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const ctx = canvas.getContext("2d")!;
  const g = ctx.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  g.addColorStop(0, "rgba(255,255,255,1)");
  g.addColorStop(0.2, "rgba(255,255,255,0.55)");
  g.addColorStop(0.5, "rgba(255,255,255,0.12)");
  g.addColorStop(1, "rgba(255,255,255,0)");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, size, size);
  glowTexture = new THREE.CanvasTexture(canvas);
  glowTexture.colorSpace = THREE.SRGBColorSpace;
  return glowTexture;
}

export function glowSprite(color: THREE.ColorRepresentation, opacity = 1): THREE.Sprite {
  const sprite = new THREE.Sprite(
    new THREE.SpriteMaterial({
      map: softDotTexture(),
      color,
      opacity,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      transparent: true,
    }),
  );
  return sprite;
}
