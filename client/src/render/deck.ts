import * as THREE from "three";

import {
  type DeckBox,
  LASHING_AT,
  type Point,
  restingPlace,
  SETTLE_TIME,
  strapOver,
} from "../game/deck";
import type { EntityFrame } from "../game/snapshots";
import type { EntityId } from "../net/protocol/EntityId";
import type { Resource } from "../net/protocol/Resource";
import type { ShipState } from "../net/protocol/ShipState";
import type { StowedBlock } from "../net/protocol/StowedBlock";
import type { AsteroidRenderer } from "./asteroids";
import type { BayLights } from "./bay-lights";
import { type BlockRenderer, sizeChunk } from "./blocks";

/** How long an unloaded block takes to leave the deck, s, and how far it goes, m. */
const LIFT_TIME = 0.9;
const LIFT = 7;
const STRAP_WIDTH = 0.09;
/** Straps stand off the stone by this, m: a rock's surface is rough between its vertices. */
const STRAP_CLEARANCE = 0.03;
/** Stone this near a strap's plane, m, holds the strap up. */
const STRAP_REACH = 0.14;
const RESOURCES: readonly Resource[] = ["ice", "iron", "platinum"];

/**
 * A block lies on its broadest face with its longest side across the deck:
 * its own X, Y and Z run along the tug's X, -Z and Y. Turned half round about
 * any of its axes it lies as well, so it takes whichever is the least turn.
 */
const LYING = [
  [0, 0, 0],
  [Math.PI, 0, 0],
  [0, Math.PI, 0],
  [0, 0, Math.PI],
].map(([x, y, z]) =>
  new THREE.Quaternion()
    .setFromEuler(new THREE.Euler(x, y, z))
    .multiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(1, 0, 0), -Math.PI / 2)),
);

interface Pose {
  position: THREE.Vector3;
  quaternion: THREE.Quaternion;
}

/** A block on its way to its place, in it, or on its way off. */
interface Riding {
  mesh: THREE.Mesh;
  /** The mesh's shape up close, which the straps are laid over. */
  shape: THREE.BufferGeometry;
  box: DeckBox;
  block: StowedBlock;
  /** The block as the world draws one, once a camera on the own tug has filmed the deck. */
  filmed: THREE.Mesh | null;
  from: Pose;
  to: Pose;
  /** 0–1 of the way. */
  along: number;
  leaving: boolean;
}

/** What one tug has on its deck, in the tug's frame. */
interface TugDeck {
  root: THREE.Group;
  /** The local player is aboard: the cockpit draws the deck with the rest of the tug. */
  own: boolean;
  riding: Map<EntityId, Riding>;
  straps: THREE.Mesh;
  /** The blocks the straps were last laid over. */
  lashed: string;
}

/** Where the local player's own tug is drawn: its scene, and what lit materials need there (Cockpit). */
export interface OwnTugScene {
  readonly scene: THREE.Scene;
  readonly camera: THREE.Camera;
  dress(material: THREE.MeshStandardMaterial): void;
}

/**
 * The blocks on the tugs' cargo decks, lashed down from the catch until the
 * Meridian has unloaded them. A caught block is the chunk that was drifting:
 * it settles from where it was caught to its place on the deck (game/deck.ts).
 */
export class DeckRenderer {
  /** The other tugs' decks, in world coordinates. */
  readonly group = new THREE.Group();

  private readonly decks = new Map<EntityId, TugDeck>();
  private readonly worldStraps = strapMaterial();
  private readonly ownStraps = strapMaterial();
  /** The own tug's deck in the world, where only that tug's cameras see it (see film). */
  private readonly filmed = new THREE.Group();
  private readonly filmedStraps = new THREE.Mesh(new THREE.BufferGeometry(), this.worldStraps);
  /** Keeps the cab's version of each rock shader compiled, so a catch doesn't stall a frame. */
  private warm: THREE.Group | null = null;

