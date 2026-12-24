import * as THREE from "three";
import type { SunLight } from "three/addons/lights/SunLight.js";
import { FullScreenQuad } from "three/addons/postprocessing/Pass.js";

import type { Resource } from "../net/protocol/Resource";

/** Must match SUN_LIGHT_CASCADES in three's shader chunks. */
const CASCADES = 2;
/** How much work the light goes to: the dust's light shafts here, shadows in the view. */
export type LightingQuality = "low" | "high";
/** Ray-march steps per dust pixel, and the widest the dust target gets. */
const DUST_QUALITY: Record<LightingQuality, { steps: number; maxWidth: number }> = {
  low: { steps: 16, maxWidth: 400 },
  high: { steps: 32, maxWidth: 640 },
};
/**
 * Bloom: a chain of half-size blurs added back up (Jimenez, "Next Generation
 * Post Processing in Call of Duty: Advanced Warfare", 2014), starting at a
 * quarter of the scene's size. No threshold: everything spreads a little,
 * but only very bright things (the sun, hot plumes, the brightest stars)
 * spread enough to see. The sun's wide glare is drawn separately.
 */
const BLOOM_LEVELS = 5;
/**
 * The sun's glare at its default reach: the core, the halo a few degrees
 * across and the veil across much of the view, where a sunlit rock is 1.
 */
const GLARE: [number, number, number] = [40, 1.45, 0.055];
/** The sun's angular radius from the belt: 0.1°. */
const SUN_ANGULAR_RADIUS = THREE.MathUtils.degToRad(0.1);

const _sun = new THREE.Vector3();
const _ndc = new THREE.Vector3();
const _glareScale = new THREE.Vector3();
/**
 * MSAA samples for the scene: a dense (high-DPI) canvas already has small
 * pixels, so it gets fewer. 4× MSAA on the HDR target cost ~2 ms a frame at
 * 2560 × 1440 on an M3 Pro; 2× about half that.
 */
const samplesFor = (pixelRatio: number) => (pixelRatio >= 1.75 ? 2 : 4);

/** Centre of the belt's ring (world x, z); see createDistantBelt. */
export const BELT_CENTRE = new THREE.Vector2(1500, 0);
/** Log-spaced steps through the haze past the ray march. */
const FAR_STEPS = 14;

/**
 * World-space box the rock dust is gathered into, and its voxel grid: the
 * field and the outskirts round it (see outskirts.ts), in cells about 50 m
 * across. WebGL 2 promises 3D textures up to 256 a side. Tall enough that
 * no rock's cloud reaches the top or bottom: one cut off there would end
 * in a flat face.
 */
const DUST_MIN = new THREE.Vector3(-5000, -900, -6500);
const DUST_MAX = new THREE.Vector3(8000, 900, 6500);
const DUST_GRID = new THREE.Vector3(256, 36, 256);

/** Anything that sheds dust: an asteroid, a landmark or a rock in the outskirts (no resource: carbonaceous rubble). */
export interface DustSource {
  position: ArrayLike<number>;
  radius: number;
  resource?: Resource;
  /** How much dust it sheds, relative to its size's usual amount (1). */
  shed?: number;
}

/**
 * The colour of the light each kind of dust scatters, from -1 (icy: white
 * with a cool cast) through 0 (neutral grey, carbonaceous) to 1 (rusty
 * tan: silicates and nickel-iron, redder than sunlight).
 */
const DUST_TINT: Record<Resource, number> = { ice: -1, iron: 1, platinum: 0.35 };
/**
 * Rubble piles are carbonaceous, near grey, but gather whatever drifts
 * around them: their dust is this much their own and the rest their
 * neighbourhood's (the rocks within a few hundred metres).
 */
const RUBBLE_TINT = 0.15;
const RUBBLE_OWN = 0.3;
const NEIGHBOURHOOD = 400;
/**
 * How rocks' dust adds up into a cloud: a lone small rock's (about 0.7)
 * makes a faint wisp, a cluster's or a landmark's (2 and up) a thick
 * cloud. 1 - e^(-shed / DUST_FULL), raised to DUST_CONTRAST.
 */
const DUST_FULL = 1.2;
const DUST_CONTRAST = 1.4;
/** The belt-wide haze is mixed fines, a little redder than sunlight, like the zodiacal light. */
const HAZE_TINT = 0.3;

/** Tunables for the belt's dust. Distances in metres, extinction per metre. */
export interface DustSettings {
  /** Extinction in the thickest of the clouds gathered around rocks. */
  density: number;
  /** Extinction of the thin haze through the whole belt, at its mid-plane (y = 0). */
  haze: number;
  /**
   * Height off the mid-plane at which the haze has thinned to 1/e, near the
   * field. Further out it follows the distant belt, which thickens with
   * distance from the belt's centre (see createDistantBelt).
   */
  hazeHeight: number;
  /** The haze's 1/e height per metre from the belt's centre, far out. */
  hazeFlare: number;
  /**
   * The haze out in the distant ring, relative to its thickness round the
   * field: kilometres of it edge-on make the band on the horizon.
   */
  ringHaze: number;
  /** Fraction of extinguished light scattered back toward the eye. */
  albedo: number;
  /** Henyey-Greenstein asymmetry of the forward lobe: toward 1 glows around the sun. */
  anisotropy: number;
  /**
   * Share of the scattering in a backward lobe: rough grains brighten again
   * looking away from the sun (the opposition effect; the zodiacal light's
   * gegenschein), so the dust doesn't vanish down-sun.
   */
  backscatter: number;
  /**
   * Ray-march this far, with shadows: as far as the sun's shadows reach
   * (SHADOW_DISTANCE in view.ts). Beyond it, a few smooth, unshadowed steps
   * through the rest of the field's clouds and the haze. Longer steps here
   * would turn shadow sampling into radial streaks.
   */
  maxDistance: number;
  /** The haze ends here, past the distant belt. */
  farDistance: number;
}

