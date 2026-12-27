# Working the cockpit: actions, controls, screens and focus panels

What the tug's cab shows its crew, how the player's clicks and keys reach the game, and how to add to both. The design behind the cockpit is in [core-loop.md](core-loop.md) §3 (Cockpit) and [threejs-cockpit-fpv.md](../research/threejs-cockpit-fpv.md) §4.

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

| To add                           | Edit                                                                   |
| -------------------------------- | ---------------------------------------------------------------------- |
| An action                        | `ui/actions.ts`, then `perform` in `game/actions.ts`                   |
| A key that acts once per press   | the key in `input/key-map.ts`, and `KEY_ACTIONS` in `game/controls.ts` |
| A switch, button or lever        | a `register…` function, called from `game/cab-features.ts`             |
| A screen the player can look at  | the same, with `registerScreen`                                        |
| A Svelte panel over a cab screen | `SCREEN_PANELS` in `ui/screen-panels.ts`                               |
| A menu over the whole view       | `MenuName` in `ui/actions.ts`, then an `{#if}` in `ui/App.svelte`      |
| A number a Svelte panel shows    | `HudState` in `ui/state.svelte.ts`, then `hudState` in `game/hud.ts`   |
| A number by the crosshair        | `readoutsOf` in `cab/readouts.ts`                                      |
| A number on a cab screen         | the screen's page in `cab/pages/`                                      |
| A warning, or a lamp             | `WARNING_SOURCES` or `LAMP_SOURCES` in `cab/warnings.ts`               |
| A camera                         | `FEEDS` and `usefulFeed` in `cab/feeds.ts`                             |

All of those paths are under `client/src/`.

## What the cab shows

The cab is the interface: a crew flies, cuts and docks by looking at the ship, and the page's corners are empty but for a list of keys. `CabDisplay` (`cab/display.ts`) works out a `CabData` ten times a second and draws everything below from it. A frame draws one canvas or one camera's picture, never two.

`CabData.tasks` holds what each seat is doing (`Task` in `cab/cab-data.ts`: in the berth, docking, flying, cutting and so on). The task picks the seat's numbers by the crosshair, its Main screen's page and its camera, so all three change together.

**Readouts round the crosshair** (`cab/readouts.ts`, drawn by `cab/visor.ts`). At most two numbers, one of a docking scale, the cut line and a line about an ice face, and the two worst warnings. The readouts keep within 12° of the line of sight and out of the middle at every window size (`cab/visor-layout.ts`). A number with part of the cab behind it gets a dark plate, and a number too wide for its place is drawn smaller: a figure that lost a digit would still read as a figure. The words under a mark on a rock or on the Meridian's bay move down out of the numbers' way (`clearOfReadouts`). The other tug's tag and a freed block's label move up or down, whichever is nearer (`besideReadouts`). A line of a mark's words that would lie across the cab is left out (`onGlass`), because Main says the same. When the gaze drops onto a screen, the numbers make way and the warnings stay, 12° up, clear of the screen.

**Screens.** Every seat has Main under its crosshair, a screen to either side and a strip of lamps over its camera. The repair panels outboard of the seats show their own system.

| Screen        | Pilot                                                           | Cutter                                                                                            |
| ------------- | --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| Main          | what to do next, a page for the task, the softkeys' labels      | the same, for the cutter's task                                                                   |
| Left          | the tanks: propellant, what home takes, what's to spare         | the beam's four settings                                                                          |
| Right         | the hold; in the berth with an empty hold, who sits where       | the hold, or while the hold is empty the drones' ice; while choosing or working a face, that face |
| Lights        | the five systems and MASTER                                     | the same                                                                                          |
| Camera        | the camera that helps with the task, or the next one with **H** | the same                                                                                          |
| Repair panels | Jets, Pressure, Bus A                                           | Optics, Coolant, Bus B                                                                            |

