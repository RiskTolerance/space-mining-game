import * as THREE from "three";

import { held } from "../game/dock";
import { RESOURCE_INFO } from "../game/resources";
import type { EntityFrame } from "../game/snapshots";
import type { EntityId } from "../net/protocol/EntityId";
import type { CutterState } from "../net/protocol/CutterState";
import type { Regime } from "../net/protocol/Regime";
import type { Resource } from "../net/protocol/Resource";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { ShipState } from "../net/protocol/ShipState";
import { glowSprite, type GlowMaterial, plumeGeometry, plumeMaterial } from "./glow";
import { Crew } from "./crew";
import { driveAnchors, type Model, showTugNumber } from "./models";
import type { Particles } from "./particles";
import { Switches } from "./switches";

/**
 * Beyond this, another tug's cabin can't be made out through its glass, so
 * its interior meshes (about 40% of the model) aren't drawn.
 */
const INTERIOR_RANGE = 300; // m
/** The model's cabin meshes: its rooms, and the screens and the seats' harnesses in them. */
const INTERIOR_PARTS = /^(Interior|Screen|Harness)/;
/**
 * Beyond this a tug's switches, a few centimetres each, aren't drawn. Each
 * switch is its own mesh, so together they'd cost about 100 draw calls.
 */
const CONTROL_RANGE = 40; // m
const CONTROL_PARTS = /^Control/;
/** Beyond this the crew are the plain figure in one mesh. */
const CREW_RANGE = 25; // m
const PLUME_RADIUS = 0.9; // m at the nozzle
const PLUME_LENGTH = 20; // m at throttle 1
/** Plume particles per second off the spot, in the window. */
const PLUME_RATE = 70;

/**
 * The spot and its plume in each regime. The cutting laser itself is
 * invisible (docs/design/visual-identity.md): what shows is the spot it
 * heats and what comes off the face. Too cold and the spot barely glows;
 * overdriven, it blisters and throws far more.
 */
const SPOT: Record<Regime, { color: number; size: number; plume: number } | null> = {
  off: null,
  outOfRange: null,
  soak: { color: 0xff8a4a, size: 1.4, plume: 0.12 },
  dross: { color: 0xff5a2a, size: 2.2, plume: 0.25 },
  window: { color: 0xfff1e0, size: 4, plume: 1 },
  glaze: { color: 0xfff6c8, size: 2.8, plume: 0.35 },
  spatter: { color: 0xffb066, size: 5, plume: 2 },
  steam: { color: 0xeaf6ff, size: 6, plume: 2.2 },
};

/** What comes off each material under the beam. */
const PLUME: Record<Resource, { color: number; speed: number; life: number; size: number }> = {
  // Ice cracks and flashes to vapour.
  ice: { color: 0xdff2ff, speed: 6, life: 1.6, size: 2.4 },
  // Metal melts and blows clear as sparks.
  iron: { color: 0xffa64d, speed: 22, life: 0.7, size: 0.6 },
  // Stone spalls as grit, the veins sparking now and then.
  platinum: { color: 0x9a8c7a, speed: 9, life: 1.2, size: 0.9 },
};

/** What the cutter is working on: a rock (with its drawn surface) or a freed block. */
export interface TargetLookup {
  (id: EntityId):
    | {
        position: THREE.Vector3;
        resource: Resource;
        /** Where a line from `from` toward the centre meets the drawn surface. */
        surface?(from: THREE.Vector3): THREE.Vector3 | undefined;
      }
    | undefined;
}

interface ShipVisual {
  /** Takes the entity's position and orientation. */
  readonly root: THREE.Group;
  /** The hull, hidden for the tug the local player sits in (the cockpit draws that). */
  body: THREE.Object3D;
  /** The body's cabin meshes, drawn only up close. */
  interior: THREE.Object3D[];
  controls: THREE.Object3D[];
  switches: Switches;
  /** Null until both the tug and the crew models load. */
  crew: Crew | null;
  /** One plume and glow per nozzle; the plumes share a material. */
  plumes: THREE.Mesh[];
  nozzleGlows: THREE.Sprite[];
  readonly plumeMaterial: GlowMaterial;
  /** The cutter's spot, in world space. */
  readonly spotGlow: THREE.Sprite;
  /** The tug whose hull number shows; -1 before the first sync. */
  tug: number;
  sparkDebt: number;
}

