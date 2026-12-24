import * as THREE from "three";

import { type DroneFace, DronePaths, type DroneWorld } from "../game/drone-path";
import { type AsteroidField, type FieldRock, rockTurn } from "../game/field";
import { iceLeft } from "../game/harvest";
import type { EntityFrame } from "../game/snapshots";
import type { CrazeState } from "../net/protocol/CrazeState";
import type { EntityId } from "../net/protocol/EntityId";
import type { HarvestState } from "../net/protocol/HarvestState";
import type { Rules } from "../net/protocol/Rules";
import type { ShipState } from "../net/protocol/ShipState";
import type { AsteroidRenderer } from "./asteroids";
import { CrazeGrid } from "./craze-grid";
import { DroneRenderer } from "./drones";
import type { FacePlace } from "./face-surface";
import { LooseIce } from "./loose-ice";
import type { Model } from "./models";
import type { Particles } from "./particles";
import { landmarkExtent } from "./rock-geometry";

/** What the harvest is drawn from this frame. */
export interface HarvestScene {
  /** Null until the server's first word of the harvest. */
  harvest: HarvestState | null;
  field: AsteroidField;
  ships: readonly ShipState[];
  /** The tug the local player is aboard: its cutter's grid shows. */
  ownShip: EntityId | null;
  meridian: EntityFrame | undefined;
  /** The server tick being drawn, with a fraction, and seconds per tick. */
  tick: number;
  tickSeconds: number;
  /** Where the camera is, in world coordinates. */
  viewer: THREE.Vector3;
  /** Seconds. */
  time: number;
}

/** A face being crazed, in its rock's own frame, for as long as the job lasts. */
interface Crazing {
  rock: EntityId;
  face: FacePlace;
  ice: LooseIce;
  /** The loose cells last drawn, to puff vapour off each new one. */
  loose: readonly number[];
}

/** An asteroid reaches this much past its radius at its furthest. */
const REACH = 1.05;

const _turn = new THREE.Quaternion();
const _at = new THREE.Vector3();
const _out = new THREE.Vector3();

/**
 * Draws the Meridian's water line: the ice faces the tugs craze, the broken
 * ice on the cracked ones and the drones that carry it to her intake.
 */
export class HarvestRenderer {
  readonly group = new THREE.Group();

  private readonly asteroids: AsteroidRenderer;
  private readonly particles: Particles;
  private readonly drones = new DroneRenderer();
  private readonly paths = new DronePaths();
  private readonly grid = new CrazeGrid();
  /** By the site's place in the harvest, once its rock is drawn. */
  private readonly faces = new Map<number, { place: string; face: DroneFace; ice: LooseIce }>();
  private readonly crazing = new Map<EntityId, Crazing>();
  private world: DroneWorld | null = null;
  private rules: Rules | null = null;
  /** The rocks' layout the drones' ways were planned for. */
  private laid = "";

  constructor(asteroids: AsteroidRenderer, particles: Particles) {
    this.asteroids = asteroids;
    this.particles = particles;
    this.group.add(this.drones.group, this.grid.mesh);
  }

  /** The Clamshell drone; none are drawn until it loads. */
  setModel(model: Model): void {
    this.drones.setModel(model);
  }

  setRules(rules: Rules): void {
    this.rules = rules;
    this.world = null;
  }

  sync(scene: HarvestScene): void {
    this.syncCrazing(scene);
    this.syncFaces(scene);
    this.syncDrones(scene);
  }

  /** The broken ice on every cracked face, less what the drones have taken. */
  private syncFaces({ harvest, field, tick, tickSeconds, viewer }: HarvestScene): void {
    const sites = harvest?.sites ?? [];
    const left = harvest ? iceLeft(harvest, tick, tickSeconds) : [];
    sites.forEach((site, i) => {
      const rock = field.asteroids.get(site.rock);
      const place = [site.rock, ...site.at].join();
      let drawn = this.faces.get(i);
      if (drawn && drawn.place !== place) {
        this.drop(i);
        drawn = undefined;
      }
      if (!rock) return;
      if (!drawn) {
        const surface = this.asteroids.surfaceUnder(site.rock, site);
        if (!surface) return;
        const ice = new LooseIce(site, surface, site.rock);
        this.group.add(ice.root);
        drawn = { place, face: { rock, site, heights: surface.cells }, ice };
        this.faces.set(i, drawn);
      }
      drawn.face.rock = rock;
      drawn.ice.show(site.cells, site.water > 0 ? left[i]! / site.water : 0);
      this.stand(drawn.ice, rock, tick, tickSeconds, viewer);
    });
    for (const i of this.faces.keys()) if (i >= sites.length) this.drop(i);
  }

  private drop(site: number): void {
    const drawn = this.faces.get(site);
    if (!drawn) return;
    this.group.remove(drawn.ice.root);
    drawn.ice.dispose();
    this.faces.delete(site);
  }

