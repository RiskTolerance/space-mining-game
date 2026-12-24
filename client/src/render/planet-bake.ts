import * as THREE from "three";

import { mulberry32 } from "./noise";
import type { BandedSurface, CrateredSurface, Ring } from "./planet";

/**
 * A planet's picture is worked out in the planet's own frame, in units of the
 * planet's radius: the centre at the origin, x to the viewer's right, y up and z toward the
 * viewer. The picture is laid out by disc coordinates: a direction's sideways
 * parts over the sine of the planet's angular radius, so the limb is a circle
 * of radius 1.
 */
export interface BakeFrame {
  /** The planet's angular radius, rad. */
  angularRadius: number;
  /** Toward the sun, in the planet's frame. */
  sun: THREE.Vector3;
  /** The sun's colour × intensity, as the scene's sun light has it. */
  sunlight: THREE.Color;
}

/** A finished picture: premultiplied radiance and coverage, out to `extent` in disc coordinates. */
export interface PlanetPicture {
  texture: THREE.Texture;
  extent: THREE.Vector2;
}

/** The picture's longer side, texels. An 80° world gets about 1.9 texels per pixel at 1080p. */
const PICTURE_SIZE = 2048;

const quadVertex = /* glsl */ `
  uniform vec2 uExtent;
  varying vec2 vDisc;
  void main() {
    vDisc = position.xy * uExtent;
    gl_Position = vec4(position.xy, 0.0, 1.0);
  }
`;

/** Between disc coordinates and points on the unit sphere, seen in true perspective. */
const discPars = /* glsl */ `
  uniform float uSin; // sine of the angular radius

  vec3 viewer() {
    return vec3(0.0, 0.0, 1.0 / uSin);
  }

  vec3 viewRay(vec2 disc) {
    vec2 s = disc * uSin;
    return vec3(s, -sqrt(max(1.0 - dot(s, s), 0.0)));
  }

  // The point of the sphere seen at disc; past the limb, the limb's own.
  vec3 onSphere(vec2 disc) {
    float r2 = dot(disc, disc);
    if (r2 > 0.9996) disc *= sqrt(0.9996 / r2);
    vec3 ray = viewRay(disc);
    return viewer() + ray * (-ray.z / uSin - sqrt(max(1.0 - dot(disc, disc), 0.0)));
  }

  vec2 toDisc(vec3 p) {
    vec3 v = p - viewer();
    return v.xy / (length(v) * uSin);
  }
`;

const noisePars = /* glsl */ `
  float hash13(vec3 p) {
    p = fract(p * vec3(0.1031, 0.1030, 0.0973));
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
  }

  // Value noise, 0..1.
  float noise3(vec3 p) {
    vec3 i = floor(p);
    vec3 f = fract(p);
    vec3 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    vec2 o = vec2(0.0, 1.0);
    return mix(
      mix(mix(hash13(i), hash13(i + o.yxx), u.x), mix(hash13(i + o.xyx), hash13(i + o.yyx), u.x), u.y),
      mix(mix(hash13(i + o.xxy), hash13(i + o.yxy), u.x), mix(hash13(i + o.xyy), hash13(i + o.yyy), u.x), u.y),
      u.z);
  }

  // Fractal sum, about -1..1.
  float fbm(vec3 p, int octaves) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < octaves; i++) {
      sum += amp * (noise3(p) * 2.0 - 1.0);
      // Each octave is turned a little, so the lattices don't line up.
      p = mat3(0.8, 0.36, -0.48, -0.6, 0.48, -0.64, 0.0, 0.8, 0.6) * p * 2.03 + 11.7;
      amp *= 0.5;
    }
    return sum;
  }
`;

/** Bare ground before any craters: broad swells, and roughness down to the smallest hills. */
const groundFragment = /* glsl */ `
  ${discPars}
  ${noisePars}
  uniform float uSwell;
  uniform float uRoughness;
  varying vec2 vDisc;
  void main() {
    vec3 p = onSphere(vDisc);
    float height = uSwell * fbm(p * 2.6 + 4.0, 3) + uRoughness * fbm(p * 11.0, 8);
    gl_FragColor = vec4(height, 0.0, 0.0, 0.0);
  }
`;

/**
 * One crater per instance, added onto the ground. Red: height, in planet
 * radii. Green: how much brighter the ground is than usual. Blue: bare salt.
 */
