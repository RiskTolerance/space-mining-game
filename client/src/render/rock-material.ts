import * as THREE from "three";

import type { Resource } from "../net/protocol/Resource";
import type { RockTextures } from "./rock-textures";

/** "rubble" is instanced gravel and scenery (far relief only); "landmark" a rubble pile up close. */
export type RockKind = Resource | "rubble" | "landmark";

const DEFINE: Record<RockKind, string> = {
  ice: "ROCK_ICE",
  iron: "ROCK_IRON",
  platinum: "ROCK_PGM",
  rubble: "ROCK_RUBBLE",
  landmark: "ROCK_LANDMARK",
};

/**
 * Rock geometry is about 1 unit across; patterns are laid out as if every
 * rock were this many metres in radius.
 */
const PATTERN_SCALE = 18;

/** Scars a rock draws: the server keeps as many (`rocks::MAX_CUT_MARKS`). */
export const MAX_CUTS = 8;

/** A minable rock's scar uniforms (`material.userData.scars`), set by render/scars.ts. */
export interface ScarUniforms {
  /** Direction from the centre (object space) and angular radius in w. */
  uCuts: { value: THREE.Vector4[] };
  /** How hot each scar still is, 0–1. */
  uCutHeat: { value: number[] };
  uCutCount: { value: number };
}

const vertexPars = /* glsl */ `
  attribute float cavity;
  varying vec3 vRockPos;
  varying vec3 vRockNormal;
  varying float vRockCavity;
  varying mat3 vRockNormalMatrix;
`;

/**
 * Takes object-space normals to view space, instance transform included
 * (three's instancing does the same to vertex normals).
 */
const normalMatrixVertex = /* glsl */ `
  #ifdef USE_INSTANCING
    mat3 rockInstance = mat3(instanceMatrix);
    vRockNormalMatrix = normalMatrix * rockInstance * mat3(
      vec3(1.0 / dot(rockInstance[0], rockInstance[0]), 0.0, 0.0),
      vec3(0.0, 1.0 / dot(rockInstance[1], rockInstance[1]), 0.0),
      vec3(0.0, 0.0, 1.0 / dot(rockInstance[2], rockInstance[2])));
  #else
    vRockNormalMatrix = normalMatrix;
  #endif
`;

