import * as THREE from "three";

import type { EntityFrame } from "../game/snapshots";
import type { Rules } from "../net/protocol/Rules";
import { glowSprite, type GlowMaterial, plumeGeometry, plumeMaterial, shellMaterial } from "./glow";
import type { Model } from "./models";

const PLUME_RADIUS = 16; // m at the nozzle
const PLUME_LENGTH = 900; // m at throttle 1
const DOCK_COLOR = 0x5cffc8;

interface Beacon {
  sprite: THREE.Sprite;
  period: number;
  phase: number;
  /** Fraction of the period the light is on. */
  duty: number;
}

/**
 * EEV Meridian: hull, running lights, the drive plume for departure, and the
 * delivery zone under the ventral flight deck's bay.
 */
export class MothershipRenderer {
  /** Takes the mothership entity's position and orientation. */
  readonly root = new THREE.Group();

  private body: THREE.Object3D;
  private readonly plume: THREE.Mesh;
  private readonly plumeMaterial = plumeMaterial();
  private readonly nozzleGlow = glowSprite(0xb8d4ff, 0.7);
  private readonly dock = new THREE.Group();
  private readonly dockShell: THREE.Mesh;
  private readonly dockShellMaterial: GlowMaterial;
  private readonly dockRing: THREE.Mesh;
  private readonly dockRingMaterial: THREE.MeshBasicMaterial;
  private readonly beacons: Beacon[] = [];
  private readonly beaconGroup = new THREE.Group();

  constructor() {
    this.plume = new THREE.Mesh(plumeGeometry, this.plumeMaterial);
    this.plume.frustumCulled = false;

    this.dockShellMaterial = shellMaterial(DOCK_COLOR);
    this.dockShell = new THREE.Mesh(new THREE.SphereGeometry(1, 32, 24), this.dockShellMaterial);
    this.dockRingMaterial = new THREE.MeshBasicMaterial({
      color: DOCK_COLOR,
      transparent: true,
      opacity: 0.6,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    this.dockRing = new THREE.Mesh(new THREE.TorusGeometry(1, 0.012, 6, 96), this.dockRingMaterial);
    this.dock.add(this.dockShell, this.dockRing);

    // Nothing to draw until the model loads but the lights and the zone.
    this.body = new THREE.Group();
    this.root.add(this.body, this.plume, this.nozzleGlow, this.dock, this.beaconGroup);
  }

  setModel(model: Model): void {
    this.applyModel(model);
  }

  setRules(rules: Rules): void {
    this.dock.position.fromArray(rules.dockOffset);
    this.dock.scale.setScalar(rules.dockRange);
    // The ring faces out from the hull's long axis, the way tugs come in.
    const out = new THREE.Vector3(this.dock.position.x, this.dock.position.y, 0).normalize();
    this.dockRing.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), out);
  }

  /** Delivery zone centre in the mothership's frame. */
  get dockOffset(): THREE.Vector3 {
    return this.dock.position;
  }

  /**
   * `dockEmphasis` (0..1) brightens the delivery zone: the player is
   * hauling cargo or the crew has been recalled. `cameraWorld` fades the zone
   * out as the camera enters it, so it marks the spot without fogging the view.
   */
  sync(
    entity: EntityFrame | undefined,
    time: number,
    dockEmphasis: number,
    cameraWorld: THREE.Vector3,
  ): void {
    this.root.visible = entity !== undefined;
    if (!entity) return;
    this.root.position.copy(entity.position);
    this.root.quaternion.copy(entity.orientation);

    const throttle = entity.throttle;
    this.plume.visible = this.nozzleGlow.visible = throttle > 0.01;
    if (this.plume.visible) {
      // Ignition: a short bright stub first, then the full lance.
      const len = PLUME_LENGTH * Math.min(throttle, 2) ** 1.5;
      const width = PLUME_RADIUS * (0.75 + 0.2 * Math.min(throttle, 2));
      this.plume.scale.set(width, width, Math.max(len, 30));
      this.plumeMaterial.uniforms.uIntensity.value = 0.5 + 0.7 * Math.min(throttle, 2);
      this.plumeMaterial.uniforms.uTime.value = time;
      this.nozzleGlow.scale.setScalar(35 + 35 * Math.min(throttle, 2));
    }

    const pulse = 0.5 + 0.5 * Math.sin(time * 2.4);
    const range = this.dock.scale.x;
    const dockWorld = this.dock.position
      .clone()
      .applyQuaternion(entity.orientation)
      .add(entity.position);
    const fade = THREE.MathUtils.smoothstep(
      dockWorld.distanceTo(cameraWorld),
      range * 0.9,
      range * 2,
    );
    this.dockShellMaterial.uniforms.uIntensity.value =
      fade * (0.25 + dockEmphasis * (0.5 + 0.35 * pulse));
    this.dockRingMaterial.opacity = fade * (0.2 + dockEmphasis * 0.5);
    this.dock.visible = throttle < 0.01 && fade > 0.001;

    for (const b of this.beacons) {
      const t = ((time + b.phase) % b.period) / b.period;
      b.sprite.visible = t < b.duty;
    }
  }

  private applyModel(model: Model): void {
    this.root.remove(this.body);
    this.body = model.scene.clone();
    this.root.add(this.body);

    const drive = model.anchors.get("Drive") ?? new THREE.Vector3(0, 0, 200);
    this.plume.position.copy(drive);
    this.nozzleGlow.position.copy(drive);

    // Running lights at the extremities of the hull.
    const box = new THREE.Box3().setFromObject(model.scene);
    this.beaconGroup.clear();
    this.beacons.length = 0;
    const addBeacon = (
      pos: THREE.Vector3,
      color: number,
      size: number,
      period: number,
      phase: number,
      duty: number,
    ) => {
      const sprite = glowSprite(color);
      sprite.position.copy(pos);
      sprite.scale.setScalar(size);
      this.beaconGroup.add(sprite);
      this.beacons.push({ sprite, period, phase, duty });
    };
    const mid = box.getCenter(new THREE.Vector3());
    addBeacon(new THREE.Vector3(mid.x, mid.y, box.min.z), 0xffffff, 14, 1.6, 0, 0.08);
    addBeacon(new THREE.Vector3(box.min.x, mid.y, mid.z), 0xff3b30, 10, 2, 0.2, 0.5);
    addBeacon(new THREE.Vector3(box.max.x, mid.y, mid.z), 0x30ff6a, 10, 2, 0.2, 0.5);
    addBeacon(new THREE.Vector3(mid.x, box.max.y, mid.z * 0.5), 0xffb030, 9, 1.1, 0.5, 0.15);
    addBeacon(new THREE.Vector3(mid.x, box.min.y, mid.z * 0.5), 0xffb030, 9, 1.1, 0.0, 0.15);
  }
}