**Coming into the berth.** The ring on the pilot's Main shows the way in, and how the tug lies against the berth. The berth holds a tug with its roof along the Meridian's +X. The arrowhead inside the ring is the tug's own roof, always at the top. The arrowhead outside the ring is the berth's roof, and an arc joins the two. Rolling toward the outer arrowhead brings the two points together, and both turn green within 5°. Until the nose is within 60° of the way in, the arrowhead is left out, because turning the nose changes the roll. The offsets to the way in wait too, in the ring and on the windscreen, because the thrust keys push the way the pilot looks: with the nose or the view elsewhere, an offset to the right and up hides most of the distance there is to fly. Until both point up the bay, the ring and the windscreen say which of the two to turn (`Approach.across`). The docking page stays up while a tug alongside the Meridian has its nose toward the bay, so a pilot can stop there to turn and roll (`taskOf` in `cab/cab-data.ts`). The berth catches a tug at any roll, so the page guides and never warns.

**Holding the distance.** The windscreen, the pilot's Main and the line on top of Main all take the move from `moveInto` in `cab/readouts.ts`, so one never says to back off while another says to close in. A beam that is too weak because its spot is out of focus gets that move as its cue, with the focus as the other way out for a hand in the cutter's seat.

**Where to fly next.** A crew with no job, no freed block and no rock worth a cut in sight has an errand (`errandOf` in `game/errand.ts`): the nearest rock worth cutting, or home with the load. A rock is worth cutting while it has something left that the Meridian's board still needs (`Rocks.prospect` in `game/targeting.ts`). A load goes home once the hold takes no more blocks, or once home is nearer than the next rock. Ice in sight can still be crazed with a full load, because the drones fetch it. The line on top of Main names the errand, and so does a mark on the glass: small corners in the resource's colour for the rock, or the loud mark of the Meridian's bay. Both marks wait at the edge of the window while their place is out of sight. A freed block comes before any errand: Main gives the block's distance from the moment the cut ends.

**Ice for the drones.** A scanned ice face adds a fourth row to Main's list of blocks, and turns the cutter's third softkey from DESPIN into CRAZE (**4**). While the cutter crazes the face, the third softkey is DONE, and is dark until enough of the face is loose. The windscreen has the loose share and the distance to hold beside the crosshair. Under the crosshair stands the water the face would give, or a warning while the beam overheats a pocket of gas. The pilot of a crew of two sees the loose share there. `CabData.harvest` holds the faces and the drones, and is null at a stop without a water line. The server refuses a face within 25 m of a cracked one, even where the ice looks whole. `wayRound` in `game/way-round.ts` finds the shortest way round the rock to a side far enough from every crack, and Main and the windscreen give that way in the pilot's own left, right, up and down. The search goes by the rock's drawn surface: a long, narrow rock may have no side far enough from its crack, and then Main says to try another rock.

**Type on the screens** (`LEAST` in `cab/ink.ts`). On the bands' screens a number stands at least 11 pixels tall, and a word 7, to an eye in the seat that looks at the screen in a 1280×720 window. A side screen has room for four numbers at that size. A fifth number needs a page of its own, for the task that wants the number; never set a page in smaller type. `cab/pages/pages.test.ts` draws every page in every scene and fails on small type, a line that's squeezed past reading, or a line that runs off the screen.

**Warnings and lamps** come from two lists in `cab/warnings.ts`. A feature adds a source to `WARNING_SOURCES`, and the windscreen, the lamps and both Main screens show its warnings. `LAMP_SOURCES` lights a lamp for something that needs nobody's hand.

**Softkeys** (`cab/softkeys.ts`). The four keys under each Main screen do what their labels over the keys say, with the keyboard key that does the same. A key moves and clicks when anybody aboard works it, by hand or from the keyboard.

**Cameras** (`cab/feeds.ts`). A camera takes 10 pictures a second while the crew works by it, and 2 otherwise. `View.film` draws the picture after the frame. The tug's cameras are the model's anchors `CamDock`, `CamDeck` and `CamHead`, and the Meridian's are `CamBay` and `CamMouth`.

**The crew** (`render/crew.ts`). Each player aboard sits in their seat, and their head turns with where they look. A client reports its player's gaze with `Look` (`game/look-report.ts`), and `PlayerState.head` carries the gaze to the others.

**The cab's light** (`render/cab-light.ts`). With the sun behind the tug, the cab's own light is all there is to see the cab by:

- **The reading lamps**, one outboard of each Camera screen, rake down the panels. Hoods, keys and side faces turned to a lamp are lit and the rest stay dark, which shows the panels' depth. The lamps' light stops behind the row of panels, so the gaps between the panels stay dark.
- **The screens** light the crew, the seats and the controls softly, and some of that light bounces round the cabin.
- **The softkeys** glow from behind (`KEY_GLOW` in `render/cockpit.ts`), so a player who turns the lamps down with **N** can still find the keys.

The light is a term in the materials of the cabin's own parts (`Cockpit.dressInside`). The glass and the tug's outside don't have the term, so the lamps change nothing that is seen through the windows. In the model, a part whose name starts with `Exterior`, `Glass` or `Numeral` is outside. The whole term costs about 0.2 ms of graphics time a frame at the default settings, the lamps about 0.07 ms of that (M3 Pro, 1080p).

**The list of keys** (`ui/keys-list.ts`) is in groups: flying, cutting, the shop and so on. A group is up while its keys are of use (`keysOfUse` in `game/keys-of-use.ts`), until the player has had the group on the page for four minutes. A newcomer therefore starts with the whole list, and a job that comes later brings back only the keys that are new. **K** puts the list away, or brings up every group of use. The browser remembers which groups its player knows. The list makes way for the repair panels, the systems page, the departure board and the shop.

**News of the crew** takes the line on top of Main for six seconds a piece, and then the line goes back to its advice. The news says who joined, left or changed seats, what a crewmate bought or did about one of the tug's systems, what the Meridian counted from a tug and what the bay took from her stores, and why **T** can't change tugs. The server sends each piece of news as a `News` message. What one player does goes to the others, and what the Meridian counts, repairs or restarts goes to everyone it concerns. `game/news.ts` writes the words, one short line that names who and what, and `NewsFeed` in `game/news-feed.ts` shows them in turn: a newer line about the same seat replaces the older one, and a crewmate who keeps working on one system is named once a minute. While Main is out of the player's view, a line waits up to four times as long, so somebody who looks round at a rock still finds the news. The departure board, the shop, the systems panel and a screen seen up close show the same line, because these cover Main. The line has room for about 49 characters, and `cab/pages/pages.test.ts` tries the longest news of each kind.

**A vote that counts down** without an idle player shows in a strip in the windscreen, or above an open panel (`VoteCountdown.svelte`), and on the line on top of Main.

**Between stops** Main names the next stop, the window and the targets there, and how many of the crew have voted to start. The shop opens by itself over the cab (`ui/shop/`). `voteCall` in `game/board.ts` writes Main's line about a vote, at the board or in the shop.

**Upgrades** reach the screens through `Situation.rules`, which `Session` keeps as the tugs' fit leaves them (`fitted` in `game/shop.ts`). A page takes a tank's size, the beam's power or a range from `rules`, never from a constant. `Target.inRange` means that the scanners reach the rock, which a lidar does from 600 m; `inBeam` in `cab/readouts.ts` says whether the beam does.

**Keys** (`input/key-map.ts`). Every key that the game reads, and every letter that a screen, a softkey, a panel or the list of keys shows, comes from one table: `KEYS.launch` is the key and `keyLabel("launch")` its letter. To move a key, change its line there; a test fails if two keys of one seat share a place. A panel's own keys, such as those of the systems page, are in the panel.

## Adding an action

1. Add a member to `UiAction` in `ui/actions.ts`, with a comment that says what the action asks for.
2. Add a case to `Actions.perform` in `game/actions.ts`. The compiler reports the missing case. The case gets the frame's `Situation` (who the player is, their tug, which controls are theirs) and the rock in their sights, and either sends a `ClientMsg` with `this.session.send` or changes something on this client.
3. Drop an action that doesn't fit the situation, as the cases there do. The server decides in the end, so the check only saves a pointless message.

A component sends the action with `ui.act({ kind: "despin" })`. The queue on `Ui` keeps actions in order, and the game loop takes them once a frame.