export const DEFAULT_DUST: DustSettings = {
  density: 4e-4,
  haze: 1.5e-5,
  hazeHeight: 350,
  hazeFlare: 0.03,
  ringHaze: 0.3,
  albedo: 0.05,
  anisotropy: 0.45,
  backscatter: 0.5,
  maxDistance: 1800,
  farDistance: 45_000,
};

const quadVertex = /* glsl */ `
  varying vec2 vUv;
  void main() {
    vUv = uv;
    gl_Position = vec4(position.xy, 0.0, 1.0);
  }
`;

/** Shared by the passes: distance along the view ray to the depth buffer. */
const depthPars = /* glsl */ `
  uniform sampler2D uDepth;
  uniform mat4 uProjectionInverse;
  uniform float uFarDistance;

  // Distance to the surface at uv (sky and anything past the haze count as
  // uFarDistance), and the view-space ray direction.
  float surfaceDistance(vec2 uv, out vec3 dirView) {
    float d = texture(uDepth, uv).r;
    vec4 v = uProjectionInverse * vec4(uv * 2.0 - 1.0, d * 2.0 - 1.0, 1.0);
    v.xyz /= v.w;
    dirView = normalize(v.xyz);
    return d >= 1.0 ? uFarDistance : min(length(v.xyz), uFarDistance);
  }
`;

const marchFragment = /* glsl */ `
  #define FAR_STEPS ${FAR_STEPS}
  #define CASCADES ${CASCADES}
  ${depthPars}
  uniform highp sampler2DShadow uShadowMap;
  uniform mat4 uShadowMatrix[CASCADES];
  uniform vec4 uCascade[CASCADES];
  uniform highp sampler3D uNoise;
  uniform mat4 uCameraWorld;
  uniform vec3 uOrigin;
  uniform vec3 uSunDirection;
  uniform float uMaxDistance;
  uniform float uDensity;
  uniform float uHaze;
  uniform float uHazeHeight;
  uniform float uHazeFlare;
  uniform float uRingHaze;
  uniform vec2 uBeltCentre;
  uniform float uAnisotropy;
  uniform float uBackscatter;
  uniform highp sampler3D uDustVolume;
  uniform vec3 uDustMin;
  uniform vec3 uDustSize;
  uniform float uTime;
  varying vec2 vUv;

  // Light scattered into the shadows too: bounced off the belt and the
  // sunlit dust around them.
  const float AMBIENT = 0.12;
  // How far behind a rock its shadow in the dust fades out, m.
  const float SHAFT_LENGTH = 450.0;
  const float HAZE_TINT = ${HAZE_TINT.toFixed(2)};
  // How far the warp on the rock clouds' lookups reaches, m; see dust().
  const float WARP = 200.0;
  const float WARP_SCALE = 2600.0;

  // 1 where the sun reaches p (scene space), 0 in a shadow.
  //
  // Shadows in the dust are wakes: a rock's shadow fades out over
  // SHAFT_LENGTH behind it. In a vacuum they'd run sharp for kilometres, and
  // every rock ahead (seen or not) would add a ray to one starburst round
  // the sun; short wakes read as the shadows of the rocks casting them.
  // Stepping toward the sun keeps the same shadow-map texel, so "is the
  // blocker within d metres?" is the same lookup at a nearer depth.
  float sunVisibility(vec3 p, float viewDepth) {
    for (int i = 0; i < CASCADES; i++) {
      if (viewDepth < uCascade[i].y) {
        vec4 c = uShadowMatrix[i] * vec4(p, 1.0);
        float lit = texture(uShadowMap, c.xyz / c.w);
        if (lit < 1.0) {
          float near = 0.0;
          for (int k = 1; k <= 3; k++) {
            vec4 q = uShadowMatrix[i] * vec4(p + uSunDirection * (SHAFT_LENGTH * float(k) / 3.0), 1.0);
            near += texture(uShadowMap, q.xyz / q.w);
          }
          lit = 1.0 - (1.0 - lit) * near / 3.0;
        }
        return lit;
      }
    }
    return 1.0;
  }

  // The belt-wide haze: thickest on the mid-plane, thinning with height,
  // and thicker further out, as the distant belt is. It's broken into
  // km-scale clouds: out in the ring they're stretched along it, as if
  // streaming round the belt, and the mid-plane wavers. Like the distant
  // belt's rocks, it bunches up toward +X and thins out behind.
  float haze(vec3 world) {
    vec2 rel = world.xz - uBeltCentre;
    float r = length(rel);
    float spread = max(uHazeHeight, uHazeFlare * r);
    float ring = smoothstep(2500.0, 6000.0, r); // 0 around the field, 1 out in the ring

    float n = texture(uNoise, world / 2200.0 + 0.37).r * 0.7 + texture(uNoise, world / 700.0 + 0.11).r * 0.3;
    float warp = 0.0;
    float bunching = 1.0;
    if (ring > 0.0) {
      // Points round a circle in noise space: features long along the ring, short across it.
      vec2 around = rel / r;
      float streams = texture(uNoise, vec3(around * 0.5, r / 6000.0 + world.y / 2400.0)).r * 0.65
        + texture(uNoise, vec3(around * 1.7, r / 1800.0 + world.y / 800.0) + 0.29).r * 0.35;
      n = mix(n, streams, ring);
      warp = ring * (texture(uNoise, vec3(around * 0.35, r / 9000.0) + 0.61).r - 0.5) * 2.0 * spread;
      float ahead = 1.0 - smoothstep(0.9, 1.6, abs(atan(rel.y, rel.x)));
      bunching = mix(1.0, mix(0.5, 1.3, ahead) * uRingHaze, ring);
    }
    float clouds = mix(0.06, 2.0, smoothstep(0.34, 0.68, n));
    float h = (world.y - warp) / spread;
    return uHaze * exp(-h * h) * clouds * bunching;
  }

  // Extinction per metre at a world position (x): clouds gathered around
  // the rocks (see setDustSources), broken into drifting clumps and fading
  // out at the edges of their box, over the haze. And the dust's colour
  // there (y), from -1 (icy) to 1 (rusty); see DUST_TINT.
  vec2 dust(vec3 world) {
    float belt = haze(world);
    vec3 q = (world - uDustMin) / uDustSize;
    vec3 edge = min(q, 1.0 - q) * uDustSize; // metres to each face
    float inside = smoothstep(0.0, 150.0, min(edge.x, min(edge.y, edge.z)));
    // Outside the field's box there are no rock clouds: skip their lookups.
    if (inside <= 0.0) return vec2(belt, HAZE_TINT);
    // The clouds' grid is coarse and their clumps' noise repeats every few
    // hundred metres, so a line of sight along one of their axes would cross
    // the same column of cells over and over and draw it as a streak, and
    // every such streak points at that axis' vanishing point: a starburst. A
    // slow, km-scale warp of the lookups bends the columns out of line.
    vec3 warped = world + (texture(uNoise, world / WARP_SCALE + 0.53).gba - 0.5) * 2.0 * WARP;
    vec2 local = texture(uDustVolume, clamp((warped - uDustMin) / uDustSize, 0.0, 1.0)).rg;
    float localTint = (local.y * 2.0 - 1.0) / max(local.x, 1.0 / 255.0);
    float broad = texture(uNoise, warped / 640.0 + vec3(0.0, 0.0, uTime * 0.0015)).r;
    float fine = texture(uNoise, warped / 170.0 + vec3(uTime * 0.003, 0.0, 0.0)).r;
    float clumps = 0.2 + 1.1 * smoothstep(0.32, 0.78, broad * 0.6 + fine * 0.4);
    float clouds = uDensity * local.x * inside * clumps;
    float sigma = clouds + belt;
    return vec2(sigma, (clouds * localTint + belt * HAZE_TINT) / max(sigma, 1e-12));
  }

  float henyeyGreenstein(float cosTheta, float g) {
    return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * cosTheta, 1.5);
  }

  // Forward lobe (glow toward the sun), backward lobe (glow away from it),
  // and an isotropic part. Isotropic scattering is 1.
  float phase(float cosTheta) {
    float lobes = mix(henyeyGreenstein(cosTheta, uAnisotropy), henyeyGreenstein(cosTheta, -0.35), uBackscatter);
    return mix(1.0, lobes, 0.6);
  }

  void main() {
    vec3 dirView;
    float surface = surfaceDistance(vUv, dirView);
    float dist = min(surface, uMaxDistance);
    vec3 dir = normalize((uCameraWorld * vec4(dirView, 0.0)).xyz);
    vec3 eye = uCameraWorld[3].xyz;
    float forward = -dirView.z; // view depth gained per metre along the ray

    // Interleaved gradient noise: a different start offset per pixel.
    float jitter = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));

    float transmittance = 1.0;
    float sunlit = 0.0;
    float scattered = 0.0;
    float tinted = 0.0; // scattered light × its tint
    float t0 = 0.0;
    for (int i = 0; i < STEPS; i++) {
      // Steps grow with distance: detail where shadows are sharp and close.
      float s = float(i + 1) / float(STEPS);
      float t1 = dist * s * s;
      float dt = t1 - t0;
      float t = t0 + dt * jitter;
      t0 = t1;

      vec3 p = eye + dir * t;
      vec2 here = dust(p + uOrigin);
      float stepTransmittance = exp(-here.x * dt);
      float absorbed = transmittance * (1.0 - stepTransmittance);
      sunlit += absorbed * sunVisibility(p, t * forward);
      scattered += absorbed;
      tinted += absorbed * here.y;
      transmittance *= stepTransmittance;
    }

    // Past the shadows' reach, a few unshadowed, log-spaced steps carry the
    // glow on through the rest of the field's clouds and the distant belt's
    // haze. No jitter: steps this long would turn it into visible noise.
    if (surface > dist) {
      float ratio = pow(surface / dist, 1.0 / float(FAR_STEPS));
      for (int i = 0; i < FAR_STEPS; i++) {
        float t1 = t0 * ratio;
        float dt = t1 - t0;
        vec2 here = dust(eye + dir * sqrt(t0 * t1) + uOrigin);
        float stepTransmittance = exp(-here.x * dt);
        float absorbed = transmittance * (1.0 - stepTransmittance);
        sunlit += absorbed;
        scattered += absorbed;
        tinted += absorbed * here.y;
        transmittance *= stepTransmittance;
        t0 = t1;
      }
    }

    // The light scattered toward the eye (in units of the sun's colour), the
    // same times its tint (so blurring averages tints by brightness), the
    // light let through, and the distance for the depth-aware upsample.
    float light = sunlit * phase(dot(dir, uSunDirection)) + AMBIENT * scattered;
    float tint = tinted / max(scattered, 1e-6);
    gl_FragColor = vec4(light, light * tint, transmittance, surface);
  }
`;

