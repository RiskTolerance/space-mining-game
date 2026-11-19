import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";

import type { EntityFrame } from "../game/snapshots";
import type { EntityId } from "../net/protocol/EntityId";
import type { PlayerId } from "../net/protocol/PlayerId";
import { createStarfield } from "./starfield";

/** Nose toward -Z, +Y up, metres. Source: assets/ship.blend. */
const SHIP_MODEL_URL = `${import.meta.env.BASE_URL}models/ship.glb`;
/** The material in ship.glb that is repainted in the owner colour. */
const ACCENT_MATERIAL = "Accent";

interface ShipVisual {
  /** Takes the entity's position and orientation; holds the body. */
  readonly root: THREE.Group;
  /** Meshes painted in the owner colour. */
  accents: THREE.Mesh[];
}

/**
 * Owns the three.js renderer, camera and scene graph, and mirrors entity
 * frames into meshes.
 *
 * Floating origin: everything is drawn relative to the local player's ship,
 * which sits at the scene origin. World coordinates can grow huge in a space
 * game; this keeps the numbers that reach the GPU small. The orbit camera
 * targets the origin, so it follows the ship for free.
 */
export class View {
  readonly camera: THREE.PerspectiveCamera;

  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene = new THREE.Scene();
  private readonly controls: OrbitControls;
  private readonly timer = new THREE.Timer();
  private readonly starfield: THREE.Points;
  /** Holds everything placed in world coordinates; offset by -origin each frame. */
  private readonly world = new THREE.Group();
  private readonly ships = new Map<EntityId, ShipVisual>();
  /** ship.glb once loaded. Ships get clones, which share its geometry and materials. */
  private shipModel: THREE.Object3D | null = null;

  /** Stands in for ship.glb until it loads, or if it fails to. */
  private readonly placeholderGeometry = new THREE.ConeGeometry(1, 3, 12).rotateX(-Math.PI / 2); // tip → -Z
  private readonly ownAccent = new THREE.MeshStandardMaterial({
    color: 0x4fd1ff,
    flatShading: true,
  });
  private readonly otherAccent = new THREE.MeshStandardMaterial({
    color: 0xff9a3c,
    flatShading: true,
  });

  constructor(container: HTMLElement) {
    this.renderer = new THREE.WebGLRenderer({ antialias: true });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    container.appendChild(this.renderer.domElement);

    this.camera = new THREE.PerspectiveCamera(60, 1, 0.1, 100_000);
    this.camera.position.set(0, 8, 22);

    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.enablePan = false;
    this.controls.minDistance = 5;
    this.controls.maxDistance = 400;

    this.timer.connect(document); // pauses delta accumulation while the tab is hidden

    this.scene.background = new THREE.Color(0x02030a);
    this.scene.add(new THREE.HemisphereLight(0x8899bb, 0x0b0d18, 1.2));
    const sun = new THREE.DirectionalLight(0xfff4e0, 2.5);
    sun.position.set(1, 0.8, 0.4);
    this.scene.add(sun);

    this.starfield = createStarfield();
    this.scene.add(this.starfield);

    // PLACEHOLDER: a world-space reference so motion is visible before there's real content.
    const grid = new THREE.GridHelper(2000, 100, 0x1d3550, 0x101c2c);
    grid.position.y = -10;
    this.world.add(grid, new THREE.AxesHelper(10));
    this.scene.add(this.world);

    window.addEventListener("resize", () => this.resize());
    this.resize();

    void this.loadShipModel();
  }

  /** Starts the render loop. `onFrame` runs before each render. */
  start(onFrame: (dt: number, now: number) => void): void {
    this.renderer.setAnimationLoop((now: number) => {
      this.timer.update(now);
      onFrame(this.timer.getDelta(), now);
      this.controls.update();
      this.starfield.position.copy(this.camera.position); // infinitely far away
      this.renderer.render(this.scene, this.camera);
    });
  }

  /** Mirrors entity frames into the scene. */
  sync(entities: readonly EntityFrame[], playerId: PlayerId | null): void {
    const own = entities.find((e) => e.owner !== null && e.owner === playerId);
    if (own) this.world.position.copy(own.position).negate();

    const seen = new Set<EntityId>();
    for (const entity of entities) {
      seen.add(entity.id);
      let ship = this.ships.get(entity.id);
      if (!ship) {
        ship = { root: new THREE.Group(), accents: [] };
        this.setBody(ship);
        this.ships.set(entity.id, ship);
        this.world.add(ship.root);
      }
      const accent = entity === own ? this.ownAccent : this.otherAccent;
      for (const mesh of ship.accents) mesh.material = accent;
      ship.root.position.copy(entity.position);
      ship.root.quaternion.copy(entity.orientation);
    }

    for (const [id, ship] of this.ships) {
      if (!seen.has(id)) {
        this.world.remove(ship.root);
        this.ships.delete(id);
      }
    }
  }

  private async loadShipModel(): Promise<void> {
    try {
      const gltf = await new GLTFLoader().loadAsync(SHIP_MODEL_URL);
      this.shipModel = gltf.scene;
      for (const ship of this.ships.values()) this.setBody(ship);
    } catch (err) {
      console.error(`Couldn't load ${SHIP_MODEL_URL}; ships stay as placeholders.`, err);
    }
  }

  /** Gives a ship the model's body, or the placeholder cone until the model loads. */
  private setBody(ship: ShipVisual): void {
    ship.root.clear();
    if (!this.shipModel) {
      const cone = new THREE.Mesh(this.placeholderGeometry);
      ship.root.add(cone);
      ship.accents = [cone];
      return;
    }
    const body = this.shipModel.clone();
    ship.root.add(body);
    ship.accents = [];
    body.traverse((obj) => {
      if (obj instanceof THREE.Mesh && isAccent(obj.material)) ship.accents.push(obj);
    });
  }

  private resize(): void {
    const { innerWidth: width, innerHeight: height } = window;
    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(width, height);
  }
}

function isAccent(material: THREE.Material | THREE.Material[]): boolean {
  return !Array.isArray(material) && material.name === ACCENT_MATERIAL;
}