const fragmentPars = /* glsl */ `
  uniform sampler2D uRockDetail;
  uniform highp sampler3D uRockNoise;
  uniform float uRockRelief;
  uniform vec3 uRockOffset;
  varying vec3 vRockPos;
  varying vec3 vRockNormal;
  varying float vRockCavity;
  varying mat3 vRockNormalMatrix;
  #ifdef ROCK_CUTS
    // Scars where blocks came off (render/scars.ts): the direction from the
    // centre and the angular radius (w), and how hot each still is, 0–1.
    uniform vec4 uCuts[MAX_CUTS];
    uniform float uCutHeat[MAX_CUTS];
    uniform int uCutCount;
  #endif

  // Far relief: the detail texture at whatever scale keeps a tile about
  // FAR_TILE_PIXELS across on screen, so distant rocks stay rough instead of
  // shading like smooth pebbles. Never finer than FAR_MIN_TILE (pattern
  // metres): closer than that, the fixed layers have it covered.
  const float FAR_TILE_PIXELS = 96.0;
  const float FAR_MIN_TILE = 14.0;
  const float FAR_RELIEF = 2.0;

  // One triplanar sample at a tile size: returns the plane-weighted texel and
  // each plane's tangent normal. Explicit gradients keep mip selection right
  // inside branches and across jumps in tile size.
  vec4 rockTriplanar(vec3 p, vec3 dpdx, vec3 dpdy, vec3 w, float tile, vec2 ox, vec2 oy, vec2 oz,
                     out vec2 tx, out vec2 ty, out vec2 tz) {
    float s = 1.0 / tile;
    // A plane with no weight reads as flat ground.
    vec4 x = vec4(0.5);
    vec4 y = vec4(0.5);
    vec4 z = vec4(0.5);
    if (w.x > 0.0) x = textureGrad(uRockDetail, p.zy * s + ox, dpdx.zy * s, dpdy.zy * s);
    if (w.y > 0.0) y = textureGrad(uRockDetail, p.xz * s + oy, dpdx.xz * s, dpdy.xz * s);
    if (w.z > 0.0) z = textureGrad(uRockDetail, p.xy * s + oz, dpdx.xy * s, dpdy.xy * s);
    tx = x.xy * 2.0 - 1.0;
    ty = y.xy * 2.0 - 1.0;
    tz = z.xy * 2.0 - 1.0;
    return x * w.x + y * w.y + z * w.z;
  }

  struct RockSurface {
    vec3 albedo;
    float roughness;
    float metalness;
    vec3 normal; // object space
    vec3 glow; // emitted
  };

  float rockNoise(vec3 p) {
    return texture(uRockNoise, p).r;
  }

  RockSurface rockSurface() {
    vec3 p = vRockPos + uRockOffset;
    vec3 n = normalize(vRockNormal);
    float cav = vRockCavity;

    float hMacro = 0.5;
    float hMicro = 0.5;
    float pits = 0.0;
    // Triplanar weights. Planes under 3% get none (the rest renormalised, so
    // blends stay continuous) and their samples are skipped.
    vec3 w = pow(abs(n), vec3(4.0));
    w /= w.x + w.y + w.z;
    w = max(w - 0.03, 0.0);
    w /= w.x + w.y + w.z;
    vec2 tx = vec2(0.0);
    vec2 ty = vec2(0.0);
    vec2 tz = vec2(0.0);
    vec2 sx, sy, sz;

    // Pattern metres per pixel. Every layer samples with explicit gradients,
    // so a layer can be skipped where it has no weight.
    vec3 dpdx = dFdx(p);
    vec3 dpdy = dFdy(p);
    float footprint = max(max(length(dpdx), length(dpdy)), 1e-6);

    #ifdef ROCK_DETAIL
      // Triplanar relief at fixed scales, ~7 m and ~1.6 m tiles (and ~38 m on
      // landmarks), each fading out as its tile shrinks under 8 pixels.
      float macroFade = smoothstep(4.0, 8.0, 7.0 / footprint);
      if (macroFade > 0.0) {
        vec4 a = rockTriplanar(p, dpdx, dpdy, w, 7.0, vec2(0.0), vec2(0.0), vec2(0.0), sx, sy, sz);
        tx += sx * macroFade;
        ty += sy * macroFade;
        tz += sz * macroFade;
        hMacro = mix(0.5, a.z, macroFade);
        pits = macroFade * clamp((a.w - 0.5) * 2.0, 0.0, 1.0);
      }
      float microFade = smoothstep(4.0, 8.0, 1.6 / footprint);
      if (microFade > 0.0) {
        vec4 b = rockTriplanar(p, dpdx, dpdy, w, 1.6, vec2(0.31), vec2(0.57), vec2(0.73), sx, sy, sz);
        float k = 0.7 * microFade;
        tx += sx * k;
        ty += sy * k;
        tz += sz * k;
        hMicro = mix(0.5, b.z, microFade);
        pits = max(pits, microFade * clamp((b.w - 0.5) * 2.0, 0.0, 1.0));
      }
      #ifdef ROCK_LANDMARK
        float megaFade = smoothstep(4.0, 8.0, 38.0 / footprint);
        if (megaFade > 0.0) {
          vec4 c = rockTriplanar(p, dpdx, dpdy, w, 38.0, vec2(0.13), vec2(0.41), vec2(0.67), sx, sy, sz);
          float k = 1.2 * megaFade;
          tx += sx * k;
          ty += sy * k;
          tz += sz * k;
          hMacro = mix(hMacro, c.z, 0.5 * megaFade);
        }
      #endif
      tx *= uRockRelief;
      ty *= uRockRelief;
      tz *= uRockRelief;
    #endif

    // Far relief, blended between two power-of-two tile sizes as the
    // footprint changes, fading in as the fixed layers blur away.
    float level = log2(footprint * FAR_TILE_PIXELS / FAR_MIN_TILE);
    float farWeight = smoothstep(-1.0, 0.0, level);
    float hFar = 0.5;
    if (farWeight > 0.0) {
      float octave = floor(level);
      float blend = level - octave;
      float tile = FAR_MIN_TILE * exp2(octave);
      // Each tile size gets its own offset, so the scales don't line up.
      vec2 oa = fract(vec2(0.618, 0.382) * octave);
      vec2 ob = fract(vec2(0.618, 0.382) * (octave + 1.0));
      vec2 fbx, fby, fbz;
      vec4 fa = rockTriplanar(p, dpdx, dpdy, w, tile, oa, oa.yx, -oa, sx, sy, sz);
      vec4 fb = rockTriplanar(p, dpdx, dpdy, w, tile * 2.0, ob, ob.yx, -ob, fbx, fby, fbz);
      float farRelief = farWeight * FAR_RELIEF * uRockRelief;
      tx += mix(sx, fbx, blend) * farRelief;
      ty += mix(sy, fby, blend) * farRelief;
      tz += mix(sz, fbz, blend) * farRelief;
      vec4 farDetail = mix(fa, fb, blend);
      hFar = farDetail.z;
      pits = max(pits, farWeight * clamp((farDetail.w - 0.5) * 2.0, 0.0, 1.0));
    }

    // Whiteout blend: swizzle each plane's tangent normal into object space.
    vec3 nx = vec3(tx + n.zy, n.x);
    vec3 ny = vec3(ty + n.xz, n.y);
    vec3 nz = vec3(tz + n.xy, n.z);
    vec3 detailNormal = normalize(nx.zyx * w.x + ny.xzy * w.y + nz.xyz * w.z);

    float h = clamp(hMacro + 0.6 * (hMicro - 0.5) + 0.8 * farWeight * (hFar - 0.5), 0.0, 1.0);
    float hollow = smoothstep(0.5, 0.85, cav);
    float edge = smoothstep(0.5, 0.2, cav);
    float occlusion = (1.0 - 0.65 * hollow) * (1.0 - 0.45 * pits);

    // Broad mottling (~80 m) and medium patches (~20 m).
    float broad = rockNoise(p * 0.012);
    float patches = rockNoise(p * 0.045 + 0.3);

    RockSurface s;
    s.normal = detailNormal;
    s.metalness = 0.0;
    s.glow = vec3(0.0);

    #if defined(ROCK_ICE)
      vec3 base = vec3(0.062, 0.068, 0.076);
    #elif defined(ROCK_IRON)
      vec3 base = vec3(0.075, 0.066, 0.056);
    #elif defined(ROCK_PGM)
      vec3 base = vec3(0.044, 0.042, 0.046);
    #elif defined(ROCK_LANDMARK)
      vec3 base = vec3(0.056, 0.053, 0.05); // rubble piles are darker than solid rock
    #else
      vec3 base = vec3(0.07, 0.066, 0.062);
    #endif
    vec3 rock = base * (0.65 + 0.7 * broad) * (0.75 + 0.5 * h) * (1.0 + 0.5 * edge);
    #ifdef ROCK_LANDMARK
      // Regolith in broad lighter and darker tracts, hundreds of metres across.
      rock *= 0.6 + 0.8 * rockNoise(p * 0.0035 + 3.0);
    #endif
    s.albedo = rock;
    s.roughness = 0.92 - 0.08 * h;

    #if defined(ROCK_ICE)
      // Dirty crust broken open on fresh faces: bright, glossy ice.
      float ice = smoothstep(0.55, 0.66, patches + 0.3 * (hMicro - 0.5) + 0.2 * (h - 0.5) + 0.1 * edge - 0.12 * hollow);
      vec3 iceColor = mix(vec3(0.22, 0.28, 0.34) * (0.7 + 0.6 * hMicro), rock * 1.5, 0.25);
      s.albedo = mix(rock, iceColor, ice);
      s.roughness = mix(s.roughness, 0.34 + 0.2 * hMicro, ice);
    #elif defined(ROCK_IRON)
      // Nickel-iron showing through the regolith: metallic, scuffed.
      float metal = smoothstep(0.56, 0.64, patches + 0.35 * (hMicro - 0.5) + 0.1 * edge - 0.1 * hollow);
      s.albedo = mix(rock, vec3(0.3, 0.285, 0.265) * (0.7 + 0.6 * hMicro), metal);
      s.roughness = mix(s.roughness, 0.42 + 0.3 * hMicro, metal);
      s.metalness = 0.9 * metal;
    #elif defined(ROCK_PGM)
      // Thin bright veins where a noise field crosses its midpoint.
      float v = rockNoise(p * 0.028 + 7.1) - 0.5;
      float vein = 1.0 - smoothstep(0.006, 0.018, abs(v));
      s.albedo = mix(rock, vec3(0.78, 0.74, 0.86), vein);
      s.roughness = mix(s.roughness, 0.22, vein);
      s.metalness = vein;
    #endif

    #ifdef ROCK_CUTS
      // Where blocks came off: a fresh face, smoother and brighter than the
      // weathered crust round it, ringed by the glazed kerf, which glows
      // while it's hot. Compared by direction from the centre, since the
      // server's scar sits on a sphere and the rock isn't one.
      vec3 dir = normalize(vRockPos);
      float face = 0.0;
      float kerf = 0.0;
      float hot = 0.0;
      for (int i = 0; i < MAX_CUTS; i++) {
        if (i >= uCutCount) break;
        float reach = uCuts[i].w;
        float angle = acos(clamp(dot(dir, uCuts[i].xyz), -1.0, 1.0));
        float inside = 1.0 - smoothstep(0.8 * reach, reach, angle);
        float ring = 1.0 - smoothstep(0.0, 0.12 * reach, abs(angle - 0.93 * reach));
        face = max(face, inside);
        kerf = max(kerf, ring);
        hot = max(hot, max(ring, 0.35 * inside) * uCutHeat[i]);
      }
      if (face + kerf > 0.0) {
        s.normal = normalize(mix(s.normal, n, 0.55 * face));
        #if defined(ROCK_ICE)
          vec3 fresh = vec3(0.3, 0.37, 0.44) * (0.85 + 0.3 * hMicro);
          float freshRough = 0.28;
        #elif defined(ROCK_IRON)
          vec3 fresh = vec3(0.34, 0.32, 0.3) * (0.85 + 0.3 * hMicro);
          float freshRough = 0.38;
          s.metalness = mix(s.metalness, 0.95, face);
        #else
          vec3 fresh = rock * 1.6;
          float freshRough = 0.75;
        #endif
        s.albedo = mix(s.albedo, fresh, 0.85 * face);
        s.roughness = mix(s.roughness, freshRough, face);
        // The kerf melted and froze again: darker and glassy.
        s.albedo *= 1.0 - 0.55 * kerf;
        s.roughness = mix(s.roughness, 0.3, 0.6 * kerf);
        #ifndef ROCK_ICE
          // Ice sublimes long before it could glow; stone and metal glow.
          s.glow = vec3(1.0, 0.42, 0.12) * (2.5 * hot * hot);
        #endif
      }
    #endif

    s.albedo *= occlusion;
    return s;
  }
`;