Held keys (thrust, turning, rolling, burn, the beam's trigger and knobs) are not actions: `Controls.fly` and `Controls.cut` read them every frame.

## Adding a cab control

The tug model names each switch, button and lever `Control · <Panel> · <Name>`, such as `Control · Flight · Assist`. The code uses that full name everywhere. While the mouse is captured, the control under the reticle and within reach of the seat's eye (`REACH` in `render/cab-parts.ts`, 1.7 m: the seat's own screens and controls, and none of the other seat's) is lit, and its label shows by the reticle. A click sends `{ kind: "control", name }`, and the registry turns that into the action the control was registered with.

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
- **`blocked`** returns the reason the control can't be used now, for the reticle, or null. The registry itself blocks every control once the stop is over, so `blocked` doesn't have to ask.
- **`press`** returns the action a click asks for. For a switch, that action names a position (`closed: true`), never "the other one". The server drops more than ten presses a tick from one player, and a lever or breaker in the cab stands where the server last said, so a dropped press can't leave a switch showing the wrong position.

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

The label of the screen under the crosshair stands beside the screen for a moment, on the side of the glass, and never on the page (`ui/aim-label.ts`).

What the screen shows is a page: a function in `cab/pages/` that draws a `CabData` in millimetres with the strokes of `cab/ink.ts`. Add the page to `pagesOf` in `cab/screens.ts` under the screen's name. `CabScreens` first runs the page on a `Sketch`, which only remembers the strokes, and draws the canvas when the strokes differ from the last ones. A page therefore draws from `CabData` alone, and rounds what it shows. Things to know:

- Each screen's face has UVs from 0 to 1, with u running left to right and v running from the top edge down, as the seated viewer sees the screen. A `CanvasTexture` on a screen therefore needs `flipY = false`.
- `screenPlane` in `render/screen-plane.ts` measures a screen's centre, axes and size in the tug's frame.
- The cab draws straight onto the canvas after the world's bloom and dust, so a screen's glow doesn't bloom.
- Other tugs draw the same parts, and hide them past 300 m with the rest of the cabin (`INTERIOR_PARTS` in `render/ships.ts`).

## Adding a focus panel

Focus mode eases the camera square onto a screen until the screen fills 76% of the view's height (or 90% of its width, if that's the tighter fit). A repair panel's view takes in the panel's switches too, and a click works them. The mouse is freed, the head stops turning, the HUD clears, and a Svelte panel can sit exactly over the screen.

1. Write a component in `client/src/ui/` that takes `ScreenPanelProps`: the `Ui` object, and `focus` with the screen's name and rectangle.
2. Add the component to `SCREEN_PANELS` in `ui/screen-panels.ts` under the screen's name.

`ScreenPanel.svelte` places the component over the screen and shows it once the view has settled. The component's root should fill its box (`h-full`). The box is a size container, so `cqw` and `cqh` units scale with the screen. A screen with no panel can still be focused, for a closer look. From a repair screen, **M** opens everything on that system.

Any code can move the view: `ui.act({ kind: "focusScreen", name })` goes to a screen, or from one screen to another, and `ui.act({ kind: "leaveScreen" })` goes back to the seat. Esc, a change of seat and a lost connection also go back. `ui.focus` holds the screen's rectangle in CSS pixels, refreshed every frame, and is null in the seat.

**The gaze stays the player's.** Focus mode moves only the picture. Thrust, targeting and despin aim use `Look.gaze` and `View.eyeWorld()`, which stays at the seat. Never use `view.camera` or `View.cameraWorld()` for anything that flies the tug or aims the laser.

## Who has the keyboard and mouse

`InputFocus` (`client/src/input/focus.ts`) is the one record of who has the keyboard and mouse:

| State    | When                                  | Keys                                                 | Mouse                                  |
| -------- | ------------------------------------- | ---------------------------------------------------- | -------------------------------------- |
| `flying` | nothing below holds                   | fly the tug                                          | a click on the view captures the mouse |
| `panel`  | a menu is open or the view is focused | the page's (Tab, Space, arrows), but Esc and `` ` `` | free                                   |
| `typing` | a text field has the DOM focus        | the field's, but Esc                                 | free                                   |

