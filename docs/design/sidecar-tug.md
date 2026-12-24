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
- **Size.** 20.3 m from nose to nozzles, 13.0 m wide and 5.3 m high.

## The game model

`assets/tug/build.py` builds the model in Blender, saves `assets/tug/tug.blend` and exports `client/public/models/tug.glb`. The README's Models section shows how to run it. The geometry is the study's, part for part (`assets/concepts/tug-layouts/build.py`: `sidecar`, `space`, `sidecar_cabin_details`), made ready for the game:

- The study's payload block, tank envelopes, cutaway guides, figures and sightline test rocks are left out. The screen readouts are left out too; the game will draw the screens.
- Every part is sorted into one of five groups:
  - `Exterior`, the hull and everything on it;
  - `Glass`, the cab's panes, at alpha 0.15;
  - `Interior`, the crew module's rooms;
  - `Numeral01` and `Numeral02`, the hull numbers (the client shows one per tug).
- Labels become meshes, double-sided. Every other material is single-sided.
- Modifiers are applied, and the meshes are joined per part and material: 37 meshes (draw calls), plus 36 in the shadow pass, and about 25.7k triangles. The interior is 42% of those and the lettering about 15%.
- Empties mark what the client needs:
  - each nozzle exit, which gets a plume;
  - the cutting head, where the beam starts;
  - the seated eyes, 1.45 m above the deck (0.87 m above the cushion; the study used 1.51 m, which is 0.93 m). From there the console's coaming meets the forward view 29° below the horizon, just above the windscreen's lower edge at 31°;
  - the cabin light;
  - the capture point over the cargo deck, where blocks are caught (the server's `CATCH_POINT`);
  - the docking port and the two stow positions, for later.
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
- The room names over the hatches are 5.5 cm tall and sit within their 9.5 cm lights. The study's letters were 7.6 cm tall and ran off the lights' top edge, where they vanished against the lintel.
- The hull lettering, the station and wall conduits, the berth plate, the locker releases and the caution plaques sit on their surfaces, and the station handrails have brackets. They floated 1–7 cm off them.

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

- **Other tugs** draw the whole model, interior included, so you can see the crew module's lit rooms through the glass. Each one carries its own number, with a plume on each drive. A stowed tug now shows in its berth in the Meridian's open bay. The client used to hide stowed tugs, from when the Meridian's hull was closed.
- **Your own tug** is drawn whole in the cockpit pass (`client/src/render/cockpit.ts`), not just the cab. From the seats you see the bumper, the cargo deck and the radiators through the glass. The cockpit's sun shadows cover the whole tug, so the window frames' shadows sweep across the cab as the tug turns. Spread over the whole tug, that map's texels are about 1.4 cm, which showed as steps along the frames' shadows on the dash. So a second, fine map covers 3 m round the seat's eye at about 3 mm a texel; the cab's materials read it there and fade to the whole-tug map towards its edge. It costs about 0.2 ms of GPU time. It draws straight onto the screen after the world's composite and costs about 0.3 ms at 1080p on the development machine. It used to have a multisampled target of its own, which cost about 3 ms (see the performance notes in [belt-rendering.md](belt-rendering.md)).
- **The bay.** Stowed tugs ride in the Meridian's ventral bay, nose down out of its mouth, in the berths the Foundry study placed them in ([meridian.md](meridian.md)).

## Collisions and the cutting head

- **Hull box.** The server treats a tug as a box round its hull, 13.0 × 5.3 × 20.3 m, centred off the tug's origin (`HULL_BOX_CENTRE`, `HULL_BOX_HALF` in `server/src/game/world.rs`). Rocks meet it as they're drawn: the server tests their surface at the box's point nearest the rock's centre and at its corners, edge midpoints and face centres, and pushes the tug out along the face's normal, so it slides along a slanted face. The Meridian is a sphere at the closest point of its spine, and a landmark is a sphere as tall as its surface towards the tug. Before this it was a 6 m sphere, so rocks could reach 5 m into the crew module and the drives.
- **Cutting head.** The laser's range and arc are measured from the cutting head under the cab's chin (`CUTTING_HEAD`, the `Laser` anchor). It's sent to the client in `Rules`, so the HUD's distances agree with the server's.
- **Freed blocks** collide with four boxes instead (`HULL_PARTS`): the crew module, the forward frame, the aft housing and the deck slab. They leave the space over the deck open, so a block can settle onto the capture point (`CATCH_POINT`, the `Capture` anchor), which is sent to the client in `Rules` for the deck marker.
- **Interiors at range.** Other tugs draw their interior only within 300 m (`INTERIOR_RANGE` in `client/src/render/ships.ts`).

## Known gaps

- The hull box fills the open space over the cargo deck, so a rock can stop up to 4.5 m above the deck there. Blocks use the four open-deck boxes; rocks could too.
- From either seat the cargo deck is behind and to the right, out of view, so a catch is flown on the HUD's catch cue and the edge-pinned deck marker. External camera feeds (cockpit note, stage 3) would show it.
- Looking back over your shoulder (past about 110°), the seat backs fill much of the view. The eye doesn't move as the head turns.
- The screens are dark glass until the game draws them.
