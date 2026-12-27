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
- **The drive truss:** the study leaves the drive standing 15 m clear of the thrust frame with nothing between them. The build's truss runs from the aft ends of the four thrust rails, through a ring at y -137, to four pads on the shadow shield's face, tapering as it goes. All four faces of both bays are cross-braced, and the reactor's service trunk and coolant mains run down the middle.
- **Loose parts:** the study leaves parts hanging in space. `CORRECTIONS` in the build moves some onto the hull behind them (the landers' sensor housings and rails, shutters, the gas feed, service rails, flags, guide lights and number plates). `repairs` joins the rest: the power core and its conversion units, the nozzle's coil spines, the debris shield, the bunker's ice, the keel frames, and the booms of four radiator wings (two run on to the thrust rails, two turn into the tanks' forward domes).
- **Lettering** stands 3 cm off the surface behind it (`LETTERING_GAP`), so it doesn't flicker from a distance.
- **Meshes:** joined per material, 23 in all, about 135k triangles. `meridian.glb` is about 5.3 MB.

### The bay

The build fits out the ventral bay for the crews who start and finish every sortie docked in it (`bay`, `cradles`). The bay uses only the materials the ship already has, and only its strips, markings and numbers glow.

- **The walls** carry ribs, stringers, conduit, light strips, each berth's number and an umbilical arm. A second arm reaches down beside each tug from the service spine, under the seam between the two starboard hoods.
- **The rear wall** has the crew airlock (a lit doorway with its door parked open beside it), lockers, the bay's control room and each berth's number, large enough to read from the approach.
- **The mouth** has a numbered guide post between the berths, chevrons and a lit sill. Two lit guide booms per berth run 15 m out of the mouth, below the tugs' path, with the berth's number on a board under the bar across their far end, clear of the bar from inside and out.
- **The cradles** are two pairs of pads under each tug. The build measures `assets/tug/tug.blend` and makes each pad as tall as the lowest part of the belly that passes over it, so the tugs rest within 5 mm of the pads and leave without scraping them.
- **The way out:** the build fails if a docked tug clips anything, in its berth or leaving, or if anything stands within 2 m of its hull on either side or above for 60 m (`check_berths`). The deck is 1.4 m under a docked tug's crew module.
- **The sun:** the game's shadow bias comes to about a metre, so sunlight leaks through thin walls onto whatever touches their inner faces. Slabs buried near the outer faces of the bay's walls and hoods keep the bay dark. The client also leaves the sun out of the bay's materials altogether up to 4 m inside the mouth.

### The bay's light

Four floodlights light the bay, in warm white (`client/src/render/bay-lights.ts`). Each stands at a `BayLight` empty and shines along the empty's -Z.

| Lamp                       | Strength | Beam: full to / ends at | Lights                                               |
| -------------------------- | -------- | ----------------------- | ---------------------------------------------------- |
| `BayLight01`, `BayLight02` | 600 cd   | 34° / 66° off the axis  | each berth's tug, the deck round it, the nearer wall |
| `BayLight03`               | 320 cd   | 30° / 66°               | the crew aisle, the airlock and the control room     |
| `BayLight04`               | 800 cd   | 18° / 56°               | the mouth and the approach guides                    |

- **The lamps aren't three.js lights.** A three.js light costs every lit material in the scene, asteroids included: four spotlights cost about 1 ms a frame out in the belt, where nobody sees them. The bay's lamps are a term added only to the Meridian's and the tugs' materials, and a fragment out of the lamps' reach costs one distance test. Baking the light into the model was ruled out because a tug moves through the bay and has to be lit by the lamps and shadow them.
- **The lamps' shadows** come from the bay's part of the ship and from the tugs. The four shadow maps share one texture, and they're only redrawn while a tug moves within 66 m of the bay's mouth.
- **The bounced light** (`FROM_DECK`, `FROM_CEILING`) stands in for the sky in the bay: warm from the lit deck, cool from the ceiling's strips, strongest over the deck and falling off into the corners. The sky's light eases back in from 8 m inside the mouth to 14 m outside.
- **The cab** is drawn in a pass of its own, with its own sun (`client/src/render/cockpit.ts`). The cab's materials take the same lamps and bounced light, and read the world's sun shadow map, so the Meridian and the rocks shade the cab in the bay, at the mouth and anywhere in their shadows outside.
- **Cost** (1080p, default settings, M3 Pro): too little to measure in the belt, and about 15% of a frame in the bay with the other tug in view, which is about 0.8 ms of a 5 ms frame. The machine was busy when this was measured, so trust the share more than the milliseconds. Looking ahead from a docked tug costs about a third of that, and a tug moving through the bay adds about 6% of a frame for the shadows.
- **Changing the bay's shape** in `build.py` means changing `BAY` and `CASTERS` in `bay-lights.ts` to match.

### Anchors

`meridian.glb` carries these empties. Those with a rotation look along their own -Z with +Y up, as a three.js camera does. `loadModel` keeps only an anchor's position, so code that needs a rotation takes the object from the scene: `scene.getObjectByName("CamBay")`.

