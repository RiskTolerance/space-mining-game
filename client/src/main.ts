import "./style.css";

import { mount } from "svelte";
import { Quaternion, Vector3 } from "three";

import { Attitude } from "./game/attitude";
import { controls, holder, otherSeat, SEATS } from "./game/crew";
import { AsteroidField } from "./game/field";
import { totalTonnes } from "./game/resources";
import { type Frame, SnapshotBuffer } from "./game/snapshots";
import { Look, MOUSE_SENSITIVITY } from "./game/look";
import { pickTarget, type Target } from "./game/targeting";
import { boostHeld, Keyboard, miningHeld, movementAxes } from "./input/keyboard";
import { Pointer } from "./input/pointer";
import { Connection } from "./net/connection";
import type { EntityId } from "./net/protocol/EntityId";
import type { PlayerId } from "./net/protocol/PlayerId";
import { PROTOCOL_VERSION } from "./net/protocol/ProtocolVersion";
import type { Rules } from "./net/protocol/Rules";
import type { Vec3 } from "./net/protocol/Vec3";
import { loadModel } from "./render/models";
import { View } from "./render/view";
import App from "./ui/App.svelte";
import { buildMarkers } from "./ui/markers";
import { bloomLevel, renderPixels } from "./ui/settings";
import { Ui } from "./ui/state.svelte";

/** Wait this long before retrying when the crew is full. */
const FULL_RETRY_MS = 5000;
/** Wait this long before retrying a server built for a different protocol. */
const MISMATCH_RETRY_MS = 5000;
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
// Until it loads, tugs show only their plumes and beams.
loadModel("tug")
  .then((model) => view.setTugModel(model))
  .catch((err: unknown) => console.error("Couldn't load the tug model", err));
const ui = new Ui();
mount(App, { target: element("ui"), props: { ui } });
const keys = new Keyboard(window);
// The mouse is for looking; while a menu is open it's for the menu.
const pointer = new Pointer(view.canvas, () => !ui.showSettings);
const look = new Look();
const attitude = new Attitude();
const snapshots = new SnapshotBuffer();
const field = new AsteroidField();

let playerId: PlayerId | null = null;
let rules: Rules | null = null;
/** Don't send input faster than the server ticks; `welcome` says how fast that is. */
let inputIntervalMs = 1000 / 30;
let full = false;
/** Set while the server speaks a different protocol version; we don't play then. */
let mismatch: { server: number; client: number } | null = null;
/**
 * Whether this connection got as far as `welcome` or `full`. One that closes
 * without either found no server, so what the last one said no longer holds.
 */
let answered = false;
/** The last world state drawn; reused when no newer snapshot has arrived. */
let lastFrame: Frame | null = null;
/** Our tug, remembered while disconnected so the view stays put. */
let lastOwnShip: EntityId | null = null;

interface SentInput {
  thrust: Vec3;
  aim: Vec3;
  boost: boolean;
  mine: EntityId | null;
}
const NO_INPUT: SentInput = { thrust: [0, 0, 0], aim: [0, 0, 0], boost: false, mine: null };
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
/** Which seat of which tug the view is in; a new one starts looking straight ahead. */
let lastSeatKey = "";
/**
 * What this client is asking the tug to do this frame, sent or not (input
 * goes out at most once a tick). The attitude prediction runs on it.
 */
const intent = { thrust: new Vector3(), aim: new Vector3() };

const connection = new Connection(serverUrl(), {
  onMessage(msg) {
    if (mismatch && msg.type !== "welcome") return;
    switch (msg.type) {
      case "welcome":
        answered = true;
        if (msg.protocolVersion !== PROTOCOL_VERSION) {
          // Misreading the other side's messages would fail in confusing ways.
          mismatch = { server: msg.protocolVersion, client: PROTOCOL_VERSION };
          playerId = null;
          connection.reconnectLater(MISMATCH_RETRY_MS);
          break;
        }
        mismatch = null;
        playerId = msg.playerId;
        rules = msg.rules;
        inputIntervalMs = 1000 / msg.tickRate;
        full = false;
        view.setRules(msg.rules);
        snapshots.reset(msg.tickRate);
        field.clear();
        lastInput = NO_INPUT; // fresh seat on the server
        lastControlKey = "";
        lastSeatKey = "";
        lastFrame = null; // the old world, read with the new player id, would mislead
        lastOwnShip = null;
        break;
      case "full":
        answered = true;
        full = true;
        connection.holdOff(FULL_RETRY_MS);
        break;
      case "field":
        field.replace(msg.asteroids, msg.landmarks);
        break;
      case "snapshot":
        field.update(msg.asteroids);
        snapshots.push(msg, performance.now());
        break;
    }
  },
  onStatus(status) {
    if (status === "connecting") answered = false;
    if (status !== "open") playerId = null;
    if (status === "closed" && !answered) {
      full = false;
      mismatch = null;
    }
  },
});
connection.connect();