/**
 * Draws the crew's tugs: the hull with its number, a drive plume per nozzle
 * scaled by throttle, and the cutter's spot with what comes off the face.
 * The local player's own tug keeps its plumes and spot but not its hull: the
 * cockpit draws that.
 */
export class ShipRenderer {
  readonly group = new THREE.Group();

  private readonly visuals = new Map<EntityId, ShipVisual>();
  /** Null until the tug model loads: the tugs draw only their plumes and spots. */
  private model: Model | null = null;
  private crewModel: Model | null = null;
  private readonly particles: Particles;

  constructor(particles: Particles) {
    this.particles = particles;
  }

  setModel(model: Model): void {
    this.model = model;
    for (const visual of this.visuals.values()) this.setBody(visual);
  }

  /** The figure in each tug's taken seats. */
  setCrewModel(model: Model): void {
    this.crewModel = model;
    for (const visual of this.visuals.values()) this.setBody(visual);
  }

  /** The hull of tug `ship` as the world draws it, which is hidden while the local player sits in that tug. */
  body(ship: EntityId): THREE.Object3D | undefined {
    return this.visuals.get(ship)?.body;
  }

  /** The keys, levers and knobs in tug `ship`, as seen from outside. */
  switches(ship: EntityId): Switches | undefined {
    return this.visuals.get(ship)?.switches;
  }

  sync(
    ships: readonly EntityFrame[],
    states: ReadonlyMap<EntityId, ShipState>,
    players: readonly PlayerState[],
    targets: TargetLookup,
    time: number,
    dt: number,
    ownShip: EntityId | null,
    viewer: THREE.Vector3,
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

      // A tug in its berth in the Meridian's open bay, or on the way in, has its engines off.
      const off = state !== undefined && held(state.dock);
      visual.body.visible = ship.id !== ownShip;
      visual.root.position.copy(ship.position);
      visual.root.quaternion.copy(ship.orientation);
      const range = ship.position.distanceTo(viewer);
      for (const part of visual.interior) part.visible = range < INTERIOR_RANGE;
      for (const part of visual.controls) part.visible = range < CONTROL_RANGE;
      visual.switches.update(dt);
      if (visual.crew && state) {
        // The crew shows the harness of an empty seat, which is hidden with the interior out here.
        const near = range < INTERIOR_RANGE;
        visual.crew.group.visible = near;
        if (near) visual.crew.sync(state, players, range < CREW_RANGE, null, dt);
      }

      this.updatePlume(visual, off ? 0 : ship.throttle, time);
      this.updateSpot(visual, off ? null : (state?.cutting ?? null), targets, dt);
    }