// Smooths the march's per-pixel jitter (it's drawn at low resolution, so
// the upsample would show it) with a 3 × 3 tent, skipping texels at a
// different depth so rock edges stay put. Keeps the centre's distance.
const blurFragment = /* glsl */ `
  uniform sampler2D uDust;
  uniform vec2 uDustSize;

  void main() {
    ivec2 c = ivec2(gl_FragCoord.xy);
    ivec2 last = ivec2(uDustSize) - 1;
    vec4 centre = texelFetch(uDust, c, 0);
    vec3 sum = vec3(0.0);
    float weights = 0.0;
    for (int j = -1; j <= 1; j++) {
      for (int i = -1; i <= 1; i++) {
        vec4 s = texelFetch(uDust, clamp(c + ivec2(i, j), ivec2(0), last), 0);
        float w = float((2 - abs(i)) * (2 - abs(j))) * exp(-abs(s.a - centre.a) / (centre.a * 0.04 + 0.5));
        sum += s.rgb * w;
        weights += w;
      }
    }
    gl_FragColor = vec4(sum / weights, centre.a);
  }
`;

/**
 * How much of the sun's disc can be seen, worked out once a frame into a
 * single texel: a grid of depth taps across the disc (nothing drawn there
 * means sky), dimmed by the dust in front, and blocked by the cab's frames
 * when the eye is in their shadow (its glass casts none). The composite and
 * the cab both read it for the glare.
 *
 * The cab is tested in its own shadow map rather than in its image: it
 * draws last, straight onto the screen. When it had an image of its own,
 * reading it in the composite's vertex shader straight after drawing it
 * stalled the GPU for about 1.4 ms a frame.
 */
