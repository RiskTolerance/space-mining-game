import * as THREE from "three";
import { FullScreenQuad } from "three/addons/postprocessing/Pass.js";

import { mulberry32 } from "./noise";

/** Shared, generated textures: nothing here is downloaded. */
export interface RockTextures {
  /**
   * Tiling rock relief, sampled triplanar at two scales. RG: tangent-space
   * normal (xy), B: height, A: local cavity (0.5 is flush, higher is a pit).
   */
  detail: THREE.Texture;
  /**
   * Tiling 3D value noise, four independent fields. R: patches, veins, the
   * Milky Way and dust clumps. GBA: the warp on the dust's lookups.
   */
  noise: THREE.Data3DTexture;
}

export function createRockTextures(renderer: THREE.WebGLRenderer): RockTextures {
  return { detail: bakeDetail(renderer), noise: noiseVolume(64, 1337) };
}

const DETAIL_SIZE = 512;

const bakeFragment = /* glsl */ `
  uniform float uSize;
  uniform float uRelief;

  vec2 hash22(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
  }

  vec2 gradient(vec2 cell, float period) {
    float a = hash22(mod(cell, period)).x * 6.2831853;
    return vec2(cos(a), sin(a));
  }

  // Gradient noise that tiles every 'period' cells.
  float tiledNoise(vec2 p, float period) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    float a = dot(gradient(i, period), f);
    float b = dot(gradient(i + vec2(1.0, 0.0), period), f - vec2(1.0, 0.0));
    float c = dot(gradient(i + vec2(0.0, 1.0), period), f - vec2(0.0, 1.0));
    float d = dot(gradient(i + vec2(1.0, 1.0), period), f - vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
  }

  // Distance to the nearest of one jittered point per cell, tiling every 'period' cells.
  float tiledCells(vec2 p, float period) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    float d = 8.0;
    for (int y = -1; y <= 1; y++) {
      for (int x = -1; x <= 1; x++) {
        vec2 o = vec2(float(x), float(y));
        vec2 point = hash22(mod(i + o, period) + 17.0);
        d = min(d, length(o + point - f));
      }
    }
    return d;
  }

  float height(vec2 uv) {
    float h = 0.0;
    float amp = 0.5;
    float period = 4.0;
    for (int i = 0; i < 6; i++) {
      h += amp * tiledNoise(uv * period, period);
      amp *= 0.5;
      period *= 2.0;
    }
    // Hairline fractures along noise zero-crossings.
    float crack = abs(tiledNoise(uv * 5.0, 5.0) + 0.5 * tiledNoise(uv * 11.0, 11.0));
    h -= 0.16 * (1.0 - smoothstep(0.0, 0.03, crack));
    // Pits of a few sizes.
    h -= 0.14 * smoothstep(0.32, 0.0, tiledCells(uv * 9.0, 9.0));
    h -= 0.06 * smoothstep(0.34, 0.0, tiledCells(uv * 23.0, 23.0));
    // Grains.
    h += 0.04 * smoothstep(0.45, 0.1, tiledCells(uv * 61.0, 61.0));
    return h;
  }

  void main() {
    vec2 uv = gl_FragCoord.xy / uSize;
    float e = 1.0 / uSize;
    float h = height(uv);
    float dx = height(uv + vec2(e, 0.0)) - height(uv - vec2(e, 0.0));
    float dy = height(uv + vec2(0.0, e)) - height(uv - vec2(0.0, e));
    vec3 n = normalize(vec3(-dx * uRelief, -dy * uRelief, 2.0 * e));

    float around = 0.0;
    for (int i = 0; i < 8; i++) {
      float a = float(i) * 0.785398;
      around += height(uv + vec2(cos(a), sin(a)) * e * 6.0);
    }
    float cavity = clamp(0.5 + (around / 8.0 - h) * 4.0, 0.0, 1.0);

    gl_FragColor = vec4(n.xy * 0.5 + 0.5, clamp(h + 0.5, 0.0, 1.0), cavity);
  }
`;

