import * as THREE from "three";

import { RESOURCE_INFO } from "../game/resources";
import type { EntityFrame } from "../game/snapshots";
import type { EntityId } from "../net/protocol/EntityId";
import type { Resource } from "../net/protocol/Resource";
import type { ShipState } from "../net/protocol/ShipState";
import {
  beamGeometry,
  beamMaterial,
  glowSprite,
  type GlowMaterial,
  plumeGeometry,
  plumeMaterial,
} from "./glow";
import { driveAnchors, type Model, showTugNumber } from "./models";
import type { Particles } from "./particles";

const PLUME_RADIUS = 0.9; // m at the nozzle
const PLUME_LENGTH = 20; // m at throttle 1
const BEAM_RADIUS = 0.35; // m
/** Sparks per second at the cutting point. */
const SPARK_RATE = 70;

export interface RockLookup {
  (id: EntityId):
    | {
        position: THREE.Vector3;
        radius: number;
        resource: Resource;
        /** Where a line from `from` toward the centre meets the rock's surface. */
        surface?(from: THREE.Vector3): THREE.Vector3 | undefined;
      }
    | undefined;
}

interface ShipVisual {
  /** Takes the entity's position and orientation. */
  readonly root: THREE.Group;
  /** The hull, hidden for the tug the local player sits in (the cockpit draws that). */
  body: THREE.Object3D;
  /** One plume and glow per nozzle; the plumes share a material. */
  plumes: THREE.Mesh[];
  nozzleGlows: THREE.Sprite[];
  readonly plumeMaterial: GlowMaterial;
  /** Mining beam, in world space (it spans ship to rock). */
  readonly beam: THREE.Mesh;
  readonly beamMaterial: GlowMaterial;
  readonly impactGlow: THREE.Sprite;
  laser: THREE.Vector3;
  /** The tug whose hull number shows; -1 before the first sync. */
  tug: number;
  sparkDebt: number;
}

/**
 * Draws the crew's tugs: the hull with its number, a drive plume per nozzle
 * scaled by throttle, and the mining beam with sparks where it cuts. The
 * local player's own tug keeps its plumes and beam but not its hull: the
 * cockpit draws that.
 */
export class ShipRenderer {
  readonly group = new THREE.Group();

  private readonly visuals = new Map<EntityId, ShipVisual>();
  /** Null until the tug model loads: the tugs draw only their plumes and beams. */
  private model: Model | null = null;
  private readonly particles: Particles;

  constructor(particles: Particles) {
    this.particles = particles;
  }

  setModel(model: Model): void {
    this.model = model;
    for (const visual of this.visuals.values()) this.setBody(visual);
  }

  sync(
    ships: readonly EntityFrame[],
    states: ReadonlyMap<EntityId, ShipState>,
    rocks: RockLookup,
    time: number,
    dt: number,
    ownShip: EntityId | null,
  ): void {
    const seen = new Set<EntityId>();
    for (const ship of ships) {
      const state = states.get(ship.id);
      let visual = this.visuals.get(ship.id);
      if (!visual) {
        visual = this.createVisual();
        this.visuals.set(ship.id, visual);
      }
      seen.add(ship.id);

      const tug = state?.tug ?? 0;
      if (visual.tug !== tug) {
        visual.tug = tug;
        showTugNumber(visual.body, tug);
      }

      // A stowed tug rides in its berth in the Meridian's open bay, engines off.
      const docked = state?.docked ?? false;
      visual.body.visible = ship.id !== ownShip;
      visual.root.position.copy(ship.position);
      visual.root.quaternion.copy(ship.orientation);

      this.updatePlume(visual, docked ? 0 : ship.throttle, time);
      this.updateBeam(visual, docked ? null : (state?.mining ?? null), rocks, time, dt);
    }

    for (const [id, visual] of this.visuals) {
      if (!seen.has(id)) {
        this.group.remove(visual.root, visual.beam, visual.impactGlow);
        // Geometries and the glow texture are shared; the materials are this ship's own.
        visual.plumeMaterial.dispose();
        visual.beamMaterial.dispose();
        for (const glow of visual.nozzleGlows) glow.material.dispose();
        visual.impactGlow.material.dispose();
        this.visuals.delete(id);
      }
    }
  }

  private createVisual(): ShipVisual {
    const root = new THREE.Group();
    const beamMat = beamMaterial(0xfff1e0, 0xff7a2e);
    const beam = new THREE.Mesh(beamGeometry, beamMat);
    beam.frustumCulled = false;
    beam.visible = false;
    const impactGlow = glowSprite(0xffb070);
    impactGlow.visible = false;

    const visual: ShipVisual = {
      root,
      plumes: [],
      nozzleGlows: [],
      plumeMaterial: plumeMaterial(),
      beam,
      beamMaterial: beamMat,
      impactGlow,
      body: new THREE.Group(),
      laser: new THREE.Vector3(),
      tug: -1,
      sparkDebt: 0,
    };
    this.setBody(visual);
    this.group.add(root, beam, impactGlow);
    return visual;
  }