const craterVertex = /* glsl */ `
  ${discPars}
  attribute vec4 aPlace; // centre on the unit sphere, radius
  attribute vec4 aShape; // depth, freshness, rays, seed
  attribute float aSalt;
  uniform vec2 uExtent;
  varying vec2 vDisc;
  flat varying vec4 vPlace;
  flat varying vec4 vShape;
  flat varying float vSalt;
  void main() {
    vPlace = aPlace;
    vShape = aShape;
    vSalt = aSalt;
    float reach = aPlace.w * (aShape.z > 0.0 ? 7.0 : 2.6);
    float away = length(aPlace.xyz - viewer());
    vDisc = toDisc(aPlace.xyz) + position.xy * (1.2 * reach / (away * uSin) + 0.002);
    gl_Position = vec4(vDisc / uExtent, 0.0, 1.0);
  }
`;

const craterFragment = /* glsl */ `
  ${discPars}
  ${noisePars}
  varying vec2 vDisc;
  flat varying vec4 vPlace;
  flat varying vec4 vShape;
  flat varying float vSalt;

  void main() {
    vec3 centre = vPlace.xyz;
    float radius = vPlace.w;
    float depth = vShape.x;
    float fresh = vShape.y;
    float rays = vShape.z;
    float seed = vShape.w * 61.7;

    // From the centre, in crater radii, along the ground.
    vec3 rel = (onSphere(vDisc) - centre) / radius;
    if (vSalt > 0.0) {
      // Salt lies in ragged patches, brightest in the middle.
      float ragged = fbm(rel * 1.7 + seed, 4);
      float salt = smoothstep(1.0, 0.2, length(rel) * (1.0 + 1.1 * ragged));
      gl_FragColor = vec4(0.0, 0.0, vSalt * salt, 0.0);
      return;
    }

    // Rims are never round: slumps push them out here and there, more so on
    // big and worn craters.
    float complex = smoothstep(0.009, 0.03, radius);
    float r = length(rel);
    vec3 outward = rel / max(r, 1e-4);
    float lobes = noise3(outward * 1.3 + seed) - 0.5;
    float slumps = fbm(outward * 2.6 + seed + 9.0, 2);
    // The crater's middle stays round: every bearing meets there.
    float outer = smoothstep(0.1, 0.7, r);
    r *= 1.0 + outer * (0.2 * lobes + 0.09 * slumps);

    // Big craters have flat, hilly floors, stepped walls and a broken-up
    // central peak; small ones are plain bowls.
    float rim = depth * mix(0.08, 0.22, fresh) * (0.65 + 0.7 * noise3(outward * 2.1 + seed + 5.0));
    float floorAt = 0.58 * complex;
    float wall = clamp((r - floorAt) / (1.0 - floorAt), 0.0, 1.0);
    float hills = fbm(rel * 4.0 + seed, 5);
    float steps = (0.03 * outer * sin(wall * 13.0 + 14.0 * lobes) + 0.14 * hills) * complex * wall * (1.0 - wall) * 4.0;
    float shape = mix(wall * wall, smoothstep(0.0, 1.0, wall), 0.7 * complex) + steps;
    float inside = mix(-depth, rim, shape);
    inside += complex * depth * 0.07 * hills * (1.0 - wall);
    float peak = smoothstep(0.02, 0.05, radius) * exp(-r * r * 26.0) * (0.55 + 1.5 * hills);
    inside += depth * 0.3 * peak;
    // Ejecta: a hummocky blanket thinning away from the rim.
    float blanket = rim * pow(max(r, 1.0), mix(-2.4, -3.4, fresh)) * smoothstep(2.5, 1.3, r);
    blanket *= 1.0 + 1.6 * complex * hills;
    // A worn rim is rounded over; a new one is an edge.
    float edge = mix(0.22, 0.04, fresh);
    float height = mix(inside, blanket, smoothstep(1.0 - edge, 1.0 + edge, r));

    // The youngest craters throw bright rays.
    float bright = 0.0;
    if (rays > 0.0) {
      float streak = noise3(outward * 3.1 + seed + 3.0);
      streak = smoothstep(0.45, 0.75, streak + 0.3 * fbm(rel * 1.1 + seed, 4));
      float apron = exp(-max(r - 0.8, 0.0) * 1.5) * (0.75 + 0.6 * hills);
      bright = rays * (0.6 * apron + 0.8 * outer * streak * exp(-r * 0.35)) * smoothstep(6.8, 3.5, r);
    }
    gl_FragColor = vec4(height, bright, 0.0, 0.0);
  }
`;