/**
 * Lets go of every control at once and tells the server straight away. Used
 * when the tab loses focus or is hidden: the frame loop that normally sends
 * input stops in a hidden tab, which would leave the tug burning.
 */
function releaseControls(): void {
  keys.releaseAll();
  if (connection.send({ type: "input", ...NO_INPUT })) {
    lastInput = NO_INPUT;
    lastInputAt = performance.now();
  }
}
window.addEventListener("blur", releaseControls);
document.addEventListener("visibilitychange", () => {
  if (document.hidden) releaseControls();
});

// Dev-only handle for poking at state from the console.
if (import.meta.env.DEV) {
  Object.assign(window, { game: { view, field, snapshots, keys, look, attitude } });
}

/**
 * Sends the control state when it changes, at most once per tick. Only the
 * parts this seat controls are filled in; the server ignores the rest anyway.
 * A seat change makes the server drop what that seat was doing, so the new
 * state goes out straight away.
 */
function sendInput(now: number, target: Target | null, control: Control): void {
  const fly = control.flying && control.pilot;
  const cut = control.flying && control.cutter;
  // Thrust is relative to where you look, not to the tug: W burns toward
  // your line of sight, and the nose swings round onto it.
  if (fly) movementAxes(keys, intent.thrust).applyQuaternion(look.gaze);
  else intent.thrust.set(0, 0, 0);
  // The nose follows the aim only while thrusting, so leave it out otherwise:
  // looking around shouldn't send anything.
  if (intent.thrust.lengthSq() > 0) look.forward(intent.aim);
  else intent.aim.set(0, 0, 0);

  const reseated = control.key !== lastControlKey;
  if (!reseated && now - lastInputAt < inputIntervalMs) return;
  const input: SentInput = {
    thrust: intent.thrust.toArray(),
    aim: intent.aim.toArray(),
    boost: fly && boostHeld(keys),
    mine: cut && miningHeld(keys) && target?.inRange && target.inArc ? target.asteroid.id : null,
  };
  const same =
    !reseated &&
    input.boost === lastInput.boost &&
    input.mine === lastInput.mine &&
    near(input.thrust, lastInput.thrust) &&
    near(input.aim, lastInput.aim);
  if (same) return;
  if (connection.send({ type: "input", ...input })) {
    lastInput = input;
    lastInputAt = now;
    lastControlKey = control.key;
  }
}

function near(a: Vec3, b: Vec3): boolean {
  return a.every((v, i) => Math.abs(v - b[i]!) < 1e-3);
}

let target: Target | null = null;
let lastHudAt = -Infinity;
const shipPosition = new Vector3();
const aim = new Vector3();
const nose = new Vector3();
const serverAttitude = new Quaternion();

