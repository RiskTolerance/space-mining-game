import "./style.css";

import { mount } from "svelte";
import { Vector3 } from "three";

import { controls, holder, otherSeat, SEATS } from "./game/crew";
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
const NO_INPUT: SentInput = { thrust: [0, 0, 0], boost: false, mine: null };
let lastInput = NO_INPUT;
let lastInputAt = -Infinity;

/** Which controls the local player works this frame. */
interface Control {
  /** Aboard a tug that's out of the bay. */
  flying: boolean;
  pilot: boolean;
  cutter: boolean;
  /** Changes whenever the seat or what it controls does. */
  key: string;
}
let lastControlKey = "";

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
        lastInput = NO_INPUT; // fresh seat on the server
        lastControlKey = "";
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

/**
 * Sends the control state when it changes, at most once per tick. Only the
 * parts this seat controls are filled in; the server ignores the rest anyway.
 * A seat change makes the server drop what that seat was doing, so the new
 * state goes out straight away.
 */
function sendInput(now: number, target: Target | null, control: Control): void {
  const reseated = control.key !== lastControlKey;
  if (!reseated && now - lastInputAt < INPUT_INTERVAL_MS) return;
  const fly = control.flying && control.pilot;
  const cut = control.flying && control.cutter;
  const input: SentInput = {
    thrust: fly
      ? movementAxes(keys, new Vector3()).applyQuaternion(view.camera.quaternion).toArray()
      : NO_INPUT.thrust,
    boost: fly && boostHeld(keys),
    mine: cut && miningHeld(keys) && target?.inRange ? target.asteroid.id : null,
  };
  const same =
    !reseated &&
    input.boost === lastInput.boost &&
    input.mine === lastInput.mine &&
    input.thrust.every((v, i) => Math.abs(v - lastInput.thrust[i]!) < 1e-3);
  if (same) return;
  if (connection.send({ type: "input", ...input })) {
    lastInput = input;
    lastInputAt = now;
    lastControlKey = control.key;
  }
}

let target: Target | null = null;
let lastFrame: Frame | null = null;
let lastHudAt = -Infinity;
const shipPosition = new Vector3();
const aim = new Vector3();

view.start((dt, now) => {
  if (keys.wasPressed("Backquote")) ui.showDebug = !ui.showDebug;
  // Read every frame so a press can't linger until the next time it's allowed.
  const switchSeat = keys.wasPressed("Tab");
  const changeTug = keys.wasPressed("KeyT");

  const frame = snapshots.sample(now) ?? lastFrame;
  lastFrame = frame;
  const players = frame?.players ?? [];
  const ships = frame?.ships ?? [];
  const me = players.find((p) => p.id === playerId) ?? null;
  const myShip = me ? (ships.find((s) => s.id === me.ship) ?? null) : null;
  const ownShip = me ? frame?.entities.find((e) => e.id === me.ship) : undefined;
  const mothership = frame?.entities.find((e) => e.kind === "mothership");
  const mission = frame?.mission ?? null;
  const flying = myShip !== null && !myShip.docked && ownShip !== undefined;
  const canPilot = me !== null && myShip !== null && controls(myShip, me.id, "pilot");
  const canCut = me !== null && myShip !== null && controls(myShip, me.id, "cutter");
  const load = myShip ? totalTonnes(myShip.cargo) : 0;
  const hauling = rules !== null && load >= rules.cargoCapacity - 1e-6;

  if (me && switchSeat) {
    connection.send({ type: "takeSeat", ship: me.ship, seat: otherSeat(me.seat) });
  }
  if (me && changeTug) {
    // The server refuses unless both tugs are at the Meridian.
    const other = ships.find((s) => s.id !== me.ship);
    const seat = other && SEATS.find((s) => holder(other, s) === null);
    if (other && seat) connection.send({ type: "takeSeat", ship: other.id, seat });
  }

  view.sync(
    {
      frame,
      ownShip: me?.ship ?? null,
      field,
      dockEmphasis: hauling || mission?.phase === "recall" ? 1 : load > 0 ? 0.5 : 0,
      cinematic: mission?.phase === "departing" || mission?.phase === "complete",
    },
    dt,
    now,
  );

  target = null;
  if (flying && ownShip && myShip && rules) {
    shipPosition.copy(ownShip.position);
    if (canCut) {
      // Hold on to the rock only while the laser is cutting it; otherwise follow
      // the line of sight, or a neighbouring rock would steal the next cut.
      const cutting = miningHeld(keys) ? myShip.mining : null;
      target = pickTarget(field, shipPosition, view.aim(aim), rules.miningRange, cutting);
    } else if (myShip.mining !== null) {
      // A pilot with a cutter aboard sees the rock being cut, and nothing else.
      const cut = pickTarget(field, shipPosition, view.aim(aim), rules.miningRange, myShip.mining);
      target = cut?.asteroid.id === myShip.mining ? cut : null;
    }
  }
  sendInput(now, target, {
    flying,
    pilot: canPilot,
    cutter: canCut,
    key: me ? `${me.ship}:${me.seat}:${canPilot}:${canCut}` : "",
  });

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
    cutting:
      myShip?.mining !== null &&
      myShip?.mining !== undefined &&
      myShip.mining === target?.asteroid.id,
    dock: flying ? dock : null,
    dockUrgent: hauling || mission?.phase === "recall",
    tugs: ships
      .filter((s) => s.id !== me?.ship && !s.docked)
      .flatMap((s) => {
        const entity = frame?.entities.find((e) => e.id === s.id);
        return entity ? [{ tug: s.tug, position: entity.position }] : [];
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
    ships,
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
