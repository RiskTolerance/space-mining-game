import * as THREE from "three";

/**
 * The light on the drones that isn't the sun's: a soft wash each drone throws
 * over its own hull, as an airliner lights its tail, and the strips in the wall
 * of the Meridian's drone cells. Without the two, a drone in the shade of the
 * Meridian or of a rock is a black shape with lamps on it.
 *
 * three.js lights would cost every lit material in the scene, so both are a
 * term in the drones' own materials (as the bay's lamps are, bay-lights.ts).
 * The shader works in the drone's frame, where neither light moves.
 */

/** Where the wash comes from, in the drone's frame, m: over the bag's handles and ahead of the cowl. */
const WASH = [new THREE.Vector3(0, 6.2, 5), new THREE.Vector3(0, 5.4, -5.5)];
/** Lux at the lamp, on three's scale, where the sun is 3.5 lux. */
const WASH_COLOR = new THREE.Color(1, 0.9, 0.74).multiplyScalar(1.05);
/** The wash has halved this far from its lamp, m. */
const WASH_HALVED = 6;
/** Share of the wash that reaches a face turned away from both lamps, off the hull around it. */
const WASH_ROUND = 0.16;

/**
 * The two strips in a cell's back wall, in the frame of the drone that lies in
 * the cell, m: they run fore and aft under the drone's belly, one a side.
 * (`Cold lights` in meridian.glb: 0.44 m inboard, 2.35 m either way, 8.3 m long.)
 */
const STRIPS = { x: 2.35, y: -3.94, half: 4.15 };
const STRIP_COLOR = new THREE.Color(0.64, 0.91, 0.9).multiplyScalar(2.4);

const glsl = (n: number) => n.toFixed(4);
const vec3 = (v: THREE.Vector3 | THREE.Color) => `vec3( ${v.toArray().map(glsl).join(", ")} )`;

const vertexPars = /* glsl */ `
  attribute vec4 aDroneAt; // where the drone is, and how much of its cell's light it gets
  attribute vec4 aDroneTurn;
  varying vec4 vDroneAt;
  varying vec3 vDroneNormal;
  // v turned back by the quaternion q.
  vec3 turnedBack( vec4 q, vec3 v ) {
    vec3 t = 2.0 * cross( v, q.xyz );
    return v + q.w * t + cross( t, q.xyz );
  }
`;
const vertex = /* glsl */ `
  vec3 fromDrone = ( instanceMatrix * vec4( transformed, 1.0 ) ).xyz - aDroneAt.xyz;
  vDroneAt = vec4( turnedBack( aDroneTurn, fromDrone ), aDroneAt.w );
  vDroneNormal = turnedBack( aDroneTurn, mat3( instanceMatrix ) * objectNormal );
`;
const fragmentPars = /* glsl */ `
  varying vec4 vDroneAt;
  varying vec3 vDroneNormal;
  vec3 droneWash( vec3 lamp, vec3 n ) {
    vec3 to = lamp - vDroneAt.xyz;
    float d2 = dot( to, to );
    float facing = max( dot( n, to ) * inversesqrt( d2 ), 0.0 );
    return ${vec3(WASH_COLOR)} * ( facing / ( 1.0 + d2 / ${glsl(WASH_HALVED ** 2)} ) );
  }
  // Light from the nearest point of the strip on the drone's side \`side\` (-1 or 1).
  vec3 cellStrip( float side, vec3 n ) {
    vec3 on = vec3( side * ${glsl(STRIPS.x)}, ${glsl(STRIPS.y)}, clamp( vDroneAt.z, ${glsl(-STRIPS.half)}, ${glsl(STRIPS.half)} ) );
    vec3 to = on - vDroneAt.xyz;
    float d2 = dot( to, to );
    return ${vec3(STRIP_COLOR)} * ( ( 0.12 + 0.88 * max( dot( n, to ) * inversesqrt( d2 ), 0.0 ) ) / ( 1.0 + 0.25 * d2 ) );
  }
`;
const fragment = /* glsl */ `
  {
    vec3 n = normalize( vDroneNormal );
    vec3 lamps = ${WASH.map((at) => `droneWash( ${vec3(at)}, n )`).join(" + ")} + ${vec3(WASH_COLOR)} * ${glsl(WASH_ROUND)};
    if ( vDroneAt.w > 0.0 ) lamps += vDroneAt.w * ( cellStrip( -1.0, n ) + cellStrip( 1.0, n ) );
    // Matt light only: a lamp this near has no highlight worth its cost.
    reflectedLight.directDiffuse += lamps * BRDF_Lambert( material.diffuseContribution );
  }
`;

/**
 * Has `material` take the drones' lamps, on top of its other changes to
 * three's shader. Its meshes must be instanced and carry `DroneLampPlaces`.
 */
export function lightDrone(material: THREE.MeshStandardMaterial): void {
  const before = material.onBeforeCompile.bind(material);
  const key = material.customProgramCacheKey();
  material.onBeforeCompile = (shader, renderer) => {
    before(shader, renderer);
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>\n${vertexPars}`)
      .replace("#include <project_vertex>", `#include <project_vertex>\n${vertex}`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>\n${fragmentPars}`)
      .replace("#include <lights_fragment_end>", `#include <lights_fragment_end>\n${fragment}`);
  };
  material.customProgramCacheKey = () => `${key}+drone`;
}

/**
 * Tells the shader which drone each instance is part of, so the drone's lamps
 * light it. Meshes drawn for the same drones in the same order share one.
 */
export class DroneLampPlaces {
  private readonly at: THREE.InstancedBufferAttribute;
  private readonly turn: THREE.InstancedBufferAttribute;

  constructor(most: number) {
    const attribute = () =>
      new THREE.InstancedBufferAttribute(new Float32Array(most * 4), 4).setUsage(
        THREE.DynamicDrawUsage,
      );
    this.at = attribute() as THREE.InstancedBufferAttribute;
    this.turn = attribute() as THREE.InstancedBufferAttribute;
  }

  /** Has the instances of `geometry` read their drones from here. */
  join(geometry: THREE.BufferGeometry): void {
    geometry.setAttribute("aDroneAt", this.at);
    geometry.setAttribute("aDroneTurn", this.turn);
  }

  /** Instance `i` belongs to the drone at `position`, which gets `berthed` (0–1) of a cell's light. */
  set(i: number, position: THREE.Vector3, turn: THREE.Quaternion, berthed: number): void {
    this.at.setXYZW(i, position.x, position.y, position.z, berthed);
    this.turn.setXYZW(i, turn.x, turn.y, turn.z, turn.w);
  }

  /** Sends what has been set. */
  update(): void {
    this.at.needsUpdate = this.turn.needsUpdate = true;
  }
}