- **A cab screen up close** without keys of its own, such as Main, also leaves the game the keys that Main names, from L to the block keys (`SCREEN_KEYS`). Main says "L to launch", so L launches there, and a launch puts the pilot back in the seat. A repair screen has keys of its own, so the game hears none of these keys there.
- **Leaving `flying`** lets go of every held key, tells the server (`Controls.release`, which also releases the beam's trigger) and frees the mouse. Coming back captures the mouse again if the view had it.
- **Text fields** need nothing special: any input, textarea, select or editable element that takes the DOM focus counts as typing.
- **A panel that shouldn't stop the flying**, such as a HUD panel with a button, needs no state either. A panel that takes over opens with `{ kind: "openPanel", panel }`.
- **A panel with keys of its own** listens on the window while it is in front, as the departure board does (`ui/BoardView.svelte`). The game hears none of those keys, so a key can mean one thing on the board and another in flight.
- **Esc** backs out one level at a time: the text field, the panel in front, the captured mouse, and then it opens the settings. Browsers handle Esc themselves while the mouse is captured, and only free the mouse.

## The departure board

B opens the board while the tug is docked at a stop that's still on, and `Actions.keepUp` closes the board when the tug leaves its berth or the Meridian leaves. `BoardView.svelte` holds the board's contents and keys and fills its container, and `BoardPanel.svelte` places the view over the cab. To put the board on a cab screen, add a component to `SCREEN_PANELS` that renders `BoardView` with `front` set to `focus.settled`. The rules behind the board are in [burn-window.md](systems/burn-window.md#client).

## Trying the cockpit without a finished model

Add `?demo` to the development server's address (http://localhost:5173/?demo). `client/src/dev/demo-cab.ts` puts four switches over the pilot's screens and a test-card screen over the pilot's knees, and registers three of the switches and the screen. The demo panel over the screen (`ui/DemoScreen.svelte`) has corner marks to check against the screen's edges, a text field and a button that sends an action. Production builds leave all of the demo out.

`bun run --filter client test` runs the tests of the pure parts: input focus, the action queue, the registry, finding and aiming at parts, and the screen's rectangle. They run in Node, with no DOM or WebGL.

## Where W goes

Thrust, the nose and the line of sight that picks targets follow the pilot's **course** (`game/course.ts`). The course is the gaze, except while the player looks at part of the cab: then the course stays where the player last looked out of the window, so W held while reading a screen flies straight on. A course that is held still takes its roll from the tug, so when the pilot rolls while reading a screen, up and right stay the tug's own. Meanwhile the head stays on the screen as the tug turns or rolls (`Head.update`); a pilot who looks out of the window keeps their eyes on the world instead, also when the tug's own turn brings a screen under their gaze. `cab/zones.ts` measures which directions meet the cab from the model's screens and controls.

A tug in its berth goes out nose first. While the Meridian holds the tug, a pilot who reads a screen therefore has their course along the tug's nose (`Course.alongNose`), wherever they looked before, and can launch and hold W without looking up. A pilot who looks out of the window launches along their gaze, as everywhere else.

**Whoever doesn't fly** looks around like a passenger, also a lone player in the cutter's seat, where no key flies the tug: their view turns and rolls with the tug (`Watch` in `game/watch.ts`). Their eyes stay on the crew's work, though: the rock of a cut, a block being caught or stopped from spinning, or the target within reach. Once the player's eyes rest on one of these, the view follows it while the tug turns or drifts, so the beam's aim stays where it was on the rock. Where the head can't turn far enough, the view goes with the tug again. A rock that sweeps past while the pilot turns doesn't catch the eye. The course goes where the view goes, and while the player reads a screen, the course stays on the work they looked up from.

**Two rocks.** `findRocks` (`game/targeting.ts`) gives the cab the rock at the crosshair and the rock of the tug's last scan. The block keys and Main's list are about the scanned rock, wherever the cutter looks, so the windscreen and the line on Main tell the two rocks apart when the crosshair is on another one. A pilot with a cutter aboard has a rock at the crosshair too, to fly by; whatever puts the beam to work asks `Situation.canCut`.

## Known gaps

- The main breaker, the bus selector, the cabin vent, the radiators, the jets' switches and the work on the optics have no control in the cab, only their keys on the systems page (**M**).
- Controls only click. A knob that turns while held, or with the wheel, needs its own kind of action.
- A screen rolled in its own plane gets an upright rectangle round it, because the baked vertices don't say which way is up.
