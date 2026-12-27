# Working the cockpit: actions, controls, screens and focus panels

How the player's clicks and keys reach the game, and how to add to them. The design behind the cockpit is in [core-loop.md](core-loop.md) §3 (Cockpit) and [threejs-cockpit-fpv.md](../research/threejs-cockpit-fpv.md) §4.

```
key ───────────► KEY_ACTIONS ────────┐
Svelte button ─► ui.act(action) ─────┤
cab switch ────► ControlRegistry ────┤
                                     ▼
                      Actions.perform, once a frame
                        │                      │
                        ▼                      ▼
              ClientMsg to the server   a change on this client
```

Everything a player can ask for is a `UiAction` (`client/src/ui/actions.ts`). A key, a button in a Svelte panel and a switch in the cab that do the same thing send the same action. `client/src/main.ts` holds the wiring and the order of a frame's work; most features don't need to touch it.

| To add                           | Edit                                                                 |
| -------------------------------- | -------------------------------------------------------------------- |
| An action                        | `ui/actions.ts`, then `perform` in `game/actions.ts`                 |
| A key that acts once per press   | `KEY_ACTIONS` in `game/controls.ts`                                  |
| A switch, button or lever        | a `register…` function, called from `game/cab-features.ts`           |
| A screen the player can look at  | the same, with `registerScreen`                                      |
| A Svelte panel over a cab screen | `SCREEN_PANELS` in `ui/screen-panels.ts`                             |
| A menu over the whole view       | `MenuName` in `ui/actions.ts`, then an `{#if}` in `ui/App.svelte`    |
| A number the panels show         | `HudState` in `ui/state.svelte.ts`, then `hudState` in `game/hud.ts` |

All of those paths are under `client/src/`.

## Adding an action

1. Add a member to `UiAction` in `ui/actions.ts`, with a comment that says what the action asks for.
2. Add a case to `Actions.perform` in `game/actions.ts`. The compiler reports the missing case. The case gets the frame's `Situation` (who the player is, their tug, which controls are theirs) and the rock in their sights, and either sends a `ClientMsg` with `this.session.send` or changes something on this client.
3. Drop an action that doesn't fit the situation, as the cases there do. The server decides in the end, so the check only saves a pointless message.

A component sends the action with `ui.act({ kind: "despin" })`. The queue on `Ui` keeps actions in order, and the game loop takes them once a frame.

Held keys (thrust, turning, rolling, burn, the beam's trigger and knobs) are not actions: `Controls.fly` and `Controls.cut` read them every frame.

## Adding a cab control

The tug model names each switch, button and lever `Control · <Panel> · <Name>`, such as `Control · Flight · Assist`. The code uses that full name everywhere. While the mouse is captured, the control under the reticle and within 1.5 m of the seat's eye is lit, and its label shows by the reticle. A click sends `{ kind: "control", name }`, and the registry turns that into the action the control was registered with.

Register a feature's controls in a function of its own, and call the function from `registerCabControls` in `game/cab-features.ts`:

```ts
export function registerFlightPanel(controls: ControlRegistry): void {
  controls.register("Control · Flight · Assist", {
    label: ({ myShip }) => `Flight assist · ${myShip?.assist ? "on" : "off"}`,
    seats: ["pilot"], // both seats if left out
    blocked: ({ myShip }) => (myShip && myShip.propellant > 0 ? null : "Tanks dry"), // optional
    press: () => ({ kind: "assist" }),
  });
}
```

- **`label`** is text, or a function of the `Situation` when the words follow the control's state.
- **`seats`** lists where the player must sit. From another seat, the control turns amber and says "Pilot seat only".
- **`blocked`** returns the reason the control can't be used now, for the reticle, or null.
- **`press`** returns the action a click asks for.

A part that nobody registered does nothing. In development, its name shows as "Not registered", so a new model's parts are easy to find.

The model's rules for a part:

- A part may be several meshes: one object with several materials, or several objects with the same name. Blender's `.001` suffixes are ignored.
- The ray tests only the named parts, so a panel or a seat back in front of a control doesn't block the control. Keep controls where the player can see them.
- The light over an aimed part is a separate mesh in one flat material (`CabParts` in `render/cab-parts.ts`), so a part's own material is free to change.

## Adding a screen

The tug model names each display `Screen · <Seat> · <Name>`, such as `Screen · Pilot · Nav`. The mesh should be the display's face alone, without the bezel: its largest face toward the seat is what the view squares up to, and its edges are what a panel lines up with.

Registering a screen makes a click on the screen put the view on it:

```ts
controls.registerScreen("Screen · Pilot · Nav", { label: "Navigation", seats: ["pilot"] });
```

A picture on the screen (a canvas texture or a camera feed) belongs in `client/src/render/`. The own tug's meshes for a screen come from `Cockpit.parts.get(name)` once the model has loaded. `Cockpit` replaces them when `setModel` runs again, so fetch them again then. Three things to know:

- Each screen's face has UVs from 0 to 1, with u running left to right and v running from the top edge down, as the seated viewer sees the screen. A `CanvasTexture` on a screen therefore needs `flipY = false`.
- `screenPlane` in `render/screen-plane.ts` measures a screen's centre, axes and size in the tug's frame.
- The cab draws straight onto the canvas after the world's bloom and dust, so a screen's glow doesn't bloom.
- Other tugs draw the same parts, and hide them past 300 m with the rest of the cabin (`INTERIOR_PARTS` in `render/ships.ts`).

## Adding a focus panel

Focus mode eases the camera square onto a screen until the screen fills 86% of the view's height (or 90% of its width, if that's the tighter fit). The mouse is freed, the head stops turning, the HUD clears, and a Svelte panel can sit exactly over the screen.

