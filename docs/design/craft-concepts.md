# Craft concepts: tug and harvester drone

Concept round, 2026-11-21. The first set of detailed prototypes was dropped because their shapes and silhouettes missed, so this round is about silhouette only: three clearly different blockouts per craft to pick from (or to combine). Detail, cockpits, materials and wear come after the pick. There is no probe; the drone is the only small craft.

![Tug concepts](concepts/tug-concepts.jpg)

![Drone concepts](concepts/drone-concepts.jpg)

**Reading the sheets.** Each column is one concept. The rows are:

- a three-quarter view;
- a second view: the pilot's seat with the cab hidden (tugs), or the drone 80 m away in belt light, at 2× zoom (drones);
- side, top and front silhouettes.

Every row is at one scale within a sheet, so sizes compare directly. Each concept includes a 1.8 m figure, and each tug holds a stock 25 t ice block (3.0 × 4.0 × 2.2 m). The blockouts use flat grey, near-black glass and a safety-orange band, nothing more.

## Tug

**The brief**, from [mining-ships-and-flight.md](../research/mining-ships-and-flight.md) §1–3 and [core-loop.md](core-loop.md) §3:

- two forward seats (pilot and cutter) looking over the tool end, first person only;
- a 150 kW beam director at the nose, and two arms;
- caught blocks go straight into a hold of about 110 m³, on the thrust axis;
- about 50 m³ of hydrolox, about 36 m³ of it liquid hydrogen;
- one 150 kN engine (or a symmetric pair), with RCS on nose and tail outriggers;
- radiators edge-on to the work face;
- a dorsal grapple fixture for the Meridian's arm, and a docking port.

### 1. Yoke

A forklift. Two deep tines straddle the hold, which is the open bay between them. The pilot flies the bay mouth over a block, the arms at the tine tips guide it in, and a gate closes. The cab rides a bridge across the tines at the back of the bay, high enough to see over them, so the crew look down the bay with a tine on each side as a range bar. Tanks and twin engines sit in a heavy aft body; the beam director stands on a mast at one tine tip.

- **For:** the clearest catch to fly in first person; the hold can be lifted out through the open top for a cassette swap.
- **Against:**
  - the crew sit about 10 m behind the nose, farther from the work face;
  - the beam director sits off-axis on one tine tip;
  - it's the longest of the three, at about 23 m with arms out;
  - side-on it reads as a plain slab, close to the Hammerhead's side view.

### 2. Hammerhead

A wide bar on posts just behind the cab, 15 m tip to tip, carries tall pods with the arms, floods and nose RCS at its ends. That gives long lever arms for the jets and widely spaced lights. A beak cab with a long chin window looks down at the hold mouth under it, and the beam director sits on the hold's lower lip. Behind, the body is a slim stack: hold, a pair of liquid-hydrogen tanks, a LOX sphere and the engine. The arms swing a block back into the hold mouth.

- **For:** unmistakable from the front and top; the best seat view of the three (the review measured 68% of the forward view and 92% of the catch zone clear); the slim tail keeps the mass on the axis.
- **Against:** the widest (about 17 m with RCS), so the bar is the first thing to hit a rock in a dense field; the arms are long.

### 3. Crab

A drum hold with its mouth forward and a faceted visor cab on its brow. Four claws reach round from the mouth's collar and close on the block, hugging it to the mouth before it goes in. Four liquid-hydrogen spheres sit at the hips, and radiator panels lie over the back like a shell.

- **For:** compact (about 13 m of body), the block sits right under the chin glass, and it's round and readable from any side.
- **Against:**
  - four claws are more mechanism than two arms;
  - the upper claws pass close to the cab;
  - the visor is a large pressure window; a smooth bubble read too much like the EVA pods in _2001_, hence the facets;
  - the beam director on the lower lip fires under the held block.

## Harvester drone

**The brief**, from [systems/harvesters.md](systems/harvesters.md):

- one of eight uncrewed drones based on the Meridian;
- it scoops ice that a tug has already cracked loose from a face into a 15 t bag (30 m³);
- it flies to the refinery intake at 0.25 m/s and hands the bag over, taking 30 min to load and 15 to unload;
- bumps are harmless;
- players mostly see drones from a distance, as small craft with a work light.

