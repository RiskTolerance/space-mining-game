# The Sidecar tug

The crew's mining tug, as the game draws it. On 2026-11-21 the user picked the **Sidecar** layout from the tug studies (`docs/design/concepts/tug-layouts.jpg` and `sidecar-refinement.jpg`; the concept rounds are summarised in [craft-concepts.md](craft-concepts.md)). The harvester drone will be the **Clamshell**, and the Meridian is the **Foundry** ([meridian.md](meridian.md)).

![The Sidecar](concepts/sidecar-refinement.jpg)

## The design

- **Crew module.** A 15.3 m pressure module runs along the port side, with three rooms:
  - **flight**, forward: the pilot (port) and cutter (starboard) seats behind a raked, split windscreen, with glass down both sides;
  - **systems**, amidships: the bus and coolant stations;
  - **airlock**, aft: the pressure station, suit lockers, and a docking hatch in the roof.
  - Two pressure hatches with 1.5 m doorways separate the rooms, so the view aft from the flight compartment runs the module's length.
- **Cargo deck.** An open deck to starboard, on the thrust axis, with two fixed stow positions (01 aft, 02 forward). Blocks come in from starboard, and the cutter watches them come through the starboard glass.
- **Aft.** A power and tank housing carries the radiator bank above twin drives, 4.2 m apart.
- **Forward.** A load frame with a replaceable bumper ties the crew module to the deck's forward end. The cutting head sits under the cab's chin, on the crew module's axis.
- **Size.** 20.5 m from nose to nozzles, 13.0 m wide and 5.3 m high.

## The game model

`assets/tug/build.py` builds the model in Blender, saves `assets/tug/tug.blend` and exports `client/public/models/tug.glb`. The README's Models section shows how to run it. The geometry is the study's, part for part (`assets/concepts/tug-layouts/build.py`: `sidecar`, `space`, `sidecar_cabin_details`), made ready for the game:

- The study's payload block, tank envelopes, cutaway guides, figures and sightline test rocks are left out. The screen readouts are left out too; the game will draw the screens.
- Every part is sorted into one of these groups:
  - `Exterior`, the hull and everything on it;
  - `Glass`, the cab's panes, at alpha 0.15;
  - `Interior`, the crew module's rooms;
  - `Numeral01` and `Numeral02`, the hull numbers (the client shows one per tug);
  - `Harness · Pilot` and `Harness · Cutter`, each empty seat's laid-out harness (the client hides a seat's while somebody sits in it, wearing their own);
  - the displays and the controls, each a mesh of its own (see [Screens and controls](#screens-and-controls)).
- Labels become meshes, double-sided, their outlines simplified to within a 25th of a capital's height. Every other material is single-sided.
- Modifiers are applied, and the meshes are joined per part and material, apart from the displays and controls: 41 joined meshes, 16 displays, 22 controls and 2 control trims, 81 meshes in all, and about 55k triangles. The build drops every triangle that has no area or repeats another, and stops if one is left; only the two numerals share triangles, those of their 0, and the client never shows both. The two harnesses have two materials each; every other mesh has one. The interior is 69% of the triangles, most of it the cab, which has about 32k with its displays and controls.
- Only the displays have texture coordinates, and only the controls have extras.
- Empties mark what the client needs:
  - each nozzle exit, which gets a plume;
  - the cutting head, where the beam starts;
  - the seated eyes, 1.28 m above the deck and 0.87 m above the cushion. Straight ahead of either seat, the glass runs from 18.5° above the horizon, at the lower edge of the camera's case, to 18.0° below it, at the main screen's hood (ray casts from `EyePilot` and `EyeCutter` at azimuth 0; the two seats measure the same). The nose, the thrust and the crosshair point along the horizon, so they sit in the window's middle;
  - the cabin light;
  - the capture point over the cargo deck, where blocks are caught (the server's `CATCH_POINT`);
  - the two stow positions, where the first two blocks lie (see [Blocks on the deck](#blocks-on-the-deck));
  - the docking port, for later;
  - the three cameras whose pictures the camera screens show. Each anchor's -Z points along its view and its +Y up the picture:
    - `CamDock`, on the bumper's nose, looks ahead;
    - `CamHead`, on the cutting head's fixed collar, looks along the head's rest direction;
    - `CamDeck`, on an arm out from the crew module's roof, looks 59° down across the cargo deck, with the nose to the picture's left. A picture 75° across holds both stow positions.
- Materials are the study's flat colours, without its noise and bump. Material and texture work waits until the model is final.

These changed from the study:

- The forward bumper and load frame are trimmed back to the crew module's skin. In the study they ran about 1.1 m into the module, standing 0.6–0.7 m proud of the cockpit floor round the cutter's seat and the optics rack.
- The cutting head moved 0.41 m forward, out of the hull chine's nose, which had buried it.
- Bulkhead plates now close the pressure sections round both hatches. The study had only jambs and a lintel, open above and at the sides.
- The wall handrails are respaced so none runs through a bulkhead, and they have brackets to the wall liners.
- The ceiling lights and the inner docking hatch are mounted on the ceiling, following its slope in the airlock. They hung 30 cm below it.
- The roof docking hardpoint reaches down to the airlock's sloping roof. It floated above the roof's aft end.
- The roof cable raceways now sit on the roof plating. They were buried in it.
- The roof berth handrails have posts.
- The cab is new: the study's two consoles, its seats and the optics rack behind the cutter's seat gave way to [the cab](#the-cab).
- The cockpit deck is level with the aisle deck. It stood 5.5 cm proud.
- The seated eyes are 0.23 m lower than the study's, and the seats 0.17 m. From the study's eye, 1.51 m above the deck, the glass ahead runs from 13.1° above the horizon to 30.9° below it, which makes the crosshair look high and the thrust look tilted up.
- The room names over the hatches are 5.5 cm tall and sit within their 9.5 cm lights. The study's letters were 7.6 cm tall and ran off the lights' top edge, where they vanished against the lintel.
- The hull chine's starboard side sits 4 cm inside the cargo deck spine's face, the load frame's nose sits 7–10 cm inside the bumper, and the aft ceramic fairing's sides sit 5–9 cm from where the study had them. In the study these ceramic and graphite skins were almost flush, so the colours met in ragged edges and stray strips.
- The hull lettering, the station and wall conduits, the berth plate, the locker releases and the caution plaques sit on their surfaces, and the station handrails have brackets. They floated 1–7 cm off them.
- The wall liners reach back into the pressure skin. They stood 6 cm off it, with nothing between.
- The windscreen's frame is one member, mitred at its corners. The study's eight square bars poked through each other there.

## The cab

The user approved the layout "Bands" on 2026-12-24 (`docs/design/concepts/cab-bands.jpg`, `assets/concepts/cab-layouts/bands.py`), then asked for more depth than its flat rows of screens and picked "Wings and Steps" (`assets/tug/concepts/wings-and-steps/`), which the cab now has. Three rules shaped both layouts, and they hold for any later cab:

1. Critical information sits in the line of sight or right beside it.
2. Nothing makes getting into or out of a seat awkward. The floor between, beside and behind the seats stays clear.
3. Screens sit both above and below the glass, centred on each seat's own crosshair.

What the cab holds:

- **The frame below the glass** is a low body on the windscreen's foot, with two titanium rails and eight uprights in front of it. Every screen below the glass hangs from this frame in a case of its own.
- **Main** stands proud in the middle of each seat's three lower screens, tilted back 10°, with a hood over its glass and its four keys on a chin below. Two brackets hold the case to bars between the rails, two latches a side let it go, and two pairs of cables drop from it to the frame.
- **Left and Right** are the wings. Each swings in 30° on an arm from an upright, tilted back 14°, with an orange lever that locks the arm. The outboard wing is the higher and has a grab handle; the inboard one has a pull tab.
- **The checklist** is on a narrow lectern between the seats, lower than the screens round it, with an air outlet at its foot.
- **Above the glass**, each seat's camera screen and caution lights share one case, hung from the roof in a yoke with a friction knob either side. Outboard of the case is a reading lamp and inboard of it an oxygen mask locker, whose lid drops open on its bottom edge. The cabin's air outlet and the tug's name plate fill the middle.
- **The repair panels** stand on the sill outboard of each seat, three to a seat, with a rail along their near edge. Each display is above the controls it reports on.
- **The seats** have a five-point harness laid ready, an armrest each side that hinges up, and a hand controller where each hand falls: the left hand's moves the tug or the beam's spot, and the right hand's turns the tug or fires the beam. The cutter's trigger has a guard. Two foot treads, 5 cm at their highest, are the only things on the floor ahead of a seat.
- **Stowed on the sills:** a tablet and a torch on the pilot's side, a lens case and a driver on the cutter's, and a drink bulb in a sprung ring on both.
- **Scenery:** the DIM, VIEW and LAMP knobs, the latches, the arm levers and the thumb screws do nothing, so none is a `Control`.

Breaker levers, position ticks and panel lettering are luminous (`Text`), because the sun is off the panels for much of a flight. So are the yellow flags (`Flag`) that show what needs attention: a tripped breaker's lever uncovers one marked OFF, and a shut hatch's lever uncovers two on its duct. While everything is healthy, no flag shows from either seat or in a panel's close view.

### The cab's measurements

`assets/tug/cab_checks.py` measures the cab during the build and stops it, with every fault listed, if a limit is broken.

| Measurement                                                        | Limit        | Pilot       | Cutter      |
| ------------------------------------------------------------------ | ------------ | ----------- | ----------- |
| Clear share of the frame looking ahead (100° across)               | ≥ 58%, ≥ 55% | 58.8%       | 55.4%       |
| Glass above straight ahead                                         | 18.5° ± 0.4° | 18.5°       | 18.5°       |
| Glass below straight ahead                                         | 18.0° ± 0.4° | 18.0°       | 18.0°       |
| Repair panels' displays from the seat's eye                        | 1.00–1.15 m  | 1.02–1.13 m | 1.02–1.13 m |
| The farthest corner of any screen or control from the seat's eye   | ≤ 1.70 m     | 1.67 m      | 1.67 m      |
| The smallest lettering's capitals, in a view 1080 pixels high      | ≥ 8 px       | 8.1 px      | 8.1 px      |
| The seat's cushion to the nearest instrument, any way a leg swings | ≥ 1.0 m      | 1.01 m      | 1.01 m      |
| Aisle between the seats' armrests                                  | ≥ 1.05 m     | 1.09 m      | 1.09 m      |
| The seats' front edges to the lectern, along the aisle             | ≥ 0.86 m     | 0.88 m      | 0.88 m      |
| Headroom under the overhead units                                  | ≥ 1.75 m     | 1.75 m      | 1.75 m      |

The checks also fail the build when:

- a named part is missing, doubled, the wrong size, turned the wrong way or hidden from its own seat;
- a part stands on the clear floor, cuts the glass, reaches outside the pressure shell or runs into a seat;
- a control touches anything in its travel, or less than 70% of the control is open to its own seat's eye or to that seat's nearer hand;
- a closed breaker or an open hatch's lever shows any of its yellow flags, from either seat or in the close view of any of that seat's repair panels, or a tripped or shut one hides more than a tenth of them from its seat;
- a part of the tug, inside or out, floats: nothing joins it to the rest within 1.5 mm (3 mm round a control, and 5.5 mm for paint outside the cab);
- lettering is covered from the nearest seat or in its panel's close view, with the controls at rest or all of them switched over (each end of a breaker's travel is meant to cover the other end's word, ON or OFF);
- lettering is too small to read from the nearest seat, or in the close view if it's on a repair panel;
- a cable ends in the open, or a bracket, stay or hanger meets nothing at one of its ends;
- one instrument touches another;
- a harness strap cuts into anything but its slot, anchor or buckle, or a stowed thing, a cable or a hanger into anything but what holds it;
- a screw sits under a bezel, or a small fitting is mostly buried;
- a surface shows its back to either seat;
- two surfaces lie in one plane, within 0.4 mm;
- a finished mesh has a triangle with no area, or two with the same corners.

The close views repeat the client's own rule (`planeRound` and `squareOn` in `client/src/render/screen-plane.ts`), so a change to that rule belongs in `close_view` in the checks too. The farthest screen or control repeats the client's `REACH` (`client/src/render/cab-parts.ts`), past which a player can't click.

## The crew figure

`assets/crew/build.py` builds one seated crew member, saves `assets/crew/crew.blend` and exports `client/public/models/crew.glb` (0.2 MB). Everyone aboard wears the same suit and helmet, so one figure stands for any of the crew. To rebuild the figure, which takes about five seconds:

```sh
Blender -b --factory-startup --python-exit-code 1 --python assets/crew/build.py
```

The figure's origin is the seated eye, with the tug's axes, so a copy placed at `EyePilot` or `EyeCutter` sits in that seat with its hands on the controllers and its boots on the treads.

| Node               | Origin             | Triangles | Draws |
| ------------------ | ------------------ | --------- | ----- |
| `Crew · Body`      | the eye            | 2,896     | 1     |
| `Crew · Head`      | the neck's pivot   | 2,048     | 2     |
| `Crew · Left arm`  | the left shoulder  | 1,088     | 1     |
| `Crew · Right arm` | the right shoulder | 964       | 1     |
| `Crew low`         | the eye            | 858       | 1     |

- **`Crew low`** is the whole figure in one mesh, for the other tug's crew. Show either `Crew low` or the other four nodes, never both.
- **A player's own head** must be hidden, because the camera is inside the helmet. The rest of the player's own figure can stay: the body and arms hide none of that seat's screens or repair controls.
- **The empty seat's harness** (`Harness · Pilot` or `Harness · Cutter` in the tug) must be hidden while the seat is taken, because the figure wears that harness: its straps leave the seat at the same slots and anchors.
- **The head** can turn 90° either way. How far the head can tilt depends on the turn, and the build measures that: facing ahead, the helmet has 6° up before the headrest and 10° down before the collar. `Crew · Head` carries the limits as three glTF extras of equal length, in radians, which three.js puts in `userData`: `turns`, the angles from ahead, 10° apart and the same to either side; and `up` and `down`, how far the head may tilt at each. A client can go straight from one row to the next. The limits leave 2° clear.
- **Colours** are in the vertices (`COLOR_0`). The `Crew` material covers everything but the visor, which has the glossier `Crew visor`.
- **The visor** is down. A face without eyes looked like a mannequin's from the other seat, 1.9 m away, as soon as the head turned. `VISOR_DOWN = False` in the build raises it.
- **What the crew wear:** a five-point harness that leaves the seat at its own strap slots, with an adjuster and an orange pull tab on each shoulder; a headset with its lead plugged in at the chest; a kneeboard on the left thigh; pens on the left sleeve; and a wristwatch.

The build puts the figure in both seats of the tug and stops if:

- the figure cuts into anything of the seat or the controllers but the padding and the grips it holds, or goes more than 3 cm into those;
- a finger, an elbow, a boot, the body's weight or a strap is more than 4 mm off its grip, armrest, tread, cushion, slot or anchor (the right index finger lies along the stick, off the trigger);
- a part of the figure floats, a trouser leg comes through its boot, webbing cuts into the suit, or a strap is laid where there's nothing under it;
- the head can't tilt 5° up and 6° down at every turn;
- the crew take either seat's clear glass below the cab's own limit, or hide a screen or a repair control from its seat;
- the figure is over 7,000 triangles, or `Crew low` over 900;
- the exported file lacks a node, its colours or the head's limits.

## Screens and controls

The client can draw on each display and work each control by name. The names, texture coordinates and pivots below are a contract: a new cab keeps the rules and fills in its own tables.

### Naming contract

- **A display** is `Screen · <Seat> · <Name>`, where the seat is `Pilot` or `Cutter`. The mesh is the display's face alone, a flat rectangle; its bezel is part of the joined interior. Its origin is the middle of the face.
- **A control** is `Control · <Panel> · <Name>`: one mesh in one material, unrotated and unscaled, with its origin at its pivot. A seat's keys take the seat as their panel (`Control · Pilot · Softkey 1`) and belong to its main screen.
- **A control's trim** is `Trim · <Panel> · <Name>`, a child of the control. It holds the parts that move with the control but are in another material, such as a pump's grip. A click on a trim is a click on its parent.
- **Numbers** run from the left, as someone facing the panel sees it.
- **Displays and controls are direct children** of the model's root, like the joined meshes. `ships.ts` tests only those when it hides a far-off tug's cabin.
- **In three.js** the loader turns spaces into underscores, so `getObjectByName` wants `Screen_·_Pilot_·_Left`. The name as written here is in `userData.name`.

### Texture coordinates

A display's coordinates run from 0 to 1 across its face, upright and unmirrored for the viewer in its seat. In Blender, u runs left to right and v bottom to top. The exporter flips v, because a glTF image starts at its top left, so in the client **v is 0 at the display's top edge**. A three.js `CanvasTexture` therefore needs `flipY = false`; with three's default, the picture is upside down.

### Motion

Each control carries three glTF extras, which three.js puts in `userData`: `motion`, how the control moves; `axis`, a unit vector in the game's frame; and `travel`, how far it goes. The controls are unrotated, so a client can use `axis` as it stands. The model holds each control in its healthy state: keys up, breakers closed, hatches open, pumps running. The other end of its travel is the other state.

| `motion` | `axis` points         | The control's origin | The control moves by                                                  | `travel`                             |
| -------- | --------------------- | -------------------- | --------------------------------------------------------------------- | ------------------------------------ |
| `press`  | out of the panel      | the key's foot       | sliding against `axis`                                                | 0.005 (metres)                       |
| `toggle` | to the viewer's right | the lever's hinge    | turning about `axis`; a positive turn tips the lever's outer end down | 2.094 (radians, 120°), to tripped    |
| `turn`   | out of the panel      | on the knob's axis   | turning about `axis`; a positive turn is anticlockwise to its viewer  | 1.571 (radians, 90°), to shut or off |

### Displays

Positions are the origins, in metres in the game's frame (nose -Z, up +Y). The cutter's Main, Camera and Lights are the pilot's, 1.90 m to starboard; the cutter's wings and repair panels mirror the pilot's.

| Name                                                     | Where                                | Pilot's position      | Cutter's position     | Face (m)      | Width ÷ height |
| -------------------------------------------------------- | ------------------------------------ | --------------------- | --------------------- | ------------- | -------------- |
| `Screen · <Seat> · Main`                                 | Below the glass, under the crosshair | -5.530, 0.522, -7.451 | -3.630, 0.522, -7.451 | 0.660 × 0.341 | 1.94           |
| `Screen · <Seat> · Left`                                 | The wing left of Main                | -6.134, 0.536, -7.446 | -4.234, 0.502, -7.446 | 0.372 × 0.317 | 1.17           |
| `Screen · <Seat> · Right`                                | The wing right of Main               | -4.926, 0.502, -7.446 | -3.026, 0.536, -7.446 | 0.372 × 0.317 | 1.17           |
| `Screen · <Seat> · Camera`                               | Above the glass, over the crosshair  | -5.530, 1.799, -7.472 | -3.630, 1.799, -7.472 | 0.660 × 0.295 | 2.24           |
| `Screen · <Seat> · Lights`                               | Along Camera's top                   | -5.530, 1.974, -7.441 | -3.630, 1.974, -7.441 | 0.660 × 0.040 | 16.5           |
| `Screen · Pilot · Jets`, `Screen · Cutter · Optics`      | Side sill, the forward panel         | -6.33, 0.58, -6.64    | -2.83, 0.58, -6.64    | 0.276 × 0.226 | 1.22           |
| `Screen · Pilot · Pressure`, `Screen · Cutter · Coolant` | Side sill, the middle panel          | -6.38, 0.62, -6.32    | -2.78, 0.62, -6.32    | 0.276 × 0.106 | 2.60           |
| `Screen · <Seat> · Bus`                                  | Side sill, the aft panel             | -6.38, 0.62, -6.00    | -2.78, 0.62, -6.00    | 0.276 × 0.106 | 2.60           |

Main leans 10° off upright, its top away from the crew; Camera and Lights lean 10° the other way. The wings lean back 14° and are turned 30° towards their seat's line. The repair panels face up and inboard, 39° off flat.

### Controls

| Names                                                                 | Where                                                                                  | Origins                                                     | `motion` |
| --------------------------------------------------------------------- | -------------------------------------------------------------------------------------- | ----------------------------------------------------------- | -------- |
| `Control · Pilot · Softkey 1` to `4`                                  | On the chin under the pilot's Main                                                     | x -5.770, -5.610, -5.450, -5.290; y 0.327; z -7.383         | `press`  |
| `Control · Cutter · Softkey 1` to `4`                                 | On the chin under the cutter's Main                                                    | x -3.870, -3.710, -3.550, -3.390; y 0.327; z -7.383         | `press`  |
| `Control · Bus · Breaker A1` to `A5`                                  | Pilot's Bus panel                                                                      | x -6.289; y 0.549; z -5.890, -5.945, -6.000, -6.055, -6.110 | `toggle` |
| `Control · Bus · Breaker B1` to `B5`                                  | Cutter's Bus panel                                                                     | x -2.871; y 0.549; z -6.110, -6.055, -6.000, -5.945, -5.890 | `toggle` |
| `Control · Pressure · Valve 1`                                        | Pilot's Pressure panel: the cockpit–cabin hatch's lever; in line with the duct is open | x -6.280; y 0.555; z -6.252                                 | `turn`   |
| `Control · Pressure · Valve 2`                                        | Pilot's Pressure panel: the cabin–tunnel hatch's lever                                 | x -6.280; y 0.555; z -6.388                                 | `turn`   |
| `Control · Coolant · Pump 1`, `Pump 2` (each with a `Trim`, the grip) | Cutter's Coolant panel; in line with the pipe is running                               | x -2.879; y 0.554; z -6.388, -6.252                         | `turn`   |

The breakers are labelled in the order of `Circuit::ALL` in `server/src/game/maintenance.rs`: laser, pumps, jets, sensors, air.

The hand controllers are part of the joined interior, and so are the systems room's and airlock's stations, which are scenery.

**Reach.** From its own seat's eye, a repair panel's control is 0.98–1.01 m away. A softkey's farthest corner is 1.55 m away, the farthest of any control.

### Adding a display or a control

`build.py` makes the part as usual, then marks it while the interior is being built; `bake()` does the rest.

- `display(face, seat, name, x, y, w, h)` adds a screen in its bezel on a `Face`, the flat mounting frame that every panel in the cab is laid out on. `screen` adds the bare rectangle.
- `control(ob, panel, name, pivot, motion, axis, travel, trim=None)` exports the whole of `ob`, and `trim` with it. Its `axis` is in Blender's frame; the export turns it into the game's.

The names the build expects are listed at the top of `cab_checks.py`, so a new part goes there too.

### Drawing cost

Each separate mesh is one more draw in the main pass and in every shadow map that covers it. The tug has 40 of them: 16 displays, 22 controls and 2 trims.
Beyond 40 m, `ships.ts` leaves another tug's controls out (`CONTROL_RANGE`), since a softkey is under 3 pixels wide there. Controls that cast no shadow would save most of the own tug's extra draws, at the price of the small shadows round the levers.

## Review

A review agent checked the model as it was before the cab, in headless Blender, using ray casts, renders from the seats, signed volumes and a read of the glb, against the study and its renders. Everything it found is fixed in `build.py`:

- **Most of the hull was inside out.** Every swept fairing (the chine, the aft frame and housings, the bumper, the load frame and the cargo stringers) wound its faces inwards. So did every square bar (the windscreen frames, the spars and sills, and the roof raceways), because their frame was left-handed. With single-sided materials, the game drew them hollow. The study has the same faults, but its renders draw both sides, which hid them.
- **The bumper and load frame came up through the cockpit floor**, and **the cutting head was buried** in the chine's nose. The study has both of these too.
- **The sloping airlock ceiling** buried the aft third of the inner docking hatch and the aft lights, and left the roof hardpoint floating.
- **A 5 mm see-through slit** ran round both bulkheads, the doorway cut left a sill that flickered against the deck, and the threshold floated.
- **Floating parts:** the lettering, the conduits, the station handrails and a few plates, as listed above.

It confirmed:

- Only the lettering is double-sided, and the glass is single-sided and blended.
- All eleven anchors reach the glb in the right places.
- Both eyes are clear of geometry, and no frame crosses eye level.
- Every part of the study is present, apart from the deliberate departures.

## In the game

- **Other tugs** draw the whole model, interior included, so you can see the crew module's lit rooms through the glass. Each one carries its own number, with a plume on each drive. A docked tug shows in its berth in the Meridian's open bay, with its drives and beam off.
- **Your own tug** is drawn whole in the cockpit pass (`client/src/render/cockpit.ts`), not just the cab. From the seats you see the bumper, the cargo deck and the radiators through the glass. The cockpit's sun shadows cover the whole tug, so the window frames' shadows sweep across the cab as the tug turns. Spread over the whole tug, that map's texels are about 1.4 cm, which showed as steps along the frames' shadows on the dash. So a second, fine map covers 3 m round the seat's eye at about 3 mm a texel; the cab's materials read it there and fade to the whole-tug map towards its edge. It costs about 0.2 ms of GPU time. It draws straight onto the screen after the world's composite and costs about 0.3 ms at 1080p on the development machine. It used to have a multisampled target of its own, which cost about 3 ms (see the performance notes in [belt-rendering.md](belt-rendering.md)).
- **The bay.** Docked tugs ride in the Meridian's ventral bay, nose down out of its mouth, in the berths the Foundry study placed them in. The pilot launches with **L**, and docks by flying back into the bay slowly enough for the berth to catch the tug ([meridian.md](meridian.md)). While a berth turns the tug, the crew's view turns with their seats.

## Manoeuvring jets

The hull has four flush vernier banks, fore and aft on each side, of three outlets each. `tug.glb` has no anchors for the outlets, so `JETS` in `client/src/game/jets.ts` lists all twelve, measured from `flush_control_bank` in the build script: move a bank there, and that table has to follow.

- **Which outlet blows which way is that table's choice.** In each bank one outlet blows fore (fore banks) or aft (aft banks), one up and one down, all slanted 40° off the skin. Together the twelve can push and turn the tug about every axis.
- **The server says how hard the jets work** (`ShipState.jets`: the push and the turn), since only the server knows a jet's push from a bump against a rock. `shareOut` shares that work out among the outlets, and `TugJets` holds an outlet open for a hard push or pulses it for a gentle one.
- **The puffs** (`render/jet-puffs.ts`) and the valves' ticks and hiss ([sound.md](sound.md)) both follow `JetWorks`, so what the crew sees and hears agree.

## Collisions and the cutting head

- **Hull box.** The server treats a tug as a box round its hull, 13.0 × 5.3 × 20.5 m, centred off the tug's origin (`HULL_BOX_CENTRE`, `HULL_BOX_HALF` in `server/src/game/world/flight.rs`). Rocks meet it as they're drawn: the server tests their surface at the box's point nearest the rock's centre and at its corners, edge midpoints and face centres, and pushes the tug out along the face's normal, so it slides along a slanted face. The Meridian is a distance field that the box slides along ([meridian.md](meridian.md)), and a landmark is a sphere as tall as its surface towards the tug. Before this it was a 6 m sphere, so rocks could reach 5 m into the crew module and the drives.
- **Cutting head.** The laser's range and arc are measured from the cutting head under the cab's chin (`CUTTING_HEAD`, the `Laser` anchor). It's sent to the client in `Rules`, so the HUD's distances agree with the server's.
- **Freed blocks** collide with four boxes instead (`HULL_PARTS`): the crew module, the forward frame, the aft housing and the deck slab. They leave the space over the deck open, so a block can settle onto the capture point (`CATCH_POINT`, the `Capture` anchor), which is sent to the client in `Rules` for the deck marker.
- **Interiors at range.** Other tugs draw their interior only within 300 m (`INTERIOR_RANGE` in `client/src/render/ships.ts`).

## Blocks on the deck

A caught block stays on the tug, lashed to the cargo deck, until the Meridian has unloaded it. The block is the same chunk of rock that was drifting, at its real size.

- **The server** keeps each tug's blocks in the order they were caught (`server/src/game/world/deck.rs`) and sends them as `ShipState.stowed`: `id`, `resource`, `mass` still aboard and `halfExtents`. The Meridian takes the last block on first, at 30 t/s, so no block is ever pulled from under another.
- **The hold's rule is tonnes, not places.** The hold takes 60 t, and a face yields blocks of 15–35 t, so a full hold is usually two to four blocks and can be more. The deck has two pads. The first two blocks lie on those, aft then forward (the `StowAft` and `StowForward` anchors), and each block after them goes wherever it lies lowest: beside the others if there's room, on top of them if not (`restingPlace` in `client/src/game/deck.ts`). Nothing in the rules depends on where a block lies.
- **Straps** run from the pads' tie-down sockets over whatever is under them, along the convex hull of the stone (`strapOver`). A block that lies between the straps' four planes isn't held by one.
- **Drawing.** `client/src/render/deck.ts` eases a caught block from where it was caught to its place in 1.3 s, and lifts an unloaded one off. The local player's own deck is drawn with the cockpit, so its materials go through `Cockpit.dress`; the other tug's is drawn in the world, with the asteroids' far shapes from ten block radii away (`AsteroidRenderer.detailChunk`), which keeps its cost in the sun's shadow maps small. Both take the bay's lamps, but cast no shadow from those.
- **Views.** The forward load frame stands between both seats and the deck, so the crew see their own blocks only once the load is stacked higher than the frame. The other tug's crew see them plainly.

## Impacts

A tug's hull striking a rock, a landmark, the Meridian or a freed block is an `impact` event in the snapshot of its tick (`MiningEvent::Impact`, `server/src/game/world/impacts.rs`). Impacts do no damage.

| Field           | What the field holds                                                                        |
| --------------- | ------------------------------------------------------------------------------------------- |
| `ship`          | The tug struck                                                                              |
| `with`, `other` | What the tug struck (`rock`, `landmark`, `meridian`, `block`), and the rock's or block's id |
| `at`, `hull`    | Where they met, in the world and in the tug's own frame, so a system can tell what was hit  |
| `push`          | The way the tug was pushed, a unit vector in the world                                      |
| `speed`         | How fast the hull was closing, m/s                                                          |
| `impulse`       | The momentum the tug took, kN·s: over the tug's mass in tonnes, the jolt in m/s             |

- **One blow, one event.** Collisions call `Ship::strike`, and `World::report_impacts` sends each tug's hardest strike of the tick. A tug left thrusting against a rock meets the rock every tick, so a strike slower than 5.5 m/s counts only when it's faster than 0.4 m/s and twice as fast as what the tug has just been meeting (forgotten over about an eighth of a second). Anything faster always counts, since no tug leans that hard. A tug that slides along the Meridian also scrapes over its unevenness: a touch slower than 5.5 m/s and than a fifth of the sliding speed isn't a strike.
- **Server systems** read the tick's impacts from `World::events` after `report_impacts` has run in `World::step`.
- **How hard a blow feels** is `impactStrength` in `client/src/game/impact.ts`, 0–1 on a logarithmic scale of the jolt: about 0.2 for 1 m/s, 0.5 for 5 m/s and 0.8 for 20 m/s. The shake, the dust, the sparks and the sound all follow that number.
- **The cab's shake** (`client/src/render/shake.ts`) moves the eye up to 2.5 cm in its seat and is over in half a second. The eye never turns, and aim and thrust don't use the camera, so a blow can't throw either off. The shake is off by default for players whose system asks for reduced motion, and the settings have a switch.

## Known gaps

- The hull box fills the open space over the cargo deck, so a rock can stop up to 4.5 m above the deck there. Blocks use the four open-deck boxes; rocks could too.
- From either seat the cargo deck is behind and to the right, out of view, so a catch is flown on the HUD's catch cue and the edge-pinned deck marker. External camera feeds (cockpit note, stage 3) would show it.
- Looking back over your shoulder (past about 110°), the seat backs fill much of the view. The eye doesn't move as the head turns.
- The screens are dark glass until the game draws them.
- The cab's lettering is set in macOS's DIN faces, like the client's. The visual identity's Sofia Sans Extra Condensed isn't in the repository yet.
- In shadow the cab is lit by one dim cabin light behind the seats, so the pump grips and hatch levers are dark red on black there. Their luminous ticks still show which way each is turned.