/** Lights the finished relief: each texel's normal, and a march toward the sun for shadows. */
const crateredFragment = /* glsl */ `
  #define SHADOW_STEPS 48
  ${discPars}
  ${noisePars}
  uniform sampler2D uRelief;
  uniform vec2 uExtent;
  uniform float uTexel; // disc units
  uniform vec3 uSun;
  uniform vec3 uSunlight;
  uniform vec3 uAlbedo;
  uniform float uMottle;
  uniform float uFlatness;
  uniform vec3 uSaltAlbedo;
  varying vec2 vDisc;

  vec4 ground(vec2 disc) {
    return texture(uRelief, disc / uExtent * 0.5 + 0.5);
  }

  float height(vec2 disc) {
    return ground(disc).r;
  }

  vec3 surface(vec2 disc) {
    return onSphere(disc) * (1.0 + height(disc));
  }

  // 0 where hills or crater rims stand between p and the sun. Near the
  // terminator their shadows run for hundreds of kilometres.
  float sunlit(vec3 p) {
    float lit = 1.0;
    float jitter = hash13(vec3(vDisc * 931.0, 1.7));
    for (int i = 0; i < SHADOW_STEPS; i++) {
      float s = (float(i) + 0.3 + 0.7 * jitter) / float(SHADOW_STEPS);
      float t = 0.0012 + 0.3 * s * s * s;
      vec3 q = p + uSun * t;
      float above = length(q) - 1.0;
      if (above > 0.02 || dot(q, viewer() - q) < 0.0) break;
      // The relief is laid out by the ground straight below, not by where q is seen.
      lit = min(lit, 0.5 + (above - height(toDisc(normalize(q)))) / (0.03 * t + 0.0002));
      if (lit <= 0.0) return 0.0;
    }
    return clamp(lit, 0.0, 1.0);
  }

  void main() {
    float r = length(vDisc);
    // Mountains stand a little proud of the limb.
    float limb = 1.0 + 0.8 * max(height(vDisc / max(r, 1e-4) * 0.997), -0.001);
    float cover = clamp((limb - r) / uTexel + 0.5, 0.0, 1.0);
    if (cover <= 0.0) {
      gl_FragColor = vec4(0.0);
      return;
    }

    vec3 p = onSphere(vDisc);
    vec2 e = vec2(uTexel, 0.0);
    vec3 n = normalize(cross(surface(vDisc + e) - surface(vDisc - e), surface(vDisc + e.yx) - surface(vDisc - e.yx)));
    // At the very limb a texel spans too much ground for a slope.
    n = normalize(mix(n, p, smoothstep(0.985, 1.0, r)));

    vec4 g = ground(vDisc);
    // Broad tracts of older and younger regolith, and a finer mottling.
    float tract = fbm(p * 2.1 + 21.0, 5);
    float fine = fbm(p * 13.0 + 5.0, 5);
    vec3 albedo = uAlbedo * max(1.0 + uMottle * (1.5 * tract + 0.75 * fine), 0.3);
    // Slightly rusty in places, slightly blue where young ground is exposed.
    float warmth = 0.05 * fbm(p * 1.6 + 40.0, 3) - 0.1 * clamp(g.g, 0.0, 1.0);
    albedo *= vec3(1.0 + warmth, 1.0, 1.0 - warmth);
    albedo *= 1.0 + g.g;
    albedo = mix(albedo, uSaltAlbedo, clamp(g.b, 0.0, 1.0));

    // Sunlit ground lights the shadows round it a little.
    vec3 colour = uSunlight * albedo / PI * 0.06 * smoothstep(-0.02, 0.5, dot(p, uSun));
    float toSun = dot(n, uSun);
    if (toSun > 0.0) {
      float toEye = max(dot(n, normalize(viewer() - p)), 0.0);
      // Dark, dusty ground scatters like the Moon's: it hardly dims toward
      // the lit limb, where a matt ball would.
      float lunar = 2.0 * toSun / (toSun + toEye);
      float law = mix(toSun, lunar, uFlatness);
      // Slopes too small to draw shade each other as the sun gets low.
      law *= 0.55 + 0.45 * clamp(dot(p, uSun), 0.0, 1.0);
      colour += uSunlight * albedo / PI * law * sunlit(p * (1.0 + height(vDisc)));
    }
    gl_FragColor = vec4(colour * cover, cover);
  }
`;

