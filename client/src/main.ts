import "./style.css";

import { mount } from "svelte";
import { Vector3 } from "three";

import { hear } from "./audio/heard";
import { ShipAudio } from "./audio/ship-audio";
import { CabDisplay } from "./cab/display";
import { SwitchWatch } from "./cab/switch-watch";
import { Actions } from "./game/actions";
import { Cab } from "./game/cab";
import { ControlRegistry } from "./game/cab-controls";
import { registerCabControls } from "./game/cab-features";
import { Controls } from "./game/controls";
import { Head } from "./game/head";
import { dockEmphasis, dockPoint, faceMarks, hudState, markerInput } from "./game/hud";
import { JetWorks } from "./game/jets";
import { keysOfUse } from "./game/keys-of-use";
import { LookReport } from "./game/look-report";
import { Session } from "./game/session";
import { findRocks, type Rocks } from "./game/targeting";
import { workOf } from "./game/watch";
import { wayRound } from "./game/way-round";
import { watchActivity } from "./input/activity";
import { gameHears, InputFocus, syncTyping } from "./input/focus";
import { Keyboard } from "./input/keyboard";
import { Pointer } from "./input/pointer";
import { followPage } from "./net/connection";
import type { EntityId } from "./net/protocol/EntityId";
import { loadModel } from "./render/models";
import { View } from "./render/view";
import App from "./ui/App.svelte";
import { buildMarkers } from "./ui/markers";
import { bloomLevel, cabShakes, renderPixels } from "./ui/settings";
import { type PanelName, Ui } from "./ui/state.svelte";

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

// Who has the keyboard and mouse. Whatever takes them from flying also lets
// go of the tug's controls.
const focus = new InputFocus<PanelName>((was) => {
  ui.panels = focus.panels;
  if (was === "flying" && focus.state !== "flying") {
    controls.release();
    pointer.suspend();
  } else if (was !== "flying" && focus.state === "flying") {
    pointer.resume();
  }
});
document.addEventListener("focusin", () => syncTyping(focus));
const keys = new Keyboard(window, (code) => gameHears(focus.state, code, cab.readsScreen));
keys.watchRightButton(view.canvas);
const cabControls = new ControlRegistry();
registerCabControls(cabControls);
const audio = new ShipAudio();
const cab = new Cab(view, audio, ui, focus, cabControls);
const pointer = new Pointer(
  view.canvas,
  () => focus.state === "flying",
  () => cab.click(),
);

const head = new Head();
const session = new Session(serverUrl(), (rules) => {
  view.setRules(rules);
  controls.reset();
  head.reset();
  lookReport.reset();
  switchWatch.reset();
});
const lookReport = new LookReport((head) => session.send({ type: "look", head }));
const controls = new Controls(keys, head.course, session);
const display = new CabDisplay(view);
const switchWatch = new SwitchWatch();
const jets = new JetWorks();
const actions = new Actions(session, ui, focus, pointer, cab, display);
session.connect();
followPage(window, session);

// Until they load, tugs show only their plumes and beams, and the Meridian
// its lights and delivery zone.
loadModel("tug")
  .then(async (model) => {
    if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
      const { addDemoCab } = await import("./dev/demo-cab");
      addDemoCab(model, cabControls);
    }
    view.setTugModel(model);
    display.setModel();
  })
  .catch((err: unknown) => console.error("Couldn't load the tug model", err));
loadModel("crew")
  .then((model) => view.setCrewModel(model))
  .catch((err: unknown) => console.error("Couldn't load the crew model", err));
loadModel("meridian")
  .then((model) => view.setMeridianModel(model))
  .catch((err: unknown) => console.error("Couldn't load the Meridian model", err));

loadModel("clamshell")
  .then((model) => view.setDroneModel(model))
  .catch((err: unknown) => console.error("Couldn't load the harvester drone model", err));

watchActivity(window, () => session.send({ type: "active" }));
window.addEventListener("blur", () => controls.release());
document.addEventListener("visibilitychange", () => {
  if (document.hidden) controls.release();
});

// Dev-only handle for poking at state from the console.
if (import.meta.env.DEV) {
  const { field, snapshots } = session;
  const { look, attitude, course } = head;
  Object.assign(window, {
    game: {
      view,
      field,
      snapshots,
      keys,
      look,
      attitude,
      session,
      ui,
      focus,
      pointer,
      course,
      display,
      audio,
      jets,
    },
  });
}