const sunFragment = /* glsl */ `
  uniform sampler2D uDepth;
  uniform sampler2D uDust;
  uniform vec2 uSunUv;
  uniform vec2 uSunSpread;
  uniform float uSunInView;
  uniform highp sampler2DShadow uCabShadow;
  uniform mat4 uCabShadowMatrix;
  uniform vec3 uCabEye;
  uniform float uCabOn;
  void main() {
    float sky = 25.0;
    float through = 1.0;
    // Off screen there's nothing to test against: assume it's clear.
    if (all(greaterThanEqual(uSunUv, vec2(0.0))) && all(lessThanEqual(uSunUv, vec2(1.0)))) {
      sky = 0.0;
      for (int j = -2; j <= 2; j++) {
        for (int i = -2; i <= 2; i++) {
          vec2 at = uSunUv + vec2(float(i), float(j)) * 0.5 * uSunSpread;
          sky += textureLod(uDepth, at, 0.0).r >= 1.0 ? 1.0 : 0.0;
        }
      }
      through = textureLod(uDust, uSunUv, 0.0).b;
    }
    float cab = 1.0;
    if (uCabOn > 0.5) {
      vec4 c = uCabShadowMatrix * vec4(uCabEye, 1.0);
      cab = texture(uCabShadow, c.xyz / c.w);
    }
    gl_FragColor = vec4(uSunInView * through * cab * sky / 25.0, 0.0, 0.0, 1.0);
  }
`;

/**
 * Glare: light scattered inside the eye around the sun. A tight core, a
 * halo a few degrees wide and a faint veil much wider; the caller scales it
 * by how much of the disc can be seen. Shared by the composite and the
 * cab's materials (see addGlare), so it lands on both alike.
 */
const glarePars = /* glsl */ `
  uniform vec3 uSunView;
  uniform vec3 uGlareColor;
  uniform vec3 uGlare;
  vec3 sunGlare(vec3 dirView) {
    float theta = degrees(atan(length(cross(dirView, uSunView)), dot(dirView, uSunView)));
    float t2 = theta * theta;
    return uGlareColor * (uGlare.x * exp(-t2 / 0.12) + uGlare.y / (1.0 + t2 / 1.4) + uGlare.z * pow(1.0 + t2 / 36.0, -1.2));
  }
`;

/** The full-screen triangle has three vertices: reading the sun's texel here is all but free. */
const compositeVertex = /* glsl */ `
  uniform sampler2D uSunVisibility;
  varying vec2 vUv;
  varying float vSunVisible;
  void main() {
    vUv = uv;
    vSunVisible = texelFetch(uSunVisibility, ivec2(0), 0).r;
    gl_Position = vec4(position.xy, 0.0, 1.0);
  }
`;

// 13 taps (two overlapping box filters) per texel of the half-size target.
const bloomDownFragment = /* glsl */ `
  uniform sampler2D uSource;
  uniform vec2 uTexel;
  varying vec2 vUv;
  vec3 tap(vec2 offset) {
    return texture(uSource, vUv + uTexel * offset).rgb;
  }
  void main() {
    vec3 sum = tap(vec2(0.0)) * 0.125;
    sum += (tap(vec2(-2.0, 2.0)) + tap(vec2(2.0, 2.0)) + tap(vec2(-2.0, -2.0)) + tap(vec2(2.0, -2.0))) * 0.03125;
    sum += (tap(vec2(0.0, 2.0)) + tap(vec2(-2.0, 0.0)) + tap(vec2(2.0, 0.0)) + tap(vec2(0.0, -2.0))) * 0.0625;
    sum += (tap(vec2(-1.0, 1.0)) + tap(vec2(1.0, 1.0)) + tap(vec2(-1.0, -1.0)) + tap(vec2(1.0, -1.0))) * 0.125;
    gl_FragColor = vec4(sum, 1.0);
  }
`;

// A 3×3 tent from the next smaller level, added onto this one.
const bloomUpFragment = /* glsl */ `
  uniform sampler2D uSource;
  uniform vec2 uTexel;
  varying vec2 vUv;
  vec3 tap(vec2 offset) {
    return texture(uSource, vUv + uTexel * offset).rgb;
  }
  void main() {
    vec3 sum = tap(vec2(0.0)) * 4.0;
    sum += (tap(vec2(-1.0, 0.0)) + tap(vec2(1.0, 0.0)) + tap(vec2(0.0, -1.0)) + tap(vec2(0.0, 1.0))) * 2.0;
    sum += tap(vec2(-1.0, -1.0)) + tap(vec2(1.0, -1.0)) + tap(vec2(-1.0, 1.0)) + tap(vec2(1.0, 1.0));
    gl_FragColor = vec4(sum / 16.0, 1.0);
  }
`;

