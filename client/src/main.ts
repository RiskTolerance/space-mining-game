import "./style.css";

import { Vector3 } from "three";

import { SnapshotBuffer } from "./game/snapshots";
import { Keyboard, movementAxes } from "./input/keyboard";
import { Connection } from "./net/connection";
import type { PlayerId } from "./net/protocol/PlayerId";
import type { Vec3 } from "./net/protocol/Vec3";
import { View } from "./render/view";
import { Hud } from "./ui/hud";

/** Don't send input faster than the server ticks. */
const INPUT_INTERVAL_MS = 1000 / 30;

function serverUrl(): string {
  if (import.meta.env.VITE_SERVER_URL) return import.meta.env.VITE_SERVER_URL;
  const scheme = location.protocol === "https:" ? "wss:" : "ws:";
  return `${scheme}//${location.host}/ws`;
}

function element(id: string): HTMLElement {
  const el = document.getElementById(id);
  if (!el) throw new Error(`#${id} missing from index.html`);
  return el;
}

const view = new View(element("app"));
const hud = new Hud(element("hud"));
const keys = new Keyboard(window);
const snapshots = new SnapshotBuffer();

let playerId: PlayerId | null = null;
let lastThrust: Vec3 = [0, 0, 0];
let lastInputAt = -Infinity;

const connection = new Connection(serverUrl(), {
  onMessage(msg) {
    switch (msg.type) {
      case "welcome":
        playerId = msg.playerId;
        snapshots.reset(msg.tickRate);
        lastThrust = [0, 0, 0]; // fresh ship on the server
        break;
      case "snapshot":
        snapshots.push(msg, performance.now());
        break;
    }
  },
  onStatus(status) {
    if (status !== "open") playerId = null;
  },
});
connection.connect();

/** Sends camera-relative movement as a world-space thrust when it changes. */
function sendInput(now: number): void {
  if (now - lastInputAt < INPUT_INTERVAL_MS) return;
  const thrust = movementAxes(keys, new Vector3())
    .applyQuaternion(view.camera.quaternion)
    .toArray();
  if (thrust.every((v, i) => Math.abs(v - lastThrust[i]!) < 1e-3)) return;
  if (connection.send({ type: "input", thrust })) {
    lastThrust = thrust;
    lastInputAt = now;
  }
}

let fps = 0;
view.start((dt, now) => {
  const entities = snapshots.sample(now);
  view.sync(entities, playerId);
  sendInput(now);

  if (dt > 0) fps += (1 / dt - fps) * 0.05;
  hud.update(
    {
      status: connection.status,
      playerId,
      rttMs: connection.rttMs,
      tick: snapshots.latestTick,
      entities: entities.length,
      fps,
    },
    now,
  );
});