  /** Gives a ship the current model's body and puts a plume on each nozzle and the beam on the laser. */
  private setBody(visual: ShipVisual): void {
    visual.root.clear();
    const body = this.model?.scene.clone() ?? new THREE.Group();
    body.visible = visual.body.visible;
    showTugNumber(body, Math.max(visual.tug, 0));
    visual.body = body;
    visual.root.add(body);

    for (const glow of visual.nozzleGlows) glow.material.dispose();
    const drives = this.model ? driveAnchors(this.model) : [new THREE.Vector3(0, 0, 10)];
    visual.plumes = drives.map((at) => {
      const plume = new THREE.Mesh(plumeGeometry, visual.plumeMaterial);
      plume.frustumCulled = false;
      plume.position.copy(at);
      return plume;
    });
    visual.nozzleGlows = drives.map((at) => {
      const glow = glowSprite(0x9cc4ff, 0.6);
      glow.position.copy(at);
      return glow;
    });
    visual.root.add(...visual.plumes, ...visual.nozzleGlows);
    visual.laser.copy(this.model?.anchors.get("Laser") ?? new THREE.Vector3(0, 0, -9));
  }

  private updatePlume(visual: ShipVisual, throttle: number, time: number): void {
    const on = throttle > 0.02;
    for (const plume of visual.plumes) plume.visible = on;
    for (const glow of visual.nozzleGlows) glow.visible = on;
    if (!on) return;
    const width = PLUME_RADIUS * (0.8 + 0.25 * Math.min(throttle, 3));
    for (const plume of visual.plumes)
      plume.scale.set(width, width, PLUME_LENGTH * Math.sqrt(throttle));
    visual.plumeMaterial.uniforms.uIntensity.value = 0.45 + 0.3 * Math.min(throttle, 3);
    visual.plumeMaterial.uniforms.uTime.value = time;
    for (const glow of visual.nozzleGlows) glow.scale.setScalar(2.5 + 1.2 * Math.min(throttle, 3));
  }

  private updateBeam(
    visual: ShipVisual,
    target: EntityId | null,
    rocks: RockLookup,
    time: number,
    dt: number,
  ): void {
    const rock = target === null ? undefined : rocks(target);
    visual.beam.visible = visual.impactGlow.visible = rock !== undefined;
    if (!rock) {
      visual.sparkDebt = 0;
      return;
    }

    const start = visual.laser
      .clone()
      .applyQuaternion(visual.root.quaternion)
      .add(visual.root.position);
    const toShip = start.clone().sub(rock.position);
    const normal = toShip.clone().normalize();
    const end =
      rock.surface?.(start) ?? rock.position.clone().addScaledVector(normal, rock.radius * 0.9);
    const length = start.distanceTo(end);

    visual.beam.position.copy(start);
    visual.beam.quaternion.setFromUnitVectors(UNIT_Z, end.clone().sub(start).normalize());
    const flicker = 1 + 0.2 * Math.sin(time * 90);
    visual.beam.scale.set(BEAM_RADIUS * flicker, BEAM_RADIUS * flicker, length);
    visual.beamMaterial.uniforms.uTime.value = time;
    visual.beamMaterial.uniforms.uIntensity.value = 1.6;

    visual.impactGlow.position.copy(end).addScaledVector(normal, 0.5);
    visual.impactGlow.scale.setScalar(7 + 2 * Math.sin(time * 40));

    visual.sparkDebt += SPARK_RATE * dt;
    const count = Math.floor(visual.sparkDebt);
    if (count > 0) {
      visual.sparkDebt -= count;
      const info = RESOURCE_INFO[rock.resource];
      // Ice flashes to vapour; metal throws hot sparks.
      this.particles.burst(end, {
        count,
        color: rock.resource === "ice" ? 0xdff2ff : 0xffa64d,
        speed: rock.resource === "ice" ? 9 : 22,
        life: rock.resource === "ice" ? 1.4 : 0.7,
        size: rock.resource === "ice" ? 2.2 : 0.7,
        direction: normal,
        spread: 1,
      });
      if (Math.random() < 0.25) {
        this.particles.burst(end, {
          count: 1,
          color: info.color,
          speed: 6,
          life: 2,
          size: 1.2,
          direction: normal,
          spread: 1,
        });
      }
    }
  }
}

const UNIT_Z = new THREE.Vector3(0, 0, 1);
