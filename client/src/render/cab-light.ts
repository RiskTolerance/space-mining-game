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
 * Light the screens and the cabin's lamps bounce off the crew, the seats and
 * the roof, lux. It reaches the panels' own faces, which no screen shines on.
 */
const BOUNCE = new THREE.Color(0xd9dde0).multiplyScalar(0.55);
/** How much of the bounce is left with the lamps down: what the screens alone make. */
const BOUNCE_DOWN = 0.35;
/** The cabin, round the middle of the two seats' eyes: the cab's light fades to nothing at `size`, m. */
const CABIN = { size: new THREE.Vector3(2.9, 2.1, 2.2), full: 0.72 };
/**
 * The reading lamp outboard of each seat's Camera screen, aimed at the crew's
 * lap. The lamps rake down the panels: hoods, keys and side faces turned to a
 * lamp are lit, and those turned away stay dark, so the panels show their depth.
 */
const LAMP = {
  color: new THREE.Color(0xffe2c4),
  /** Strength, cd. */
  candela: 4,
  /** From the middle of the Camera screen to the lamp, m: outboard, up and toward the crew. */
  from: new THREE.Vector3(0.496, 0.1, 0.03),
  /** Which way the lamp shines: inboard, up and toward the crew. */
  aim: new THREE.Vector3(0.28, -0.825, 0.491).normalize(),
  /** The cosines of the angles off its aim where the beam starts to fade, and ends. */
  full: 0.8,
  edge: 0.35,
};
/**
 * The lamps' light ends behind the row of panels, where a panel's own shadow
 * would fall: from `start` to `end` ahead of the Main screens' middle, m. The
 * gaps between the panels stay dark.
 */
const BEHIND = { start: 0.1, end: 0.18 };

const glsl = (n: number) => n.toFixed(4);
const COUNT = GROUPS.length;
const vec3 = (c: THREE.Color) => `vec3( ${c.toArray().map(glsl).join(", ")} )`;

const pars = /* glsl */ `
  uniform vec3 uScreenAt[ ${COUNT} ]; // view space, as is the way each group faces
  uniform vec4 uScreenFacing[ ${COUNT} ]; // w: lux at a metre
  uniform mat4 uCabinFromView; // 1 at the cabin's edges
  uniform float uCabinBounce;
  uniform vec3 uReaderAt[ 2 ]; // view space, as is the way each lamp shines
  uniform vec3 uReaderAim[ 2 ];
  uniform float uReaderCandela;
  uniform vec2 uReaderBehind; // cabin depths where the lamps' light starts to fade, and ends

  // The light of the cab's screens on a point facing along n, both in view space.
  vec3 screenSpill( vec3 at, vec3 n, float inside ) {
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
    return ${vec3(COLOR)} * lux + ${vec3(BOUNCE)} * ( uCabinBounce * inside );
  }
`;

/** Runs after three's own lights, with their variables: what's aft of the cabin skips it all. */
const light = /* glsl */ `
  {
    vec3 inCabin = ( uCabinFromView * vec4( geometryPosition, 1.0 ) ).xyz;
    vec3 out3 = abs( inCabin );
    float inside = 1.0 - smoothstep( ${glsl(CABIN.full)}, 1.0, max( out3.x, max( out3.y, out3.z ) ) );
    if ( inside > 0.0 ) {
      irradiance += screenSpill( geometryPosition, geometryNormal, inside );
      float open = uReaderCandela * inside * smoothstep( uReaderBehind.y, uReaderBehind.x, inCabin.z );
      if ( open > 0.0 ) {
        IncidentLight lamp;
        lamp.visible = true;
        #pragma unroll_loop_start
        for ( int i = 0; i < 2; i ++ ) {
          {
            vec3 to = uReaderAt[ i ] - geometryPosition;
            float d2 = dot( to, to );
            lamp.direction = to * inversesqrt( d2 );
            float beam = smoothstep( ${glsl(LAMP.edge)}, ${glsl(LAMP.full)}, - dot( lamp.direction, uReaderAim[ i ] ) );
            lamp.color = ${vec3(LAMP.color)} * ( open * beam / ( d2 + 0.05 ) );
            RE_Direct( lamp, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
          }
        }
        #pragma unroll_loop_end
      }
    }
  }
`;

