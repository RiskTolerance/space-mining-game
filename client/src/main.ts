import "./style.css";

import { mount } from "svelte";
import { Quaternion, Vector3 } from "three";

import { Attitude } from "./game/attitude";
import { controls, holder, otherSeat, SEATS } from "./game/crew";
import { CutterInput, type CutterSettings, settingsChanged } from "./game/cutter";
import { held } from "./game/dock";
import { AsteroidField } from "./game/field";
import { totalTonnes } from "./game/resources";
import { type Frame, SnapshotBuffer } from "./game/snapshots";
import { Look, MOUSE_SENSITIVITY } from "./game/look";
import { pickTarget, type Target } from "./game/targeting";
import { boostHeld, firingHeld, Keyboard, movementAxes } from "./input/keyboard";
import { Pointer } from "./input/pointer";
import { Connection } from "./net/connection";
import type { CutterJob } from "./net/protocol/CutterJob";
import type { EntityId } from "./net/protocol/EntityId";
import type { PlayerId } from "./net/protocol/PlayerId";
import { PROTOCOL_VERSION } from "./net/protocol/ProtocolVersion";
import type { Resource } from "./net/protocol/Resource";
import type { Rules } from "./net/protocol/Rules";
import type { ScanState } from "./net/protocol/ScanState";
import type { Vec3 } from "./net/protocol/Vec3";
import { loadModel } from "./render/models";
import { View } from "./render/view";
import App from "./ui/App.svelte";
import { CATCH_NEAR } from "./ui/cutting";
import { buildMarkers, type MarkerInput } from "./ui/markers";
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
// Until they load, tugs show only their plumes and beams, and the Meridian
// its lights and delivery zone.
loadModel("tug")
  .then((model) => view.setTugModel(model))
  .catch((err: unknown) => console.error("Couldn't load the tug model", err));
loadModel("meridian")
  .then((model) => view.setMeridianModel(model))
  .catch((err: unknown) => console.error("Couldn't load the Meridian model", err));
const ui = new Ui();
mount(App, { target: element("ui"), props: { ui } });
const keys = new Keyboard(window);
// The mouse is for looking; while a menu is open it's for the menu.
const pointer = new Pointer(view.canvas, () => !ui.showSettings);
const look = new Look();
const attitude = new Attitude();
const snapshots = new SnapshotBuffer();
const field = new AsteroidField();
const cutter = new CutterInput();
/** Each tug's last scan, by tug. */
const scans = new Map<EntityId, ScanState | null>();
/** What each freed block is made of, kept after it's caught so effects can colour it. */
const blockResources = new Map<EntityId, Resource>();
/** Mouse-wheel notches since the last frame (positive: focus further out). */
let wheel = 0;
view.canvas.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    wheel -= Math.sign(e.deltaY);
  },
  { passive: false },
);

let playerId: PlayerId | null = null;
let rules: Rules | null = null;
/** Don't send input faster than the server ticks; `welcome` says how fast that is. */
let inputIntervalMs = 1000 / 30;
let tickSeconds = 1 / 30;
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
}
const NO_INPUT: SentInput = { thrust: [0, 0, 0], aim: [0, 0, 0], boost: false };
let lastInput = NO_INPUT;
let lastInputAt = -Infinity;
let lastCutter: CutterSettings | null = null;
let lastCutterAt = -Infinity;

/** Which controls the local player works this frame. */
interface Control {
  /** Aboard a tug that the Meridian isn't holding. */
  flying: boolean;
  /** The flight keys fly: sitting in the pilot seat. */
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
        tickSeconds = 1 / msg.tickRate;
        full = false;
        view.setRules(msg.rules);
        snapshots.reset(msg.tickRate);
        field.clear();
        scans.clear();
        blockResources.clear();
        lastCutter = null;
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
        field.replace(msg.asteroids, msg.landmarks, msg.tick);
        for (const { ship, scan } of msg.scans) scans.set(ship, scan);
        break;
      case "scan":
        scans.set(msg.ship, msg.scan);
        break;
      case "snapshot":
        field.update(msg.asteroids, msg.tick);
        for (const block of msg.blocks) blockResources.set(block.id, block.resource);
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
function sendInput(now: number, control: Control): void {
  const fly = control.flying && control.pilot;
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
  };
  const same =
    !reseated &&
    input.boost === lastInput.boost &&
    near(input.thrust, lastInput.thrust) &&
    near(input.aim, lastInput.aim);
  if (same) return;
  if (connection.send({ type: "input", ...input })) {
    lastInput = input;
    lastInputAt = now;
    lastControlKey = control.key;
  }
}