let lastHudAt = -Infinity;
/** The rocks as of the last frame. */
let rocks: Rocks = { target: null, scanned: null, prospect: null };
const _sight = new Vector3();

view.start((dt, now) => {
  syncTyping(focus);
  // The browser can grant the mouse late, after a panel has taken it.
  if (focus.state !== "flying") pointer.release();
  if (ui.pointerLocked !== pointer.locked) ui.pointerLocked = pointer.locked;
  view.setMaxRenderPixels(renderPixels(ui.settings.resolution));
  const bloom = bloomLevel(ui.settings.bloom);
  view.setBloom(bloom.strength, bloom.glare);
  view.setLighting(ui.settings.lighting);
  view.setShake(cabShakes(ui.settings));
  audio.setVolume(ui.settings.muted ? 0 : ui.settings.volume);

  const s = session.situation(now);
  ui.keysList.play(pointer.locked ? dt : 0, keysOfUse(s, rocks));
  if (ui.keys !== ui.keysList.shown) ui.keys = ui.keysList.shown;
  // The menu covers the news and doesn't show it, so the news waits.
  if (s.me && s.news && ui.panels.at(-1) !== "settings") {
    session.news.play(dt, cab.showsNews(s.me.seat));
  }
  if (ui.skipped !== session.skipped) ui.skipped = session.skipped;
  const { me, ownShip } = s;
  const meetsCab = (direction: Vector3) => me !== null && display.meetsCab(me.seat, direction);
  const eye = me ? view.cab.eye(me.seat) : _sight.set(0, 0, 0);
  const work = workOf(s, session.field, rocks.target);
  head.update(dt, s, session, controls.intent, pointer.take(), meetsCab, eye, work);
  display.look(me?.seat ?? null, _sight.set(0, 0, -1).applyQuaternion(head.look.head));
  if (ui.onCab !== display.onCab) ui.onCab = display.onCab;
  if (ui.onRepair !== display.onRepair) ui.onRepair = display.onRepair;

  if (me) lookReport.update(now, head.look.head);
  jets.update(s.ships, dt);

  view.sync(
    {
      frame: s.frame,
      ownShip: s.ownShipId,
      seat:
        me && ownShip
          ? { seat: me.seat, head: head.look.head, attitude: ownShip.orientation }
          : null,
      gaze: head.look.gaze,
      jets,
      field: session.field,
      harvest: session.harvest,
      tickSeconds: session.tickSeconds,
      dockEmphasis: dockEmphasis(s),
    },
    dt,
    now,
  );
  cab.update(s, pointer.locked, pointer.cursor);

  const surface = (rock: EntityId, from: Vector3) => view.rock(rock)?.surface(from);
  const nearest = rocks.prospect?.asteroid.id ?? null;
  rocks = findRocks(s, session.field, head.course, surface, nearest);
  const { target } = rocks;
  for (const action of [...controls.takeActions(), ...ui.takeActions()]) {
    actions.perform(action, s, target);
  }
  actions.keepUp(s);
  controls.fly(now, s);
  const notches = pointer.takeNotches();
  const turned = focus.state === "flying" ? notches : 0;
  controls.cut(now, dt, turned, s, view.eyeWorld(), head.look.gaze);

  const way = head.course.direction;
  const { scanned } = rocks;
  const drawn = scanned ? view.rock(scanned.asteroid.id) : undefined;
  const round = wayRound(s, scanned, session.field, way, session.tickSeconds, drawn);
  display.update(s, rocks, round, ui.hud.harvest, way, dt, now);
  for (const { ship, key } of switchWatch.worked(s.ships)) {
    cab.pushKey(ship, key, ship === s.myShip?.id);
  }

  const events = session.snapshots.takeEvents();
  if (events.length > 0) view.playEvents(events, session.blockResources);
  const ownJets = s.myShip ? jets.of(s.myShip.id) : undefined;
  audio.update(hear(s, ownJets, head.look.yaw, target, session.upkeep.at(now)), events, dt);

  const dock = dockPoint(s);
  const marks = markerInput(s, rocks, dock, faceMarks(s, session));
  ui.markers = buildMarkers(view, marks, (x, y) => {
    const { innerWidth: w, innerHeight: h } = window;
    return meetsCab(view.cab.sight((x / w) * 2 - 1, 1 - (y / h) * 2, _sight));
  });
  if (now - lastHudAt < HUD_REFRESH_MS) return;
  lastHudAt = now;
  ui.hud = hudState(s, session, view);
  ui.systems = session.upkeep.at(now);
});