| Name                       | Place                                               | Rotation                                   |
| -------------------------- | --------------------------------------------------- | ------------------------------------------ |
| `Drive`                    | the nozzle's exit, where the departure plume starts | none                                       |
| `Dock`                     | the delivery zone's centre                          | none                                       |
| `Berth01`, `Berth02`       | the docked tugs' origins, as in `meridian.json`     | the tug's attitude                         |
| `CamBay`                   | high in the bay's rear corner beside berth 1        | over both berths, out of the mouth         |
| `CamMouth`                 | under the hoods' lip on the centreline              | down the approach guides                   |
| `CamStern`                 | 80 m behind the nozzle's exit, to starboard         | into the nozzle, the ship beyond           |
| `CamKeel`                  | 104 m below the thrust axis, to starboard           | up into the bay's mouth and along the keel |
| `BayLight01`, `BayLight02` | over the bow of the tug in berth 1, berth 2         | down at that tug                           |
| `BayLight03`               | over the crew aisle                                 | at the airlock                             |
| `BayLight04`               | under the hoods' lip                                | down the approach guides                   |

`CamBay` and `CamMouth` are framed for a 75° horizontal field of view (47° vertical at 16:9), `CamStern` and `CamKeel` for 60° (36° vertical).

The client's floodlights stand at the `BayLight` empties (see [The bay's light](#the-bays-light)).

### The server's files

The build also writes what the server needs, in the game's frame (nose -Z, up +Y):

- **`server/src/game/meridian.json`:**
  - **Berths:** the study's docked Sidecars, shifted so the game tug's origin, not its hull box's centre, sits there. Tug 1 rides aft and tug 2 forward, both nose down out of the bay's mouth, roofs to starboard, resting on their cradles.
  - **The delivery zone:** a sphere of 45 m radius centred 24 m under the bay's mouth, so it reaches up past both berths. A tug unloads and refuels anywhere from its berth to about 70 m under the bay.
  - **Launch points:** inside the zone, 44 m under the bay's mouth and 30 m from the zone's centre towards the belt, level with each berth, nose towards the belt. The server doesn't read the launch points: a tug launches from its berth.
- **`server/src/game/meridian_hull.bin`:** the signed distance from a surface 1.1 m off the hull, on a 2 m grid (100 × 82 × 230 samples, 661 KB run-length encoded). It's positive outside, and negative in enclosed space (such as the habitat jacket and the tanks) and within 1.1 m of any part. That margin makes the thinnest parts, the radiator panels, read as solid slabs on a 2 m grid. The enclosed space is found by flood-filling the outside from the grid's edges. The tugs' cradles are left out of the field: a docked tug touches them, and would otherwise sit inside that margin.

## In the game

- **Orientation:** the ship rides upright on the belt's plane with its nose at -Z, as the whitebox did. The belt lies to starboard (+X), so a returning tug comes in under the keel and up into the zone.
- **Docked tugs** ride in their berths. Crews start each level docked, an empty tug left alongside docks by itself, and every tug is docked for the departure. A tug counts as aboard for the recall anywhere in the delivery zone.
- **Berth catch (`world/docking.rs`):**
  - A berth catches its own crewed tug at any attitude once the tug is slower than 5 m/s relative to the Meridian and at least partly in the bay: within 13 m of the berth, or with its nose or tail inside the mouth in front of either berth.
  - The guide booms hold up a tug that lies across the berth's own attitude, because its lower side meets the bar at their far end, about 40 m from the berth. A berth also takes a tug whose nose or tail is over the booms, but only while the tug touches the hull and its pilot thrusts inwards.
  - A berth never catches a tug whose pilot thrusts out of the bay, or one that passes the mouth faster than 5 m/s. A tug that hovers over the booms or in the delivery zone is left alone.
  - The marker that leads a pilot home (`dockPoint` in `client/src/game/hud.ts`) sits on the tug's berth only while the tug is within 30° of straight in front of the bay. From anywhere else alongside, the marker sits at the delivery zone's centre and leads the tug round the bay's walls first.
- **The way in (`world/berthing.rs`):**
  - The berth lays the tug's belly to its floor while it spins the tug about the floor's normal until the nose points out. The way in starts at the tug's own velocity and ends at rest. A berth that catches a tug in the middle of a roll lets the roll ease off over 0.8 s, about 16° at the full rate, and the pilot's keys do nothing from the catch until the next launch.
  - The berth plans the whole way before it takes the tug. Some ways go in along one curve, straight or lifted off the floor and swung out towards the mouth. Others go by a place outside the mouth where the tug has room to turn, and some of those back the tug out to there first. The berth takes the quickest way that goes no deeper than 0.1 m into the 1.1 m margin round the hull. If no way is that clear, the berth takes the least bad one, so no tug is refused for lack of room.
  - Thin parts are why the limit is so small. On the field's 2 m grid, the umbilical arm between the berths and the guide booms read up to a metre shallower than they're drawn, so a deeper limit let a way go right through them. The field still hides a little: in about 1 catch in 100, a part as drawn comes 0.3 to 1 m into the tug's hull box on the way in.
  - A single curve takes 3 s, up to 3 s more for the turn, and a second for each 5 m past the first 13. The moves of a longer way overlap, so the tug never stops between them. A tug that comes to the mouth nose first takes about 10 s, and the longest ways take 21 s.
  - The plan also keeps 0.6 m from the other tug, wherever it's docked, being drawn in or flying. A tug that already touches the docked one, or is closer to it than that, only has to draw away from it, so a tug flown into the docked tug docks too. If a tug that's flying or being drawn in is in every way, the berth waits. Two tugs that each stop right in front of the other's berth both wait until one of them moves.
- **Launching:** the berth pushes the tug straight out at 4 m/s, nose first. The flight computer holds that speed until the pilot thrusts, and otherwise stops the tug 46 m from its berth, its tail past the guide booms, so it can turn any way. If the pilot turns sooner and the tail meets a wall or a boom, the tug flies on without turning until its tail is clear. The berth leaves a launched tug alone, hovering or not, until the tug is 46 m from its berth or its pilot thrusts back in, so a pilot may turn aside right by the bay.
- **A refused launch:** while the other tug is being drawn in across a tug's way out, the berth doesn't let go. The server tells the pilot who tried to launch (`LaunchRefused`), and the status line on that player's Main screen says why until the other tug is in its berth.
- **Launch slack:** a docked tug's belly is about 0.13 m inside the hull field's margin, which would push a launched tug sideways. A launched tug may therefore sit 0.8 m into the margin until its hull is clear of the field.
- **Hull collisions (`world/contact.rs`):**
  - A tug's hull box is tested against the distance field at points no more than 0.5 m apart over its surface.
  - The deepest point inside the field pushes the tug out, against the faces of the box that the point is on, until the hull is clear. A tug keeps about 1.1 m off the hull even in a corner.
  - Each push takes the speed into the surface off the tug and leaves the rest, so a tug that thrusts at a slant slides along the hull. A tug that meets the hull faster than 5.5 m/s bounces, and a slower one leans on it: a tug on boost with dry tanks gains 5 m/s in a tick, and would otherwise bounce on a wall that it leans on.
  - A tug pressed squarely on something narrow, such as the end of a guide boom, slips off towards the nearer edge of its own hull. The slip only turns speed that the surface took, so it never adds any. A tug pressed squarely on a broad wall stays there until its pilot thrusts another way.
  - Near the Meridian a tug goes in steps that carry no part of its hull more than 1 m, and each step moves the tug and then turns it. Neither flying at boost nor swinging its nose round nor rolling takes a tug past a radiator panel's 2 m slab. A move that would leave the tug deeper in the hull is tried again along the surface, up to three times, and is undone only if none of the tries works.
  - A tug that turns against a wall pushes itself off at 3 m/s at most, and turns as slowly as that takes: end for end in about 4 s. A turn that would jam the hull doesn't happen, and the tug flies on without it.
  - A tug that rubs in a gap it only just fits gets up to 0.8 m of the margin as slack, like a launched one, so the field's unevenness can't jam it there.
  - Freed blocks are pushed out by their bounding radius.
- **Running lights** go at the hull's extremities, so the side lights sit on the radiator tips.

## Known gaps

- **Lighting:** under level 1's sun, which comes mostly from behind the stern, the habitat's starboard flank is lit only at a grazing angle and sits in the radiator wings' shadow. Lighting it from the belt means turning the ship or the sun. That's an art-direction call ([belt-rendering.md](belt-rendering.md) sets the sun).
- **Dark consoles in the berth:** the tug's roof keeps the floodlights off most of the pilot's console, which is charcoal, so a docked pilot sees the console mostly as a silhouette.
- **Collisions:** holding thrust into the hull burns propellant, and a tug under the bay's sill that's flown straight up at the marker can still stop against the underside of the guide booms. Thrusting any way but up frees it.
- **Under a docked tug:** the server doesn't collide with the cradles, so a tug pushed down in its berth sinks into the pads by up to 0.15 m before the deck's margin stops it.
- **The radiator wings:** two wings stand 2.9 m and 6.1 m off the hull. Their booms now cross those openings, but the openings stay open between the booms.
- **Download size:** the model is 5.3 MB uncompressed; meshopt or Draco compression would shrink it.
- **Source files:** the build reads the study's `.blend` (`assets/concepts/meridian-layouts/meridian-layouts.blend`) and the tug's (`assets/tug/tug.blend`), so changing either changes the game model on the next build. `assets/meridian/meridian.blend` keeps the processed model.
- **The landers** are the study's placeholders.
- **Smaller things from the model review,** none blocking:
  - the tanks' tessellation shows up close;
  - some parts of the same material share a plane, such as the thrust rails and their cross members, which doesn't show while materials are flat colours but would with textures;
  - the bay floor's strips and trim stand only 1.4 cm off the floor.
