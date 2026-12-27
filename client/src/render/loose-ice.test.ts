import * as THREE from "three";
import { describe, expect, it } from "vite-plus/test";

import { type FacePlace, faceSurface } from "./face-surface";
import { LooseIce } from "./loose-ice";

describe("the loose ice on a face", () => {
  const face = { at: [40, 0, 0], right: [0, 0, -1], up: [0, 1, 0] } satisfies FacePlace;
  const surface = faceSurface(new THREE.IcosahedronGeometry(1, 24), 40, face);
  const ice = new LooseIce(face, surface, 7);
  const mesh = ice.root.children[0] as THREE.InstancedMesh;

  it("follows the cells that come loose and the share that is left", () => {
    ice.show([0, 0, 0, 0, 0, 0, 0, 0], 1);
    expect([mesh.count, mesh.visible]).toEqual([0, false]);
    ice.show([255, 0, 0, 0, 0, 0, 0, 0], 1);
    expect([mesh.count, mesh.visible]).toEqual([24, true]);
    ice.show([255, 0, 0, 0, 0, 0, 0, 1], 1);
    expect(mesh.count).toBe(27);
    ice.show([255, 255, 255, 255, 255, 255, 255, 255], 0.5);
    expect(mesh.count).toBe(96);
    ice.show([255, 255, 255, 255, 255, 255, 255, 255], 0);
    expect(mesh.visible).toBe(false);
  });

  it("only compares the rows while nothing changes", () => {
    let reads = 0;
    const rows = () =>
      new Proxy([255, 15, 0, 0, 0, 0, 0, 0], {
        get(cells, key, receiver) {
          if (typeof key === "string" && /^\d+$/.test(key)) reads++;
          return Reflect.get(cells, key, receiver);
        },
      });
    ice.show(rows(), 1);
    const { version } = mesh.instanceMatrix;
    reads = 0;
    ice.show(rows(), 0.999);
    expect(mesh.instanceMatrix.version).toBe(version);
    expect(reads).toBeLessThanOrEqual(16);
  });
});
