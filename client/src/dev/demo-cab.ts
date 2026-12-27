import * as THREE from "three";

import type { ControlRegistry } from "../game/cab-controls";
import type { Model } from "../render/models";

/**
 * Stand-in cab parts for development, added with `?demo` in the page's
 * address: a row of switches over the pilot's screens and, over the pilot's
 * knees, a screen that opens the demo panel (ui/DemoScreen.svelte). The parts
 * are built the way the tug model exports its own, with the vertices baked in
 * the tug's frame, and a production build has none of them.
 */
export function addDemoCab(model: Model, controls: ControlRegistry): void {
  const plastic = new THREE.MeshStandardMaterial({ color: 0x8a8f94, roughness: 0.6 });
  const cap = new THREE.MeshStandardMaterial({ color: 0xc9a13b, roughness: 0.5 });
  const button = (x: number) => new THREE.BoxGeometry(0.05, 0.05, 0.03).translate(x, 1.0, -6.95);

  // A control in two materials reaches the client as a group of two meshes.
  const assist = named(new THREE.Group(), "Control · Demo · Assist");
  assist.add(
    new THREE.Mesh(button(-5.75), plastic),
    new THREE.Mesh(new THREE.BoxGeometry(0.03, 0.03, 0.02).translate(-5.75, 1.0, -6.93), cap),
  );
  model.scene.add(
    assist,
    named(new THREE.Mesh(button(-5.6), plastic), "Control · Demo · Auto-cutter"),
    named(new THREE.Mesh(button(-5.45), plastic), "Control · Demo · Despin"),
    named(new THREE.Mesh(button(-5.3), plastic), "Control · Demo · Unregistered"),
    named(new THREE.Mesh(screenGeometry(), screenMaterial()), "Screen · Pilot · Demo"),
  );

  controls.register("Control · Demo · Assist", {
    label: ({ myShip }) => `Flight assist · ${myShip?.assist ? "on" : "off"}`,
    seats: ["pilot"],
    press: () => ({ kind: "assist" }),
  });
  controls.register("Control · Demo · Auto-cutter", {
    label: "Auto-cutter",
    seats: ["cutter"],
    press: () => ({ kind: "autoCutter" }),
  });
  controls.register("Control · Demo · Despin", {
    label: "Despin",
    blocked: ({ myShip }) => (myShip?.catch ? null : "No block near the deck"),
    press: () => ({ kind: "despin" }),
  });
  controls.registerScreen("Screen · Pilot · Demo", { label: "Demo screen", seats: ["pilot"] });
}

/** Names `obj` as GLTFLoader does: the model's name in `userData`, and one without spaces on the object. */
function named<T extends THREE.Object3D>(obj: T, name: string): T {
  obj.userData.name = name;
  obj.name = THREE.PropertyBinding.sanitizeNodeName(name);
  return obj;
}

/** A thin slab over the pilot's knees, under their Main screen and square to their eyes. */
function screenGeometry(): THREE.BufferGeometry {
  const tilt = new THREE.Matrix4().makeRotationX(-Math.PI / 4);
  return new THREE.BoxGeometry(0.48, 0.31, 0.01).applyMatrix4(tilt).translate(-5.53, 0.55, -6.74);
}

/** A test card, so a panel over the screen can be checked against the screen's edges. */
function screenMaterial(): THREE.Material {
  const canvas = document.createElement("canvas");
  canvas.width = 480;
  canvas.height = 310;
  const ink = canvas.getContext("2d")!;
  ink.fillStyle = "#04141c";
  ink.fillRect(0, 0, 480, 310);
  ink.strokeStyle = "#4fd1ff";
  ink.lineWidth = 4;
  ink.strokeRect(2, 2, 476, 306);
  ink.beginPath();
  ink.moveTo(0, 0);
  ink.lineTo(480, 310);
  ink.moveTo(480, 0);
  ink.lineTo(0, 310);
  ink.stroke();
  const map = new THREE.CanvasTexture(canvas);
  map.colorSpace = THREE.SRGBColorSpace;
  return new THREE.MeshBasicMaterial({ map });
}
