import * as THREE from "three";

const vertex = /* glsl */ `
  attribute float aSize;
  attribute vec3 aColor;
  attribute float aAlpha;
  uniform float uScale;
  varying vec3 vColor;
  varying float vAlpha;
  void main() {
    vColor = aColor;
    vAlpha = aAlpha;
    vec4 viewPos = modelViewMatrix * vec4(position, 1.0);
    gl_PointSize = clamp(aSize * uScale / -viewPos.z, 1.0, 64.0);
    gl_Position = projectionMatrix * viewPos;
  }
`;

const fragment = /* glsl */ `
  varying vec3 vColor;
  varying float vAlpha;
  void main() {
    float a = smoothstep(0.5, 0.0, length(gl_PointCoord - 0.5)) * vAlpha;
    gl_FragColor = vec4(vColor * a, 1.0);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

export interface BurstOptions {
  count: number;
  color: THREE.ColorRepresentation;
  /** Metres per second. */
  speed: number;
  /** Seconds. */
  life: number;
  /** Metres. */
  size: number;
  /** Bias direction (unit); particles spray around it. Omit for all directions. */
  direction?: THREE.Vector3;
  /** 0 = tight jet along `direction`, 1 = hemisphere, 2 = full sphere. */
  spread?: number;
  /** Start points are scattered over a sphere this big. */
  radius?: number;
}

/**
 * One pool of additive point particles for sparks, ice vapour and debris.
 * Simulated on the CPU (a few thousand at most); positions are in world space.
 */
export class Particles {
  readonly points: THREE.Points;

  private readonly capacity: number;
  private readonly position: Float32Array;
  private readonly velocity: Float32Array;
  private readonly color: Float32Array;
  private readonly size: Float32Array;
  private readonly alpha: Float32Array;
  private readonly age: Float32Array;
  private readonly life: Float32Array;
  private next = 0;
  /** Slots written by `burst` since the last upload (inclusive), or lo > hi. */
  private spawnedLo = Infinity;
  private spawnedHi = -1;
  private readonly material: THREE.ShaderMaterial;

  constructor(capacity = 4000) {
    this.capacity = capacity;
    this.position = new Float32Array(capacity * 3);
    this.velocity = new Float32Array(capacity * 3);
    this.color = new Float32Array(capacity * 3);
    this.size = new Float32Array(capacity);
    this.alpha = new Float32Array(capacity);
    this.age = new Float32Array(capacity).fill(1);
    this.life = new Float32Array(capacity).fill(1);

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute(
      "position",
      new THREE.BufferAttribute(this.position, 3).setUsage(THREE.DynamicDrawUsage),
    );
    geometry.setAttribute(
      "aColor",
      new THREE.BufferAttribute(this.color, 3).setUsage(THREE.DynamicDrawUsage),
    );
    geometry.setAttribute(
      "aSize",
      new THREE.BufferAttribute(this.size, 1).setUsage(THREE.DynamicDrawUsage),
    );
    geometry.setAttribute(
      "aAlpha",
      new THREE.BufferAttribute(this.alpha, 1).setUsage(THREE.DynamicDrawUsage),
    );
    this.material = new THREE.ShaderMaterial({
      vertexShader: vertex,
      fragmentShader: fragment,
      uniforms: { uScale: { value: 600 } },
      blending: THREE.AdditiveBlending,
      transparent: true,
      depthWrite: false,
    });
    this.points = new THREE.Points(geometry, this.material);
    this.points.frustumCulled = false;
  }

  /** Point size is in metres; this converts to pixels for the current viewport. */
  setViewport(heightPx: number, fovDeg: number): void {
    this.material.uniforms.uScale!.value =
      heightPx / (2 * Math.tan(THREE.MathUtils.degToRad(fovDeg) / 2));
  }

  burst(at: THREE.Vector3, o: BurstOptions): void {
    const c = new THREE.Color(o.color);
    const dir = new THREE.Vector3();
    const spread = o.spread ?? 2;
    for (let n = 0; n < o.count; n++) {
      const i = this.next;
      this.next = (this.next + 1) % this.capacity;

      dir.randomDirection();
      if (o.direction) {
        if (spread < 1) dir.multiplyScalar(spread).add(o.direction).normalize();
        else if (spread < 2 && dir.dot(o.direction) < 0) dir.negate();
      }
      const speed = o.speed * (0.35 + Math.random() * 0.65);
      const r = (o.radius ?? 0) * Math.cbrt(Math.random());
      const jitter = new THREE.Vector3().randomDirection().multiplyScalar(r);
      this.position[i * 3] = at.x + jitter.x;
      this.position[i * 3 + 1] = at.y + jitter.y;
      this.position[i * 3 + 2] = at.z + jitter.z;
      this.velocity[i * 3] = dir.x * speed;
      this.velocity[i * 3 + 1] = dir.y * speed;
      this.velocity[i * 3 + 2] = dir.z * speed;
      const tint = 0.75 + Math.random() * 0.5;
      this.color[i * 3] = c.r * tint;
      this.color[i * 3 + 1] = c.g * tint;
      this.color[i * 3 + 2] = c.b * tint;
      this.size[i] = o.size * (0.5 + Math.random());
      this.age[i] = 0;
      this.life[i] = o.life * (0.5 + Math.random() * 0.8);
      this.spawnedLo = Math.min(this.spawnedLo, i);
      this.spawnedHi = Math.max(this.spawnedHi, i);
    }
  }

  /**
   * Moves live particles and uploads only the slots that changed: positions
   * and fade for the live ones (and those that just died), colour and size
   * for the newly spawned. With nothing alive, nothing is uploaded.
   */
  update(dt: number): void {
    let lo = Infinity;
    let hi = -1;
    for (let i = 0; i < this.capacity; i++) {
      if (this.age[i]! >= this.life[i]!) {
        if (this.alpha[i] !== 0) {
          this.alpha[i] = 0;
          lo = Math.min(lo, i);
          hi = Math.max(hi, i);
        }
        continue;
      }
      const age = (this.age[i]! += dt);
      const t = Math.min(age / this.life[i]!, 1);
      for (let k = 0; k < 3; k++) this.position[i * 3 + k]! += this.velocity[i * 3 + k]! * dt;
      this.alpha[i] = (1 - t) * (1 - t);
      lo = Math.min(lo, i);
      hi = Math.max(hi, i);
    }
    if (hi >= lo) {
      this.upload("position", 3, lo, hi);
      this.upload("aAlpha", 1, lo, hi);
    }
    if (this.spawnedHi >= this.spawnedLo) {
      this.upload("aColor", 3, this.spawnedLo, this.spawnedHi);
      this.upload("aSize", 1, this.spawnedLo, this.spawnedHi);
      this.spawnedLo = Infinity;
      this.spawnedHi = -1;
    }
  }

  /** Marks slots `lo..=hi` of an attribute for upload; the renderer clears the range after. */
  private upload(name: string, itemSize: number, lo: number, hi: number): void {
    const attribute = this.points.geometry.getAttribute(name) as THREE.BufferAttribute;
    attribute.addUpdateRange(lo * itemSize, (hi - lo + 1) * itemSize);
    attribute.needsUpdate = true;
  }
}