/** A cloudy giant with rings, traced a few rays to the texel. */
const bandedFragment = /* glsl */ `
  #define SAMPLES 3
  ${discPars}
  ${noisePars}
  uniform float uTexel;
  uniform vec3 uSun;
  uniform vec3 uSunlight;
  uniform vec3 uPole;
  uniform float uSquash; // polar radius over equatorial
  uniform vec3 uLight;
  uniform vec3 uDark;
  uniform vec3 uHaze;
  uniform sampler2D uRings; // red: optical depth, green: albedo, blue: warmth
  uniform vec2 uRingSpan; // inner and outer radius
  varying vec2 vDisc;

  // Stretches space along the pole until the flattened body is a unit sphere.
  vec3 sphered(vec3 v) {
    return v + uPole * dot(v, uPole) * (1.0 / uSquash - 1.0);
  }

  vec3 ringAt(float r) {
    float u = (r - uRingSpan.x) / (uRingSpan.y - uRingSpan.x);
    return u < 0.0 || u > 1.0 ? vec3(0.0) : texture(uRings, vec2(u, 0.5)).rgb;
  }

  vec3 clouds(vec3 p) {
    float latitude = dot(p, uPole);
    // Winds drag every cloud out along its latitude; eddies ruffle the band edges.
    vec3 drawn = p + uPole * latitude * 9.0;
    float eddies = fbm(drawn * 3.0, 4);
    float y = latitude + 0.012 * eddies * (1.0 - latitude * latitude);
    float bands = 0.62 * fbm(vec3(y * 5.5, 0.5, 3.0), 2) + 0.4 * fbm(vec3(y * 19.0, 7.5, 1.0), 3);
    float streaks = fbm(vec3(p.xz * 2.2, y * 46.0), 4);
    float tone = clamp(0.55 + 1.35 * bands + 0.2 * streaks, 0.0, 1.0);
    vec3 colour = mix(uDark, uLight, tone);
    // The poles run darker and greyer.
    float polar = smoothstep(0.62, 0.98, abs(latitude));
    return mix(colour, vec3(dot(colour, vec3(0.3, 0.5, 0.2))) * 0.72, polar * 0.75);
  }

  vec4 trace(vec2 disc) {
    vec3 eye = viewer();
    vec3 ray = viewRay(disc);
    vec3 e = sphered(eye);
    vec3 d = sphered(ray);
    float along = -dot(e, d) / dot(d, d);
    float miss = length(e + d * along); // 1 at the limb

    vec3 colour = vec3(0.0);
    float cover = 0.0;
    float bodyAt = 1e9;
    if (miss < 1.0) {
      bodyAt = along - sqrt((1.0 - miss * miss) / dot(d, d));
      vec3 p = eye + ray * bodyAt;
      vec3 q = sphered(p);
      vec3 n = normalize(sphered(q));
      float toSun = dot(n, uSun);
      float toEye = max(dot(n, -ray), 0.0);
      // Deep cloud: the terminator is soft, and the limb a little darker.
      float law = smoothstep(-0.04, 0.24, toSun) * max(toSun + 0.03, 0.0) * (0.72 + 0.28 * pow(toEye, 0.5));
      float side = dot(uSun, uPole);
      float up = -dot(p, uPole) / side;
      if (up > 0.0) {
        float r = length(p + uSun * up);
        // Light through the rings slants across them, so they shade more than they hide.
        law *= mix(1.0, exp(-ringAt(r).r / max(abs(side), 0.05)), 0.88);
      }
      colour = uSunlight / PI * clouds(q) * law;
      // High haze, brightest edge on, catches the sun a little past the terminator.
      float veil = pow(1.0 - toEye, 4.0);
      colour = mix(colour, uSunlight / PI * uHaze * smoothstep(-0.12, 0.5, toSun), 0.55 * veil);
      cover = 1.0;
    } else {
      float veil = 0.5 * exp(-(miss - 1.0) / 0.0045);
      vec3 n = normalize(eye + ray * along);
      colour = uSunlight / PI * uHaze * smoothstep(-0.12, 0.5, dot(n, uSun)) * veil;
      cover = veil;
    }

    float slope = dot(ray, uPole);
    float ringAtT = -dot(eye, uPole) / slope;
    vec3 p = eye + ray * ringAtT;
    vec3 ring = ringAt(length(p));
    if (ringAtT > 0.0 && ring.r > 0.0) {
      float mu = max(abs(slope), 0.02);
      float mu0 = max(abs(dot(uSun, uPole)), 0.02);
      float opacity = 1.0 - exp(-ring.r / mu);
      // Light scattered once by a layer of ice grains.
      float scattered = mu0 / (mu + mu0) * (1.0 - exp(-ring.r * (1.0 / mu + 1.0 / mu0)));
      // The planet's own shadow falls across the rings.
      vec3 rp = sphered(p);
      vec3 rs = sphered(uSun);
      float t = -dot(rp, rs) / dot(rs, rs);
      float lit = t > 0.0 ? smoothstep(0.985, 1.015, length(rp + rs * t)) : 1.0;
      vec3 tint = vec3(1.0 + 0.1 * ring.b, 1.0, 1.0 - 0.2 * ring.b);
      vec3 ringLight = uSunlight / PI * ring.g * tint * scattered * lit;
      if (ringAtT < bodyAt) {
        colour = ringLight + colour * (1.0 - opacity);
        cover = opacity + cover * (1.0 - opacity);
      } else {
        colour += ringLight * (1.0 - cover);
        cover += opacity * (1.0 - cover);
      }
    }
    return vec4(colour, cover);
  }

  void main() {
    vec4 sum = vec4(0.0);
    for (int j = 0; j < SAMPLES; j++) {
      for (int i = 0; i < SAMPLES; i++) {
        vec2 offset = (vec2(float(i), float(j)) + 0.5) / float(SAMPLES) - 0.5;
        sum += trace(vDisc + offset * uTexel);
      }
    }
    gl_FragColor = sum / float(SAMPLES * SAMPLES);
  }
`;

