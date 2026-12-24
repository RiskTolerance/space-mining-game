import * as THREE from "three";

import type { Seat } from "../net/protocol/Seat";
import type { CabParts } from "./cab-parts";
import { screenPlane } from "./screen-plane";

/**
 * The screens that light the cab together, one group to a soft lamp: `screens`
 * picks a group's faces by name, and `glow` is how bright they are on average
 * against a white one. Camera pictures are brighter than pages of numbers.
 */
const GROUPS: readonly { seat: Seat; screens: RegExp; glow: number }[] = (
  ["pilot", "cutter"] as const
).flatMap((seat) => {
  const side = seat === "pilot" ? "Pilot" : "Cutter";
  return [
    { seat, screens: new RegExp(`^Screen · ${side} · (Main|Left|Right)$`), glow: 1 },
    { seat, screens: new RegExp(`^Screen · ${side} · (Camera|Lights)$`), glow: 1.2 },
    {
      seat,
      screens: new RegExp(`^Screen · ${side} · (?!Main|Left|Right|Camera|Lights)`),
      glow: 1,
    },
  ];
});
/** A cool white, with the numbers' green and orange lost in it. */
const COLOR = new THREE.Color(0xc4dce6);
/** Lux a metre in front of a square metre of screen: what an eye used to the dark makes of it. */
const STRENGTH = 5;
/** Nothing further from a screen than this gets its light, m. */
const RANGE = 3.2;
/**
 * Light the screens and the cabin's lamp bounce off the crew, the seats and
 * the roof, lux. It reaches the panels' own faces, which no screen shines on.
 */
const BOUNCE = new THREE.Color(0xd9dde0).multiplyScalar(0.55);
/** The cabin, round the middle of the two seats' eyes: the bounce fades to nothing at `size`, m. */
const CABIN = { size: new THREE.Vector3(2.9, 2.1, 2.2), full: 0.72 };

const glsl = (n: number) => n.toFixed(4);
const COUNT = GROUPS.length;

const pars = /* glsl */ `
  uniform vec3 uScreenAt[ ${COUNT} ]; // view space, as is the way each group faces
  uniform vec4 uScreenFacing[ ${COUNT} ]; // w: lux at a metre
  uniform mat4 uCabinFromView;
  uniform float uCabinBounce;

  // The light of the cab's screens on a point facing along n, both in view space.
  vec3 screenSpill( vec3 at, vec3 n ) {
    float lux = 0.0;
    #pragma unroll_loop_start
    for ( int i = 0; i < ${COUNT}; i ++ ) {
      {
        vec3 to = uScreenAt[ i ] - at;
        float d2 = dot( to, to );
        vec3 l = to * inversesqrt( d2 );
        // Wide sources wrap round what they light, and stay soft up close.
        float facing = saturate( - dot( l, uScreenFacing[ i ].xyz ) );
        float turned = saturate( ( dot( l, n ) + 0.25 ) / 1.25 );
        lux += uScreenFacing[ i ].w * facing * turned * saturate( 1.0 - d2 / ${glsl(RANGE ** 2)} ) / ( d2 + 0.35 );
      }
    }
    #pragma unroll_loop_end
    vec3 out3 = abs( ( uCabinFromView * vec4( at, 1.0 ) ).xyz );
    float inside = 1.0 - smoothstep( ${glsl(CABIN.full)}, 1.0, max( out3.x, max( out3.y, out3.z ) ) );
    return ${`vec3( ${COLOR.toArray().map(glsl).join(", ")} )`} * lux
      + ${`vec3( ${BOUNCE.toArray().map(glsl).join(", ")} )`} * ( uCabinBounce * inside );
  }
`;

/**
 * The light the cab's live screens cast on the crew, the seats and the
 * controls, and what bounces round the cabin. It's a term in the cab's own
 * materials rather than three.js lights: the rows of screens are too wide for
 * point lights, and nothing here casts a shadow. Every group's place, angle
 * and size come from the model's faces. The glass takes none of it, so the
 * view outside stays as dark as it is.
 */
export class ScreenSpill {
  /** How much of the bounce there is, 0 to 1: the cabin's lamp makes most of it. */
  bounce = 1;

  private readonly at = GROUPS.map(() => new THREE.Vector3());
  private readonly facing = GROUPS.map(() => new THREE.Vector4());
  private readonly cabin = new THREE.Matrix4();
  private readonly uniforms: Record<string, THREE.IUniform> = {
    uScreenAt: { value: GROUPS.map(() => new THREE.Vector3()) },
    uScreenFacing: { value: GROUPS.map(() => new THREE.Vector4()) },
    uCabinFromView: { value: new THREE.Matrix4() },
    uCabinBounce: { value: 0 },
  };

  /** Measures the screens among `parts`, as each seat's eye sees its own. */
  setModel(parts: CabParts, eyes: Record<Seat, THREE.Vector3>): void {
    GROUPS.forEach(({ seat, screens, glow }, i) => {
      const [at, facing] = [this.at[i]!.set(0, 0, 0), new THREE.Vector3()];
      let area = 0;
      for (const [name, meshes] of parts.all) {
        const plane = screens.test(name) ? screenPlane(meshes, eyes[seat]) : null;
        if (!plane) continue;
        const size = plane.width * plane.height;
        at.addScaledVector(plane.center, size);
        facing.addScaledVector(plane.normal, size);
        area += size;
      }
      if (area > 0) at.divideScalar(area);
      facing.normalize();
      this.facing[i]!.set(facing.x, facing.y, facing.z, area * glow * STRENGTH);
    });
    const middle = eyes.pilot.clone().add(eyes.cutter).multiplyScalar(0.5);
    const { size } = CABIN;
    this.cabin
      .makeScale(1 / size.x, 1 / size.y, 1 / size.z)
      .multiply(new THREE.Matrix4().makeTranslation(middle.negate()));
  }

  /** Has `material` take the screens' light, on top of its other changes to three's shader. */
  lightMaterial(material: THREE.MeshStandardMaterial): void {
    if (material.transparent) return;
    const before = material.onBeforeCompile.bind(material);
    const key = material.customProgramCacheKey();
    material.onBeforeCompile = (shader, renderer) => {
      before(shader, renderer);
      Object.assign(shader.uniforms, this.uniforms);
      shader.fragmentShader = shader.fragmentShader
        .replace("void main() {", `${pars}\nvoid main() {`)
        .replace(
          "#include <lights_fragment_end>",
          `irradiance += screenSpill( geometryPosition, geometryNormal );\n#include <lights_fragment_end>`,
        );
    };
    material.customProgramCacheKey = () => `${key}+spill`;
  }

  /** Places the screens for this frame's `camera`, which is in the tug's frame. */
  sync(camera: THREE.Camera): void {
    const at = this.uniforms.uScreenAt!.value as THREE.Vector3[];
    const facing = this.uniforms.uScreenFacing!.value as THREE.Vector4[];
    this.at.forEach((p, i) => {
      at[i]!.copy(p).applyMatrix4(camera.matrixWorldInverse);
      // A direction in a Vector4 whose w is the strength, which must stay put.
      const { x, y, z, w } = this.facing[i]!;
      _way.set(x, y, z).transformDirection(camera.matrixWorldInverse);
      facing[i]!.set(_way.x, _way.y, _way.z, w);
    });
    (this.uniforms.uCabinFromView!.value as THREE.Matrix4).multiplyMatrices(
      this.cabin,
      camera.matrixWorld,
    );
    this.uniforms.uCabinBounce!.value = this.bounce;
  }
}

const _way = new THREE.Vector3();
