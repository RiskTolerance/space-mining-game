import "./style.css";

import { mount } from "svelte";
import { Vector3 } from "three";

import { AsteroidField } from "./game/field";
import { totalTonnes } from "./game/resources";
import { type Frame, SnapshotBuffer } from "./game/snapshots";
import { pickTarget, type Target } from "./game/targeting";
import { boostHeld, Keyboard, miningHeld, movementAxes } from "./input/keyboard";
import { Connection } from "./net/connection";
import type { EntityId } from "./net/protocol/EntityId";
import type { PlayerId } from "./net/protocol/PlayerId";
import type { Rules } from "./net/protocol/Rules";
import type { Vec3 } from "./net/protocol/Vec3";
import { View } from "./render/view";
import App from "./ui/App.svelte";
import { buildMarkers } from "./ui/markers";
import { Ui } from "./ui/state.svelte";

/** Don't send input faster than the server ticks. */
const INPUT_INTERVAL_MS = 1000 / 30;
/** Wait this long before retrying when the crew is full. */
const FULL_RETRY_MS = 5000;
/** HUD numbers refresh this often so they're readable; markers track every frame. */
const HUD_REFRESH_MS = 100;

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
const ui = new Ui();
mount(App, { target: element("ui"), props: { ui } });
const keys = new Keyboard(window);
const snapshots = new SnapshotBuffer();
const field = new AsteroidField();

let playerId: PlayerId | null = null;
let rules: Rules | null = null;
let full = false;

interface SentInput {
  thrust: Vec3;
  boost: boolean;
  mine: EntityId | null;
}
let lastInput: SentInput = { thrust: [0, 0, 0], boost: false, mine: null };
let lastInputAt = -Infinity;

const connection = new Connection(serverUrl(), {
  onMessage(msg) {
    switch (msg.type) {
      case "welcome":
        playerId = msg.playerId;
        rules = msg.rules;
        full = false;
        view.setRules(msg.rules);
        snapshots.reset(msg.tickRate);
        field.clear();
        lastInput = { thrust: [0, 0, 0], boost: false, mine: null }; // fresh ship on the server
        break;
      case "full":
        full = true;
        connection.holdOff(FULL_RETRY_MS);
        break;
      case "field":
        field.replace(msg.asteroids);
        break;
      case "snapshot":
        field.update(msg.asteroids);
        snapshots.push(msg, performance.now());
        break;
    }
  },
  onStatus(status) {
    if (status !== "open") playerId = null;
  },
});
connection.connect();

// Dev-only handle for poking at state from the console.
if (import.meta.env.DEV) {
  Object.assign(window, { game: { view, field, snapshots, keys } });
}

/** Sends the control state when it changes, at most once per tick. */
function sendInput(now: number, target: Target | null, flying: boolean): void {
  if (now - lastInputAt < INPUT_INTERVAL_MS) return;
  const thrust = flying
    ? movementAxes(keys, new Vector3()).applyQuaternion(view.camera.quaternion).toArray()
    : ([0, 0, 0] as Vec3);
  const input: SentInput = {
    thrust,
    boost: flying && boostHeld(keys),
    mine: flying && miningHeld(keys) && target?.inRange ? target.asteroid.id : null,
  };
  const same =
    input.boost === lastInput.boost &&
    input.mine === lastInput.mine &&
    input.thrust.every((v, i) => Math.abs(v - lastInput.thrust[i]!) < 1e-3);
  if (same) return;
  if (connection.send({ type: "input", ...input })) {
    lastInput = input;
    lastInputAt = now;
  }
}

let target: Target | null = null;
let lastFrame: Frame | null = null;
let lastHudAt = -Infinity;
const shipPosition = new Vector3();
const aim = new Vector3();

view.start((dt, now) => {
  if (keys.wasPressed("Backquote")) ui.showDebug = !ui.showDebug;

  const frame = snapshots.sample(now) ?? lastFrame;
  lastFrame = frame;
  const players = frame?.players ?? [];
  const me = players.find((p) => p.id === playerId) ?? null;
  const ownShip = frame?.entities.find((e) => e.owner !== null && e.owner === playerId);
  const mothership = frame?.entities.find((e) => e.kind === "mothership");
  const mission = frame?.mission ?? null;
  const flying = me !== null && !me.docked && ownShip !== undefined;
  const hauling =
    me !== null && rules !== null && totalTonnes(me.cargo) >= rules.cargoCapacity - 1e-6;

  view.sync(
    {
      frame,
      playerId,
      field,
      dockEmphasis:
        hauling || mission?.phase === "recall" ? 1 : me && totalTonnes(me.cargo) > 0 ? 0.5 : 0,
      cinematic: mission?.phase === "departing" || mission?.phase === "complete",
    },
    dt,
    now,
  );

  if (flying && ownShip && rules) {
    shipPosition.copy(ownShip.position);
    // Hold on to the rock only while the laser is cutting it; otherwise follow
    // the line of sight, or a neighbouring rock would steal the next cut.
    const cutting = miningHeld(keys) ? me.mining : null;
    target = pickTarget(field, shipPosition, view.aim(aim), rules.miningRange, cutting);
  } else {
    target = null;
  }
  sendInput(now, target, flying);

  let dock: { position: Vector3; distance: number } | null = null;
  if (mothership && rules && ownShip) {
    const position = new Vector3()
      .fromArray(rules.dockOffset)
      .applyQuaternion(mothership.orientation)
      .add(mothership.position);
    dock = {
      position,
      distance: Math.max(position.distanceTo(ownShip.position) - rules.dockRange, 0),
    };
  }

  ui.markers = buildMarkers(view, {
    target,
    cutting: me?.mining !== null && me?.mining !== undefined && me.mining === target?.asteroid.id,
    dock: flying ? dock : null,
    dockUrgent: hauling || mission?.phase === "recall",
    crew: players
      .filter((p) => p.id !== playerId && !p.docked)
      .flatMap((p) => {
        const ship = frame?.entities.find((e) => e.id === p.ship);
        return ship ? [{ slot: p.slot, position: ship.position }] : [];
      }),
  });

  if (now - lastHudAt < HUD_REFRESH_MS) return;
  lastHudAt = now;
  ui.hud = {
    status: connection.status,
    full,
    rules,
    playerId,
    players,
    mission,
    speed: ownShip?.velocity.length() ?? 0,
    target,
    dockDistance: dock?.distance ?? null,
    debug: {
      rttMs: connection.rttMs,
      tick: snapshots.latestTick,
      frame: { ...view.frameStats },
      entities: frame?.entities.length ?? 0,
      asteroids: field.asteroids.size,
    },
  };
});