/** A blank picture `extent` across, sized so its longer side is PICTURE_SIZE. */
function pictureTarget(renderer: THREE.WebGLRenderer, extent: THREE.Vector2) {
  const longest = Math.max(extent.x, extent.y);
  const target = new THREE.WebGLRenderTarget(
    Math.round((PICTURE_SIZE * extent.x) / longest),
    Math.round((PICTURE_SIZE * extent.y) / longest),
    {
      // Eight bits would band in the long, dark run into the terminator.
      type: THREE.HalfFloatType,
      minFilter: THREE.LinearMipmapLinearFilter,
      magFilter: THREE.LinearFilter,
      generateMipmaps: true,
      depthBuffer: false,
    },
  );
  target.texture.anisotropy = Math.min(4, renderer.capabilities.getMaxAnisotropy());
  return { target, texel: (2 * longest) / PICTURE_SIZE };
}

/** A pass of the bake: what to draw, and where. */
interface Pass {
  scene: THREE.Scene;
  target: THREE.WebGLRenderTarget;
}

const bakeCamera = new THREE.Camera();

/**
 * Compiles the passes' shaders without holding up frames, then draws them in
 * order and throws the working parts away.
 */
async function bake(
  renderer: THREE.WebGLRenderer,
  passes: Pass[],
  scratch: { dispose(): void }[],
): Promise<void> {
  const previous = renderer.getRenderTarget();
  // Shaders are built for the kind of target they draw into.
  renderer.setRenderTarget(passes[0]!.target);
  const ready = passes.map(({ scene }) => renderer.compileAsync(scene, bakeCamera));
  renderer.setRenderTarget(previous);
  await Promise.all(ready);

  const { autoClear } = renderer;
  const before = renderer.getRenderTarget();
  renderer.autoClear = false;
  for (const { scene, target } of passes) {
    renderer.setRenderTarget(target);
    renderer.render(scene, bakeCamera);
  }
  renderer.setRenderTarget(before);
  renderer.autoClear = autoClear;
  for (const part of scratch) part.dispose();
}

function fullScreen(material: THREE.ShaderMaterial): {
  scene: THREE.Scene;
  geometry: THREE.BufferGeometry;
} {
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), material);
  mesh.frustumCulled = false;
  const scene = new THREE.Scene();
  scene.add(mesh);
  return { scene, geometry: mesh.geometry };
}