All three bags are the same pale fabric and hold 30 m³. At 80 m the bag is what reads; the dark machinery mostly disappears against space. Beyond about 150 m the Tick and the Jelly both shrink to a pale ball, while the Horn's dumbbell still reads at 300 m.

### 1. Tick

It lands on the face on six legs with gripping feet, digs with a toothed drum under its belly, and fills the bag riding on its back. It reads as a spider carrying a pale sphere.

- **For:** the strongest read up close, legs and all; the whole bag lifts off the cradle for the handover.
- **Against:** landing and taking off become a sequence, and anchoring on loose ice is the hard part.

### 2. Jelly

The bag is the body: a stiffened sack on a hoop, mouth toward the face. A slow rake rotor sweeps loose ice into the mouth, the hoop cinches shut, and the whole bag goes to the intake and is swapped for an empty one.

- **For:** the simplest machine, with the fewest parts to fail.
- **Against:** it reads as a blob, close to a re-entry capsule, and handing over means docking mouth-first to the intake and squeezing the bag empty.

### 3. Horn

A flying auger. A wide intake horn with a cutter head is pressed into the loose ice, the auger neck feeds it back, and the bag trails behind as a long sock.

- **For:** the most plausible loading (an auger) and handover (swap the bag at its collar); directional, so it's easy to tell which way it is working.
- **Against:** the longest, at about 9 m, and it must push into the face while it works.

## Review

An independent review agent checked all six in headless Blender (raycasts from the seats, plume and beam clearance, overlaps, volumes) against the docs. Every hold sits on its thrust axis, every radiator is edge-on to the work face, and every main-engine plume is clear. What it found, now fixed in the scripts and the sheets:

- **Hammerhead (blocker):** the bar ran through the cab at head height. It now sits on posts behind the cab, and the docking port moved to the cab roof. The beam director hung in the hold mouth, 7 cm from a caught block, so it moved to the lower lip.
- **Yoke:** the tines blocked 41% of the forward view, so the cab now rides a bridge 1.2 m higher. Its own arm sat in the beam's path, so the beam director is on a mast. The nose jets fired into the tanks, so they now sit on outriggers. The docking port overlapped the grapple fixture, and the radiators floated above the tanks.
- **Crab:** the shell radiators cut through the hydrogen spheres. The cab sat too low and too far back: its glass was buried in the collar, and the lower claws were out of sight. The nose and tail jets fired at each other.
- **Tick:** the jets were buried in the bag and the lamps shone into the legs; the legs were too thin to see past about 200 m.
- **Jelly:** the bag was 43 m³ instead of 30, its lamps faced only downward, its jets hit the bag, and the rake sat 0.8 m above the ice.
- **Horn:** the bag was 27 m³ and hung by its tip, and the lamp shone into the horn's own lip.
- **Sheets:** each hero view was framed to its own size, so the views weren't at one scale (the Crab drew 1.27× the Hammerhead), and the distance view was zoomed about 2.7×, not 2×.

The reviewer's read: the Hammerhead is strongest on function, the Crab has the best catch-to-hold path and a compact claw silhouette, and the Yoke has the most distinctive top view but needed the most fixes. Of the drones, the Horn is clearly strongest; the Tick's function is sound; the Jelly needs the most work.

## After the pick

1. Detail the chosen tug and drone (combining ideas is fine), with a review agent checking each model's meshes and materials.
2. Build the chosen tug's cockpit around its seat view.
3. Wire them into the client in place of the stand-ins (see the README's Models section).

## Files

- `assets/concepts/blockout.py`: blockout helpers, scene and lighting.
- `assets/concepts/tug_concepts.py` and `drone_concepts.py`: one function per concept.
- `assets/concepts/render_concepts.py`: the renders; `assets/concepts/sheet.sh` composites them into the sheets with ImageMagick.
- `assets/concepts/tug-concepts.blend` and `drone-concepts.blend`: the built scenes, one collection per concept.

To rebuild in Blender (via the MCP), run `exec(open("assets/concepts/tug_concepts.py").read()); build_all()` with the absolute path, then `render_concept` or `render_drone` from `render_concepts.py`. Then run `sheet.sh` (its header shows the arguments).
