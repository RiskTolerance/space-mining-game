import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";

import type { EntityFrame } from "../game/snapshots";
import type { EntityId } from "../net/protocol/EntityId";
import type { PlayerId } from "../net/protocol/PlayerId";
import { createStarfield } from "./starfield";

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
  private readonly ships = new Map<EntityId, THREE.Mesh>();

  // PLACEHOLDER ship visuals.
  private readonly shipGeometry = new THREE.ConeGeometry(1, 3, 12).rotateX(-Math.PI / 2); // tip → -Z
  private readonly ownShipMaterial = new THREE.MeshStandardMaterial({
    color: 0x4fd1ff,
    flatShading: true,
  });
  private readonly otherShipMaterial = new THREE.MeshStandardMaterial({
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
      let mesh = this.ships.get(entity.id);
      if (!mesh) {
        mesh = new THREE.Mesh(this.shipGeometry);
        this.ships.set(entity.id, mesh);
        this.world.add(mesh);
      }
      mesh.material = entity === own ? this.ownShipMaterial : this.otherShipMaterial;
      mesh.position.copy(entity.position);
      mesh.quaternion.copy(entity.orientation);
    }

    for (const [id, mesh] of this.ships) {
      if (!seen.has(id)) {
        this.world.remove(mesh);
        this.ships.delete(id);
      }
    }
  }

  private resize(): void {
    const { innerWidth: width, innerHeight: height } = window;
    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(width, height);
  }
}
