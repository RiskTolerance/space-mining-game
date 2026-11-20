import * as THREE from "three";

import type { Resource } from "../net/protocol/Resource";
import type { RockTextures } from "./rock-textures";

/** "rubble" is distant scenery (instanced, no detail); "landmark" a rubble pile up close. */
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
 * rock were this many metres in radius. Using a constant (not the rock's
 * live scale) keeps the surface from swimming as a rock is mined down.
 */
const PATTERN_SCALE = 18;

const vertexPars = /* glsl */ `
  attribute float cavity;
  varying vec3 vRockPos;
  varying vec3 vRockNormal;
  varying float vRockCavity;
`;

const fragmentPars = /* glsl */ `
  uniform sampler2D uRockDetail;
  uniform highp sampler3D uRockNoise;
  uniform float uRockRelief;
  uniform vec3 uRockOffset;
  varying vec3 vRockPos;
  varying vec3 vRockNormal;
  varying float vRockCavity;
  #ifdef ROCK_DETAIL
    uniform mat3 normalMatrix;
  #endif

  struct RockSurface {
    vec3 albedo;
    float roughness;
    float metalness;
    vec3 normal; // object space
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
    vec3 detailNormal = n;

    #ifdef ROCK_DETAIL
      // Triplanar relief at two scales: ~7 m and ~1.6 m tiles.
      vec3 w = pow(abs(n), vec3(4.0));
      w /= w.x + w.y + w.z;
      const float MACRO = 1.0 / 7.0;
      const float MICRO = 1.0 / 1.6;
      vec4 ax = texture(uRockDetail, p.zy * MACRO);
      vec4 ay = texture(uRockDetail, p.xz * MACRO);
      vec4 az = texture(uRockDetail, p.xy * MACRO);
      vec4 bx = texture(uRockDetail, p.zy * MICRO + 0.31);
      vec4 by = texture(uRockDetail, p.xz * MICRO + 0.57);
      vec4 bz = texture(uRockDetail, p.xy * MICRO + 0.73);

      vec2 tx = ((ax.xy * 2.0 - 1.0) + (bx.xy * 2.0 - 1.0) * 0.7) * uRockRelief;
      vec2 ty = ((ay.xy * 2.0 - 1.0) + (by.xy * 2.0 - 1.0) * 0.7) * uRockRelief;
      vec2 tz = ((az.xy * 2.0 - 1.0) + (bz.xy * 2.0 - 1.0) * 0.7) * uRockRelief;
      #ifdef ROCK_LANDMARK
        // Landmarks are big enough to need a coarser relief too: ~38 m tiles.
        const float MEGA = 1.0 / 38.0;
        vec4 cx = texture(uRockDetail, p.zy * MEGA + 0.13);
        vec4 cy = texture(uRockDetail, p.xz * MEGA + 0.41);
        vec4 cz = texture(uRockDetail, p.xy * MEGA + 0.67);
        tx += (cx.xy * 2.0 - 1.0) * 1.2 * uRockRelief;
        ty += (cy.xy * 2.0 - 1.0) * 1.2 * uRockRelief;
        tz += (cz.xy * 2.0 - 1.0) * 1.2 * uRockRelief;
      #endif
      // Whiteout blend: swizzle each plane's tangent normal into object space.
      vec3 nx = vec3(tx + n.zy, n.x);
      vec3 ny = vec3(ty + n.xz, n.y);
      vec3 nz = vec3(tz + n.xy, n.z);
      detailNormal = normalize(nx.zyx * w.x + ny.xzy * w.y + nz.xyz * w.z);

      hMacro = dot(vec3(ax.z, ay.z, az.z), w);
      #ifdef ROCK_LANDMARK
        hMacro = mix(hMacro, dot(vec3(cx.z, cy.z, cz.z), w), 0.5);
      #endif
      hMicro = dot(vec3(bx.z, by.z, bz.z), w);
      pits = max(dot(vec3(ax.w, ay.w, az.w), w), dot(vec3(bx.w, by.w, bz.w), w));
      pits = clamp((pits - 0.5) * 2.0, 0.0, 1.0);
    #endif

    float h = clamp(hMacro + 0.6 * (hMicro - 0.5), 0.0, 1.0);
    float hollow = smoothstep(0.5, 0.85, cav);
    float edge = smoothstep(0.5, 0.2, cav);
    float occlusion = (1.0 - 0.65 * hollow) * (1.0 - 0.45 * pits);

    // Broad mottling (~80 m) and medium patches (~20 m).
    float broad = rockNoise(p * 0.012);
    float patches = rockNoise(p * 0.045 + 0.3);

    RockSurface s;
    s.normal = detailNormal;
    s.metalness = 0.0;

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
  const detail = kind !== "rubble";
  const material = new THREE.MeshStandardMaterial({ name: `rock-${kind}` });
  material.defines = { [DEFINE[kind]]: "", PATTERN_SCALE: patternScale.toFixed(1) };
  if (detail) material.defines.ROCK_DETAIL = "";

  const uniforms = {
    uRockDetail: { value: textures.detail },
    uRockNoise: { value: textures.noise },
    uRockRelief: { value: 1.0 },
    uRockOffset: { value: new THREE.Vector3() },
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
        "#include <begin_vertex>\nvRockPos = position * PATTERN_SCALE;\nvRockCavity = cavity;",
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
        detail
          ? "#include <normal_fragment_maps>\nnormal = normalize(normalMatrix * rock.normal);"
          : "#include <normal_fragment_maps>",
      );
  };
  material.userData.rockOffset = uniforms.uRockOffset.value;
  material.customProgramCacheKey = () => `rock-${kind}-${patternScale.toFixed(1)}`;
  return material;
}