  /** The faces the tugs are crazing now, and the grid over our own. */
  private syncCrazing(scene: HarvestScene): void {
    const { ships, ownShip, field, tick, tickSeconds, viewer } = scene;
    this.grid.mesh.visible = false;
    const seen = new Set<EntityId>();
    for (const { id, cutting } of ships) {
      const { craze, target } = cutting;
      const rock = craze && target !== null ? field.asteroids.get(target) : undefined;
      if (!craze || target === null || !rock) continue;
      seen.add(id);
      let job = this.crazing.get(id);
      const centre = _at.fromArray(rock.state.position);
      // The face as the server's snapshot has it, back in the rock's own frame.
      const place = faceOnRock(craze, centre, rockTurn(rock, tick, tickSeconds, _turn));
      const moved = job && _out.fromArray(place.at).distanceTo(_at.fromArray(job.face.at)) > 3;
      if (!job || job.rock !== target || moved) {
        this.endCrazing(id);
        const surface = this.asteroids.surfaceUnder(target, place);
        if (!surface) continue;
        const ice = new LooseIce(place, surface, target);
        this.group.add(ice.root);
        job = { rock: target, face: place, ice, loose: craze.loose };
        this.crazing.set(id, job);
        if (id === ownShip) this.grid.drape(place, surface.cells, craze.cellSize);
      }
      job.ice.show(craze.loose, 1);
      this.stand(job.ice, rock, tick, tickSeconds, viewer);
      this.puff(job, craze);
      if (id === ownShip) {
        this.grid.show(craze);
        this.grid.mesh.visible = true;
        this.grid.mesh.position.copy(job.ice.root.position);
        this.grid.mesh.quaternion.copy(job.ice.root.quaternion);
      }
    }
    for (const id of this.crazing.keys()) if (!seen.has(id)) this.endCrazing(id);
  }

  private endCrazing(ship: EntityId): void {
    const job = this.crazing.get(ship);
    if (!job) return;
    this.group.remove(job.ice.root);
    job.ice.dispose();
    this.crazing.delete(ship);
  }

  /** A puff of vapour and ice off each cell that has just come loose. */
  private puff(job: Crazing, craze: CrazeState): void {
    if (craze.loose === job.loose) return;
    const middle = (craze.loose.length - 1) / 2;
    craze.loose.forEach((bits, row) => {
      const fresh = bits & ~(job.loose[row] ?? 0);
      for (let column = 0; fresh >> column; column++) {
        if (!((fresh >> column) & 1)) continue;
        const [right, up] = [_right.fromArray(craze.right), _up.fromArray(craze.up)];
        _at
          .fromArray(craze.centre)
          .addScaledVector(right, (column - middle) * craze.cellSize)
          .addScaledVector(up, (middle - row) * craze.cellSize);
        this.particles.burst(_at, {
          count: 10,
          color: 0xdff2ff,
          speed: 2.5,
          life: 2.2,
          size: 1.1,
          direction: _out.crossVectors(right, up),
          spread: 1,
          radius: 1,
        });
      }
    });
    job.loose = craze.loose;
  }

  private syncDrones(scene: HarvestScene): void {
    const { harvest, field, meridian, tick, tickSeconds, viewer, time } = scene;
    if (!harvest || !meridian || !this.rules) {
      this.drones.sync([], viewer, time);
      return;
    }
    // A wait moves every rock, so one rock's place tells whether they've been laid out anew.
    const first = field.asteroids.values().next().value;
    const rocks = `${field.generation}/${first?.state.position.join() ?? ""}`;
    if (!this.world || this.laid !== rocks) {
      this.laid = rocks;
      this.world = {
        meridian,
        cells: this.rules.droneCells,
        saddles: this.rules.droneSaddles,
        obstacles: [
          ...[...field.asteroids.values()].map(({ state }) => ({
            position: new THREE.Vector3().fromArray(state.position),
            radius: state.radius * REACH,
          })),
          ...field.landmarks.map((l) => ({
            position: new THREE.Vector3().fromArray(l.position),
            radius: l.radius * landmarkExtent(l.shape),
          })),
        ],
      };
    }
    this.world.meridian = meridian;
    const poses = this.paths.update(
      harvest,
      this.world,
      (site) => this.faces.get(site)?.face ?? null,
      `${rocks}/${this.faces.size}`,
      tick,
      tickSeconds,
    );
    this.drones.sync(poses, viewer, time);
  }

  /** Stands a face's ice on its rock as the rock is turned now. */
  private stand(
    ice: LooseIce,
    rock: FieldRock,
    tick: number,
    tickSeconds: number,
    viewer: THREE.Vector3,
  ): void {
    const centre = _at.fromArray(rock.state.position);
    ice.place(centre, rockTurn(rock, tick, tickSeconds, _turn), centre.distanceTo(viewer));
  }
}

const _right = new THREE.Vector3();
const _up = new THREE.Vector3();

/** `craze`'s face in the frame of its rock, which stands at `centre` turned by `turn`. */
function faceOnRock(craze: CrazeState, centre: THREE.Vector3, turn: THREE.Quaternion): FacePlace {
  const back = turn.clone().invert();
  return {
    at: new THREE.Vector3().fromArray(craze.centre).sub(centre).applyQuaternion(back).toArray(),
    right: new THREE.Vector3().fromArray(craze.right).applyQuaternion(back).toArray(),
    up: new THREE.Vector3().fromArray(craze.up).applyQuaternion(back).toArray(),
  };
}
