# The Clamshell harvester drone

The Clamshell is the Meridian's harvester drone, as the game draws it. Eight of them scoop loose ice from the faces the tugs crack, fill a bag each, fly the bags to the Meridian's intake and swap them for empty ones ([systems/harvesters.md](systems/harvesters.md)). On 2026-11-21 the user picked the Clamshell from the harvester studies (`docs/design/concepts/meridian-harvesters.jpg`), and the design was refined the same day. The concept rounds are summarised in [craft-concepts.md](craft-concepts.md).

![The Clamshell](concepts/clamshell-refinement.jpg)

## The Clamshell's design

- **Bucket.** One bucket hangs from a bearing on the nose of each pod. The bucket lies open at 0° to slide under loose ice, and tips the ice into the throat under the cowl at 80°. The study flies home with the bucket at 38°.
- **Bag.** A 30 m³ bag holds 15 t of loose ice behind the spine. The bag and its frame slide straight aft along two fixed guides for handover. The orange handles on top of the frame are the Meridian's grapple point.
- **Hull.** A pale fixed cowl covers the throat and carries two radiators, two work lamps and the pickup rangefinder. A pod on each side holds a main nozzle, two jet banks and the drone's number.

## The Clamshell's game model

`assets/clamshell/build.py` builds the model in headless Blender, saves `assets/clamshell/clamshell.blend` and exports `client/public/models/clamshell.glb` (about 0.5 MB). To rebuild the model:

```
Blender -b --factory-startup --python-exit-code 1 --python assets/clamshell/build.py
```

The build script carries the study's dimensions, part for part (`clamshell` in `assets/concepts/harvester-layouts/build_harvesters.py`), so a rebuild needs neither the study's script nor its `.blend`. The build stops if:

- a closed part is wound inwards, or a part doesn't touch the rest of its group;
- an end or edge that should be buried in a neighbour shows (the frame ribs, the straps, the bucket links, the pod soles and the throat's cheek walls);
- the bucket touches anything but its hinges, or leaves a bearing, anywhere from 2° below pickup to 2° past transfer;
- the full bag touches the hull anywhere along its slide, or the bag's frame cuts into the fabric;
- the full bag's drawn shape is more than about 15% off 30 m³ (the build then scales the bag to exactly 30 m³);
- a detail level is over its triangle budget.

**Frame.** The model is in metres, with its nose at -Z and up at +Y in three.js (nose +Y, up +Z in Blender). The origin is on the thrust axis, level with the main nozzles and 3.8 m forward of their exits. The study's origin was 0.89 m higher.

**Size.** The drone is 5.5 m wide and 5.2 m high. Its length, bag included, depends on the bucket: 8.6 m at 0°, 9.1 m at 38° and 8.3 m at 80°. The bag reaches 4.6 m aft of the origin, and the cowl's lamps 3.3 m forward.

**Materials.** The model has twelve flat colours from the study and the tug's palette. Only the hull lettering is double-sided. Texture work waits until the model is final.

### Nodes in clamshell.glb

Every node below is a group with one mesh per material, except the numerals, which are single meshes. None of these nodes has a rotation or a scale. Positions are in three.js's frame.

| Node                       | Parent       | Origin             | Triangles | Meshes | What the node holds                                             |
| -------------------------- | ------------ | ------------------ | --------- | ------ | --------------------------------------------------------------- |
| `HighDetail`               | none         | 0, 0, 0            | 4,884     | 8      | The hull, and the parent of the moving parts                    |
| `Numeral01` to `Numeral08` | `HighDetail` | 0, 0, 0            | 274–338   | 1 each | EEV MERIDIAN and H01 to H08, on both pods                       |
| `Bucket`                   | `HighDetail` | 0, 0.34, -1.72     | 636       | 4      | The bucket; the origin is on the hinge axis, which runs along X |
| `Bag`                      | `HighDetail` | 0, 1.21, 3.08      | 672       | 3      | The bag's frame; the origin is the middle of the full bag       |
| `BagFull`                  | `Bag`        | the `Bag`'s origin | 1,188     | 2      | The filled bag with its straps                                  |
| `BagEmpty`                 | `Bag`        | the `Bag`'s origin | 444       | 1      | The folded bag                                                  |
| `LowDetail`                | none         | 0, 0, 0            | 680       | 4      | The hull and the bag's frame in plain forms                     |
| `LowBucket`                | `LowDetail`  | 0, 0.34, -1.72     | 84        | 1      | The bucket for `LowDetail`, with the `Bucket`'s hinge axis      |
| `LowBagFull`               | `LowDetail`  | 0, 1.21, 3.08      | 220       | 1      | The filled bag for `LowDetail`                                  |
| `LowBagEmpty`              | `LowDetail`  | 0, 1.21, 3.08      | 220       | 1      | The folded bag for `LowDetail`                                  |

A loaded drone draws about 7.7k triangles in 18 meshes at high detail, and 984 triangles in 6 meshes at low detail.

The export doesn't mark nodes as hidden, so all the alternatives start visible. The client has to:

- **Choose a detail level.** The client shows `HighDetail` or `LowDetail`, never both. At 1080p and a 60° field of view the two look alike from about 150 m, where the drone is some 55 pixels long.
- **Choose a bag.** The client shows `BagFull` or `BagEmpty`, and `LowBagFull` or `LowBagEmpty` to match.
- **Choose a number.** `showTugNumber` in `client/src/render/models.ts` works unchanged: drone 0 is H01.
- **Move the bucket.** `Bucket.rotation.x` runs from 0 (pickup) to 80° (transfer), positive upwards. `LowBucket.rotation.x` takes the same angle, so the client turns both buckets together.
- **Slide the bag.** Adding to `Bag.position.z` moves the bag aft. The study's handover picture has the bag 0.89 m out, and the bag is clear of its guides from about 2.6 m.

### Anchors in clamshell.glb

Anchors are childless empties. Exhaust leaves a nozzle or jet anchor along the anchor's own +Z, and light leaves a lamp anchor along the anchor's own -Z, so an unrotated anchor points the way the drone does.

| Anchor                                  | Parent   | Position (three.js)        | What the anchor marks                                                      |
| --------------------------------------- | -------- | -------------------------- | -------------------------------------------------------------------------- |
| `DrivePort`, `DriveStarboard`           | none     | ∓2.14, 0, 3.78             | The main nozzles' exits; `driveAnchors` finds both                         |
| `Drive`                                 | none     | 0, 0, 3.78                 | The point between the main nozzles, as on the tug                          |
| `JetPortForward`, `JetStarboardForward` | none     | ∓2.45, -0.06, -1.06        | The forward jet banks, firing outboard and 17° forward                     |
| `JetPortAft`, `JetStarboardAft`         | none     | ∓2.70, -0.06, 3.11         | The aft jet banks, firing outboard and 9° aft                              |
| `LampPort`, `LampStarboard`             | none     | ∓0.94, 1.88, -3.24         | The work lamps' lenses, aimed 20° below the nose                           |
| `ScoopMouth`                            | `Bucket` | 0, -1.20, -4.05 (at 0°)    | The middle of the bucket's wear edge; the anchor swings with it            |
| `BagGrapple`                            | `Bag`    | 0, 3.55, 3.78 (bag stowed) | The point between the orange handles' tops; the anchor slides with the bag |

## What changed from the Clamshell study

Faults in the study that the build fixes:

- **Winding.** The study's cowl, spine, throat, lip, pods and frame ribs were inside out. Every closed part now faces outward.
- **Handover guides.** The guides and their locks hung free of the hull. The guides now run forward into the spine. The frame's shoes, which rode 2 cm above the guides, now rest on them.
- **Radiators.** The panels were level over a sloping roof, clear of the cowl at one end and sunk into its ridge. They now lie flat on the roof's aft slope, 0.28 m further aft.
- **Bag frame.** The ribs were twisted bars with open joints, and the straps ran through them. The ribs are now mitred and stand just outside the full bag from the aft beam to the saddle, and the straps stop at the frame. The saddle is 4 cm thicker, to bury the ribs' ends, and the handles sit 3 cm higher. A forward crossmember now holds the folded bag, which nothing joined to the frame.
- **Bag flange.** The full bag buried its own fill flange and cut into the throat's gasket. The bag sits 3 cm further aft, and the flange stands proud of the fabric and meets the gasket.
- **Hinge.** The mount covered half of each bearing's cover and two of its four bolts. The mount is now a lug behind the bearing, and a hub joins each bucket link to its bearing.
- **Main nozzles.** The bells were open shells with the pod's end cap showing inside. The bells are now closed and have a throat.
- **Pod soles.** The skid soles were buried in the pods. They now stand 4 cm proud underneath.
- **Pod colours.** The ceramic jacket had ragged corners. The jacket now ends on clean seams.
- **Bucket.** The liner is one bent plate reaching both walls, where the study had two plates and a slit. The orange corner markers follow the liner's slope.

Differences made for the game:

- **Jets.** The study has only the two main nozzles. The build adds four small flush jet banks, in the style of the tug's, so the drone has somewhere to fire jets from.
- **Materials.** Some small parts share a neighbour's colour to save draw calls: the soles use the hull graphite, the radiator panels and the flange the hull ceramic, the guides the radiator channels' slate, and the bag's seams the strap webbing. The study's noise and bump are left out.
- **Lamps.** The lamps' emission is 2.5, the client's cap, where the study has 5.
- **The hull's own light.** Under the Meridian's keel and behind a rock the sun leaves a drone black, so each drone's materials carry two lights of their own (`render/drone-lamps.ts`). A soft wash, as an airliner lights its tail, falls on the hull from over the bag's handles and from ahead of the cowl, about 1 lux at the lamp against the sun's 3.5. In its cell, a drone also takes the light of the strips in the wall, which fades over the first 14 m out. The two are a term in the drones' materials rather than three.js lights, for the reason [belt-rendering.md](belt-rendering.md) gives.
- **Ice.** The study's loose ice in the bucket is left out.

## Known gaps in the Clamshell

- The four jet banks fire sideways only. Nothing on the model fires up or down.
- The bag's frame is part of `LowDetail` itself, so the low-detail bag can't slide and a drone at handover needs `HighDetail`.
- The bucket stops 9.9 cm short of the cowl's lip at 80° and touches the work lamps at 84°, so the hinge has no room for a wider swing.
- The work lamps' axes pass over the bucket until the bucket is raised to about 59°, so at pickup the lamps light the ice ahead of the bucket rather than the bucket.
