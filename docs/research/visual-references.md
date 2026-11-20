# Visual references

Scope: real-world references to ground the game's visual identity, turned into rules an artist and a developer can start from. It covers spacecraft interiors, display colour conventions, safety markings, exterior materials and ageing, lighting, typography, screen precedents and mission identity. This is a research note only, and no project code was changed. Compiled 2026-11-19 against `client/src/style.css` and `client/src/render/` as they stand.

**Confidence tags.** **[S]** means read in a primary source this pass (standard, NASA report, regulation). **[S2]** means a secondary source (press, museum, trade blog). **[R]** means recalled and not re-verified. **[J]** means my own judgement or arithmetic. No standard publishes sRGB, so every hex here is an approximate starting swatch.

## TL;DR

- **The darkness comes from the scene, not a dim sun.** Sunlight is about 17 klx at 2.7 AU and 1.4 klx at Saturn [J, from NASA's 125 klx at 1 AU]. Even at Saturn that is far brighter than cabin lighting (100–300 lux [S]). Shadows go black because nothing fills them: no Earthshine, rock albedo of 0.04–0.2, and an exposure set for sunlit surfaces.
- **Real spacecraft use colour sparingly and by rule.** NASA guidance says to use colour sparingly with standard meanings and a "quiet/dark" default. Red is the top alert, yellow the next. The FAA's display guidance assigns white, green, cyan and magenta fixed jobs [S].
- **Borrow the existing safety vocabulary:** ISO 3864 colours, 45° hazard stripes, ISO 14726 pipe colours, and yellow EVA handrails [S].
- **Seven years in deep space doesn't mean rust.** The UV dose is small and there's no atomic oxygen. Ageing means foil cracked and patched by thermal cycling (Hubble), contamination halos, repairs and, above all, **mining dust**. Hayabusa2's wide-angle camera lost about 60% of its sensitivity to dust after one touchdown [S].
- **Typefaces:** **B612** (Airbus/ENAC cockpit-display research, OFL) for screens, **D-DIN** (OFL DIN 1451) for placards, **Jost** for the insignia only. Avoid Eurostile-style extended faces.
- **The current build conflicts in places:** a strong hemisphere fill, a visible orange laser beam, tug 2 sharing `#ffb347` with the warning colour, an iron colour near amber, and Apple-only fonts.

## 1. Spacecraft interiors and controls

| Vehicle                   | What it looks like, and why                                                                                                                                                                                                                                                              | Conf.  |
| ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ |
| **ISS, US segment**       | Off-white rack faces, bar-code (IMS) labels on everything, Velcro, bungees, cable runs. Colour has its own standard (SSP 50008, "Color Scheme"), and labels have their own process                                                                                                       | S / R  |
| **ISS, Russian (Zvezda)** | A NASA photo shows **sage-green floor panels, pale grey walls**, tan Velcro straps, engraved metal ID plates, orange cargo straps and bare-aluminium rails. The colour marks "down"; NASA tested colour brightness as an orientation cue in 1990                                         | S      |
| **Soyuz / Mir**           | Interiors by Galina Balashova, who aimed for a homely cabin (watercolours aboard). Soviet cockpits used blue-green paint, said to cut glare and keep black dials and red or yellow lamps equally visible                                                                                 | S2     |
| **Apollo CM / LM**        | Grey panels, white legends, the **first fully backlit panels** (white electroluminescent placards), guarded toggles. The mass-critical LM exposed its structure and wiring                                                                                                               | S2 / R |
| **Space Shuttle**         | Endeavour had 466 toggles and 391 toggle guards. **Wicket guards** on most toggles, lever-locks where a bump would hurt, **cover guards where actuation is irreversible**                                                                                                                | S2     |
| **Crew Dragon**           | Three touchscreens on a dark UI. Physical buttons for deorbit, **fire suppression** and parachutes, several under clear covers, plus an abort handle                                                                                                                                     | S2     |
| **Orion / Artemis**       | Orion Display Format Standard (MPCV 72242): a system summary, a **"quiet/dark" approach**, an always-visible status bar, **hardware controls for safety- and time-critical actions, guards on hazardous controls**. NASA lists non-standard colours and small text among common failures | S      |

**NASA-STD-3001 Vol. 2 rules to adopt** [S]:

- Labels sit on or next to their item.
- Labels are **categorised (safety, procedure, identification), each with a distinct look**.
- Units are always shown with values.
- **Colour that carries meaning needs a second cue.**
- Label capital height is at least **0.4°** of visual angle. Display text is at least 0.25°, with 0.4° preferred.
- Display ambient contrast ratio is at least 10:1.

**For the tug [J]:** a mass-critical cab looks more like the LM and Zvezda than a glossy bridge.

- Dark grey panels with integrally lit white legends.
- Exposed tubing and harnesses, fabric stowage, Velcro.
- Engraved ID plates and guards graded by consequence.
- A few screens that stay quiet and dark when all is well.

## 2. Display colour conventions

**FAA AC 25-11A** (2007, read in full; 25-11B keeps the approach [R]) [S]:

| Colour       | Meaning                            |
| ------------ | ---------------------------------- |
| Red          | Warnings, limits                   |
| Amber/yellow | Cautions                           |
| White        | Scales, current data               |
| Green        | Engaged modes, normal              |
| Cyan         | Sky; armed modes and selected data |
| Magenta      | "Fly-to / keep centred" cues       |
| Tan          | Earth                              |
| Light grey   | Units, dividers, inactive labels   |

The same AC [S]:

- Use **six or fewer coding colours**, always with a second coding dimension.
- **Pure blue must not carry important information** (low luminance).
- Don't make crews tell apart shades of one hue, and minimise transparency.
- Avoid these pairs: saturated red/blue, red/green, blue/green, yellow on white, green on white, **blue on black and red on black**.

14 CFR 25.1322 reserves red, amber and yellow for alerting [S2]. NASA-STD-3001 makes red the highest alert and yellow the second [S].

**Lighting standards** [S]: white light must sit between 2,700 and 6,500 K with a colour-fidelity score of 90 ± 10. Long missions need three settings: general, pre-sleep and alertness.

**Night lighting** [S2]:

- Cockpits went red, then white, then NVIS blue-green. Red preserved dark adaptation; goggles forced green (MIL-STD-3009).
- Red light also hides red print [R].

**For this game [J]:** an optional dim red "run dark" cabin mode works, since there are no goggles and all alerts are self-lit. Never print critical marks in red on unlit surfaces. Keep the aviation meanings exactly: sim players know them, and NASA's own lesson is that non-standard colour costs workload.

## 3. Safety and industrial markings

**ISO 3864 / ANSI Z535** [S2]:

| Colour | Meaning                             | Contrast colour |
| ------ | ----------------------------------- | --------------- |
| Red    | Prohibition, danger, fire equipment | White           |
| Yellow | Hazard location                     | Black           |
| Blue   | Mandatory action                    | White           |
| Green  | Safe condition, egress              | White           |
| Orange | Z535's middle "WARNING" tier        | Black           |

- Hazard **stripes run at 45° in equal widths**: yellow/black for physical hazards, red/white for fire equipment and prohibition [S].
- The usual RAL references are 1003, 3001, 5005, 6032 and 2010 [R].

**ISO 14726:2008 pipe colours** (read in full) [S]:

- **Main colours:** black waste; blue fresh water; brown fuel; green sea water; grey non-flammable gas; maroon air and sounding; orange non-fuel oils; silver steam; red fire-fighting; violet acids and alkalis; white ventilation; yellow flammable gas.
- **Bands mark sub-types:** oxygen grey–blue–grey; nitrogen grey–green–grey; cooling fresh water blue–violet–blue; hydraulic fluid orange–grey–orange.

For a water-to-hydrogen-and-oxygen tug [J]:

| Line             | Coding                  |
| ---------------- | ----------------------- |
| Water            | Blue                    |
| Hydrogen         | Yellow (flammable gas)  |
| Oxygen           | Grey with a blue band   |
| Coolant          | Blue with a violet band |
| Fire suppression | Red                     |
| Vents            | Black                   |

**Aircraft exteriors** [S]:

- **Break-in areas:** red or yellow corner bars, outlined in white where needed, with "CUT HERE FOR EMERGENCY RESCUE" inside.
- **Exit handles:** red, or chrome yellow on red backgrounds (14 CFR 25.811).
- **Walkways:** "NO STEP" marks the edges.

**Spacecraft:**

- The Shuttle carried national insignia and hatch, rescue and ejection markings (Rockwell's 1977 diagrams) [S2].
- The Apollo CM had a yellow "RESCUE" arrow [S2].
- ISS EVA handrails are **yellow** aluminium, "to stand out against white, silver and black" hardware, and they define the safe path [S2].

**Ship identity:** SOLAS XI-1/3 requires the IMO number permanently marked on hull or superstructure, and on passenger ships also on a surface visible from the air [S].

## 4. Exterior materials and ageing

| Material                  | Look                                                                                                                    | Conf. |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------------- | ----- |
| "Gold" MLI                | Amber Kapton over aluminium; LDEF called it **bronze**. Crinkled, quilted, stitched, taped                              | S     |
| Silver MLI                | Aluminised FEP (Hubble's outer layer): mirror, crinkled                                                                 | S     |
| Beta cloth                | White Teflon-coated glass weave (the Shuttle's outer cover)                                                             | S     |
| White paints              | Inorganic Z-93 stays white (chosen for Space Station Freedom); organic-binder A276 and S13G **darken under UV**         | S     |
| Black paint, black Kapton | About 0.95 absorptance, but still reads dark grey in sun                                                                | R     |
| Radiators                 | White panels (ISS), or mirror tiles that reflect black space and glint                                                  | R     |
| Metals and tanks          | Brushed aluminium, anodised (clear greyer, black matte), titanium, carbon-overwrapped tanks showing their winding helix | R     |

**How surfaces age, and what applies out here:**

- **UV darkening is mild.** A276 on LDEF's trailing edge "darkened significantly", but Kapton changed under 0.1 in absorptance from UV, electrons and protons in vacuum [S]. At 14% of Earth's sunlight falling to 1%, a sun-facing surface gets a few thousand equivalent sun hours over the voyage, less than a year in low Earth orbit [J]. So: a slight warm cast on old paint, not brown.
- **No atomic oxygen** beyond low Earth orbit, so no LDEF-style erosion of bronze Kapton to silver [S/J].
- **Contamination.** Outgassing plus UV browns surfaces: Z-93P with about 5,000 Å of silicone went from α 0.16 to 0.23 [S]. Expect **halos at vents, thrusters and seams**.
- **Thermal cycling with radiation.** Hubble's FEP layer had over 100 cracks by 1997 and **curled back**, and it was patched and then re-covered [S]. A 7-year ship shows cracked, curling, patched foil.
- **Pits and dust.** Micrometeoroid pits have bright rims and spalled paint [R]. A debris swarm far exceeds background flux [J]. Dust dominates: Hayabusa2's thrusters and sampler threw dust onto its wide-angle camera (about 60% sensitivity lost, images blurred), while the **hooded** camera beside it lost about 15% [S].
- **Handling.** Polished wear on rails and latches, tape repairs, and replaced blankets in a fresher shade [J].
- **No rust, drips or water stains.**

## 5. Lighting and photography

- **Sunlight.**
  - Effective temperature 5,772 K, white in space [R]. The current `0xfff1de` is slightly warm.
  - Illuminance scales as 1/r² from about 125 klx at 1 AU [S/J]:

    | Distance | Illuminance   | Sun's angular size |
    | -------- | ------------- | ------------------ |
    | 2.7 AU   | about 17 klx  | 0.20°              |
    | 5.2 AU   | about 4.6 klx | 0.10°              |
    | 9.5 AU   | about 1.4 klx | 0.06°              |

- **Contrast.** No atmosphere means no skylight. NASA's lunar south pole study warns that eyes "cannot adapt quickly from bright to dark" [S2]. That is the basis for near-black shadows.
- **Stars.** Exposures set for sunlit subjects miss stars; long ISS exposures show them [S2]. Dark-adapted eyes in shadow see them [R].
- **Cameras, not eyes.** Flare, ghosts and clipping are camera effects. So are radiation speckle and hot pixels (driven in low Earth orbit by the South Atlantic Anomaly [S2]; here by solar storms [J]) and dust scatter (Hayabusa2). **Keep them on the camera feeds, never in the eye view [J].**
- **Spacecraft lighting.**
  - The ISS solid-state lights offer general, **phase-shift (6,500 K, blue-enriched)** and **pre-sleep (2,700 K, at most about 50 lux)** modes [S2]. General mode is about 4,500 K [R].
  - NASA task lighting: 20 lux at night, 100–300 lux nominal, over 1,000 lux for precision work. Glare, including from windows, must be prevented [S].
- **The cutter laser [J].** A 1 µm fibre-laser beam is **invisible** and has nothing to scatter off in vacuum. What shows is the incandescent spot (about 2,500–3,000 K), the plume, and a visible aiming laser like real industrial units carry. Silicon camera sensors see 1 µm, so the laser camera can show the beam where it crosses the plume.
- **Exhaust [J].** Hydrogen-oxygen exhaust is nearly transparent. Sunlit vented water-ice crystals sparkle.

## 6. Typography

- **Real practice** [S2]:
  - NASA's 1975 Graphics Standards Manual made **Helvetica** primary, with Futura allowed for text.
  - **Futura** is on Apollo labels, the Apollo 11 plaque and Boeing cockpit legends.
  - **DIN 1451** is the German engineering and signage face.
  - Airbus and ENAC research produced **B612** for cockpit screens, released as open source (OFL on Google Fonts; the repo also lists Eclipse licences).
- **Open-licence options** (SIL OFL 1.1):
  - B612 and B612 Mono [S2].
  - **D-DIN**, Datto's DIN 1451 by Charles Nix; the name is reserved, hence forks like DINish [S2].
  - Barlow, IBM Plex, Jost (Futura-like), Big Shoulders Stencil and Saira Stencil One [R].
- **Clichés:**
  - Eurostile Bold Extended is "used in countless sci-fi titles", _Alien_'s screens among them [S2]. Its clones (Orbitron, Michroma, Audiowide) carry the same baggage.
  - Glowing blue holograms and translucent screens.
  - Tiny, widely tracked capitals everywhere.
- **Stencils are a ground habit [J].** Spacecraft markings are mostly decals, silk-screen or masked paint. Keep bridged stencils for marks the crew paints in the field.

## 7. Screen and game precedents (lessons only)

| Work                                | What read as real                                                                                                                                          | Lesson                                                                             |
| ----------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| **The Expanse** (S2)                | Sets "virtually entirely lit practically" with built-in LED ribbons. A dim bridge. Warning signs in awkward spots, labelled props. Decks stacked by thrust | The ship's fixtures are the key light. "Down" is aft. **Copy none of its designs** |
| **Alien** (S2)                      | Ron Cobb's "Semiotic Standard" of icons and colour, used consistently                                                                                      | A consistent sign system beats decoration                                          |
| **2001** (R)                        | NASA and industry consultants, real brands, procedural placards                                                                                            | Procedures and institutions are set dressing                                       |
| **For All Mankind** (S2)            | Real Apollo hardware and materials; "form follows function" (Seth Reed)                                                                                    | Extrapolate from real hardware one step at a time                                  |
| **Gravity** (S2)                    | Lubezki's LED light box matched key and bounce light to the CG world                                                                                       | Cockpit light moves with attitude                                                  |
| **Interstellar** (S2)               | Rear projection outside the windows; IMAX cameras mounted on large miniatures                                                                              | External feeds feel **bolted on**: fixed mounts, vibration                         |
| **Hardspace: Shipbreaker** (S2 / R) | "The entire environment is the antagonist"; deep shadows; decal Danger signs; scanner colour-coding                                                        | Put colour coding in a diegetic scan mode, not on every surface                    |
| **Outer Wilds / Elite** (R)         | Cockpit-held information; Elite players recolouring its orange HUD                                                                                         | Diegetic first. Let players remap neutral hues, never alert colours                |

## 8. Mission identity

- **Patches** [S2]:
  - The first crew patch was Gemini 5 (1965), and crews direct their designs.
  - Names usually run around the border; Apollo 11 and Chinese patches have none.
  - Apollo 11 used the numerals "11" so non-English speakers could read it.
  - Demo-2's patch had the capsule's shape.
- **Joint emblems** [S2]. Balashova's Apollo–Soyuz emblem pairs both craft and both scripts in a neutral roundel.
- **Vehicles** [S/R]. An agency mark plus flags near the hatch, serials (OV-105, C206), crew-chosen names, and for ships a permanent IMO number.
- **For the Meridian [J].**
  - An original insignia from the route: an Earth-to-Titan arc, five ticks for the belt stops, a ring ellipse.
  - An "EEV" registry with a seven-digit number on the bow, the stern and an approach-facing surface.
  - Per-stage expedition patches with crew names, plus tug patches.
  - Numerals and symbols over words, so it reads across nations.

## Recommendations

### Starter palette

Exterior and hull. These are base colours in sRGB; three.js converts them to linear:

| Token                    | Hex                   | Role                                                                                                    |
| ------------------------ | --------------------- | ------------------------------------------------------------------------------------------------------- |
| `hull-white`             | `#E2DFD6`             | Fresh inorganic thermal white (albedo about 0.75), roughness 0.7                                        |
| `hull-white-aged`        | `#CFC6B1`             | Organic-binder white after years of UV; replaced panels stay fresher                                    |
| `hull-stain`             | `#8E8371`             | Contamination halos at vents, thrusters and seams                                                       |
| `hull-grey`              | `#8A8C88`             | Structure, primer, trusses                                                                              |
| `hull-black`             | `#2E2E2C`             | Black thermal paint. Never darker: it must still read in sun                                            |
| `alu-bare`               | `#D6D9DB`             | Metalness 1, roughness 0.35–0.6, brushed anisotropy                                                     |
| `alu-anodised`           | `#B9BCBE`             | Metalness 1, roughness 0.45. Black anodise is `#1E1F21` (dielectric, roughness 0.4)                     |
| `titanium`               | `#C2BAB0`             | Metalness 1                                                                                             |
| `foil-bronze`            | `#C8955A`             | "Gold" MLI: metalness 1, roughness 0.2–0.35, strong crinkle normal map, quilting stitches               |
| `foil-bronze-aged`       | `#A9804F`             | Patched, scuffed blankets                                                                               |
| `foil-silver`            | `#D8DBDD`             | Aluminised FEP and Mylar: metalness 1, roughness 0.15                                                   |
| `beta-cloth`             | `#E3DDCF`             | Woven white fabric, roughness 0.85                                                                      |
| `kapton-black`           | `#1D1D1F`             | Semi-gloss, roughness 0.3                                                                               |
| `radiator-white`         | `#DADAD3`             | Painted radiators. Mirror-tile radiators: metal `#E8EAEC`, roughness 0.05, reading as black with glints |
| `copv-carbon`            | `#232427`             | Overwrapped tanks, helical anisotropy                                                                   |
| `rock-dark` / `rock-mid` | `#3F3E3B` / `#7C766C` | C-type (albedo about 0.05) and S-type (about 0.2) rock bases, so ships and rocks share one exposure     |
| `tug-1-livery`           | `#2C57A0`             | Cobalt band, number and nose. Blue and orange is the most colour-blind-robust pair                      |
| `tug-2-livery`           | `#D9531E`             | International-orange band                                                                               |

Hazard and marking (check against RAL swatches):

| Token           | Hex       | Role                                                                                                                                                     |
| --------------- | --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `safety-yellow` | `#F3BC00` | ≈ RAL 1003. Hazard location, with black stripes                                                                                                          |
| `safety-orange` | `#D9601F` | ≈ RAL 2010. Z535 "warning" tier, rarely used                                                                                                             |
| `safety-red`    | `#A8201A` | ≈ RAL 3001. Fire, emergency and prohibition, with white                                                                                                  |
| `safety-green`  | `#237F52` | ≈ RAL 6032. Safe condition, egress, first aid                                                                                                            |
| `safety-blue`   | `#1F4E8F` | ≈ RAL 5005. Mandatory actions                                                                                                                            |
| `eva-yellow`    | `#E8B10E` | EVA handrails and tether points                                                                                                                          |
| `mark-black`    | `#161616` | Stripes, legends                                                                                                                                         |
| `mark-white`    | `#EDEBE4` | Legends on dark, ID labels                                                                                                                               |
| Pipe colours    | ISO 14726 | Blue `#2F5E9E` water · yellow `#D9B300` H₂ · grey `#8A8D8F` with blue band for O₂ · blue with violet `#6A4C93` band for coolant · red fire · black waste |

Interior:

| Token          | Hex       | Role                                                                     |
| -------------- | --------- | ------------------------------------------------------------------------ |
| `panel-dark`   | `#2B2E30` | Console faces, matte                                                     |
| `glareshield`  | `#141516` | Matte black around the canopy and screens: no reflections in the glass   |
| `lining`       | `#BDB9AE` | Aft cabin liner, off-white matte, away from the canopy                   |
| `deck-sage`    | `#737D5C` | The aft "floor" under thrust: an orientation cue in the Zvezda tradition |
| `velcro-tan`   | `#A89274` | Hook-and-loop pads and straps                                            |
| `strap-orange` | `#C8702A` | Cargo and restraint webbing                                              |
| `wire-kapton`  | `#B4884C` | Kapton-insulated wire, lacing                                            |
| `wire-white`   | `#D9D8D1` | Jacketed harnesses                                                       |
| `label-id`     | `#F1EFE8` | Identification labels, with `#151515` text                               |
| `guard-red`    | `#B3241D` | Covers on irreversible switches                                          |

Display semantics (MFD and helmet HUD, on `#07090A`). All pass at least 5.7:1 contrast [J]:

| Token         | Hex                                                   | Meaning                                                                                |
| ------------- | ----------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `mfd-bg`      | `#07090A`                                             | Display black (LCD black, not pure)                                                    |
| `mfd-chrome`  | `#3A4245`                                             | Grids, frames                                                                          |
| `mfd-label`   | `#8D979B`                                             | Labels, units, inactive                                                                |
| `mfd-white`   | `#E8EAE4`                                             | Current values (speed, range, mass, propellant)                                        |
| `mfd-green`   | `#57D468`                                             | Engaged modes; in band (velocity hold on, cutter in its charge window)                 |
| `mfd-cyan`    | `#4FD1FF`                                             | Selected or armed (target rock, planned cut, armed cutter). Keep the existing `signal` |
| `mfd-magenta` | `#E879F0`                                             | Fly-to cues: flip-now marker, approach corridor, standoff target, bingo route home     |
| `mfd-amber`   | `#FFB000`                                             | Caution: heat approaching limit, bingo propellant, off band                            |
| `mfd-red`     | `#FF4033`                                             | Warning. Use as a filled box with white text, not small red text on black              |
| `mfd-terrain` | `#A58A64`                                             | Rock silhouettes on scan and radar                                                     |
| Resources     | ice `#BCD8E4`, NiFe uses `mfd-terrain`, PGM `#C7B8EE` | Always with a glyph; never amber, red or green                                         |

Light colours (approximate blackbody colours, white-balanced to D65):

| Light                         | Hex                                | Notes                                                        |
| ----------------------------- | ---------------------------------- | ------------------------------------------------------------ |
| Sun (5,772 K)                 | `#FFF3EA`                          | Intensity ∝ 1/r²                                             |
| Cabin general (4,500 K)       | `#FFDBBA`                          | 100–300 lux equivalent                                       |
| Cabin pre-sleep (2,700 K)     | `#FFA957`                          | At most 50 lux                                               |
| Alert / phase shift (6,500 K) | `#F5F7FF`                          |                                                              |
| Run-dark flood                | `#FF2A12`                          | 2–5%, optional                                               |
| Integral legend lighting      | `#FFF0D6`                          | Low emissive                                                 |
| Tug floodlights (5,000 K)     | `#FFE4CE`                          | Distinct from the sun; good colour rendering for prospecting |
| Laser spot                    | `#FFC48A` → `#FFB46B`              | Incandescent core to rim                                     |
| Aiming laser                  | `#FF2A1A`                          | Dot or thin line                                             |
| Meridian traffic lights       | `#FF2A1A`, `#2AE06A`, white strobe | A stated fiction: tug traffic control around a crewed ship   |

### Material rules

1. **Roughness carries age, not hue.** Old surfaces change in roughness, in patches and in contamination, not in colour saturation.
2. Bare metal only where function needs it: handrails, latches, mechanisms, fresh laser cuts.
3. Everything within the canopy's reflection path is matte dark (`glareshield`).
4. Every exterior asset gets five things: a wear mask (contact points polished), a contamination mask (around vents and thrusters), a dust mask (forward and up-sun faces, crevices), a micro-pit normal detail, and one or two repair patches.
5. MLI is always crinkled and quilted, with visible stitch lines and tape seams. On the Meridian, add cracked and curling patches, Hubble-style.
6. Optics get hoods. Unhooded cameras accumulate dust, the Hayabusa2 precedent, which feeds the Clean Optics minigame.
7. No rust, drips, puddles, oil sheen or organic grime.

### Lighting rules

1. **One key light.** A sun directional light scaled by 1/r² per stage, `#FFF3EA`.
2. **Fill comes from geometry, not ambient.** Replace `HemisphereLight(…, 0.55)` with a near-zero floor, plus local bounce from the nearest large lit surface: the Meridian's white hull matters, a rock barely does.
3. **Exposure is sun-locked when anything sunlit is in view.** Allow slow eye adaptation (several seconds) only when the view is all shadow. Then reveal stars.
4. **The cockpit has its own lights.** Integrally lit legends, low general light, and the sun sweeping through the canopy as the tug turns (the Gravity lesson).
5. **No bloom, flares or god rays in the eye view.** At most a faint veiling glare within a few degrees of the sun disc, and sunlight catching scratches in the canopy.
6. **Camera feeds get camera artefacts:** clipping, radiation speckle during solar events, dust scatter, a fixed mount with vibration.
7. **Laser:** no visible beam in the eye view. Show an incandescent spot, the plume and the aiming dot. The laser camera may show the beam inside the plume.
8. **Plumes:** short dim flashes, plus sunlit ice sparkle on venting. Not blue jets.

### Display and HUD colour semantics

- At most six coding colours, each always paired with shape, text or position.
- The **quiet/dark** default: nominal systems show white and grey only. Colour appears only when something needs attention.
- Amber and red are for alerts only.
- A master caution and master warning pair with distinct tones.
- Alerts are never shown by colour alone.
- Players may recolour neutral or identity hues for accessibility, never red, amber, green or magenta.
- Tug identity appears on displays as **callsign plus glyph plus a small livery chip**, never as text colour.

### Marking and stencil rules

1. **Size by distance:** capital height = distance × 0.007, NASA's 0.4° rule [S/J], then ×2–3 for a game screen. That gives about 5 mm at a 0.7 m panel, 0.7 m for tug numbers read at 100 m, and 7 m for MERIDIAN read at 1 km.
2. **Three label categories with distinct looks:**
   - identification: white with black text, or an engraved plate;
   - caution: yellow with black text;
   - warning or emergency: red with white text.
     Optionally, procedure labels are blue with white text.
3. **Control legends** are all capitals with consistent abbreviations, and units always shown.
4. **Exterior vocabulary:**
   - tug numbers on four faces;
   - registry and name;
   - yellow EVA handrails;
   - a "RESCUE" arrow and release at hatches;
   - thruster keep-out hatching at 45°;
   - "NO HANDHOLD" on fragile parts;
   - laser hazard triangles at the cutter;
   - flammable-gas yellow on hydrogen lines;
   - black-and-white docking targets.
5. **Hazard stripes** only where there is a hazard, never as decoration.
6. **Factory marks** are crisp decals. **Field marks** are bridged stencils or hand lettering, slightly irregular and newer than the surface beneath.

### Typeface pairings

| Pairing                          | Faces                                                                                                                                                                                                                                                                                                                          | Use                                                                    |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------- |
| **A. Cockpit** (recommended)     | [B612](https://fonts.google.com/specimen/B612) with [B612 Mono](https://fonts.google.com/specimen/B612+Mono); [D-DIN](https://www.fontsquirrel.com/fonts/d-din) ([repo](https://github.com/amcchord/datto-d-din)) for placards; [Big Shoulders Stencil](https://fonts.google.com/?query=Big+Shoulders+Stencil) for field marks | MFDs and the helmet HUD in B612; physical labels and exterior in D-DIN |
| **B. Industrial, Google-hosted** | [Barlow Semi Condensed](https://fonts.google.com/specimen/Barlow+Semi+Condensed) with [IBM Plex Mono](https://fonts.google.com/specimen/IBM+Plex+Mono); [Saira Stencil One](https://fonts.google.com/specimen/Saira+Stencil+One)                                                                                               | One family close to today's condensed look                             |
| **C. Agency heritage**           | [IBM Plex Sans Condensed](https://fonts.google.com/specimen/IBM+Plex+Sans+Condensed) with IBM Plex Mono; [Jost](https://fonts.google.com/specimen/Jost) for insignia only                                                                                                                                                      | A Helvetica-and-Futura lineage without copying NASA                    |

Developer notes:

- Replace `"Avenir Next Condensed"` and `"DIN Alternate"`. They exist only on Apple systems, so Windows and Linux players get a different game.
- Self-host the OFL files, for example with Fontsource packages.
- `await document.fonts.load()` before the first canvas MFD draw.

### Changes the current build implies

| Where                  | Now                                                                                       | Suggest                                                                                        |
| ---------------------- | ----------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| `view.ts`              | `HemisphereLight(…, 0.55)`; sun `0xfff1de` at 2.8                                         | Fill at 0.02–0.05 or local bounce; sun `0xfff3ea`, scaled per stage                            |
| `game/resources.ts`    | `TUG_COLORS[1]` = `#ffb347` = `--color-warn`; iron `#d9925b` near amber                   | Two tugs: cobalt and orange as livery chips only; NiFe goes to the terrain tan                 |
| `ships.ts` / `glow.ts` | Visible orange beam; blue nozzle glow                                                     | Spot, plume and aiming laser; dim, brief plume                                                 |
| `mothership.ts`        | `DOCK_COLOR` `#5cffc8` glowing shell                                                      | A docking-target marking and white floods; keep green for "engaged/clear to enter" on displays |
| `style.css`            | `signal` cyan as the general accent; `ok`, `dock` and `warn` near their reserved meanings | Restrict cyan to selected or armed; neutral white and grey by default (quiet/dark)             |

### Where readability bends realism

- **Text:** 2–3× NASA minimums, plus focus mode, because screen pixels and head motion cost legibility.
- **Shadow floor:** about 1–3% of sunlit rather than about 0.1%, so silhouettes read. Generous floodlights and a helmet lamp.
- **Stars:** a faint starfield kept for orientation once the view is mostly shadow.
- **Laser:** a visible aiming line and a HUD overlay for a beam that is really invisible.
- **Plumes:** slightly more visible than real.
- **Markings:** oversized and higher-contrast; liveries brighter than real paint would be.
- **Running lights** on the Meridian, which real spacecraft largely lack [R].
- **Ageing:** heavier than 7 years of deep-space UV would cause. Attribute it to mining dust and repairs, which is honest.

### Avoid

- Eurostile or Microgramma-style extended faces (Orbitron, Michroma, Audiowide) as the house face.
- Glowing blue holograms, translucent floating screens, scanlines, hex grids, chromatic aberration.
- Bloom, anamorphic flares, god rays in vacuum, colourful nebulae, dense stars in sunlit views.
- Rust, drips, wet grime, red "alert" floods bathing the cabin.
- Red, amber or green used for identity or decoration. Saturated pure blue text. Small red or magenta text on black.
- Hazard stripes or stencils as ornament.
- Visible laser beams or roaring blue plumes in the eye view.
- **Copying The Expanse** (ship silhouettes, faction logos, its transparent-glass UI, Belter lettering), Alien's Semiotic Standard icons, or real agency marks (NASA meatball or worm, ESA, SpaceX). Invent our own.

## Sources

Primary (read this pass):

- [NASA-STD-3001 Vol. 2 Rev B](https://standards.nasa.gov/sites/default/files/standards/NASA/C/Historical/nasa-std-3001_vol_2_rev_b.pdf): labels, display parameters, alert colours, lighting
- [NASA OCHMO Lighting Design technical brief (2021)](https://www.nasa.gov/wp-content/uploads/2023/03/lighting-design-technical-brief-ochmo.pdf)
- [Holden, NASA CLDP HSI Workshop: Crew Interfaces (2024)](https://ntrs.nasa.gov/api/citations/20240003566/downloads/CLD%20HSI%20Workshop%20Crew%20Interfaces.pdf)
- [FAA AC 25-11A Electronic Flight Deck Displays (2007), via SKYbrary](https://skybrary.aero/sites/default/files/bookshelf/1589.pdf); [AC 25-11B](https://www.faa.gov/documentLibrary/media/Advisory_Circular/AC_25-11B.pdf) (blocked to automated fetch)
- [ISO 14726:2008 (public.resource.org)](https://law.resource.org/pub/us/cfr/ibr/inc/iso/iso.14726.2008.pdf)
- [UK CAA AMC1 CAT.IDE.A.260 break-in markings](https://regulatorylibrary.caa.co.uk/965-2012/Content/AMC%20GM%202/AMC1%20CAT%20IDE%20A%20260%20Marking.htm); [US Army TM 55-1500-345-23](https://aviationmiscmanuals.tpub.com/TM-55-1500-345-23/0600720466.htm); [14 CFR 25.811](https://www.govinfo.gov/content/pkg/CFR-2010-title14-vol1/pdf/CFR-2010-title14-vol1-sec25-811.pdf)
- [IMO identification number scheme](https://www.imo.org/en/ourwork/msas/pages/imo-identification-number-scheme.aspx)
- NASA photo of Koichi Wakata in Zvezda, via the [ISS Archaeological Project blog](https://news.flinders.edu.au/blog/2021/10/11/life-and-culture-on-the-international-space-station/a-method-for-space-archaeology-research-the-international-space-station-archaeological-project-2/)

NASA technical reports (abstracts and summaries):

- LDEF thermal-control coatings: [19930019088](https://ntrs.nasa.gov/api/citations/19930019088/downloads/19930019088.pdf), [19950017490](https://ntrs.nasa.gov/api/citations/19950017490/downloads/19950017490.pdf); MISSE contamination [20080031037](https://ntrs.nasa.gov/api/citations/20080031037/downloads/20080031037.pdf); [ECSS-E-HB-31-01 Part 6A](https://ecss.nl/wp-content/uploads/handbooks/ecss-e-hb/ECSS-E-HB-31-01_Part6A.pdf)
- LDEF aluminised Kapton [19940026511](https://ntrs.nasa.gov/api/citations/19940026511/downloads/19940026511.pdf); Shuttle MLI [19840007201](https://ntrs.nasa.gov/api/citations/19840007201/downloads/19840007201.pdf); Kapton radiation [20010072172](https://ntrs.nasa.gov/citations/20010072172)
- Hubble FEP degradation [20000082020](https://ntrs.nasa.gov/api/citations/20000082020/downloads/20000082020.pdf); NOBLs [20120016680](https://ntrs.nasa.gov/api/citations/20120016680/downloads/20120016680.pdf)
- ISS solid-state lighting [20160005080](https://ntrs.nasa.gov/citations/20160005080); [SSLA patent](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/10022556)
- ISS standards listings: [SSP 50008C Color Scheme](https://everyspec.com/NASA/NASA-JSC/NASA-SSP-PUBS/SSP_50008C_3408/), [SSP 50313](https://everyspec.com/NASA/NASA-JSC/NASA-SSP-PUBS/SSP_50313_3473/), [SAE 2000-01-2437 ISS crew labels](https://saemobilus.sae.org/content/2000-01-2437)
- [NASA NESC lunar south pole visual environment](https://nasa.gov/centers-and-facilities/nesc/characterizing-the-visual-experience-of-astronauts-at-the-lunar-south-pole); [IAASS 2023 paper](https://ntrs.nasa.gov/api/citations/20230006313/downloads/IAASS%202023%20Paper_Final_24apr23.pdf)
- Hayabusa2 cameras: [Kouyama et al. (IAC summary)](https://www.iac.es/en/science-and-technology/publications/post-arrival-calibration-hayabusa2s-optical-navigation-cameras-oncs-severe-effects); [Earth, Planets and Space review](https://link.springer.com/article/10.1186/s40623-023-01789-5)
- Space camera radiation: [PICARD/SODISM hot pixels](https://arxiv.org/pdf/1303.1437); [HDEV abstract](https://eol.jsc.nasa.gov/ESRS/HDEV/files/HDEVsubmit151_LongAbstract_0324104250.pdf)

Secondary:

- Interiors and controls: [Shuttle cockpit exhibit details](https://space1.com/Museum_Exhibits/High_Fidelity_Exhibits/Space_Shuttle_Cockpit/Exhibit_Details/exhibit_details.html); [Shuttle panels](https://space1.com/Spacecraft_Data/Information_Kits/Space_Shuttle_Info/Shuttle_Panels/shuttle_panels.html); [MIL-P-7788F](https://ibiblio.org/apollo/Documents/assist.dla.mil/MIL_P_7788F.pdf); [Spaceflight Now on Dragon](https://spaceflightnow.com/2020/05/30/dragon-astronauts-name-their-spacecraft-endeavour-complete-first-manual-flight-test/); [The Drive on Dragon](https://www.thedrive.com/news/22887/the-spacex-dragon-capsule-has-controls-like-a-tesla); [Space.com SSLA](https://www.space.com/35997-led-lights-help-astronauts-sleep-better.html); [Balashova (Wallpaper)](https://www.wallpaper.com/lifestyle/soviet-space-programme-philipp-meuser-lifts-the-lid-on-the-seminal-cosmic-design-of-galina-balashova); [MiG cockpit colour](https://migflug.com/jetflights/mig-21-cockpit-color-turquoise-green/page/2/)
- Night lighting: [Flying, cockpit lighting choices](https://www.flyingmag.com/cockpit-lighting-choices/); [Grayhill on MIL-STD-3009](https://grayhill.com/blog/understanding-nvis-compatibility-and-mil-std-3009-testing/)
- Safety colours: [In Compliance on ANSI Z535.1](https://incompliancemag.com/ansi-z535-1-safety-colors-in-focus/); [ISO 3864](https://en.wikipedia.org/wiki/ISO_3864); [UK SI 1996/341](https://www.legislation.gov.uk/uksi/1996/341/schedule/1/part/V/made/data.pdf); [Norway workplace regulations §5-16](https://arbeidstilsynet.no/en/laws-and-regulations/regulations/the-workplace-regulations/6/section5-16)
- Exterior markings: [NASM EVA handrail](https://www.airandspace.si.edu/collection-objects/handrail-extravehicular-activity-eva/nasm_A20120166000); [Rockwell orbiter marking diagrams](https://up-ship.com/blog/?p=12178)
- Space photography: [Planetary Society: why no stars](https://www.planetary.org/articles/why-are-there-no-stars); [NASA Earth Matters](https://science.nasa.gov/blogs/earth-matters/2011/09/28/where-are-the-stars/)
- Screen precedents: [Benning on The Expanse](https://firedbydesign.com/?p=11010); [Gizmodo set visit](https://gizmodo.com/our-visit-to-the-mind-blowingly-realistic-spaceship-set-1743284262); [Typeset in the Future: Alien](https://typesetinthefuture.com/2014/12/01/alien/); [Definition on Gravity](https://definitionmagazine.com/features/lubezki-and-cuaron-test-the-limits-of-filmmaking-technology-on-gravity/); [fxguide on Interstellar](https://www.fxguide.com/fxfeatured/interstellar-inside-the-black-art/); [Space.com For All Mankind tour](https://www.space.com/for-all-mankind-moon-base-tour.html); [Cinemablend, FAM season 4](https://www.cinemablend.com/interviews/how-accurate-for-all-mankinds-space-technology-season-4-apple-tv-nasa-advisor-explains); [Unity on Shipbreaker](https://unity.com/resources/shipbreaker)
- Typography: [NASA Graphics Standards Manual](https://wearethemutants.com/2020/01/09/unity-precision-thrust-the-nasa-graphics-standards-manual-1975/); [Fonts In Use: Apollo 11](https://fontsinuse.com/uses/56966/nasa-apollo-11-mission); [B612 on Fontsource](https://fontsource.org/fonts/b612/about); [D-DIN on Font Squirrel](https://www.fontsquirrel.com/fonts/d-din)
- Mission identity: [Mission patch](https://en.wikipedia.org/wiki/Mission_patch); [Demo-2 patch](https://www.space.com/spacex-demo-2-mission-patch.html)
