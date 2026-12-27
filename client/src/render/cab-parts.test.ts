import * as THREE from "three";
import { describe, expect, it } from "vite-plus/test";

import { CabParts, findCabParts, parsePartName } from "./cab-parts";

/** An object named as GLTFLoader names it. */
function named<T extends THREE.Object3D>(obj: T, name: string): T {
  obj.userData.name = name;
  obj.name = THREE.PropertyBinding.sanitizeNodeName(name);
  return obj;
}

/** A 10 cm switch `z` m ahead of the origin. */
function box(z: number): THREE.Mesh {
  return new THREE.Mesh(new THREE.BoxGeometry(0.1, 0.1, 0.02).translate(0, 0, -z));
}

const camera = new THREE.PerspectiveCamera(70, 1, 0.02, 60);
camera.updateMatrixWorld();

describe("parsePartName", () => {
  it("reads controls and screens, and nothing else", () => {
    expect(parsePartName("Control · Flight · Assist")).toEqual({
      kind: "control",
      group: "Flight",
      title: "Assist",
    });
    expect(parsePartName("Screen · Pilot · Nav")?.kind).toBe("screen");
    expect(parsePartName("Interior · Screen face")).toBeNull();
    expect(parsePartName("Control · Flight")).toBeNull();
  });
});

describe("findCabParts", () => {
  it("gathers a part's meshes from groups, repeats and Blender's suffixes", () => {
    const root = new THREE.Group();
    const split = named(new THREE.Group(), "Control · Flight · Assist");
    split.add(box(1), box(1));
    root.add(
      split,
      named(box(1), "Control · Flight · Assist.001"),
      named(box(1), "Screen · Pilot · Nav"),
      named(box(1), "Interior · Slate"),
    );
    const parts = findCabParts(root);
    expect([...parts.keys()]).toEqual(["Control · Flight · Assist", "Screen · Pilot · Nav"]);
    expect(parts.get("Control · Flight · Assist")).toHaveLength(3);
  });
});

describe("CabParts", () => {
  it("aims at the nearest part within reach", () => {
    const parts = new CabParts();
    expect(parts.under(camera)).toBeNull();
    const tug = new THREE.Group();
    tug.add(named(box(1.2), "Control · A · Far"), named(box(0.8), "Control · A · Near"));
    parts.setModel(tug);
    expect(parts.under(camera)).toBe("Control · A · Near");
    parts.setModel(new THREE.Group().add(named(box(2), "Control · A · Out of reach")));
    expect(parts.under(camera)).toBeNull();
  });

  it("lights a part without touching the part's own material", () => {
    const parts = new CabParts();
    const mesh = named(box(1), "Control · A · B");
    const material = mesh.material;
    parts.setModel(new THREE.Group().add(mesh));
    parts.light("Control · A · B");
    const light = parts.highlight.children[0] as THREE.Mesh;
    expect(light.geometry).toBe(mesh.geometry);
    expect(mesh.material).toBe(material);
    parts.light(null);
    expect(light.geometry).not.toBe(mesh.geometry);
  });

  it("turns the light with a lever that is thrown under the reticle", () => {
    const parts = new CabParts();
    const lever = named(box(1), "Control · A · Lever");
    parts.setModel(new THREE.Group().add(lever));
    parts.light("Control · A · Lever");
    lever.rotation.z = 1;
    lever.updateMatrixWorld(true);
    parts.light("Control · A · Lever");
    expect(parts.highlight.children[0]!.matrix.equals(lever.matrixWorld)).toBe(true);
  });
});