/** Bakes an airless, cratered world, lit. */
export async function bakeCratered(
  renderer: THREE.WebGLRenderer,
  frame: BakeFrame,
  surface: CrateredSurface,
): Promise<PlanetPicture> {
  const extent = new THREE.Vector2(1.02, 1.02);
  const { target, texel } = pictureTarget(renderer, extent);
  const relief = new THREE.WebGLRenderTarget(target.width, target.height, {
    type: THREE.HalfFloatType,
    depthBuffer: false,
  });
  const common = {
    uSin: { value: Math.sin(frame.angularRadius) },
    uExtent: { value: extent },
  };
  const flat = { depthTest: false, depthWrite: false };

  const ground = new THREE.ShaderMaterial({
    ...flat,
    vertexShader: quadVertex,
    fragmentShader: groundFragment,
    uniforms: {
      ...common,
      uSwell: { value: surface.swell },
      uRoughness: { value: surface.roughness },
    },
    blending: THREE.NoBlending,
  });
  const stamps = new THREE.ShaderMaterial({
    ...flat,
    vertexShader: craterVertex,
    fragmentShader: craterFragment,
    uniforms: common,
    transparent: true,
    blending: THREE.CustomBlending,
    blendSrc: THREE.OneFactor,
    blendDst: THREE.OneFactor,
  });
  const light = new THREE.ShaderMaterial({
    ...flat,
    vertexShader: quadVertex,
    fragmentShader: crateredFragment,
    uniforms: {
      ...common,
      uRelief: { value: relief.texture },
      uTexel: { value: texel },
      uSun: { value: frame.sun },
      uSunlight: { value: frame.sunlight },
      uAlbedo: { value: new THREE.Vector3(...surface.albedo) },
      uMottle: { value: surface.mottle },
      uFlatness: { value: surface.flatness },
      uSaltAlbedo: { value: new THREE.Vector3(...surface.saltAlbedo) },
    },
    defines: { PI: Math.PI.toFixed(8) },
    blending: THREE.NoBlending,
  });

  const base = fullScreen(ground);
  const craters = craterStamps(surface, frame.angularRadius, texel);
  const stamped = new THREE.Mesh(craters, stamps);
  stamped.frustumCulled = false;
  const stampScene = new THREE.Scene();
  stampScene.add(stamped);
  const lit = fullScreen(light);

  await bake(
    renderer,
    [
      { scene: base.scene, target: relief },
      { scene: stampScene, target: relief },
      { scene: lit.scene, target },
    ],
    [relief, ground, stamps, light, base.geometry, craters, lit.geometry],
  );
  return { texture: target.texture, extent };
}

interface Stamp {
  centre: THREE.Vector3;
  radius: number;
  freshness: number;
  /** When it formed: bigger is later. */
  time: number;
  rays: number;
  salt: number;
}

/** Everything stamped onto the ground: craters scattered on the visible side, and the ones set by hand. */
function planCraters(surface: CrateredSurface, angularRadius: number, texel: number): Stamp[] {
  const random = mulberry32(surface.seed);
  const stamps: Stamp[] = [];
  const add = (centre: THREE.Vector3, radius: number, freshness: number, time: number, rays = 0) =>
    stamps.push({ centre: centre.clone(), radius, freshness, time, rays, salt: 0 });

  // A crater too small to draw is only noise.
  const smallest = 3 * texel;
  const { largest } = surface;
  // How far from the middle of the disc the ground can be seen, and a little more.
  const horizon = Math.cos(Math.PI / 2 - angularRadius + 0.1);
  const centre = new THREE.Vector3();
  for (let i = 0; i < surface.craters; i++) {
    const z = horizon + (1 - horizon) * random();
    const angle = random() * Math.PI * 2;
    const flat = Math.sqrt(1 - z * z);
    centre.set(flat * Math.cos(angle), flat * Math.sin(angle), z);
    // N(>radius) ∝ radius^-2: every scale covers about as much ground.
    const share = 1 - (smallest / largest) ** 2;
    const radius = smallest / Math.sqrt(1 - random() * share);
    const size = Math.log(radius / smallest) / Math.log(largest / smallest);
    // Most craters are old and worn; a few are crisp, hardly any of them big.
    const freshness = random() ** (1.3 + 1.7 * size);
    add(centre, radius, freshness, random() * 0.7 + 0.3 * freshness - 0.4 * size);
  }

  for (const feature of surface.features) {
    const at = discToSphere(feature.at, angularRadius);
    const time = 0.2 + 0.7 * feature.freshness;
    add(at, feature.radius, feature.freshness, time, feature.rays);
    // Blocks thrown out of the crater land around it in strings of small ones.
    for (let i = 0; i < (feature.secondaries ?? 0); i++) {
      const string = Math.floor(random() * 11) * 2.4 + (random() - 0.5) * 0.16;
      const reach = feature.radius * (1.4 + 2.4 * random() ** 1.4);
      offset(centre, at, string, reach);
      add(centre, smallest * (0.6 + 0.8 * random() ** 3), 0.7, 1);
    }
    for (const salt of feature.salt ?? []) {
      offset(centre, at, salt.bearing, salt.distance * feature.radius);
      stamps.push({
        centre: centre.clone(),
        radius: salt.radius,
        freshness: 0,
        time: 2,
        rays: 0,
        salt: salt.strength,
      });
    }
  }

  // A big impact wipes out the older craters inside it. Every crater's shape
  // is added onto the ground, so one dug in another's floor sits in that
  // floor; the wiped ones must go before they're drawn.
  const big = stamps
    .filter((s) => s.salt === 0 && s.radius > WIPES)
    .map((s) => ({ ...s, reach: (s.radius * (0.75 + 0.45 * s.freshness)) ** 2 }));
  return stamps.filter(
    (s) =>
      !big.some(
        (b) =>
          b.time > s.time && b.radius > s.radius && b.centre.distanceToSquared(s.centre) < b.reach,
      ),
  );
}

