import * as THREE from "three";

import { mulberry32 } from "./noise";

/** Sky objects sit this far out and follow the camera, so they never parallax. */
const SKY_RADIUS = 50_000;

/**
 * The galaxy's frame in world space: its north pole and the direction of its
 * centre. Its plane is tilted about 33° to the belt's, so from the spawn view
 * the band crosses the sky diagonally behind the field, climbing to the
 * left, with the bright core up and to the left, well clear of the sun.
 */
const GALACTIC_POLE = new THREE.Vector3(-0.259, 0.842, 0.473).normalize();
const GALACTIC_CENTRE = new THREE.Vector3(0.963, 0.189, 0.189);
GALACTIC_CENTRE.addScaledVector(GALACTIC_POLE, -GALACTIC_CENTRE.dot(GALACTIC_POLE)).normalize();
const GALACTIC_EAST = new THREE.Vector3().crossVectors(GALACTIC_POLE, GALACTIC_CENTRE);

/** Star sizes are in pixels at this render height, and scale with it. */
const REFERENCE_HEIGHT = 1080;

const galaxyVertex = /* glsl */ `
  varying vec3 vDir;
  void main() {
    vDir = position;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

const galaxyFragment = /* glsl */ `
  uniform highp sampler3D uNoise;
  uniform vec3 uPole;
  uniform vec3 uCentre;
  uniform vec3 uEast;
  uniform float uBrightness;
  uniform vec3 uBackground;
  varying vec3 vDir;

  float noise(vec3 p) {
    return texture(uNoise, p).r;
  }

  float fbm(vec3 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
      sum += amp * noise(p);
      p = p * 2.07 + 0.31;
      amp *= 0.5;
    }
    return sum / 0.9375;
  }

  void main() {
    vec3 d = normalize(vDir);
    float b = asin(clamp(dot(d, uPole), -1.0, 1.0)); // galactic latitude
    float l = atan(dot(d, uEast), dot(d, uCentre)); // longitude, 0 at the centre
    float ab = abs(b);

    // The disc: thin, thicker and much brighter toward the centre.
    float centre = exp(-l * l / (2.0 * 0.85 * 0.85));
    float thickness = radians(3.0) + radians(5.0) * centre;
    float disc = exp(-ab / thickness) * (0.3 + 0.7 * centre);
    // A broad, faint glow either side of it.
    float wide = exp(-ab / radians(14.0)) * (0.4 + 0.6 * centre);
    // The bulge: a warm, flattened glow around the centre.
    float bulge = exp(-(l * l + b * b * 2.2) / (2.0 * radians(7.0) * radians(7.0)));

    // Star clouds break the disc into patches; dust lanes cut dark rifts along it.
    float clouds = fbm(d * 2.3 + 3.1);
    float knots = fbm(d * 6.5 + 1.7);
    float light = disc * (0.35 + 1.3 * clouds * clouds) * (0.65 + 0.7 * knots) + 2.0 * bulge + 0.08 * wide;
    // Lanes are filaments: where a noise field crosses its midpoint.
    float ridge = 1.0 - abs(fbm(d * 3.2 + 9.3) * 2.0 - 1.0);
    float lanes = smoothstep(0.72, 0.95, ridge) * exp(-abs(b - radians(0.8)) / radians(2.5));
    float rift = smoothstep(0.45, 0.62, fbm(d * 1.4 + 5.0)) * exp(-abs(b + radians(0.4)) / radians(1.1));
    float absorb = clamp(0.85 * lanes + 0.9 * rift * (0.4 + 0.6 * centre), 0.0, 0.95);
    light *= 1.0 - absorb;

    // Warm core, cooler arms; dust reddens what it lets through.
    vec3 cool = vec3(0.6, 0.73, 1.0);
    vec3 warm = vec3(1.0, 0.76, 0.5);
    vec3 colour = mix(cool, warm, clamp(1.6 * bulge + 0.35 * centre + 0.5 * absorb, 0.0, 1.0));

    // Emission nebulae: knots of hydrogen glowing pink along the plane,
    // dimmed where dust lies in front.
    float nebulae = smoothstep(0.56, 0.8, fbm(d * 5.0 + 13.7)) * exp(-ab / radians(3.0)) * (1.0 - 0.6 * absorb);
    vec3 glow = vec3(1.0, 0.28, 0.4) * 2.6 * nebulae;

    // Unresolved stars: a fine grain, densest in the disc.
    float grain = pow(noise(d * 24.0 + 0.5), 8.0) * 5.0;
    vec3 stars = vec3(0.9, 0.93, 1.0) * grain * (0.02 + 0.6 * disc * (1.0 - absorb));

    gl_FragColor = vec4(uBackground + uBrightness * (colour * light + glow + stars), 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

const starVertex = /* glsl */ `
  attribute vec3 aColor;
  attribute float aSize;
  uniform float uScale;
  varying vec3 vColor;
  void main() {
    vColor = aColor;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    gl_PointSize = aSize * uScale;
  }
`;

const starFragment = /* glsl */ `
  uniform float uBrightness;
  varying vec3 vColor;
  void main() {
    vec2 c = gl_PointCoord * 2.0 - 1.0;
    float r2 = dot(c, c);
    if (r2 > 1.0) discard;
    // A soft spot about a pixel across, so stars don't crawl as the view turns.
    gl_FragColor = vec4(vColor * uBrightness * exp(-5.0 * r2), 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

/**
 * The sky behind everything: the Milky Way (a procedural band with a bright
 * core, star clouds and dust lanes) and several thousand stars, as bright
 * and as coloured as real ones relative to each other. Follows the camera,
 * so it reads as infinitely far away.
 */
export class Sky {
  readonly object = new THREE.Group();
  private readonly stars: THREE.ShaderMaterial;

  constructor(noise: THREE.Data3DTexture) {
    const galaxy = new THREE.Mesh(
      new THREE.SphereGeometry(SKY_RADIUS, 64, 32),
      new THREE.ShaderMaterial({
        vertexShader: galaxyVertex,
        fragmentShader: galaxyFragment,
        uniforms: {
          uNoise: { value: noise },
          uPole: { value: GALACTIC_POLE },
          uCentre: { value: GALACTIC_CENTRE },
          uEast: { value: GALACTIC_EAST },
          uBrightness: { value: 0.04 },
          uBackground: { value: new THREE.Color(0x010207) },
        },
        side: THREE.BackSide,
        depthWrite: false,
      }),
    );
    // Opaque, but drawn after the other opaque objects so rocks in front
    // save its pixels. Stars and the sun add on top in the transparent pass.
    galaxy.renderOrder = 1;
    galaxy.frustumCulled = false;

    this.stars = new THREE.ShaderMaterial({
      vertexShader: starVertex,
      fragmentShader: starFragment,
      uniforms: { uScale: { value: 1 }, uBrightness: { value: 1 } },
      blending: THREE.AdditiveBlending,
      transparent: true,
      depthWrite: false,
    });
    const points = new THREE.Points(starGeometry(), this.stars);
    points.frustumCulled = false;
    // The stars go before the planet (planet.ts), which covers the ones behind it.
    points.renderOrder = -2;
    this.object.add(galaxy, points);
  }

  /** Keeps the sky centred on the camera and stars a constant size on screen. */
  update(camera: THREE.Camera, renderHeight: number): void {
    this.object.position.copy(camera.position);
    this.stars.uniforms.uScale!.value = renderHeight / REFERENCE_HEIGHT;
  }
}

/**
 * Two populations: nearby stars all over the sky, with the full range of
 * brightness, and fainter, denser ones crowding the galaxy's plane and
 * centre. Brightness follows N(>flux) ∝ flux^-1.5 (stars spread evenly
 * through space), so most are faint and a few dozen stand out.
 */
function starGeometry(): THREE.BufferGeometry {
  const random = mulberry32(4711);
  const NEARBY = 3500;
  const DISC = 9000;
  const count = NEARBY + DISC;
  const positions = new Float32Array(count * 3);
  const colors = new Float32Array(count * 3);
  const sizes = new Float32Array(count);
  const dir = new THREE.Vector3();
  const color = new THREE.Color();

  for (let i = 0; i < count; i++) {
    const nearby = i < NEARBY;
    if (nearby) {
      dir.randomDirection();
    } else {
      // Latitude falls off exponentially from the plane; longitude bunches
      // toward the centre.
      const b = Math.log(1 - random()) * THREE.MathUtils.degToRad(6) * (random() < 0.5 ? -1 : 1);
      const l =
        random() < 0.45
          ? gaussian(random) * THREE.MathUtils.degToRad(40)
          : (random() * 2 - 1) * Math.PI;
      dir
        .copy(GALACTIC_CENTRE)
        .multiplyScalar(Math.cos(b) * Math.cos(l))
        .addScaledVector(GALACTIC_EAST, Math.cos(b) * Math.sin(l))
        .addScaledVector(GALACTIC_POLE, Math.sin(b));
    }
    dir.multiplyScalar(SKY_RADIUS * 0.98).toArray(positions, i * 3);

    const flux = nearby
      ? Math.min(0.06 * (1 - random()) ** (-2 / 3), 30)
      : Math.min(0.035 * (1 - random()) ** (-2 / 3), 3);
    starColor(starTemperature(random, flux), color)
      .multiplyScalar(flux)
      .toArray(colors, i * 3);
    sizes[i] = 4 + Math.min(Math.log2(1 + flux), 3) * 0.7;
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("aColor", new THREE.BufferAttribute(colors, 3));
  geometry.setAttribute("aSize", new THREE.BufferAttribute(sizes, 1));
  return geometry;
}

/** Mostly sun-like and cooler; the bright ones skew to hot blue stars and red giants. */
function starTemperature(random: () => number, flux: number): number {
  const pick = random();
  if (flux > 1.5) {
    if (pick < 0.45) return 9000 + random() * 16_000;
    if (pick < 0.75) return 3400 + random() * 1200;
  }
  if (pick < 0.15) return 3000 + random() * 1000;
  if (pick < 0.6) return 4000 + random() * 2000;
  if (pick < 0.85) return 6000 + random() * 2000;
  return 8000 + random() * 12_000;
}

/** Approximate blackbody colour (linear), brightest channel 1, a little desaturated: stars look mostly white. */
function starColor(kelvin: number, out: THREE.Color): THREE.Color {
  const t = kelvin / 100;
  const r = t <= 66 ? 255 : 329.7 * (t - 60) ** -0.1332;
  const g = t <= 66 ? 99.47 * Math.log(t) - 161.12 : 288.12 * (t - 60) ** -0.0755;
  const b = t >= 66 ? 255 : t <= 19 ? 0 : 138.52 * Math.log(t - 10) - 305.04;
  const c = (v: number) => THREE.MathUtils.clamp(v, 0, 255) / 255;
  out.setRGB(c(r), c(g), c(b), THREE.SRGBColorSpace);
  const max = Math.max(out.r, out.g, out.b);
  return out.multiplyScalar(1 / max).lerp(new THREE.Color(1, 1, 1), 0.2);
}

/** Standard normal, Box-Muller. */
function gaussian(random: () => number): number {
  return Math.sqrt(-2 * Math.log(1 - random())) * Math.cos(2 * Math.PI * random());
}
