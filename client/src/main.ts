import "./style.css";

import { mount } from "svelte";

import { Controls } from "./game/controls";
import { Head } from "./game/head";
import { dockEmphasis, dockPoint, hudState, markerInput } from "./game/hud";
import { Session } from "./game/session";
import { findTarget } from "./game/targeting";
import { Keyboard } from "./input/keyboard";
import { Pointer } from "./input/pointer";
import { loadModel } from "./render/models";
import { View } from "./render/view";
import App from "./ui/App.svelte";
import { buildMarkers } from "./ui/markers";
import { bloomLevel, renderPixels } from "./ui/settings";
import { Ui } from "./ui/state.svelte";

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
const head = new Head();
const session = new Session(serverUrl(), (rules) => {
  view.setRules(rules);
  controls.reset();
  head.reset();
});
const controls = new Controls(keys, head.look, session);
session.connect();

window.addEventListener("blur", () => controls.release());
document.addEventListener("visibilitychange", () => {
  if (document.hidden) controls.release();
});

// Dev-only handle for poking at state from the console.
if (import.meta.env.DEV) {
  const { field, snapshots } = session;
  const { look, attitude } = head;
  Object.assign(window, { game: { view, field, snapshots, keys, look, attitude, session, ui } });
}

let lastHudAt = -Infinity;

view.start((dt, now) => {
  if (keys.wasPressed("Backquote")) ui.showDebug = !ui.showDebug;
  if (keys.wasPressed("Escape")) ui.showSettings = !ui.showSettings;
  if (ui.showSettings) pointer.release();
  if (ui.pointerLocked !== pointer.locked) ui.pointerLocked = pointer.locked;
  view.setMaxRenderPixels(renderPixels(ui.settings.resolution));
  const bloom = bloomLevel(ui.settings.bloom);
  view.setBloom(bloom.strength, bloom.glare);
  view.setLighting(ui.settings.lighting);
  const presses = controls.takePresses();
  const notches = pointer.takeNotches();

  const s = session.situation(now);
  const { me, ownShip } = s;
  controls.crew(presses, s);
  head.update(dt, s, session, controls.intent, pointer.take());

  view.sync(
    {
      frame: s.frame,
      ownShip: s.ownShipId,
      seat:
        me && ownShip
          ? { seat: me.seat, head: head.look.head, attitude: ownShip.orientation }
          : null,
      gaze: head.look.gaze,
      field: session.field,
      tickSeconds: session.tickSeconds,
      dockEmphasis: dockEmphasis(s),
    },
    dt,
    now,
  );

  const target = findTarget(s, session.field, head.look, (rock, from) =>
    view.rock(rock)?.surface(from),
  );
  controls.fly(now, s);
  controls.cut(now, dt, presses, notches, s, target, view.cameraWorld());

  const events = session.snapshots.takeEvents();
  if (events.length > 0) view.playEvents(events, session.blockResources);

  const dock = dockPoint(s);
  ui.markers = buildMarkers(view, markerInput(s, target, dock));
  if (now - lastHudAt < HUD_REFRESH_MS) return;
  lastHudAt = now;
  ui.hud = hudState(s, session, view, target, dock);
});