const compositeFragment = /* glsl */ `
  ${depthPars}
  uniform sampler2D uScene;
  uniform sampler2D uDust;
  uniform vec2 uDustSize;
  uniform vec3 uSunColor;
  uniform sampler2D uBloom;
  uniform float uBloomStrength;
  ${glarePars}
  varying vec2 vUv;
  varying float vSunVisible;

  void main() {
    vec3 scene = texture(uScene, vUv).rgb;
    vec3 dirView;
    float dist = surfaceDistance(vUv, dirView);

    // Depth-aware upsample: blend the four nearest dust texels, trusting
    // the ones whose distance matches this pixel's. Keeps silhouettes crisp.
    vec2 pos = vUv * uDustSize - 0.5;
    ivec2 base = ivec2(floor(pos));
    vec2 f = fract(pos);
    ivec2 last = ivec2(uDustSize) - 1;
    vec4 sum = vec4(0.0);
    float weights = 0.0;
    for (int j = 0; j < 2; j++) {
      for (int i = 0; i < 2; i++) {
        vec4 s = texelFetch(uDust, clamp(base + ivec2(i, j), ivec2(0), last), 0);
        float bilinear = (i == 0 ? 1.0 - f.x : f.x) * (j == 0 ? 1.0 - f.y : f.y);
        float similar = exp(-abs(s.a - dist) / (dist * 0.04 + 0.5));
        float w = bilinear * similar + 1e-4;
        sum += s * w;
        weights += w;
      }
    }
    vec4 dust = sum / weights;

    // Rusty dust scatters warmer light, icy dust cooler (about the same brightness).
    float tint = clamp(dust.g / max(dust.r, 1e-6), -1.0, 1.0);
    vec3 dustColour = 1.0 + tint * vec3(0.27, -0.02, -0.37);
    vec3 lit = scene * dust.b + uSunColor * dust.r * dustColour;

    // The bloom chain sums every level; each holds the whole image's light.
    if (uBloomStrength > 0.0) {
      lit = mix(lit, texture(uBloom, vUv).rgb / ${BLOOM_LEVELS.toFixed(1)}, uBloomStrength);
    }
    // The sun's glare is in the eye: the cab, drawn over this, adds its own.
    if (vSunVisible > 0.0) lit += vSunVisible * sunGlare(dirView);
    gl_FragColor = vec4(lit, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

/**
 * The local player's own tug (see Cockpit), drawn over everything else,
 * straight onto the screen.
 */
export interface CabPass {
  readonly scene: THREE.Scene;
  readonly camera: THREE.Camera;
  /** The sun's shadow over the tug, in the cab's frame: it says whether the frames hide the sun. */
  readonly sunShadow: THREE.LightShadow;
  /**
   * Draws that shadow. It's done first thing in the frame: left to the cab's
   * own render, it would break the screen's pass in two.
   */
  updateShadow(renderer: THREE.WebGLRenderer): void;
  /** Takes the shadows the world casts on the tug, from the sun's `shadow` as drawn for `camera`. */
  shadeFrom(shadow: SunLight["shadow"], camera: THREE.Camera): void;
}

/** What a material needs to add the sun's glare (see addGlare). */
export interface GlareUniforms {
  [name: string]: THREE.IUniform;
  /** One texel: how much of the sun's disc can be seen this frame. */
  uSunVisibility: THREE.IUniform<THREE.Texture>;
  uSunView: THREE.IUniform<THREE.Vector3>;
  uGlareColor: THREE.IUniform<THREE.Color>;
  uGlare: THREE.IUniform<THREE.Vector3>;
}

/**
 * Adds the sun's glare to a lit material drawn straight onto the screen
 * after the composite (the cab's), as the composite adds it to the world:
 * before tone mapping, so a window frame across the sun's halo shows the
 * halo over it rather than cutting it off.
 */
export function addGlare(material: THREE.MeshStandardMaterial, glare: GlareUniforms): void {
  const before = material.onBeforeCompile.bind(material);
  const key = material.customProgramCacheKey();
  material.onBeforeCompile = (shader, renderer) => {
    before(shader, renderer);
    Object.assign(shader.uniforms, glare);
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>\nuniform sampler2D uSunVisibility;\n${glarePars}`,
      )
      .replace(
        "#include <tonemapping_fragment>",
        /* glsl */ `{
          float sunVisible = texelFetch(uSunVisibility, ivec2(0), 0).r;
          if (sunVisible > 0.0) gl_FragColor.rgb += sunVisible * sunGlare(normalize(-vViewPosition));
        }
        #include <tonemapping_fragment>`,
      );
  };
  material.customProgramCacheKey = () => `${key}+sun-glare`;
}

/**
 * Renders the scene into an HDR target, then lights the belt's dust: a
 * ray march per (half-resolution) pixel that samples the sun's cascaded
 * shadow map, so rocks throw visible shafts through the haze and distant
 * rocks fade into it. Optionally blooms the scene, then the composite
 * applies tone mapping. The cab, if any, draws last, onto the screen.
 */
export class PostProcess {
  readonly settings: DustSettings;
  /** For the cab's materials: see addGlare. */
  readonly glare: GlareUniforms;

  private readonly renderer: THREE.WebGLRenderer;
  private readonly sun: SunLight;
  private readonly sceneTarget: THREE.WebGLRenderTarget;
  private readonly dustTarget: THREE.WebGLRenderTarget;
  private readonly blurTarget: THREE.WebGLRenderTarget;
  /** One texel: how much of the sun can be seen (see sunFragment). */
  private readonly sunTarget: THREE.WebGLRenderTarget;
  private readonly march: THREE.ShaderMaterial;
  private readonly blur: THREE.ShaderMaterial;
  private readonly sunPass: THREE.ShaderMaterial;
  private readonly composite: THREE.ShaderMaterial;
  private readonly marchQuad: FullScreenQuad;
  private readonly blurQuad: FullScreenQuad;
  private readonly sunQuad: FullScreenQuad;
  private readonly compositeQuad: FullScreenQuad;
  private readonly dustVolume: THREE.Data3DTexture;
  private readonly bloomTargets: THREE.WebGLRenderTarget[];
  private readonly bloomDown: THREE.ShaderMaterial;
  private readonly bloomUp: THREE.ShaderMaterial;
  private readonly bloomDownQuad: FullScreenQuad;
  private readonly bloomUpQuad: FullScreenQuad;
  private bloomStrength = 0;
  private quality: LightingQuality = "high";
  /** The last size given, in CSS pixels, to re-apply when the quality changes. */
  private size = { width: 1, height: 1, pixelRatio: 1 };