/**
 * The cab's own light: what its live screens cast on the crew, the seats and
 * the controls, its two reading lamps, and what bounces round the cabin. The
 * light is a term in the cab's own materials rather than three.js lights: the
 * rows of screens are too wide for point lights, and nothing here casts a
 * shadow. Every place, angle and size comes from the model's screens. The
 * glass and the tug's outside are not given the light (`Cockpit.dress`), so
 * the view outside stays as dark as it is.
 */
export class CabLight {
  /** How far up the lamps are, 0 to 1. */
  lamps = 1;

  private readonly at = GROUPS.map(() => new THREE.Vector3());
  private readonly facing = GROUPS.map(() => new THREE.Vector4());
  private readonly cabin = new THREE.Matrix4();
  private readonly uniforms: Record<string, THREE.IUniform> = {
    uScreenAt: { value: GROUPS.map(() => new THREE.Vector3()) },
    uScreenFacing: { value: GROUPS.map(() => new THREE.Vector4()) },
    uCabinFromView: { value: new THREE.Matrix4() },
    uCabinBounce: { value: 0 },
    uReaderAt: { value: [new THREE.Vector3(), new THREE.Vector3()] },
    uReaderAim: { value: [new THREE.Vector3(), new THREE.Vector3()] },
    uReaderCandela: { value: 0 },
    uReaderBehind: { value: new THREE.Vector2(-1, -1) },
  };
  /** The pilot's and the cutter's reading lamps; none until a model with Camera screens loads. */
  private readonly readers: { at: THREE.Vector3; aim: THREE.Vector3 }[] = [];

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
      .multiply(new THREE.Matrix4().makeTranslation(middle.clone().negate()));
    this.setLamps(parts, eyes, middle);
  }

  private setLamps(
    parts: CabParts,
    eyes: Record<Seat, THREE.Vector3>,
    middle: THREE.Vector3,
  ): void {
    this.readers.length = 0;
    const centre = (screen: string, seat: Seat) => {
      const meshes = parts.get(screen);
      return meshes && screenPlane(meshes, eyes[seat])?.center;
    };
    const main = centre("Screen · Pilot · Main", "pilot");
    const cameras = [
      centre("Screen · Pilot · Camera", "pilot"),
      centre("Screen · Cutter · Camera", "cutter"),
    ];
    for (const camera of cameras) {
      if (!main || !camera) continue;
      const outboard = Math.sign(camera.x - middle.x);
      const [{ from, aim }, side] = [LAMP, new THREE.Vector3(outboard, 1, 1)];
      this.readers.push({
        at: from.clone().multiply(side).add(camera),
        aim: aim.clone().multiply(side.setX(-outboard)),
      });
    }
    if (!main || this.readers.length < 2) return void (this.readers.length = 0);
    const depth = (ahead: number) => (main.z - ahead - middle.z) / CABIN.size.z;
    (this.uniforms.uReaderBehind!.value as THREE.Vector2).set(
      depth(BEHIND.start),
      depth(BEHIND.end),
    );
  }

  /** Has `material` take the cab's light, on top of its other changes to three's shader. */
  lightMaterial(material: THREE.MeshStandardMaterial): void {
    if (material.transparent) return;
    const before = material.onBeforeCompile.bind(material);
    const key = material.customProgramCacheKey();
    material.onBeforeCompile = (shader, renderer) => {
      before(shader, renderer);
      Object.assign(shader.uniforms, this.uniforms);
      shader.fragmentShader = shader.fragmentShader
        .replace("void main() {", `${pars}\nvoid main() {`)
        .replace("#include <lights_fragment_end>", `${light}\n#include <lights_fragment_end>`);
    };
    material.customProgramCacheKey = () => `${key}+cab-light`;
  }

  /** Places the screens and the lamps for this frame's `camera`, which is in the tug's frame. */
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
    this.uniforms.uCabinBounce!.value = THREE.MathUtils.lerp(BOUNCE_DOWN, 1, this.lamps);
    this.uniforms.uReaderCandela!.value = this.readers.length > 0 ? LAMP.candela * this.lamps : 0;
    this.readers.forEach((lamp, i) => {
      (this.uniforms.uReaderAt!.value as THREE.Vector3[])
        [i]!.copy(lamp.at)
        .applyMatrix4(camera.matrixWorldInverse);
      (this.uniforms.uReaderAim!.value as THREE.Vector3[])
        [i]!.copy(lamp.aim)
        .transformDirection(camera.matrixWorldInverse);
    });
  }
}

const _way = new THREE.Vector3();