/** Craters under this radius (planet radii) don't wipe out others: too small to notice. */
const WIPES = 0.02;

/** The craters as a unit quad and one instance each. */
function craterStamps(
  surface: CrateredSurface,
  angularRadius: number,
  texel: number,
): THREE.InstancedBufferGeometry {
  const random = mulberry32(surface.seed + 1);
  const stamps = planCraters(surface, angularRadius, texel);
  const place = new Float32Array(stamps.length * 4);
  const shape = new Float32Array(stamps.length * 4);
  stamps.forEach((s, i) => {
    s.centre.toArray(place, i * 4);
    place[i * 4 + 3] = s.radius;
    const depth = craterDepth(s.radius) * surface.relief * (0.22 + 0.78 * s.freshness);
    shape.set([depth, s.freshness, s.rays, random()], i * 4);
  });
  const geometry = new THREE.InstancedBufferGeometry();
  const quad = new THREE.PlaneGeometry(2, 2);
  geometry.index = quad.index;
  geometry.setAttribute("position", quad.getAttribute("position"));
  geometry.setAttribute("aPlace", new THREE.InstancedBufferAttribute(place, 4));
  geometry.setAttribute("aShape", new THREE.InstancedBufferAttribute(shape, 4));
  geometry.setAttribute(
    "aSalt",
    new THREE.InstancedBufferAttribute(
      Float32Array.from(stamps, (s) => s.salt),
      1,
    ),
  );
  geometry.instanceCount = stamps.length;
  return geometry;
}

/**
 * How deep a crater of this radius is, both in planet radii. Small ones are
 * bowls a fifth as deep as they're wide; past about 10 km across (on Ceres)
 * the floor rebounds, and depth grows much slower than width.
 */
function craterDepth(radius: number): number {
  const TURNOVER = 0.0106;
  return radius < TURNOVER ? 0.36 * radius : 0.36 * TURNOVER * (radius / TURNOVER) ** 0.42;
}

/** Moves `from` (on the unit sphere) by `distance` radii along `bearing`, rad from the viewer's right. */
function offset(out: THREE.Vector3, from: THREE.Vector3, bearing: number, distance: number): void {
  const right = new THREE.Vector3(0, 1, 0).cross(from).normalize();
  const up = new THREE.Vector3().crossVectors(from, right);
  out
    .copy(from)
    .addScaledVector(right, Math.cos(bearing) * distance)
    .addScaledVector(up, Math.sin(bearing) * distance)
    .normalize();
}

/** The point of the unit sphere seen at disc coordinates (the shaders' `onSphere`). */
function discToSphere([x, y]: readonly [number, number], angularRadius: number): THREE.Vector3 {
  const sin = Math.sin(angularRadius);
  const r2 = x * x + y * y;
  const ray = new THREE.Vector3(x * sin, y * sin, -Math.sqrt(1 - r2 * sin * sin));
  const t = -ray.z / sin - Math.sqrt(1 - r2);
  return ray.multiplyScalar(t).add(new THREE.Vector3(0, 0, 1 / sin));
}