  constructor(
    renderer: THREE.WebGLRenderer,
    sun: SunLight,
    noise: THREE.Data3DTexture,
    settings: DustSettings = DEFAULT_DUST,
  ) {
    this.renderer = renderer;
    this.sun = sun;
    this.settings = settings;

    this.sceneTarget = new THREE.WebGLRenderTarget(1, 1, {
      type: THREE.HalfFloatType,
      samples: 4,
      depthTexture: new THREE.DepthTexture(1, 1),
    });
    const dustOptions = {
      type: THREE.HalfFloatType,
      depthBuffer: false,
      minFilter: THREE.NearestFilter,
      magFilter: THREE.NearestFilter,
    };
    this.dustTarget = new THREE.WebGLRenderTarget(1, 1, dustOptions);
    this.blurTarget = new THREE.WebGLRenderTarget(1, 1, dustOptions);
    this.sunTarget = new THREE.WebGLRenderTarget(1, 1, dustOptions);

    const grid = DUST_GRID;
    // Density in red; the dust's tint in green (0.5 is neutral; see DUST_TINT).
    this.dustVolume = new THREE.Data3DTexture(
      new Uint8Array(grid.x * grid.y * grid.z * 2),
      grid.x,
      grid.y,
      grid.z,
    );
    this.dustVolume.format = THREE.RGFormat;
    this.dustVolume.minFilter = this.dustVolume.magFilter = THREE.LinearFilter;
    this.dustVolume.unpackAlignment = 1;
    this.dustVolume.needsUpdate = true;

    const shadow = sun.shadow;
    // Private to three, but stable: per-cascade (begin, end, fade start) view depths.
    const cascades = (shadow as unknown as { _cascadeData: THREE.Vector4[] })._cascadeData;
    const depth = {
      uDepth: { value: this.sceneTarget.depthTexture },
      uProjectionInverse: { value: new THREE.Matrix4() },
      uFarDistance: { value: settings.farDistance },
    };
    const dustSize = { value: new THREE.Vector2(1, 1) };

    this.march = new THREE.ShaderMaterial({
      vertexShader: quadVertex,
      fragmentShader: marchFragment,
      defines: { STEPS: DUST_QUALITY[this.quality].steps },
      uniforms: {
        ...depth,
        uShadowMap: { value: null },
        uShadowMatrix: { value: Array.from({ length: CASCADES }, (_, i) => shadow.getMatrix(i)) },
        uCascade: { value: cascades },
        uNoise: { value: noise },
        uCameraWorld: { value: new THREE.Matrix4() },
        uOrigin: { value: new THREE.Vector3() },
        uSunDirection: { value: new THREE.Vector3() },
        uMaxDistance: { value: settings.maxDistance },
        uDensity: { value: settings.density },
        uHaze: { value: settings.haze },
        uHazeHeight: { value: settings.hazeHeight },
        uHazeFlare: { value: settings.hazeFlare },
        uRingHaze: { value: settings.ringHaze },
        uBeltCentre: { value: BELT_CENTRE },
        uAnisotropy: { value: settings.anisotropy },
        uBackscatter: { value: settings.backscatter },
        uDustVolume: { value: this.dustVolume },
        uDustMin: { value: DUST_MIN },
        uDustSize: { value: DUST_MAX.clone().sub(DUST_MIN) },
        uTime: { value: 0 },
      },
      depthTest: false,
      depthWrite: false,
    });
    this.blur = new THREE.ShaderMaterial({
      vertexShader: quadVertex,
      fragmentShader: blurFragment,
      uniforms: { uDust: { value: this.dustTarget.texture }, uDustSize: dustSize },
      depthTest: false,
      depthWrite: false,
    });
    this.sunPass = new THREE.ShaderMaterial({
      vertexShader: quadVertex,
      fragmentShader: sunFragment,
      uniforms: {
        uDepth: depth.uDepth,
        uDust: { value: this.blurTarget.texture },
        uSunUv: { value: new THREE.Vector2() },
        uSunSpread: { value: new THREE.Vector2() },
        uSunInView: { value: 0 },
        uCabShadow: { value: null },
        uCabShadowMatrix: { value: new THREE.Matrix4() },
        uCabEye: { value: new THREE.Vector3() },
        uCabOn: { value: 0 },
      },
      depthTest: false,
      depthWrite: false,
    });
    this.glare = {
      uSunVisibility: { value: this.sunTarget.texture },
      uSunView: { value: new THREE.Vector3() },
      uGlareColor: { value: new THREE.Color(0xfff3ea) },
      uGlare: { value: new THREE.Vector3() },
    };
    this.composite = new THREE.ShaderMaterial({
      vertexShader: compositeVertex,
      fragmentShader: compositeFragment,
      uniforms: {
        ...depth,
        ...this.glare,
        uScene: { value: this.sceneTarget.texture },
        uDust: { value: this.blurTarget.texture },
        uDustSize: dustSize,
        uSunColor: { value: new THREE.Color() },
        uBloom: { value: null },
        uBloomStrength: { value: 0 },
      },
      depthTest: false,
      depthWrite: false,
    });
    this.marchQuad = new FullScreenQuad(this.march);
    this.blurQuad = new FullScreenQuad(this.blur);
    this.sunQuad = new FullScreenQuad(this.sunPass);
    this.compositeQuad = new FullScreenQuad(this.composite);

    this.bloomTargets = Array.from(
      { length: BLOOM_LEVELS },
      () => new THREE.WebGLRenderTarget(1, 1, { type: THREE.HalfFloatType, depthBuffer: false }),
    );
    const bloomUniforms = () => ({
      uSource: { value: null },
      uTexel: { value: new THREE.Vector2() },
    });
    this.bloomDown = new THREE.ShaderMaterial({
      vertexShader: quadVertex,
      fragmentShader: bloomDownFragment,
      uniforms: bloomUniforms(),
      depthTest: false,
      depthWrite: false,
    });
    this.bloomUp = new THREE.ShaderMaterial({
      vertexShader: quadVertex,
      fragmentShader: bloomUpFragment,
      uniforms: bloomUniforms(),
      blending: THREE.AdditiveBlending,
      depthTest: false,
      depthWrite: false,
    });
    this.bloomDownQuad = new FullScreenQuad(this.bloomDown);
    this.bloomUpQuad = new FullScreenQuad(this.bloomUp);
    this.composite.uniforms.uBloom!.value = this.bloomTargets[0]!.texture;
  }

