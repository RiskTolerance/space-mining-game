import * as THREE from "three";

import type { AsteroidField } from "../game/field";
import { mulberry32 } from "./noise";
import { rockMaterial, varyRock } from "./rock-material";
import { loadLandmarkShapes } from "./rock-shapes";
import type { RockTextures } from "./rock-textures";

/** Icosphere subdivisions close up, and from further than LOD_RADII radii away. */
const NEAR_DETAIL = 64;
const FAR_DETAIL = 20;
const LOD_RADII = 4;

/**
 * The level's rubble-pile landmarks: squat, boulder-strewn tops hundreds of
 * metres across. Shapes come from the server's seeds (built in a worker);
 * they cast and receive the sun's shadows. Static for the level.
 */
export class LandmarkRenderer {
  readonly group = new THREE.Group();
  private readonly textures: RockTextures;
  private generation = -1;
  /** Bumped per field, so a slow build for an old field is thrown away. */
  private build = 0;

  constructor(textures: RockTextures) {
    this.textures = textures;
  }

  sync(field: AsteroidField): void {
    if (field.generation === this.generation) return;
    this.generation = field.generation;
    const build = ++this.build;
    this.clear();
    const landmarks = field.landmarks;
    if (landmarks.length === 0) return;

    void loadLandmarkShapes([...landmarks], [NEAR_DETAIL, FAR_DETAIL]).then((shapes) => {
      if (build !== this.build) {
        for (const levels of shapes) for (const g of levels) g.dispose();
        return;
      }
      landmarks.forEach((landmark, i) => {
        const [near, far] = shapes[i]!;
        // Surface patterns at true scale: one geometry unit is the landmark's radius.
        const material = rockMaterial("landmark", this.textures, landmark.radius);
        varyRock(material, mulberry32(landmark.seed));
        const object = new THREE.LOD();
        for (const [geometry, distance] of [
          [near!, 0],
          [far!, landmark.radius * LOD_RADII],
        ] as const) {
          const mesh = new THREE.Mesh(geometry, material);
          mesh.castShadow = mesh.receiveShadow = true;
          object.addLevel(mesh, distance, 0.1);
        }
        object.position.fromArray(landmark.position);
        object.quaternion.fromArray(landmark.orientation);
        object.scale.setScalar(landmark.radius);
        this.group.add(object);
      });
    });
  }

  private clear(): void {
    let object: THREE.Object3D | undefined;
    while ((object = this.group.children[0])) {
      object.traverse((o) => {
        if (o instanceof THREE.Mesh) o.geometry.dispose();
      });
      const first = (object as THREE.LOD).levels[0]?.object as THREE.Mesh | undefined;
      (first?.material as THREE.Material | undefined)?.dispose();
      this.group.remove(object);
    }
  }
}