  constructor(
    private readonly rocks: AsteroidRenderer,
    private readonly loose: BlockRenderer,
    private readonly cab: OwnTugScene,
    bay: BayLights,
  ) {
    bay.lightMaterial(this.worldStraps);
    cab.dress(this.ownStraps);
    this.filmed.visible = false;
    this.group.add(this.filmed);
  }

  /**
   * Stands the own tug's deck in the world while a camera on that tug films
   * it (`View.film`), since the cockpit's scene draws it otherwise. Call with
   * null once the picture is taken.
   */
  film(ship: EntityFrame | null): void {
    const deck = ship && this.decks.get(ship.id);
    this.filmed.visible = Boolean(deck?.own);
    if (!ship || !deck?.own) return;
    this.filmed.clear();
    this.filmed.position.copy(ship.position);
    this.filmed.quaternion.copy(ship.orientation);
    this.filmedStraps.geometry = deck.straps.geometry;
    this.filmedStraps.visible = deck.straps.visible;
    this.filmed.add(this.filmedStraps);
    for (const ride of deck.riding.values()) {
      const { resource, id, halfExtents } = ride.block;
      ride.filmed ??= this.loose.chunk(resource, id, halfExtents);
      if (!ride.filmed) continue;
      ride.filmed.position.copy(ride.mesh.position);
      ride.filmed.quaternion.copy(ride.mesh.quaternion);
      this.filmed.add(ride.filmed);
    }
    this.filmed.updateWorldMatrix(true, true);
  }

  /**
   * Call before `BlockRenderer.sync`, which drops the blocks that are no
   * longer adrift: a caught one is taken over from there. `eye` is the
   * camera's place in the world.
   */
  sync(
    renderer: THREE.WebGLRenderer,
    ships: readonly EntityFrame[],
    states: ReadonlyMap<EntityId, ShipState>,
    ownShip: EntityId | null,
    eye: THREE.Vector3,
    dt: number,
  ): void {
    if (!this.warm) this.warmUp(renderer);
    const seen = new Set<EntityId>();
    for (const ship of ships) {
      const state = states.get(ship.id);
      if (!state) continue;
      seen.add(ship.id);
      const own = ship.id === ownShip;
      let deck = this.decks.get(ship.id);
      if (deck && deck.own !== own) {
        this.remove(ship.id, deck);
        deck = undefined;
      }
      // A deck seen for the first time has its blocks in place already.
      const settled = deck === undefined;
      deck ??= this.create(ship.id, own);
      this.follow(deck, state.stowed, settled);
      this.move(deck, dt);
      this.lash(deck);
      deck.root.userData.position.copy(ship.position);
      deck.root.userData.quaternion.copy(ship.orientation);
      if (own) continue; // the cockpit's scene is the tug's own frame
      const away = eye.distanceTo(ship.position);
      for (const { mesh } of deck.riding.values()) this.rocks.detailChunk(mesh, away);
      deck.root.position.copy(ship.position);
      deck.root.quaternion.copy(ship.orientation);
    }
    for (const [id, deck] of this.decks) if (!seen.has(id)) this.remove(id, deck);
  }

  private create(ship: EntityId, own: boolean): TugDeck {
    const straps = new THREE.Mesh(
      new THREE.BufferGeometry(),
      own ? this.ownStraps : this.worldStraps,
    );
    straps.castShadow = straps.receiveShadow = true;
    straps.visible = false;
    const root = new THREE.Group();
    // Where the tug was drawn last frame, in the world.
    root.userData = { position: new THREE.Vector3(), quaternion: new THREE.Quaternion() };
    root.add(straps);
    (own ? this.cab.scene : this.group).add(root);
    const deck: TugDeck = { root, own, riding: new Map(), straps, lashed: "" };
    this.decks.set(ship, deck);
    return deck;
  }

  private remove(ship: EntityId, deck: TugDeck): void {
    deck.root.removeFromParent();
    deck.straps.geometry.dispose();
    for (const ride of deck.riding.values()) disposeOf(ride);
    this.decks.delete(ship);
  }

