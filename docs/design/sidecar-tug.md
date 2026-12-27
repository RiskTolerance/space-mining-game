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
  - the displays and the controls, each a mesh of its own (see [Screens and controls](#screens-and-controls)).
- Labels become meshes, double-sided. Every other material is single-sided.
- Modifiers are applied, and the meshes are joined per part and material, apart from the displays and controls: 35 joined meshes, 5 displays, 31 controls and 2 control trims, 73 meshes in all, and about 25.8k triangles. The interior is 42% of those and the lettering about 15%.
- Only the displays have texture coordinates, and only the controls have extras.
- Empties mark what the client needs:
  - each nozzle exit, which gets a plume;
  - the cutting head, where the beam starts;
  - the seated eyes, 1.28 m above the deck and 0.87 m above the cushion. Straight ahead of either seat, the glass runs from 19.0° above the horizon, at the windscreen's top frame, to 21.0° below it, at the console's coaming (ray casts from `EyePilot` and `EyeCutter` at azimuth 0; the two seats measure the same). The nose, the thrust and the crosshair point along the horizon, so they sit near the window's middle;
  - the cabin light;
  - the capture point over the cargo deck, where blocks are caught (the server's `CATCH_POINT`);
  - the two stow positions, where the first two blocks lie (see [Blocks on the deck](#blocks-on-the-deck));
  - the docking port, for later.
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
- The cockpit deck is level with the aisle deck. It stood 5.5 cm proud.
- Both seats and their eyes sit lower than the study's: the cushions by 0.17 m and the eyes by 0.23 m. From the study's eye, 1.51 m above the deck, the glass ahead runs from 13.1° above the horizon to 30.9° below it, which makes the crosshair look high and the thrust look tilted up.
- The room names over the hatches are 5.5 cm tall and sit within their 9.5 cm lights. The study's letters were 7.6 cm tall and ran off the lights' top edge, where they vanished against the lintel.
- The hull chine's starboard side sits 4 cm inside the cargo deck spine's face, the load frame's nose sits 7–10 cm inside the bumper, and the aft ceramic fairing's sides sit 5–9 cm from where the study had them. In the study these ceramic and graphite skins were almost flush, so the colours met in ragged edges and stray strips.
- The hull lettering, the station and wall conduits, the berth plate, the locker releases and the caution plaques sit on their surfaces, and the station handrails have brackets. They floated 1–7 cm off them.

## Screens and controls

The client can draw on each display and work each control by name. The names, texture coordinates and pivots below are a contract: a new cab keeps the rules and fills in its own tables.

### Naming contract

- **A display** is `Screen · <Seat> · <Name>`, where the seat is `Pilot`, `Cutter` or `Aft`. The mesh is the display's face alone; the bezel stays in `Interior · Screen face`. Its origin is the middle of the face.
- **A control** is `Control · <Panel> · <Name>`: one mesh in one material, unrotated and unscaled, with its origin at its pivot. A console's keys take their seat as the panel, and their names begin with their display's (`Left softkey 1` belongs to `Screen · Pilot · Left`).
- **A control's trim** is `Trim · <Panel> · <Name>`, a child of the control. It holds the parts that move with the control but are in another material, such as a pump's grip. A click on a trim is a click on its parent.
- **Numbers** run from the left, as someone facing the panel sees it.
- **Displays and controls are direct children** of the model's root, like the joined meshes. `ships.ts` tests only those when it hides a far-off tug's cabin.
- **In three.js** the loader turns spaces into underscores, so `getObjectByName` wants `Screen_·_Pilot_·_Left`. The name as written here is in `userData.name`.

### Texture coordinates

A display's coordinates run from 0 to 1 across its face, upright and unmirrored for the viewer in its seat. In Blender, u runs left to right and v bottom to top. The exporter flips v, because a glTF image starts at its top left, so in the client **v is 0 at the display's top edge**. A three.js `CanvasTexture` therefore needs `flipY = false`; with three's default, the picture is upside down.

### Motion

Each control carries two glTF extras, which three.js puts in `userData`: `motion`, how the control moves, and `axis`, a unit vector in the game's frame. The controls are unrotated, so a client can use `axis` as it stands.

| `motion` | `axis` points         | The control's origin           | The control moves by                                                   |
| -------- | --------------------- | ------------------------------ | ---------------------------------------------------------------------- |
| `press`  | out of the panel      | the middle of the key          | sliding against `axis`; a key's top is 2.2 cm above the console        |
| `toggle` | to the viewer's right | the hinge, at the panel's face | turning about `axis`; a positive turn tips the switch's outer end down |
| `turn`   | out of the panel      | on the knob's axis             | turning about `axis`; a positive turn is anticlockwise to its viewer   |

### Displays

Positions are the origins, in metres in the game's frame (nose -Z, up +Y).

| Name                      | Where                                                             | Position           | Face (m)      | Width ÷ height |
| ------------------------- | ----------------------------------------------------------------- | ------------------ | ------------- | -------------- |
| `Screen · Pilot · Left`   | Pilot's console, 22° up from flat                                 | -5.82, 0.77, -6.91 | 0.482 × 0.302 | 1.60           |
| `Screen · Pilot · Right`  | Pilot's console                                                   | -5.24, 0.77, -6.91 | 0.482 × 0.302 | 1.60           |
| `Screen · Cutter · Left`  | Cutter's console, 22° up from flat                                | -3.92, 0.77, -6.91 | 0.482 × 0.302 | 1.60           |
| `Screen · Cutter · Right` | Cutter's console                                                  | -3.34, 0.77, -6.91 | 0.482 × 0.302 | 1.60           |
| `Screen · Aft · Pressure` | Pressure station, airlock's port wall; out of sight of both seats | -5.84, 1.06, 5.51  | 0.868 × 0.208 | 4.17           |

### Controls

| Names                                                                        | Where                                                   | Origins                                                   | `motion` |
| ---------------------------------------------------------------------------- | ------------------------------------------------------- | --------------------------------------------------------- | -------- |
| `Control · Pilot · Left softkey 1` to `4`                                    | Under the pilot's left display                          | x -5.964, -5.868, -5.772, -5.676; y 0.687; z -6.734       | `press`  |
| `Control · Pilot · Right softkey 1` to `4`                                   | Under the pilot's right display                         | x -5.384, -5.288, -5.192, -5.096; y 0.687; z -6.734       | `press`  |
| `Control · Cutter · Left softkey 1` to `4`                                   | Under the cutter's left display                         | x -4.064, -3.968, -3.872, -3.776; y 0.687; z -6.734       | `press`  |
| `Control · Cutter · Right softkey 1` to `4`                                  | Under the cutter's right display                        | x -3.484, -3.388, -3.292, -3.196; y 0.687; z -6.734       | `press`  |
| `Control · Bus · Breaker A1` to `A5`                                         | Bus station, systems room's starboard wall, lower row   | x -3.336; y 0.690; z -0.454, -0.257, -0.060, 0.137, 0.334 | `toggle` |
| `Control · Bus · Breaker B1` to `B5`                                         | Bus station, upper row                                  | x -3.336; y 0.970; z as the lower row                     | `toggle` |
| `Control · Coolant · Pump 1`, `Pump 2` (each with a `Trim`, the red grip)    | Coolant station, systems room's port wall: aft, forward | x -5.874; y 0.840; z 1.610, 0.910                         | `turn`   |
| `Control · Pressure · Valve 1` to `3` (the yellow handle; the body is fixed) | Pressure station, under the readout: aft to forward     | x -5.803; y 0.660; z 5.890, 5.510, 5.130                  | `turn`   |

The hand controllers and the optics cartridges' release tabs are still part of the joined interior.

**Reach.** The client's click ray stops 1.5 m from the seat's eye. From either seat that covers the seat's own two displays and eight softkeys, 0.8–1.1 m away, and nothing else. The other seat's console starts at 1.6 m, the bus breakers and coolant pumps are 5.6–8.3 m away, and the pressure station more than 11 m.

### Adding a display or a control

`build.py` makes the part as usual, then marks it while the interior is being built; `bake()` does the rest.

- `screen(ob, seat, name, facing, up)` exports the side of `ob` that looks along `facing`, with `up` pointing up the picture.
- `control(ob, panel, name, pivot, motion, axis, trim=None)` exports the whole of `ob`, and `trim` with it. Its `axis` is in Blender's frame; the export turns it into the game's.

### Drawing cost

Each separate mesh is one more draw in the main pass and in every shadow map that covers it. The tug alone takes a frame from 159 draws to 223, and with another tug 25 m ahead from 265 to 437. That was measured with the client's `View` in headless Chrome on an M3 Pro, and costs 0.15–0.25 ms of CPU time; the GPU's share is lost in the noise. Two savings are open to the client:

- **Leaving the controls off other tugs** saves about 100 of those draws (437 down to 338). Through another tug's glass, a softkey is a few pixels wide at most.
- **Controls that cast no shadow** save 57 of the own tug's 64 extra draws, at the price of the small shadows round the keys.

## Review

A review agent checked the model in headless Blender, using ray casts, renders from the seats, signed volumes and a read of the glb, against the study and its renders. Everything it found is fixed in `build.py`:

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

- **One blow, one event.** Collisions call `Ship::strike`, and `World::report_impacts` sends each tug's hardest strike of the tick. A tug left thrusting against a rock meets the rock every tick, so a strike counts only when it's faster than 0.4 m/s and twice as fast as what the tug has just been meeting (forgotten over about an eighth of a second).
- **Server systems** read the tick's impacts from `World::events` after `report_impacts` has run in `World::step`.
- **How hard a blow feels** is `impactStrength` in `client/src/game/impact.ts`, 0–1 on a logarithmic scale of the jolt: about 0.2 for 1 m/s, 0.5 for 5 m/s and 0.8 for 20 m/s. The shake, the dust, the sparks and the sound all follow that number.
- **The cab's shake** (`client/src/render/shake.ts`) moves the eye up to 2.5 cm in its seat and is over in half a second. The eye never turns, and aim and thrust don't use the camera, so a blow can't throw either off. The shake is off by default for players whose system asks for reduced motion, and the settings have a switch.

## Known gaps

- The hull box fills the open space over the cargo deck, so a rock can stop up to 4.5 m above the deck there. Blocks use the four open-deck boxes; rocks could too.
- From either seat the cargo deck is behind and to the right, out of view, so a catch is flown on the HUD's catch cue and the edge-pinned deck marker. External camera feeds (cockpit note, stage 3) would show it.
- The hand controllers stand on nothing, beside and ahead of each seat, with their grips 0.42 m above the cushion: chest height, where an elbow rest would put them at about 0.25 m.
- Looking back over your shoulder (past about 110°), the seat backs fill much of the view. The eye doesn't move as the head turns.
- The screens are dark glass until the game draws them.