/** Renders the tiling relief map once on the GPU. */
function bakeDetail(renderer: THREE.WebGLRenderer): THREE.Texture {
  const target = new THREE.WebGLRenderTarget(DETAIL_SIZE, DETAIL_SIZE, {
    wrapS: THREE.RepeatWrapping,
    wrapT: THREE.RepeatWrapping,
    minFilter: THREE.LinearMipmapLinearFilter,
    magFilter: THREE.LinearFilter,
    generateMipmaps: true,
    depthBuffer: false,
  });
  target.texture.anisotropy = Math.min(8, renderer.capabilities.getMaxAnisotropy());
  const material = new THREE.ShaderMaterial({
    vertexShader: /* glsl */ `void main() { gl_Position = vec4(position.xy, 0.0, 1.0); }`,
    fragmentShader: bakeFragment,
    uniforms: { uSize: { value: DETAIL_SIZE }, uRelief: { value: 0.035 } },
  });
  const quad = new FullScreenQuad(material);
  const previous = renderer.getRenderTarget();
  renderer.setRenderTarget(target);
  quad.render(renderer);
  renderer.setRenderTarget(previous);
  quad.dispose();
  material.dispose();
  return target.texture;
}

/**
 * Value noise in a tiling cube: four independent fields (RGBA), each three
 * octaves normalised to the full 0..255 range.
 */
function noiseVolume(size: number, seed: number): THREE.Data3DTexture {
  const data = new Uint8Array(size ** 3 * 4);
  for (let channel = 0; channel < 4; channel++) {
    const field = noiseField(size, seed + channel);
    let min = Infinity;
    let max = -Infinity;
    for (const v of field) {
      min = Math.min(min, v);
      max = Math.max(max, v);
    }
    for (let i = 0; i < field.length; i++)
      data[i * 4 + channel] = Math.round(((field[i]! - min) / (max - min)) * 255);
  }

  const texture = new THREE.Data3DTexture(data, size, size, size);
  texture.format = THREE.RGBAFormat;
  texture.type = THREE.UnsignedByteType;
  texture.minFilter = THREE.LinearFilter;
  texture.magFilter = THREE.LinearFilter;
  texture.wrapS = texture.wrapT = texture.wrapR = THREE.RepeatWrapping;
  texture.needsUpdate = true;
  return texture;
}

function noiseField(size: number, seed: number): Float32Array {
  const random = mulberry32(seed);
  const field = new Float32Array(size ** 3);
  for (const [cells, amp] of [
    [4, 0.55],
    [8, 0.3],
    [16, 0.15],
  ] as const) {
    const lattice = Float32Array.from({ length: cells ** 3 }, () => random());
    const at = (x: number, y: number, z: number) =>
      lattice[((z % cells) * cells + (y % cells)) * cells + (x % cells)]!;
    const step = cells / size;
    let i = 0;
    for (let z = 0; z < size; z++) {
      const fz = z * step;
      const z0 = Math.floor(fz);
      const tz = fade(fz - z0);
      for (let y = 0; y < size; y++) {
        const fy = y * step;
        const y0 = Math.floor(fy);
        const ty = fade(fy - y0);
        for (let x = 0; x < size; x++, i++) {
          const fx = x * step;
          const x0 = Math.floor(fx);
          const tx = fade(fx - x0);
          const a = lerp(at(x0, y0, z0), at(x0 + 1, y0, z0), tx);
          const b = lerp(at(x0, y0 + 1, z0), at(x0 + 1, y0 + 1, z0), tx);
          const c = lerp(at(x0, y0, z0 + 1), at(x0 + 1, y0, z0 + 1), tx);
          const d = lerp(at(x0, y0 + 1, z0 + 1), at(x0 + 1, y0 + 1, z0 + 1), tx);
          field[i]! += amp * lerp(lerp(a, b, ty), lerp(c, d, ty), tz);
        }
      }
    }
  }
  return field;
}

function fade(t: number): number {
  return t * t * t * (t * (t * 6 - 15) + 10);
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}