  /** Takes aboard what's newly stowed and sends off what no longer is. */
  private follow(deck: TugDeck, stowed: readonly StowedBlock[], settled: boolean): void {
    for (const block of stowed) {
      if (!deck.riding.has(block.id)) this.stow(deck, block, settled);
    }
    for (const [id, ride] of deck.riding) {
      if (ride.leaving || stowed.some((b) => b.id === id)) continue;
      ride.leaving = true;
      ride.along = 0;
      ride.from = poseOf(ride.mesh);
      ride.to = poseOf(ride.mesh);
      ride.to.position.y += LIFT;
    }
  }

  private stow(deck: TugDeck, block: StowedBlock, settled: boolean): void {
    const caught = this.loose.take(block.id);
    let mesh = caught;
    if (deck.own) {
      mesh = this.rocks.chunk(block.resource, block.id) ?? undefined;
      if (!mesh) return; // the rocks' shapes are still loading
      sizeChunk(mesh, block.halfExtents);
      this.cab.dress(mesh.material as THREE.MeshStandardMaterial);
    }
    mesh ??= this.loose.chunk(block.resource, block.id, block.halfExtents) ?? undefined;
    if (!mesh) return;

    // Where the block was last drawn, as seen from the tug as last drawn.
    let from: Pose | null = null;
    if (caught && !settled) {
      const { position, quaternion } = deck.root.userData as Pose;
      const back = quaternion.clone().invert();
      from = {
        position: caught.position.clone().sub(position).applyQuaternion(back),
        quaternion: back.multiply(caught.quaternion),
      };
    }
    if (caught && caught !== mesh) (caught.material as THREE.Material).dispose();

    const facing = from?.quaternion;
    const lying = facing
      ? LYING.reduce((a, b) => (Math.abs(b.dot(facing)) > Math.abs(a.dot(facing)) ? b : a))
      : LYING[0]!;
    const { half, middle } = drawnBox(mesh, lying);
    const aboard = [...deck.riding.values()].filter((r) => !r.leaving).map((r) => r.box);
    const centre = restingPlace([half.x, half.y, half.z], aboard);
    const to: Pose = {
      position: new THREE.Vector3().fromArray(centre).sub(middle),
      quaternion: lying,
    };
    deck.riding.set(block.id, {
      mesh,
      shape: mesh.geometry,
      box: { centre, half: [half.x, half.y, half.z] },
      block,
      filmed: null,
      from: from ?? to,
      to,
      along: from ? 0 : 1,
      leaving: false,
    });
    mesh.position.copy((from ?? to).position);
    mesh.quaternion.copy((from ?? to).quaternion);
    deck.root.add(mesh);
  }

  private move(deck: TugDeck, dt: number): void {
    for (const [id, ride] of deck.riding) {
      if (ride.along >= 1 && !ride.leaving) continue;
      ride.along = Math.min(ride.along + dt / (ride.leaving ? LIFT_TIME : SETTLE_TIME), 1);
      if (ride.along >= 1 && ride.leaving) {
        ride.mesh.removeFromParent();
        disposeOf(ride);
        deck.riding.delete(id);
        continue;
      }
      const t = ride.along;
      const eased = ride.leaving ? t * t : t * t * (3 - 2 * t);
      ride.mesh.position.lerpVectors(ride.from.position, ride.to.position, eased);
      ride.mesh.quaternion.slerpQuaternions(ride.from.quaternion, ride.to.quaternion, eased);
    }
  }