/** Sends the cutter seat's settings when they change, at most once a tick. */
function sendCutter(now: number): void {
  const settings = cutter.settings();
  if (lastCutter && !settingsChanged(settings, lastCutter)) return;
  if (now - lastCutterAt < inputIntervalMs) return;
  if (connection.send({ type: "cutter", ...settings })) {
    lastCutter = settings;
    lastCutterAt = now;
  }
}

function near(a: Vec3, b: Vec3): boolean {
  return a.every((v, i) => Math.abs(v - b[i]!) < 1e-3);
}

let target: Target | null = null;
let lastHudAt = -Infinity;
/** The own tug's cutting head, in world coordinates: range and arc are measured from it. */
const cuttingHead = new Vector3();
const aim = new Vector3();
const nose = new Vector3();
const eye = new Vector3();
const blockAt = new Vector3();
const captureAt = new Vector3();
const spotAt = new Vector3();
const aimMark = new Vector3();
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
  const launchKey = keys.wasPressed("KeyL");
  const scanKey = keys.wasPressed("KeyF");
  const pick = ["Digit1", "Digit2", "Digit3"].findIndex((code) => keys.wasPressed(code));
  const toggleAuto = keys.wasPressed("KeyC");
  const stopKey = keys.wasPressed("Backspace");
  const despinKey = keys.wasPressed("KeyG");
  const notches = wheel;
  wheel = 0;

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
  const berthed = myShip === null || held(myShip.dock);
  const flying = !berthed && ownShip !== undefined;
  const canPilot = me !== null && myShip !== null && controls(myShip, me.id, "pilot");
  const canCut = me !== null && myShip !== null && controls(myShip, me.id, "cutter");
  // The seat you sit in decides your keys: a solo player in the cutter seat
  // cuts by hand while the flight computer holds the tug.
  const flies = canPilot && me?.seat === "pilot";
  const myScan = myShip ? (scans.get(myShip.id) ?? null) : null;
  const load = myShip ? totalTonnes(myShip.cargo) : 0;
  const hauling = rules !== null && load >= rules.cargoCapacity - 1e-6;

  if (toggleAssist && canPilot && myShip) {
    // The tug holds the setting, so this works from whatever is in force now.
    connection.send({ type: "assist", on: !myShip.assist });
  }
  if (launchKey && canPilot && myShip?.dock === "docked") connection.send({ type: "launch" });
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
    if (berthed || !snapshots.latestOrientation(ownShip.id, serverAttitude)) {
      serverAttitude.copy(ownShip.orientation);
    }
    attitude.update(dt, serverAttitude, intent.thrust, intent.aim, berthed, rules);
    ownShip.orientation.copy(attitude.orientation);
  }
  if (seatKey !== lastSeatKey) {
    lastSeatKey = seatKey;
    if (ownShip) look.reset(ownShip.orientation);
  }
  if (berthed && ownShip) look.ride(ownShip.orientation);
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
      tickSeconds,
      dockEmphasis: hauling || mission?.phase === "recall" ? 1 : load > 0 ? 0.5 : 0,
    },
    dt,
    now,
  );

  target = null;
  if (flying && ownShip && myShip && rules) {
    cuttingHead
      .fromArray(rules.cuttingHead)
      .applyQuaternion(ownShip.orientation)
      .add(ownShip.position);
    const laser = {
      range: rules.beamRange,
      arc: rules.laserArc,
      nose: nose.set(0, 0, -1).applyQuaternion(ownShip.orientation),
    };
    // Hold on to the rock being cut; otherwise follow the line of sight.
    const job = myShip.cutting.mode === "kerf" ? myShip.cutting.target : null;
    if (canCut) {
      target = pickTarget(field, cuttingHead, look.forward(aim), laser, job);
    } else if (job !== null) {
      // A pilot with a cutter aboard sees the rock being cut, and nothing else.
      const cut = pickTarget(field, cuttingHead, look.forward(aim), laser, job);
      target = cut?.asteroid.id === job ? cut : null;
    }
    // Measured to the rock as drawn, as the server measures it, not to its
    // bounding sphere: a long rock's side can be well inside that.
    const drawn = target ? view.rock(target.asteroid.id)?.surface(cuttingHead) : undefined;
    if (target && drawn) {
      const distance = drawn.distanceTo(cuttingHead);
      target = { ...target, distance, inRange: distance <= laser.range };
    }
  }
  sendInput(now, {
    flying,
    pilot: flies,
    cutter: canCut,
    key: me ? `${me.ship}:${me.seat}:${canPilot}:${canCut}` : "",
  });

  // The cutter: scan, pick a block, and run the beam (or hand it to the auto-cutter).
  if (myShip) cutter.follow(myShip.cutting);
  if (flying && canCut && myShip && rules) {
    const cutting = myShip.cutting;
    const job = (j: CutterJob) => connection.send({ type: "cutterJob", job: j });
    if (scanKey && target?.inRange && target.inArc) job({ kind: "scan", rock: target.asteroid.id });
    const plan = pick >= 0 ? myScan?.blocks[pick] : undefined;
    if (plan && myScan) job({ kind: "kerf", rock: myScan.rock, block: pick });
    if (toggleAuto) job({ kind: "auto", on: !cutting.auto });
    if (stopKey && cutting.mode !== "idle") job({ kind: "stop" });
    if (despinKey && myShip.catch) job({ kind: "despin", block: myShip.catch.block });
    if (!cutting.auto) {
      if (me?.seat === "cutter") cutter.adjust(keys, dt, notches, rules.cutter);
      cutter.firing = firingHeld(keys);
      const block =
        cutting.mode === "despin"
          ? frame?.entities.find((e) => e.id === cutting.target)
          : undefined;
      if (block)
        cutter.aimAlong(view.cameraWorld(eye), look.forward(aim), blockAt.copy(block.position));
      sendCutter(now);
    }
  } else {
    lastCutter = null;
  }

  const events = snapshots.takeEvents();
  if (events.length > 0) view.playEvents(events, blockResources);

  // The way home: to the delivery zone, then to our tug's own berth.
  let dock: MarkerInput["dock"] = null;
  if (mothership && rules && ownShip && myShip) {
    const inWorld = (local: Vec3) =>
      new Vector3()
        .fromArray(local)
        .applyQuaternion(mothership.orientation)
        .add(mothership.position);
    const zone = inWorld(rules.dockOffset);
    const berth = rules.berths[myShip.tug];
    dock = {
      phase: myShip.dock,
      position: myShip.dock === "out" || !berth ? zone : inWorld(berth),
      distance: Math.max(zone.distanceTo(ownShip.position) - rules.dockRange, 0),
    };
  }

  // The cutter's marks: the free block nearest the deck (or the one being
  // despun), the deck's catch point while it's near, the spot and the despin aim.
  const cutting = flying ? (myShip?.cutting ?? null) : null;
  const near = flying ? (myShip?.catch ?? null) : null;
  const blockId = cutting?.mode === "despin" ? cutting.target : (near?.block ?? null);
  const blockEntity = blockId !== null ? frame?.entities.find((e) => e.id === blockId) : undefined;
  const blockState = blockId !== null ? frame?.blocks.find((b) => b.id === blockId) : undefined;
  const watched = near?.block === blockId ? near : null;
  ui.markers = buildMarkers(view, {
    target,
    scanned: myScan?.rock ?? null,
    cut:
      cutting?.mode === "kerf" && cutting.target !== null
        ? { rock: cutting.target, progress: cutting.progress }
        : null,
    block:
      blockEntity && blockState && ownShip
        ? {
            position: blockEntity.position,
            radius: Math.hypot(...blockState.halfExtents),
            resource: blockState.resource,
            mass: blockState.mass,
            speed: blockEntity.velocity.distanceTo(ownShip.velocity),
            distance: watched?.distance ?? null,
            check: watched?.check ?? null,
            despinning: cutting?.mode === "despin",
          }
        : null,
    capture:
      near && near.distance <= CATCH_NEAR && ownShip && rules
        ? {
            position: captureAt
              .fromArray(rules.catchPoint)
              .applyQuaternion(ownShip.orientation)
              .add(ownShip.position),
            ready: near.check === "ready",
          }
        : null,
    spot:
      cutting?.mode === "kerf" && cutting.spotAt
        ? { position: spotAt.fromArray(cutting.spotAt), rock: cutting.target, live: cutting.firing }
        : null,
    despinAim:
      cutting?.mode === "despin" && cutting.aim && blockEntity
        ? aimMark.fromArray(cutting.aim).add(blockEntity.position)
        : null,
    dock: flying ? dock : null,
    dockUrgent: hauling || mission?.phase === "recall",
    tugs: ships
      .filter((s) => s.id !== ownShipId && !held(s.dock))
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
    seat: me?.seat ?? null,
    scan: myScan,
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
