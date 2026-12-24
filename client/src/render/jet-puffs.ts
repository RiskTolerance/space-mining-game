import * as THREE from "three";

import { JETS, type JetWorks } from "../game/jets";
import type { EntityFrame } from "../game/snapshots";
import type { EntityId } from "../net/protocol/EntityId";

/** Both tugs, every jet open. */
const MOST = 2 * JETS.length;
/** A wide-open jet's puff, m: how far it carries, and its radius at the outlet. */
const LENGTH = 4.5;
const RADIUS = 0.13;
/** How quickly a puff thins out once its valve shuts, 1/s. */
const THINNING = 7;
/** How quickly its last gas leaves the outlet behind, puff lengths a second. */
const DRIFT = 5;
/** Below this there is nothing to see. */
const GONE = 0.01;

const vertex = /* glsl */ `
  attribute vec2 aPuff; // how much gas, and how far its tail has left the outlet
  varying vec2 vPuff;
  varying float vAlong;
  varying float vFacing;
  void main() {
    vPuff = aPuff;
    vAlong = position.z;
    vec4 viewPos = modelViewMatrix * instanceMatrix * vec4(position, 1.0);
    // A puff is far longer than wide: undo that scale twice over for its normals.
    mat3 turn = mat3(instanceMatrix);
    vec3 scale2 = vec3(dot(turn[0], turn[0]), dot(turn[1], turn[1]), dot(turn[2], turn[2]));
    vec3 n = normalize(normalMatrix * turn * (normal / scale2));
    vFacing = clamp(abs(dot(n, normalize(-viewPos.xyz))), 0.0, 1.0);
    gl_Position = projectionMatrix * viewPos;
  }
`;

const fragment = /* glsl */ `
  uniform vec3 uColor;
  varying vec2 vPuff;
  varying float vAlong;
  varying float vFacing;
  void main() {
    float t = clamp(vAlong, 0.0, 1.0);
    // Gas thins as it spreads: dense at the outlet, nothing at the far end.
    float density = pow(1.0 - t, 2.0) * (0.22 + 0.78 * exp(-t * 6.0));
    density *= smoothstep(vPuff.y - 0.2, vPuff.y + 0.05, t);
    float body = pow(clamp(vFacing, 0.0, 1.0), 2.6);
    gl_FragColor = vec4(uColor * density * body * vPuff.x, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

/** One tug's puffs: what is left of each jet's gas. */
interface Puffs {
  gas: Float32Array;
  drift: Float32Array;
}

/**
 * The gas from both tugs' manoeuvring jets: short, faint and white, as cold
 * gas looks in sunlight. One instanced cone for each open jet, so all of
 * them are one draw call, and none when no jet fires.
 */
export class JetPuffs {
  /** Lives in the world group: instances are placed in world coordinates. */
  readonly mesh: THREE.InstancedMesh;

  private readonly tugs = new Map<EntityId, Puffs>();
  private readonly puff: THREE.InstancedBufferAttribute;
  /** Each jet's place and heading in the tug's frame: +Z along the gas. */
  private readonly outlets = JETS.map(({ at, exhaust }) =>
    new THREE.Matrix4().compose(
      new THREE.Vector3().fromArray(at),
      new THREE.Quaternion().setFromUnitVectors(
        new THREE.Vector3(0, 0, 1),
        new THREE.Vector3().fromArray(exhaust),
      ),
      new THREE.Vector3(1, 1, 1),
    ),
  );
  private readonly tug = new THREE.Matrix4();
  private readonly one = new THREE.Matrix4();
  private readonly size = new THREE.Vector3();

  constructor() {
    // Runs 1 m along +Z from the outlet, flaring quickly at first, as gas does in vacuum.
    const profile = Array.from({ length: 9 }, (_, i) => {
      const t = (i / 8) ** 1.5;
      return new THREE.Vector2(1 + 9 * t ** 0.65, t);
    });
    const geometry = new THREE.LatheGeometry(profile, 16).rotateX(Math.PI / 2);
    this.puff = new THREE.InstancedBufferAttribute(new Float32Array(MOST * 2), 2);
    this.puff.setUsage(THREE.DynamicDrawUsage);
    geometry.setAttribute("aPuff", this.puff);
    const material = new THREE.ShaderMaterial({
      vertexShader: vertex,
      fragmentShader: fragment,
      uniforms: { uColor: { value: new THREE.Color(0.2, 0.215, 0.24) } },
      blending: THREE.AdditiveBlending,
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
    });
    this.mesh = new THREE.InstancedMesh(geometry, material, MOST);
    this.mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    this.mesh.frustumCulled = false;
    this.mesh.visible = false;
  }

  /** Follows `jets` for every tug in `ships`, `dt` seconds on. */
  sync(ships: readonly EntityFrame[], jets: JetWorks, dt: number): void {
    for (const id of this.tugs.keys()) {
      if (!ships.some((ship) => ship.id === id)) this.tugs.delete(id);
    }
    let count = 0;
    for (const ship of ships) {
      let puffs = this.tugs.get(ship.id);
      if (!puffs) {
        puffs = { gas: new Float32Array(JETS.length), drift: new Float32Array(JETS.length) };
        this.tugs.set(ship.id, puffs);
      }
      const flow = jets.of(ship.id)?.gas;
      this.tug.compose(ship.position, ship.orientation, this.size.setScalar(1));
      for (let i = 0; i < JETS.length && count < MOST; i++) {
        const fresh = flow?.[i] ?? 0;
        const left = puffs.gas[i]! * Math.exp(-THINNING * dt);
        puffs.drift[i] = fresh >= left ? 0 : puffs.drift[i]! + DRIFT * dt;
        const gas = Math.max(fresh, left);
        puffs.gas[i] = gas < GONE ? 0 : gas;
        if (gas < GONE) continue;
        const width = RADIUS * (0.7 + 0.3 * gas);
        this.one.multiplyMatrices(this.tug, this.outlets[i]!);
        this.one.scale(this.size.set(width, width, LENGTH * (0.45 + 0.55 * gas)));
        this.mesh.setMatrixAt(count, this.one);
        this.puff.setXY(count, gas, puffs.drift[i]!);
        count++;
      }
    }
    this.mesh.visible = count > 0;
    this.mesh.count = count;
    if (count === 0) return;
    this.mesh.instanceMatrix.needsUpdate = true;
    this.puff.needsUpdate = true;
  }
}