/** Bakes a banded giant and its rings, lit, with each shading the other. */
export async function bakeBanded(
  renderer: THREE.WebGLRenderer,
  frame: BakeFrame,
  surface: BandedSurface,
  /** The planet's axis in its frame. */
  pole: THREE.Vector3,
): Promise<PlanetPicture> {
  const span = new THREE.Vector2(
    Math.min(...surface.rings.map((r) => r.from)),
    Math.max(...surface.rings.map((r) => r.to)),
  );
  const extent = ringExtent(frame.angularRadius, pole, span.y);
  const { target, texel } = pictureTarget(renderer, extent);
  const rings = ringTexture(surface.rings, span);
  const trace = new THREE.ShaderMaterial({
    vertexShader: quadVertex,
    fragmentShader: bandedFragment,
    uniforms: {
      uSin: { value: Math.sin(frame.angularRadius) },
      uExtent: { value: extent },
      uTexel: { value: texel },
      uSun: { value: frame.sun },
      uSunlight: { value: frame.sunlight },
      uPole: { value: pole },
      uSquash: { value: 1 - surface.flattening },
      uLight: { value: new THREE.Vector3(...surface.light) },
      uDark: { value: new THREE.Vector3(...surface.dark) },
      uHaze: { value: new THREE.Vector3(...surface.haze) },
      uRings: { value: rings },
      uRingSpan: { value: span },
    },
    defines: { PI: Math.PI.toFixed(8) },
    depthTest: false,
    depthWrite: false,
    blending: THREE.NoBlending,
  });
  const { scene, geometry } = fullScreen(trace);
  await bake(renderer, [{ scene, target }], [rings, trace, geometry]);
  return { texture: target.texture, extent };
}

/** How far the rings reach across the disc, seen in perspective: half the picture's size. */
function ringExtent(angularRadius: number, pole: THREE.Vector3, outer: number): THREE.Vector2 {
  const eye = new THREE.Vector3(0, 0, 1 / Math.sin(angularRadius));
  const a = new THREE.Vector3(0, 0, 1).cross(pole).normalize();
  const b = new THREE.Vector3().crossVectors(pole, a);
  const extent = new THREE.Vector2(1.05, 1.05);
  const p = new THREE.Vector3();
  for (let i = 0; i < 360; i++) {
    const angle = (i / 360) * Math.PI * 2;
    p.copy(a)
      .multiplyScalar(Math.cos(angle) * outer)
      .addScaledVector(b, Math.sin(angle) * outer)
      .sub(eye);
    const scale = 1.01 / (p.length() * Math.sin(angularRadius));
    extent.x = Math.max(extent.x, Math.abs(p.x) * scale);
    extent.y = Math.max(extent.y, Math.abs(p.y) * scale);
  }
  return extent;
}

/** The rings from the inside out, one texel per step: optical depth, albedo and warmth. */
function ringTexture(rings: readonly Ring[], span: THREE.Vector2): THREE.DataTexture {
  const SIZE = 4096;
  const random = mulberry32(1610);
  /** Ringlets: smooth noise at several widths, about -1..1. */
  const octaves = [24, 71, 190, 460, 1100].map((cells) =>
    Float32Array.from({ length: cells + 2 }, () => random() * 2 - 1),
  );
  const ringlets = (u: number) => {
    let sum = 0;
    octaves.forEach((values, i) => {
      const x = u * (values.length - 2);
      const cell = Math.floor(x);
      const t = THREE.MathUtils.smoothstep(x - cell, 0, 1);
      sum += (values[cell]! * (1 - t) + values[cell + 1]! * t) * [0.4, 0.35, 0.3, 0.22, 0.16][i]!;
    });
    return sum;
  };
  const data = new Uint16Array(SIZE * 4);
  for (let i = 0; i < SIZE; i++) {
    const u = (i + 0.5) / SIZE;
    const r = span.x + (span.y - span.x) * u;
    const ring = rings.find((band) => r >= band.from && r < band.to);
    if (!ring) continue;
    const ripple = ringlets(u);
    const edge = Math.min(r - ring.from, ring.to - r);
    const depth = ring.depth * Math.max(1 + ring.ripple * ripple, 0.05);
    data[i * 4] = THREE.DataUtils.toHalfFloat(depth * THREE.MathUtils.smoothstep(edge, 0, 0.004));
    data[i * 4 + 1] = THREE.DataUtils.toHalfFloat(ring.albedo * (1 + 0.25 * ring.ripple * ripple));
    data[i * 4 + 2] = THREE.DataUtils.toHalfFloat(ring.warmth);
  }
  const texture = new THREE.DataTexture(data, SIZE, 1, THREE.RGBAFormat, THREE.HalfFloatType);
  texture.minFilter = texture.magFilter = THREE.LinearFilter;
  texture.needsUpdate = true;
  return texture;
}