view.start((dt, now) => {
  if (keys.wasPressed("Backquote")) ui.showDebug = !ui.showDebug;
  if (keys.wasPressed("Escape")) ui.showSettings = !ui.showSettings;
  if (ui.showSettings) pointer.release();
  if (ui.pointerLocked !== pointer.locked) ui.pointerLocked = pointer.locked;
  view.setMaxRenderPixels(renderPixels(ui.settings.resolution));
  const bloom = bloomLevel(ui.settings.bloom);
  view.setBloom(bloom.strength, bloom.glare);
  view.setLighting(ui.settings.lighting);
  // Read every frame so a press can't linger until the next time it's allowed.
  const switchSeat = keys.wasPressed("Tab");
  const changeTug = keys.wasPressed("KeyT");
  const toggleAssist = keys.wasPressed("KeyX");

  const frame = snapshots.sample(now) ?? lastFrame;
  lastFrame = frame;
  const players = frame?.players ?? [];
  const ships = frame?.ships ?? [];
  const me = players.find((p) => p.id === playerId) ?? null;
  if (me) lastOwnShip = me.ship;
  const ownShipId = me?.ship ?? lastOwnShip;
  const myShip = me ? (ships.find((s) => s.id === me.ship) ?? null) : null;
  const ownShip = me ? frame?.entities.find((e) => e.id === me.ship) : undefined;
  const mothership = frame?.entities.find((e) => e.kind === "mothership");
  const mission = frame?.mission ?? null;
  const flying = myShip !== null && !myShip.docked && ownShip !== undefined;
  const canPilot = me !== null && myShip !== null && controls(myShip, me.id, "pilot");
  const canCut = me !== null && myShip !== null && controls(myShip, me.id, "cutter");
  const load = myShip ? totalTonnes(myShip.cargo) : 0;
  const hauling = rules !== null && load >= rules.cargoCapacity - 1e-6;

  if (toggleAssist && canPilot && myShip) {
    // The tug holds the setting, so this works from whatever is in force now.
    connection.send({ type: "assist", on: !myShip.assist });
  }
  if (me && switchSeat) {
    connection.send({ type: "takeSeat", ship: me.ship, seat: otherSeat(me.seat) });
  }
  if (me && changeTug) {
    // The server refuses unless both tugs are at the Meridian.
    const other = ships.find((s) => s.id !== me.ship);
    const seat = other && SEATS.find((s) => holder(other, s) === null);
    if (other && seat) connection.send({ type: "takeSeat", ship: other.id, seat });
  }

  // Our tug's attitude, predicted from what we're asking of it (see Attitude).
  // Everything downstream, the camera and the laser's arc included, uses it.
  const seatKey = me && ownShip ? `${me.ship}:${me.seat}` : "";
  if (seatKey !== lastSeatKey) attitude.reset();
  if (ownShip && rules) {
    if (!snapshots.latestOrientation(ownShip.id, serverAttitude)) {
      serverAttitude.copy(ownShip.orientation);
    }
    attitude.update(dt, serverAttitude, intent.thrust, intent.aim, myShip?.docked ?? true, rules);
    ownShip.orientation.copy(attitude.orientation);
  }
  if (seatKey !== lastSeatKey) {
    lastSeatKey = seatKey;
    if (ownShip) look.reset(ownShip.orientation);
  }
  const mouse = pointer.take();
  look.update(
    mouse.dx * MOUSE_SENSITIVITY,
    mouse.dy * MOUSE_SENSITIVITY,
    ownShip ? ownShip.orientation : null,
  );

  view.sync(
    {
      frame,
      ownShip: ownShipId,
      seat:
        me && ownShip ? { seat: me.seat, head: look.head, attitude: ownShip.orientation } : null,
      gaze: look.gaze,
      field,
      dockEmphasis: hauling || mission?.phase === "recall" ? 1 : load > 0 ? 0.5 : 0,
    },
    dt,
    now,
  );

  target = null;
  if (flying && ownShip && myShip && rules) {
    shipPosition.copy(ownShip.position);
    const laser = {
      range: rules.miningRange,
      arc: rules.laserArc,
      nose: nose.set(0, 0, -1).applyQuaternion(ownShip.orientation),
    };
    if (canCut) {
      // Hold on to the rock only while the laser is cutting it; otherwise follow
      // the line of sight, or a neighbouring rock would steal the next cut.
      const cutting = miningHeld(keys) ? myShip.mining : null;
      target = pickTarget(field, shipPosition, look.forward(aim), laser, cutting);
    } else if (myShip.mining !== null) {
      // A pilot with a cutter aboard sees the rock being cut, and nothing else.
      const cut = pickTarget(field, shipPosition, look.forward(aim), laser, myShip.mining);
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
    cutting: target !== null && myShip?.mining === target.asteroid.id,
    dock: flying ? dock : null,
    dockUrgent: hauling || mission?.phase === "recall",
    tugs: ships
      .filter((s) => s.id !== ownShipId && !s.docked)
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
    mismatch,
    rules,
    playerId,
    players,
    ships,
    mission,
    speed: ownShip?.velocity.length() ?? 0,
    target,
    dockDistance: dock?.distance ?? null,
    renderSize: view.renderSize,
    nativeSize: view.nativeSize,
    debug: {
      rttMs: connection.rttMs,
      tick: snapshots.latestTick,
      frame: { ...view.frameStats },
      entities: frame?.entities.length ?? 0,
      asteroids: field.asteroids.size,
    },
  };
});