  /** Lays the straps over whatever is in its place, whenever that changes. */
  private lash(deck: TugDeck): void {
    const down = [...deck.riding].filter(([, r]) => r.along >= 1 && !r.leaving);
    const lashed = down.map(([id]) => id).join();
    if (lashed === deck.lashed) return;
    deck.lashed = lashed;

    const under: Point[][] = LASHING_AT.map(() => []);
    const p = new THREE.Vector3();
    for (const [, { mesh, shape }] of down) {
      mesh.updateMatrix();
      const at = shape.getAttribute("position");
      for (let i = 0; i < at.count; i++) {
        p.fromBufferAttribute(at, i).applyMatrix4(mesh.matrix);
        for (const [n, z] of LASHING_AT.entries()) {
          if (Math.abs(p.z - z) < STRAP_REACH) under[n]!.push([p.x, p.y]);
        }
      }
    }
    const lines = under.map(strapOver);
    deck.straps.geometry.dispose();
    deck.straps.geometry = strapGeometry(lines);
    deck.straps.visible = lines.some((line) => line !== null);
  }

  /** Compiles the cab's version of each resource's shader ahead of the first catch. */
  private warmUp(renderer: THREE.WebGLRenderer): void {
    const chunks = RESOURCES.map((resource) => this.rocks.chunk(resource, 0));
    if (chunks.some((chunk) => chunk === null)) return;
    this.warm = new THREE.Group();
    for (const chunk of chunks) {
      this.cab.dress(chunk!.material as THREE.MeshStandardMaterial);
      this.warm.add(chunk!);
    }
    this.warm.add(new THREE.Mesh(chunks[0]!.geometry, this.ownStraps));
    void renderer.compileAsync(this.warm, this.cab.camera, this.cab.scene);
  }
}

/** Lets go of a block's materials: every chunk has its own. */
function disposeOf({ mesh, filmed }: Riding): void {
  for (const chunk of [mesh, filmed]) (chunk?.material as THREE.Material | undefined)?.dispose();
}

function poseOf(object: THREE.Object3D): Pose {
  return { position: object.position.clone(), quaternion: object.quaternion.clone() };
}

/** The box round `mesh` as drawn, turned by `turn`: half its size, and its middle from the mesh's origin. */
function drawnBox(
  mesh: THREE.Mesh,
  turn: THREE.Quaternion,
): { half: THREE.Vector3; middle: THREE.Vector3 } {
  if (!mesh.geometry.boundingBox) mesh.geometry.computeBoundingBox();
  const box = mesh.geometry
    .boundingBox!.clone()
    .applyMatrix4(new THREE.Matrix4().compose(new THREE.Vector3(), turn, mesh.scale));
  return {
    half: box.getSize(new THREE.Vector3()).multiplyScalar(0.5),
    middle: box.getCenter(new THREE.Vector3()),
  };
}

/** Woven webbing, in the model's flat colours. */
function strapMaterial(): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    name: "strap",
    color: 0xb5551f,
    roughness: 0.85,
    metalness: 0,
    side: THREE.DoubleSide,
  });
}

/** One ribbon along each line, in the plane its lashing is made fast in. */
function strapGeometry(lines: readonly (Point[] | null)[]): THREE.BufferGeometry {
  const position: number[] = [];
  const normal: number[] = [];
  const index: number[] = [];
  for (const [n, line] of lines.entries()) {
    if (!line) continue;
    const z = LASHING_AT[n]!;
    for (const [i, [x, y]] of line.entries()) {
      // Outward: square to the line through the points either side.
      const [ax, ay] = line[Math.max(i - 1, 0)]!;
      const [bx, by] = line[Math.min(i + 1, line.length - 1)]!;
      const length = Math.hypot(bx - ax, by - ay) || 1;
      const [ox, oy] = [-(by - ay) / length, (bx - ax) / length];
      const base = position.length / 3;
      for (const side of [-STRAP_WIDTH / 2, STRAP_WIDTH / 2]) {
        position.push(x + ox * STRAP_CLEARANCE, y + oy * STRAP_CLEARANCE, z + side);
        normal.push(ox, oy, 0);
      }
      if (i > 0) index.push(base - 2, base - 1, base, base, base - 1, base + 1);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(position, 3));
  geometry.setAttribute("normal", new THREE.Float32BufferAttribute(normal, 3));
  geometry.setIndex(index);
  return geometry;
}
