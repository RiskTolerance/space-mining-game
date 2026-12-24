# The Meridian: the Foundry layout

The expedition ship as the game draws it. Of the three Meridian layouts studied on 2026-11-21 (Causeway, Foundry and Trestle; `docs/design/concepts/meridian-layouts.jpg`), the Foundry was refined (`foundry-refinement.jpg`) and replaced the whitebox the same day. The study's scene is `assets/concepts/meridian-layouts/meridian-layouts.blend`, built from the system volumes in `assets/concepts/meridian-volumes/`.

![Foundry](concepts/foundry-refinement.jpg)

## The ship

437 m long, 176 m across its deployed radiators and 140 m deep, for 900 people:

- **Forward:** two shielded habitat drums inside a static water jacket, with broad armoured shoulders carrying six Titan landers in outboard cradles.
- **Amidships:** the thrust frame, four reaction-water tanks and the radiator wings, hot panels aft.
- **Aft:** the reactor's shadow shield, the power core and a single magnetic nozzle, 34 m across at its exit.
- **Under the thrust axis:** the flight deck, a hangar rolled on its side. Its floor is the port wall, and its bay opens downward. Two 30 × 18 × 12 m berths sit fore and aft of each other. Further forward are the Clamshell parking cells, the ice intake with its bag gantry, the melt plant and the fabrication enclosure.

## The game model

`assets/meridian/build.py` (headless Blender) makes the study ready for the game:

- **What's kept:** only the exterior. The study's system reservations, its 1:1 Sidecar and Clamshell references and its crew figure are dropped; the docked Sidecars only set the berths.
- **Geometry:** the bevel modifiers are applied and labels become meshes. The study paints parts it copies per object, so materials come from each object's slots, not its mesh.
- **Materials:** reduced to the study's flat Principled values; the bump noise is dropped. A shader the study left unwired to its output (the flight deck's windscreen, which exported as white metal) is wired up. They're single-sided except the labels.
- **Normals:** the study has 155 parts modelled inside out, which drew dark from outside, the habitat worst. The build turns every closed part outward and fails if any stay inverted.
- **The drive truss:** the study leaves the drive standing 15 m clear of the thrust frame with nothing between them. The build bridges the gap with four cross-braced longerons in the panel charcoal, a stand-in until the study closes it.
- **Meshes:** joined per material, 23 in all, about 121k triangles. `meridian.glb` is about 4.3 MB.
- **The client's anchor:** `Drive`, the nozzle exit, where the departure plume starts.

The build also writes what the server needs, in the game's frame (nose -Z, up +Y):

- **`server/src/game/meridian.json`:**
  - **Berths:** the study's docked Sidecars, shifted so the game tug's origin, not its hull box's centre, sits there. Tug 1 rides aft and tug 2 forward, both nose down out of the bay's mouth with their bellies on its floor.
  - **The delivery zone:** a sphere of 45 m radius centred 24 m under the bay's mouth, so it reaches up past both berths. A tug unloads and refuels anywhere from its berth to about 70 m under the bay.
  - **Launch points:** inside the zone, 44 m under the bay's mouth and 30 m from the zone's centre towards the belt, level with each berth, nose towards the belt.
- **`server/src/game/meridian_hull.bin`:** the signed distance from a surface 1.1 m off the hull, on a 2 m grid (100 × 82 × 230 samples, 641 KB run-length encoded). It's positive outside, and negative in enclosed space (such as the habitat jacket and the tanks) and within 1.1 m of any part. That margin makes the thinnest parts, the radiator panels, read as solid slabs on a 2 m grid. The enclosed space is found by flood-filling the outside from the grid's edges.

## In the game

- **Orientation:** the ship rides upright on the belt's plane with its nose at -Z, as the whitebox did. The belt lies to starboard (+X), so a returning tug comes in under the keel and up into the zone.
- **Stowed tugs** ride in their berths. Launching, changing tug and the recall work as before, from the new berths, zone and launch points.
- **Hull collisions (`meridian.rs`):**
  - A tug's hull box is tested against the distance field at points no more than 2 m apart over its surface.
  - The deepest point inside the field pushes the tug out along its slope, up to four times a step, so a tug keeps about 1.1 m off the hull even in a corner.
  - Near the Meridian a tug moves and turns together, in steps that carry no part of its hull more than 1 m. Neither flying at boost nor swinging its nose round takes it past a radiator panel's 2 m slab. A step that would leave the tug deeper in the hull is undone.
  - Freed blocks are pushed out by their bounding radius.
- **Running lights** go at the hull's extremities, so the side lights sit on the radiator tips.

## Known gaps

- **Lighting:** under level 1's sun, which comes mostly from behind the stern, the habitat's starboard flank is lit only at a grazing angle and sits in the radiator wings' shadow. Lighting it from the belt means turning the ship or the sun. That's an art-direction call ([belt-rendering.md](belt-rendering.md) sets the sun).
- **The bay is dark inside:** only its emissive strips glow. A real light there would cost every lit material in the scene a little.
- **Collisions:** holding thrust into the hull bounces the tug off it (`BOUNCE`) and burns propellant.
- **The radiator booms:** the study leaves gaps between the radiator panels at their booms, 2.9 m and 6.1 m. A tug can slip through the wider one. Closing or keeping them is for the study.
- **The drive truss** is the build's stand-in (above).
- **Download size:** the model is 4.3 MB uncompressed; meshopt or Draco compression would shrink it.
- **Source file:** the build reads the study's `.blend` (`assets/concepts/meridian-layouts/meridian-layouts.blend`), so moving or changing that file changes the game model. `assets/meridian/meridian.blend` keeps the processed model.
- **The landers** are the study's placeholders.
- **Smaller things from the model review,** none blocking:
  - the tanks' tessellation shows up close;
  - keel frames and the ice fill float clear of the hull in places;
  - the thrust rails z-fight;
  - the task lights' emission;
  - decal offsets;
  - a 0.8 m slit between the two starboard bay hoods shows sky from inside the bay, probably the intended seam.