/**
 * Gives one rock its own tone and pattern: brightness ±25%, a slight warm or
 * cool cast, and its patches and veins shifted, so rocks sharing a shape
 * (or a material) don't look stamped out. For instanced rocks, use
 * `rockTint` with per-instance colours instead.
 */
export function varyRock(material: THREE.MeshStandardMaterial, random: () => number): void {
  rockTint(random, material.color);
  (material.userData.rockOffset as THREE.Vector3).set(
    random() * 400,
    random() * 400,
    random() * 400,
  );
}

export function rockTint(random: () => number, out: THREE.Color): THREE.Color {
  const brightness = 0.75 + random() * 0.55;
  const warmth = (random() - 0.5) * 2;
  return out.setRGB(brightness * (1 + 0.07 * warmth), brightness, brightness * (1 - 0.07 * warmth));
}

/**
 * The asteroid surface: three.js's standard (PBR) material, with albedo,
 * roughness, metalness and a detail normal generated in the shader from
 * two small tiling textures. Dark regolith by default; each resource adds
 * its own exposures (ice, nickel-iron, platinum veins).
 */
export function rockMaterial(
  kind: RockKind,
  textures: RockTextures,
  /** Metres per unit of the geometry, for the surface patterns; see PATTERN_SCALE. */
  patternScale = PATTERN_SCALE,
): THREE.MeshStandardMaterial {
  const material = new THREE.MeshStandardMaterial({ name: `rock-${kind}` });
  material.defines = { [DEFINE[kind]]: "", PATTERN_SCALE: patternScale.toFixed(1) };
  // Rubble (gravel, the distant belt) is too small or too far for the fixed
  // layers to show; the far relief alone does.
  if (kind !== "rubble") material.defines.ROCK_DETAIL = "";
  // Minable rocks (and their blocks) can be scarred.
  const cuts = kind !== "rubble" && kind !== "landmark";
  if (cuts) Object.assign(material.defines, { ROCK_CUTS: "", MAX_CUTS: String(MAX_CUTS) });

  const scars: ScarUniforms = {
    uCuts: { value: Array.from({ length: MAX_CUTS }, () => new THREE.Vector4()) },
    uCutHeat: { value: Array.from({ length: MAX_CUTS }, () => 0) },
    uCutCount: { value: 0 },
  };
  const uniforms = {
    uRockDetail: { value: textures.detail },
    uRockNoise: { value: textures.noise },
    uRockRelief: { value: 1.0 },
    uRockOffset: { value: new THREE.Vector3() },
    ...(cuts ? scars : {}),
  };

  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>\n${vertexPars}`)
      .replace(
        "#include <beginnormal_vertex>",
        "#include <beginnormal_vertex>\nvRockNormal = objectNormal;",
      )
      .replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>\nvRockPos = position * PATTERN_SCALE;\nvRockCavity = cavity;\n${normalMatrixVertex}`,
      );
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>\n${fragmentPars}`)
      .replace(
        "#include <color_fragment>",
        // The material's colour (and any per-instance colour) tints the rock.
        "#include <color_fragment>\nRockSurface rock = rockSurface();\ndiffuseColor.rgb *= rock.albedo;",
      )
      .replace(
        "#include <roughnessmap_fragment>",
        "#include <roughnessmap_fragment>\nroughnessFactor = rock.roughness;",
      )
      .replace(
        "#include <metalnessmap_fragment>",
        "#include <metalnessmap_fragment>\nmetalnessFactor = rock.metalness;",
      )
      .replace(
        "#include <normal_fragment_maps>",
        "#include <normal_fragment_maps>\nnormal = normalize(vRockNormalMatrix * rock.normal);",
      )
      .replace(
        "#include <emissivemap_fragment>",
        "#include <emissivemap_fragment>\ntotalEmissiveRadiance += rock.glow;",
      );
  };
  material.userData.rockOffset = uniforms.uRockOffset.value;
  if (cuts) material.userData.scars = scars;
  material.customProgramCacheKey = () => `rock-${kind}-${patternScale.toFixed(1)}`;
  return material;
}