1. Write a component in `client/src/ui/` that takes `ScreenPanelProps`: the `Ui` object, and `focus` with the screen's name and rectangle.
2. Add the component to `SCREEN_PANELS` in `ui/screen-panels.ts` under the screen's name.

`ScreenPanel.svelte` places the component over the screen and shows it once the view has settled. The component's root should fill its box (`h-full`). The box is a size container, so `cqw` and `cqh` units scale with the screen. A screen with no panel can still be focused, for a closer look.

Any code can move the view: `ui.act({ kind: "focusScreen", name })` goes to a screen, or from one screen to another, and `ui.act({ kind: "leaveScreen" })` goes back to the seat. Esc, a change of seat and a lost connection also go back. `ui.focus` holds the screen's rectangle in CSS pixels, refreshed every frame, and is null in the seat.

**The gaze stays the player's.** Focus mode moves only the picture. Thrust, targeting and despin aim use `Look.gaze` and `View.eyeWorld()`, which stays at the seat. Never use `view.camera` or `View.cameraWorld()` for anything that flies the tug or aims the laser.

## Who has the keyboard and mouse

`InputFocus` (`client/src/input/focus.ts`) is the one record of who has the keyboard and mouse:

| State    | When                                  | Keys                                                 | Mouse                                  |
| -------- | ------------------------------------- | ---------------------------------------------------- | -------------------------------------- |
| `flying` | nothing below holds                   | fly the tug                                          | a click on the view captures the mouse |
| `panel`  | a menu is open or the view is focused | the page's (Tab, Space, arrows), but Esc and `` ` `` | free                                   |
| `typing` | a text field has the DOM focus        | the field's, but Esc                                 | free                                   |

- **Leaving `flying`** lets go of every held key, tells the server (`Controls.release`, which also releases the beam's trigger) and frees the mouse. Coming back captures the mouse again if the view had it.
- **Text fields** need nothing special: any input, textarea, select or editable element that takes the DOM focus counts as typing.
- **A panel that shouldn't stop the flying**, such as a HUD panel with a button, needs no state either. A panel that takes over opens with `{ kind: "openPanel", panel }`.
- **A panel with keys of its own** listens on the window while it is in front, as the departure board does (`ui/BoardView.svelte`). The game hears none of those keys, so a key can mean one thing on the board and another in flight.
- **Esc** backs out one level at a time: the text field, the panel in front, the captured mouse, and then it opens the settings. Browsers handle Esc themselves while the mouse is captured, and only free the mouse.

## The departure board

B opens the board while the tug is docked at a stop that's still on, and `Actions.keepUp` closes the board when the tug leaves its berth or the Meridian leaves. `BoardView.svelte` holds the board's contents and keys and fills its container, and `BoardPanel.svelte` places the view over the cab. To put the board on a cab screen, add a component to `SCREEN_PANELS` that renders `BoardView` with `front` set to `focus.settled`. The rules behind the board are in [burn-window.md](systems/burn-window.md#client).

## Trying the cockpit without a finished model

Add `?demo` to the development server's address (http://localhost:5173/?demo). `client/src/dev/demo-cab.ts` puts four switches and a test-card screen over the pilot's dash, and registers three of the switches and the screen. The demo panel over the screen (`ui/DemoScreen.svelte`) has corner marks to check against the screen's edges, a text field and a button that sends an action. Production builds leave all of the demo out.

`bun run --filter client test` runs the tests of the pure parts: input focus, the action queue, the registry, finding and aiming at parts, and the screen's rectangle. They run in Node, with no DOM or WebGL.

## Known gaps

- W burns toward the line of sight, so a pilot who thrusts while looking down at a switch turns the tug's nose down too, and the switch moves out from under the reticle.
- Controls only click. A knob that turns while held, or with the wheel, needs its own kind of action.
- A screen rolled in its own plane gets an upright rectangle round it, because the baked vertices don't say which way is up.