    for (const [id, visual] of this.visuals) {
      if (!seen.has(id)) {
        this.group.remove(visual.root, visual.spotGlow);
        // Geometries and the glow texture are shared; the materials are this ship's own.
        visual.plumeMaterial.dispose();
        for (const glow of visual.nozzleGlows) glow.material.dispose();
        visual.spotGlow.material.dispose();
        this.visuals.delete(id);
      }
    }
  }

  private createVisual(): ShipVisual {
    const root = new THREE.Group();
    const spotGlow = glowSprite(0xffb070);
    spotGlow.visible = false;

    const visual: ShipVisual = {
      root,
      plumes: [],
      nozzleGlows: [],
      plumeMaterial: plumeMaterial(),
      spotGlow,
      body: new THREE.Group(),
      interior: [],
      controls: [],
      switches: new Switches(root),
      crew: null,
      tug: -1,
      sparkDebt: 0,
    };
    this.setBody(visual);
    this.group.add(root, spotGlow);
    return visual;
  }

  /** Gives a ship the current model's body and puts a plume on each nozzle. */
  private setBody(visual: ShipVisual): void {
    visual.root.clear();
    const body = this.model?.scene.clone() ?? new THREE.Group();
    body.visible = visual.body.visible;
    showTugNumber(body, Math.max(visual.tug, 0));
    body.traverse((obj) => {
      // The sun must not light the windscreen of a tug in the Meridian's shade.
      if (obj instanceof THREE.Mesh) obj.receiveShadow = true;
    });
    visual.body = body;
    visual.interior = body.children.filter((child) => INTERIOR_PARTS.test(child.name));
    visual.controls = body.children.filter((child) => CONTROL_PARTS.test(child.name));
    visual.switches = new Switches(body);
    visual.root.add(body);
    visual.crew = null;
    const [pilot, cutter] = [
      this.model?.anchors.get("EyePilot"),
      this.model?.anchors.get("EyeCutter"),
    ];
    if (this.crewModel && pilot && cutter) {
      visual.crew = new Crew(this.crewModel.scene, body, { pilot, cutter });
      body.add(visual.crew.group); // hidden with the hull of the player's own tug
    }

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

  /** The cutter's spot and plume: where the beam heats the face, or pulses a block. */
  private updateSpot(
    visual: ShipVisual,
    cutting: CutterState | null,
    targets: TargetLookup,
    dt: number,
  ): void {
    const look = cutting?.firing && cutting.spotAt ? SPOT[cutting.regime] : null;
    const target = cutting?.target != null ? targets(cutting.target) : undefined;
    visual.spotGlow.visible = look !== null && target !== undefined;
    if (!look || !target || !cutting?.spotAt) {
      visual.sparkDebt = 0;
      return;
    }

    // On a rock the server's spot is on a sphere; draw it where that radial
    // line meets the rock as drawn. On a block, where the pulse lands.
    const spot = _spot.fromArray(cutting.spotAt);
    if (cutting.mode === "despin") {
      spot.add(_normal.fromArray(cutting.aim ?? [0, 0, 0]));
    }
    _normal.subVectors(spot, target.position).normalize();
    const from = _from.copy(spot).addScaledVector(_normal, 10);
    const surface = target.surface?.(from);
    if (surface) spot.copy(surface);

    const flicker = 1 + 0.15 * Math.sin(performance.now() * 0.04);
    visual.spotGlow.position.copy(spot).addScaledVector(_normal, 0.3);
    visual.spotGlow.scale.setScalar(look.size * flicker);
    visual.spotGlow.material.color.set(look.color);

    const plume = PLUME[target.resource];
    const steam = cutting.regime === "steam";
    visual.sparkDebt += PLUME_RATE * look.plume * dt;
    const count = Math.floor(visual.sparkDebt);
    if (count <= 0) return;
    visual.sparkDebt -= count;
    this.particles.burst(spot, {
      count,
      color: steam ? PLUME.ice.color : plume.color,
      speed: plume.speed * (cutting.regime === "spatter" ? 1.6 : 1),
      life: plume.life * (steam ? 1.5 : 1),
      size: plume.size * (steam ? 1.6 : 1),
      direction: _normal,
      spread: 1,
    });
    if (target.resource === "platinum" && Math.random() < 0.3) {
      this.particles.burst(spot, { ...PLUME.iron, count: 1, direction: _normal, spread: 1 });
    } else if (Math.random() < 0.15) {
      const info = RESOURCE_INFO[target.resource];
      this.particles.burst(spot, {
        count: 1,
        color: info.color,
        speed: 6,
        life: 2,
        size: 1.2,
        direction: _normal,
        spread: 1,
      });
    }
  }
}

const _spot = new THREE.Vector3();
const _normal = new THREE.Vector3();
const _from = new THREE.Vector3();