  /**
   * How much the bloom spreads light (0 turns it off and skips its passes),
   * and how far the sun's glare reaches (1 is the default look).
   */
  setBloom(strength: number, glare: number): void {
    this.bloomStrength = strength;
    this.composite.uniforms.uBloomStrength!.value = strength;
    this.glare.uGlare.value.set(...GLARE).multiply(_glareScale.set(1, glare, glare ** 2));
  }

  /**
   * Where the sun is for its glare: on screen (uv), its disc's angular
   * radius, and in view space.
   */
  private placeSun(camera: THREE.PerspectiveCamera): void {
    const u = this.sunPass.uniforms;
    const direction = _sun.copy(this.sun.position).normalize();
    const view = this.glare.uSunView.value
      .copy(direction)
      .transformDirection(camera.matrixWorldInverse);
    const ndc = _ndc.copy(direction).multiplyScalar(1000).add(camera.position).project(camera);
    (u.uSunUv!.value as THREE.Vector2).set(ndc.x * 0.5 + 0.5, ndc.y * 0.5 + 0.5);
    // Taps reach a little past the disc, so an edge crossing it fades the glare smoothly.
    const spread =
      Math.tan(SUN_ANGULAR_RADIUS * 2) / Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2);
    (u.uSunSpread!.value as THREE.Vector2).set(spread / camera.aspect, spread).multiplyScalar(0.5);
    // Fades as the sun leaves the screen, and gone once it's behind.
    const outside = Math.max(Math.abs(ndc.x), Math.abs(ndc.y)) - 1;
    u.uSunInView!.value = view.z < 0 ? 1 - THREE.MathUtils.smoothstep(outside, 0, 0.5) : 0;
  }

  /** Fewer ray-march steps on a smaller dust target for "low". */
  setLighting(quality: LightingQuality): void {
    if (quality === this.quality) return;
    this.quality = quality;
    this.march.defines!.STEPS = DUST_QUALITY[quality].steps;
    this.march.needsUpdate = true;
    this.setSize(this.size.width, this.size.height, this.size.pixelRatio);
  }

  /**
   * Gathers dust around rocks: collisions and slow grinding leave each one
   * in a cloud of fines, thicker around big rocks. Call when the field is
   * laid out; mined-out rocks can leave their dust behind.
   */
  setDustSources(sources: Iterable<DustSource>): void {
    const grid = DUST_GRID;
    const cell = DUST_MAX.clone().sub(DUST_MIN).divide(grid);
    const field = new Float32Array(grid.x * grid.y * grid.z);
    const tinted = new Float32Array(field.length); // density × tint
    const lo = [0, 0, 0];
    const hi = [0, 0, 0];
    const all = [...sources];
    const rocks = all.filter((s) => s.resource);
    for (const { position, radius, resource, shed: share = 1 } of all) {
      const tint = resource ? DUST_TINT[resource] : rubbleTint(position, rocks);
      // Bigger rocks shed more, up to a point: a landmark's cloud would
      // otherwise swallow the field. Where rocks crowd together their dust
      // adds up (see DUST_FULL), so clouds follow how dense the field is.
      const sigma = resource ? 70 + Math.min(radius, 40) * 3 : 60 + Math.min(radius, 70) * 3;
      const amount =
        share * (resource ? 0.3 + Math.min(radius, 40) / 40 : 0.35 + Math.min(radius, 90) / 45);
      for (let a = 0; a < 3; a++) {
        const min = DUST_MIN.getComponent(a);
        const c = cell.getComponent(a);
        lo[a] = Math.max(0, Math.floor((position[a]! - 3 * sigma - min) / c));
        hi[a] = Math.min(grid.getComponent(a) - 1, Math.ceil((position[a]! + 3 * sigma - min) / c));
      }
      for (let z = lo[2]!; z <= hi[2]!; z++) {
        const dz = DUST_MIN.z + (z + 0.5) * cell.z - position[2]!;
        for (let y = lo[1]!; y <= hi[1]!; y++) {
          const dy = DUST_MIN.y + (y + 0.5) * cell.y - position[1]!;
          for (let x = lo[0]!; x <= hi[0]!; x++) {
            const dx = DUST_MIN.x + (x + 0.5) * cell.x - position[0]!;
            const d2 = dx * dx + dy * dy + dz * dz;
            const shed = amount * Math.exp(-d2 / (2 * sigma * sigma));
            const i = (z * grid.y + y) * grid.x + x;
            field[i]! += shed;
            tinted[i]! += shed * tint;
          }
        }
      }
    }
    const data = this.dustVolume.image.data as Uint8Array;
    for (let i = 0; i < field.length; i++) {
      // Saturates softly where rocks crowd, and falls away faster than the
      // dust shed where they're sparse. Tint is stored times density, so
      // filtering between voxels weighs each one's colour by how much dust
      // it holds.
      const density = (1 - Math.exp(-field[i]! / DUST_FULL)) ** DUST_CONTRAST;
      const tint = field[i]! > 1e-4 ? tinted[i]! / field[i]! : 0;
      data[i * 2] = Math.round(255 * density);
      data[i * 2 + 1] = Math.round(127.5 + 127.5 * THREE.MathUtils.clamp(tint, -1, 1) * density);
    }
    this.dustVolume.needsUpdate = true;
  }

  /** Size in CSS pixels. */
  setSize(width: number, height: number, pixelRatio: number): void {
    this.size = { width, height, pixelRatio };
    const w = Math.max(1, Math.round(width * pixelRatio));
    const h = Math.max(1, Math.round(height * pixelRatio));
    const samples = samplesFor(pixelRatio);
    if (samples !== this.sceneTarget.samples) {
      this.sceneTarget.samples = samples;
      this.sceneTarget.dispose(); // three rebuilds it with the new sample count
    }
    this.sceneTarget.setSize(w, h);
    // Half resolution at most, and narrow: the dust is soft, and the
    // depth-aware upsample keeps rock edges sharp.
    const scale = Math.min(0.5, DUST_QUALITY[this.quality].maxWidth / w);
    const dw = Math.max(1, Math.round(w * scale));
    const dh = Math.max(1, Math.round(h * scale));
    this.dustTarget.setSize(dw, dh);
    this.blurTarget.setSize(dw, dh);
    (this.composite.uniforms.uDustSize!.value as THREE.Vector2).set(dw, dh); // shared with the blur
    this.bloomTargets.forEach((target, i) => {
      target.setSize(Math.max(1, w >> (i + 2)), Math.max(1, h >> (i + 2)));
    });
  }

  /**
   * `origin` is the world position drawn at the scene origin. `cab`, if
   * given, is drawn over everything after the composite, straight onto the
   * screen and in the same pass (its scene needs no background).
   */
  render(
    scene: THREE.Scene,
    camera: THREE.PerspectiveCamera,
    origin: THREE.Vector3,
    time: number,
    cab: CabPass | null = null,
  ): void {
    const renderer = this.renderer;
    cab?.updateShadow(renderer);
    renderer.setRenderTarget(this.sceneTarget);
    renderer.render(scene, camera);

    const s = this.settings;
    const march = this.march.uniforms;
    march.uShadowMap!.value = this.sun.shadow.map?.depthTexture ?? null;
    (march.uProjectionInverse!.value as THREE.Matrix4).copy(camera.projectionMatrixInverse);
    (march.uCameraWorld!.value as THREE.Matrix4).copy(camera.matrixWorld);
    (march.uOrigin!.value as THREE.Vector3).copy(origin);
    (march.uSunDirection!.value as THREE.Vector3).copy(this.sun.position).normalize();
    march.uDensity!.value = s.density;
    march.uHaze!.value = s.haze;
    march.uHazeHeight!.value = s.hazeHeight;
    march.uHazeFlare!.value = s.hazeFlare;
    march.uRingHaze!.value = s.ringHaze;
    march.uAnisotropy!.value = s.anisotropy;
    march.uBackscatter!.value = s.backscatter;
    march.uMaxDistance!.value = s.maxDistance;
    march.uFarDistance!.value = s.farDistance; // shared with the composite
    march.uTime!.value = time;
    renderer.setRenderTarget(this.dustTarget);
    this.marchQuad.render(renderer);
    renderer.setRenderTarget(this.blurTarget);
    this.blurQuad.render(renderer);

    // How much of the sun can be seen, for the glare. Done before the bloom
    // so it's long finished when the composite reads it.
    this.placeSun(camera);
    const sun = this.sunPass.uniforms;
    sun.uCabOn!.value = cab?.sunShadow.map ? 1 : 0;
    if (cab?.sunShadow.map) {
      sun.uCabShadow!.value = cab.sunShadow.map.depthTexture;
      (sun.uCabShadowMatrix!.value as THREE.Matrix4).copy(cab.sunShadow.matrix);
      (sun.uCabEye!.value as THREE.Vector3).copy(cab.camera.position);
    }
    renderer.setRenderTarget(this.sunTarget);
    this.sunQuad.render(renderer);

    if (this.bloomStrength > 0) this.renderBloom();

    const composite = this.composite.uniforms;
    const sunColor = composite.uSunColor!.value as THREE.Color;
    sunColor.copy(this.sun.color).multiplyScalar(this.sun.intensity * s.albedo);
    renderer.setRenderTarget(null);
    this.compositeQuad.render(renderer);

    // The cab goes over the world: no dust haze or bloom on it, and it adds
    // the sun's glare itself (see addGlare). The composite cleared the depth
    // and wrote none, so the cab draws in the same pass with no clear. Drawn
    // into a multisampled target of its own and laid over the world in the
    // composite, as it was, it cost about 3 ms a frame at 1080p on an M3
    // Pro; this way, about 0.3 ms.
    if (cab) {
      cab.shadeFrom(this.sun.shadow, camera);
      const autoClear = renderer.autoClear;
      renderer.autoClear = false;
      renderer.render(cab.scene, cab.camera);
      renderer.autoClear = autoClear;
    }
  }

  /** Downsamples the scene level by level, then adds each level back onto the next larger. */
  private renderBloom(): void {
    const renderer = this.renderer;
    const down = this.bloomDown.uniforms;
    let source: THREE.WebGLRenderTarget = this.sceneTarget;
    for (const target of this.bloomTargets) {
      // The first step shrinks 4×, so its taps spread twice as far.
      const reach = source === this.sceneTarget ? 2 : 1;
      down.uSource!.value = source.texture;
      (down.uTexel!.value as THREE.Vector2).set(reach / source.width, reach / source.height);
      renderer.setRenderTarget(target);
      this.bloomDownQuad.render(renderer);
      source = target;
    }
    const up = this.bloomUp.uniforms;
    const autoClear = renderer.autoClear;
    renderer.autoClear = false; // the upsample adds onto what's there
    for (let i = BLOOM_LEVELS - 2; i >= 0; i--) {
      const smaller = this.bloomTargets[i + 1]!;
      up.uSource!.value = smaller.texture;
      (up.uTexel!.value as THREE.Vector2).set(1 / smaller.width, 1 / smaller.height);
      renderer.setRenderTarget(this.bloomTargets[i]!);
      this.bloomUpQuad.render(renderer);
    }
    renderer.autoClear = autoClear;
  }
}

/** A rubble pile's dust colour: partly its own, mostly that of the rocks around it, by mass and nearness. */
function rubbleTint(position: ArrayLike<number>, rocks: DustSource[]): number {
  let sum = 0;
  let weights = 0;
  for (const rock of rocks) {
    const dx = rock.position[0]! - position[0]!;
    const dy = rock.position[1]! - position[1]!;
    const dz = rock.position[2]! - position[2]!;
    const w = rock.radius ** 3 / (dx * dx + dy * dy + dz * dz + NEIGHBOURHOOD * NEIGHBOURHOOD);
    sum += w * DUST_TINT[rock.resource!];
    weights += w;
  }
  const around = weights > 0 ? sum / weights : RUBBLE_TINT;
  return RUBBLE_OWN * RUBBLE_TINT + (1 - RUBBLE_OWN) * around;
}
