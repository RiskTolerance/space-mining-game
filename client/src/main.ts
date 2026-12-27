import "./style.css";

import { mount } from "svelte";

import { hear } from "./audio/heard";
import { ShipAudio } from "./audio/ship-audio";
import { Actions } from "./game/actions";
import { Cab } from "./game/cab";
import { ControlRegistry } from "./game/cab-controls";
import { registerCabControls } from "./game/cab-features";
import { Controls } from "./game/controls";
import { Head } from "./game/head";
import { dockEmphasis, dockPoint, faceMarks, hudState, markerInput } from "./game/hud";
import { JetWorks } from "./game/jets";
import { Session } from "./game/session";
import { findTarget } from "./game/targeting";
import { watchActivity } from "./input/activity";
import { gameHears, InputFocus, syncTyping } from "./input/focus";
import { Keyboard } from "./input/keyboard";
import { Pointer } from "./input/pointer";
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
const keys = new Keyboard(window, (code) => gameHears(focus.state, code));
keys.watchRightButton(view.canvas);
const cabControls = new ControlRegistry();
registerCabControls(cabControls);
const cab = new Cab(view, ui, focus, cabControls);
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
});
const controls = new Controls(keys, head.look, session);
const jets = new JetWorks();
const audio = new ShipAudio();
const actions = new Actions(session, ui, focus, pointer, cab);
session.connect();

// Until they load, tugs show only their plumes and beams, and the Meridian
// its lights and delivery zone.
loadModel("tug")
  .then(async (model) => {
    if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
      const { addDemoCab } = await import("./dev/demo-cab");
      addDemoCab(model, cabControls);
    }
    view.setTugModel(model);
  })
  .catch((err: unknown) => console.error("Couldn't load the tug model", err));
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
  const { look, attitude } = head;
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
      audio,
      jets,
    },
  });
}

let lastHudAt = -Infinity;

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
  if (ui.skipped !== session.skipped) ui.skipped = session.skipped;
  const { me, ownShip } = s;
  head.update(dt, s, session, controls.intent, pointer.take());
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
  cab.update(s, pointer.locked);

  const target = findTarget(s, session.field, head.look, (rock, from) =>
    view.rock(rock)?.surface(from),
  );
  for (const action of [...controls.takeActions(), ...ui.takeActions()]) {
    actions.perform(action, s, target);
  }
  actions.keepUp(s);
  controls.fly(now, s);
  const notches = pointer.takeNotches();
  controls.cut(now, dt, focus.state === "flying" ? notches : 0, s, view.eyeWorld());

  const events = session.snapshots.takeEvents();
  if (events.length > 0) view.playEvents(events, session.blockResources);
  const ownJets = s.myShip ? jets.of(s.myShip.id) : undefined;
  audio.update(
    hear(s, ownJets, head.look.yaw, target, session.harvest, session.upkeep.at(now)),
    events,
    dt,
  );

  const dock = dockPoint(s);
  ui.markers = buildMarkers(view, markerInput(s, target, dock, faceMarks(s, session)));
  if (now - lastHudAt < HUD_REFRESH_MS) return;
  lastHudAt = now;
  ui.hud = hudState(s, session, view, target, dock);
  ui.systems = session.upkeep.at(now);
});
