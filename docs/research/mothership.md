# Colony mothership

Research note for the EEV Meridian, compiled 2026-11-19. It asks how big a ship carrying colonists to a new world must be, what it has to do, and how those jobs shape it. Sci-fi propulsion is set aside except where flagged.

Confidence tags: **[M]** published or measured value. **[C]** my arithmetic from published inputs, with the method shown. **[S]** speculative, a vendor or press claim, or a design-study assumption. Sibling notes cover the rocks (`asteroid-belts.md`, `asteroid-resources.md`) and the tugs. This one covers the ship they feed.

## TL;DR

- **People.** Genetic minimums for a closed population come out at roughly 100–200 (Marin & Beluffi 98; Moore 150–180). Keeping nearly all genetic diversity takes about 10,000–40,000 (Smith 2014). Running a self-supporting colony takes about 110 workers even with easy local resources (Salotti 2020). About **1,000 people plus a frozen gamete bank** is the defensible middle, and it matches the Project Hyperion brief (1,000 ± 500).
- **Shielding sets the mass, not the people.** Holding a population that includes children near 20 mSv/yr in deep space takes about **6–7 t of water per m² of hull** (Globus & Strout). For a 1,000-person habitat that is **100–200 kt of water**, several times the mass of everything else in it. Shielded designs come out at **~400–1,000 t per person**.
- **Store food for trips, grow it for voyages.** Stored food is about 0.66 t per person per year. A crop system is about 5 t per person plus 6–15 kW of lighting each, so it breaks even only after something like a decade [C]. An interplanetary ship carries a garden; a generation ship is mostly farm.
- **Gravity.** The comfort rule of ≤2 rpm needs a 224 m radius for 1 g. Adapted residents may tolerate 4–6 rpm (56–25 m). Spin wants radius and shielding wants compactness, so the efficient answer is **counter-rotating drums inside a static water jacket**.
- **Heat is what a real ship looks like.** Everything used aboard ends up as waste heat. A 1,000-person ship's ~20 MW hotel load needs **~13,000 m² of radiator at 350 K** [C], and a GW-class drive adds thousands more at 1,000 K and up. Radiator wings are the most honest visual cue available.
- **Propulsion.** Hops between belt regions cost about **1.5–5 km/s** [C]. With water as reaction mass, a steam nuclear-thermal rocket (~350 s) would spend 35–75% of the ship's mass per hop. Electric or fusion drives (30–100 km/s exhaust) spend 1.5–12%. **Expanse-style 0.3 g for a 300 kt ship takes ~44,000 GW** [C], about twice humanity's total power use. That is the miracle.
- **Verdict on the 400 m Meridian: plausible** as an interplanetary colony transport for **~900 people over 2–3 years**. That holds if it masses ~350 kt (a loaded supertanker), mostly water, keeps its people in counter-rotating drums inside a ~6 m water jacket, and gets a fusion-drive concession. As an interstellar generation ship it is ~100× too light.
- **Quotas.** A realistic belt stop needs **~10–40 kt of water**, not 1,200 t. The 240 t platinum quota is about 1.4 years of world mine output. Both can be reframed without changing the gameplay (see _The Meridian_).

## How many people

| Study                                       | Number                          | What it is a minimum _for_                                                                                   | Notes                                                                                         |
| ------------------------------------------- | ------------------------------- | ------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------- |
| Marin & Beluffi 2018 (HERITAGE Monte Carlo) | **98**                          | Genetic and demographic survival of a closed crew on a 6,300-year voyage                                     | Needs strict breeding rules. With 25 pairs and inbreeding banned, ~50% of runs go extinct [M] |
| Moore 2002/03 (ETHNOPOP)                    | **150–180**                     | A ~200-year voyage with a kin-based crew                                                                     | Marin's later runs reached the destination but showed high inbreeding [M]                     |
| Salotti 2020                                | **110**                         | Work-hours to run ecosystem, energy, industry, buildings and social life on Mars with Earth's supply cut off | Assumes water, O₂ and elements are easy to exploit. The author calls it a rough estimate [M]  |
| Project Hyperion brief (i4is, 2024–25)      | **1,000 ± 500**                 | Design target for a 250-year generation ship                                                                 | The winner, Chrysalis, settled on ~1,500 [M]                                                  |
| Smith 2014                                  | **14,000–44,000** (aim ~40,000) | Keeping genetic diversity through catastrophes                                                               | About 10,000 bare minimum by his own account [M]                                              |

These are different minimums. Genetic numbers ask whether the gene pool survives. Salotti's asks whether there are enough hands to keep the lights on. A colony also needs a society with schools, medicine, governance and enough people for a working labour market.

**Gamete and embryo banks** can cover genetic diversity, which pulls the founding population toward the ~100–200 floor. Freeze-dried mouse sperm stored on the ISS for 5 years 10 months gave healthy offspring at normal birth rates (Wakayama et al. 2021) [M]. Banks don't supply labour, though: a banked embryo is a mouth for about 18 years before it is a pair of hands. Full ex-utero gestation for humans doesn't exist [S]. Smith himself argues against sending banks in place of people.

**Torpor and hibernation are [S].** SpaceWorks' NASA NIAC study projected a Mars habitat of 5–7 t for 4–6 torpid crew, against 20–50 t for an awake crew. That figure is a pre-Phase-II projection, and the approach would extend therapeutic hypothermia (cooling by 5–10 °F). An ESA design study estimated about a one-third cut in spacecraft mass. ESA researchers suggest human torpor trials might come in the mid-2030s, and the neural mechanism of torpor is still unknown. Nobody has kept a human in torpor for weeks.

## Per-person budgets

| Budget                                  | Value                                                                                                                                              | Source / tag                                    |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| Oxygen                                  | 0.82 kg/day (CO₂ out 1.04 kg/day)                                                                                                                  | NASA BVAD 2018, Table 3-33 [M]                  |
| Food                                    | 1.51 kg/day without packaging, 12.6 MJ                                                                                                             | BVAD [M]                                        |
| Drinking water (incl. food rehydration) | 2.5 kg/day                                                                                                                                         | BVAD [M]                                        |
| All water use                           | 3.2 (ISS), 4.5 (transit vehicle), 9.8 (mature base with showers, laundry, dishes) kg/day                                                           | BVAD Table 4-20 [M]                             |
| Metabolic heat                          | 12 MJ/day ≈ 140 W                                                                                                                                  | BVAD [M]                                        |
| Water recovery                          | ~98% on ISS since the Brine Processor (2023), up from 93–94%                                                                                       | NASA via press [M]                              |
| Minimum net habitable volume            | 25 m³ per person for exploration missions                                                                                                          | NASA HRP expert consensus (Whitmire et al.) [M] |
| Pressurised volume, as built            | ISS 144 m³/person; Mars Transit Habitat 100 m³/person; Starship ~10 m³/person                                                                      | [M]; Starship is a claim [S]                    |
| Crop area for full diet                 | ~50 m²/person (20–25 m² covers O₂ only; 35–40 m² with separate protein)                                                                            | Wheeler / NASA [M]                              |
| Achieved crop areas                     | Yuegong-1: 120 m² for 4 people (30 m² each), 98% closure over 370 days. Biosphere 2: ~2,000 m² for 8 people (~250 m² each) gave ~80% of their diet | [M]; per-person division [C]                    |
| Crop-system cost                        | 101.5 kg, 1.03 m³ and 2.6 kW (HPS-era lamps) per m² grown                                                                                          | BVAD Table 4-95 [M]                             |
| Crop lighting with LEDs                 | 120–290 W/m² averaged (DLI 30–50 mol/m²/day at 2–3 µmol/J), so **6–15 kW per person** at 50 m²                                                     | [C] from Kusuma et al. 2020 efficacies          |
| Other power per person                  | ISS 75–90 kW for 7 people (~11–13 kW each); NASA sized a 40 kWe reactor for 4–6 people (7–10 kW each)                                              | [M]; division [C]                               |

**Food: store or grow?** Stored food comes to about 0.66 t per person per year (1.8 kg/day with packaging). A 50 m² farm is about 5 t per person (BVAD's 101.5 kg/m²), plus the reactor and radiator mass for 6–15 kW of lighting. The farm wins only on voyages longer than roughly a decade [C]. In sunlight it would win sooner, but sunlight at 2.7 AU is 187 W/m² and at 5.2 AU it is 50 W/m². So an interplanetary colony ship carries **stored food, a garden** for fresh food, morale and trimming O₂, and **the colony's farm as cargo**. A generation ship has to grow everything.

**Volume.** Families living in a ship for years should get well above the 25 m³ minimum. I plan on 100–150 m³ of pressurised volume per person plus agriculture, which puts ~150–200 m³ per person in the spun section [S/C].

## Gravity: spin, thrust, or both

| rpm | Radius for 1 g | For 0.5 g | For 0.38 g (Mars) |
| --- | -------------- | --------- | ----------------- |
| 1   | 894 m          | 447 m     | 340 m             |
| 2   | 224 m          | 112 m     | 85 m              |
| 3   | 99 m           | 50 m      | 38 m              |
| 4   | 56 m           | 28 m      | 21 m              |
| 6   | 25 m           | 12 m      | 9 m               |

Radius is r = g/ω² [C]. Hall's comfort chart limits spin to **2 rpm**, gravity to 0.8–1.2 g, and Coriolis to 25% of centripetal at 5 m/s. Globus & Hall argue **4 rpm (56 m)** is acceptable after a few days' adaptation, and **up to 6 rpm (25 m)** for residents [M]. Gilruth gave 6 rpm for "comfort" and 2 rpm for "optimum comfort". The head-to-foot gravity gradient is about 1.8 m/r, so 7% at 26 m and 0.8% at 224 m [C]. Whether 0.4–0.7 g keeps people healthy long term is unknown.

**Thrust gravity** (the Expanse's decks stacked like a skyscraper floor plan, perpendicular to the drive) works only while the drive burns, and sustained burns cost absurd power (see Propulsion). **A ship that does both** puts the drum's spin axis on the thrust axis. "Down" then tilts by atan(a_thrust / a_spin): 0.8° at 0.01 g of thrust under 0.73 g of spin, which doesn't matter, but 22° at 0.3 g, which does [C]. So low-thrust ships spin through their burns, and high-thrust ships spin down and move people to the thrust decks.

Consequences for form:

- **Counter-rotating pairs.** One spinning drum makes the ship a gyroscope that resists every course change. Two drums spinning opposite ways cancel the angular momentum, which is why O'Neill paired his cylinders.
- **Docking happens on the non-rotating part**: a despun hub, or a static hull around the drum. Janhunen's dumbbell puts its docks on the spin axis.
- **Tethered counterweights** buy radius cheaply, but they rule out thrust while spinning and complicate docking. They don't suit a ship that works in a belt.
- **The static shield is the big win.** A shield that doesn't spin can be as thick as you like without loading the rotating structure.

## Radiation

- **Dose in transit.** Curiosity's RAD instrument measured about **1.8 mSv/day** during the cruise to Mars, or ~660 mSv a year with roughly spacecraft-level shielding [M].
- **Limits.** NASA's career limit is **600 mSv**, which caps the mean excess risk of cancer death at 3% [M]. For settlements with children and pregnancies, Globus & Strout recommend **20 mSv/yr** [M].
- **Shielding needed.** Meeting 20 mSv/yr in free space takes about **6–7 t/m² of water or polyethylene**, or **~10 t/m² of regolith**. The 1970s studies' 4.5–5 t/m² was too little [M]. `asteroid-resources.md` quotes the 4.5 t/m² figure, so treat it as a floor.
- **The thin-shield trap.** GCR dose falls slowly with depth. In aluminium, dose may _bottom out_ around 20–30 g/cm², because secondary neutrons rise beyond that; polyethylene doesn't show the rise [M]. About 20 g/cm² (0.2 t/m²) is enough for **solar storm shelters**, but it barely touches GCR and roughly quadruples a module's mass [M].
- **Geometry matters.** Shield mass scales with area, but people scale with volume. A 150,000 m³ sphere has 13,700 m² of skin. A ring of the same volume (R = 100 m, 15 × 15 m section) has 37,700 m² [C], so a ring costs ~2.8× the shielding.
- **Mass per person.** Janhunen's 200-person L5 dumbbell uses 9 t/m² (rock plus a water moderator and boron-10). It masses 89 kt, 97% of that shield, which is **446 t per person** [M]. The Stanford Torus is ~10 Mt for 10,000 people, about 95% shield [M].

**Gameplay link.** The shield can be the cargo. Water is a better GCR shield per tonne than rock, it's the reaction mass, and electrolysis turns it into oxygen. A water jacket drawn down as emergency propellant and topped up at each belt is a real design idea and a natural quota.

## Power and heat

**Solar fades fast.** At 30% efficiency, 20 MWe needs 0.36 km² of array at 2.7 AU and 1.3 km² at 5.2 AU [C]. Outer-system ships are nuclear.

| Source                                            | Status                    | Numbers                                                                                                                                                                               |
| ------------------------------------------------- | ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Kilopower / KRUSTY                                | Ground-tested in 2018 [M] | 5.5 kWt test. The 1 kWe unit is 134 kg; the 10 kWe unit is ~1.5 t                                                                                                                     |
| MW-class NEP (NASA studies)                       | Paper designs [M/S]       | Reference 1.9 MWe, capped by **2,500 m² of radiator** (what fits in the launch fairing), under 25 t. NEP pays off for Mars below ~10 kg/kWe; earlier architectures assumed ≥20 kg/kWe |
| Direct Fusion Drive (Princeton Satellite Systems) | Research [S]              | 1–10 MW per engine, Isp ~10,000 s, **2.5–10 N per MW**. A 7.5 N, ~1 MW design delivers 1 t to Pluto in 3.75 years                                                                     |
| GW-class fission or fusion                        | No design exists [S]      | Needed for any multi-hundred-kt ship to move on human timescales                                                                                                                      |

**Radiators.** Rejected power per m² of two-sided panel at emissivity 0.9, ignoring sunlight and view factors, is 2εσT⁴ [C]:

| Panel temperature          | kW per m² | m² per MW rejected |
| -------------------------- | --------- | ------------------ |
| 300 K (cabin heat, direct) | 0.83      | 1,210              |
| 350 K (heat-pumped)        | 1.53      | 650                |
| 600 K                      | 13.2      | 76                 |
| 1,000 K                    | 102       | 9.8                |
| 1,500 K                    | 517       | 1.9                |

For scale, the ISS rejects up to ~70 kW [M]. NASA's Mars Transit Habitat carries seven 2 × 4 m radiator panels [M]. Two lessons follow:

- **Cold heat is bulky.** The hotel load (people, lights, computers) leaves at near-cabin temperature. Heat pumps lift it to ~350 K and halve the area, at a cost of ~30% more power.
- **Hot radiators glow.** At 800 K and above they glow dull red, which is physically right and looks good.

**Radiator placement.** Panels sit edge-on to the reactor, inside the shadow shield's cone so they don't scatter neutrons back to the crew, and edge-on to the sun. They are the most fragile thing on the ship in a debris field.

## Propulsion

**Δv between destinations** (Hohmann, circular coplanar orbits, no planetary capture) [C]:

| Leg                                           | Δv        | Time   |
| --------------------------------------------- | --------- | ------ |
| 1 → 1.52 AU (Mars orbit)                      | 5.6 km/s  | 0.7 yr |
| 1 → 2.7 AU (mid belt)                         | 11.0 km/s | 1.3 yr |
| 2.2 → 3.2 AU (inner to outer belt)            | 3.4 km/s  | 2.2 yr |
| 2.7 → 3.2 AU                                  | 1.5 km/s  | 2.5 yr |
| 2.7 → 5.2 AU (Jupiter Trojans / Jovian moons) | 4.9 km/s  | 3.9 yr |
| 2.7 → 9.5 AU (Saturn)                         | 7.7 km/s  | 7.6 yr |

**Share of the ship's mass spent as propellant**, from the rocket equation 1 − e^(−Δv/vₑ) [C]:

| Drive (with water as reaction mass unless noted) | vₑ         | 3 km/s | 5 km/s | 10 km/s | 30 km/s |
| ------------------------------------------------ | ---------- | ------ | ------ | ------- | ------- |
| Steam nuclear-thermal, ~350 s [S]                | 3.4 km/s   | 58%    | 77%    | 95%     | ~100%   |
| Hydrogen NTR, 900 s (needs cryo H₂)              | 8.8 km/s   | 29%    | 43%    | 68%     | 97%     |
| NEP, 3,000–5,000 s [S for water]                 | 29–49 km/s | 6–10%  | 10–16% | 18–29%  | 46–64%  |
| Fusion, 10,000 s (DFD-class) [S]                 | 98 km/s    | 3%     | 5%     | 10%     | 26%     |

Water is a poor _thermal_ propellant because of its molecular mass of 18; a gas-core study rates it the lowest-Isp option, but notes it is the one you can get in the belt [M]. Water only works well with electric or fusion heating.

**Why Expanse burns are the miracle.** Jet power is ½·m·a·vₑ. With vₑ = 100 km/s, every 100 kt of ship takes **4.9 GW per 0.0001 g**. A 300 kt ship at 0.3 g needs ~44,000 GW, about twice humanity's total primary power (~600 EJ/yr ≈ 19 TW, approximate and not re-verified here). A fast 0.01 g brachistochrone (accelerate, flip, decelerate) across 2.5 AU in 45 days needs 383 km/s of Δv [C]. A real fusion ship would accelerate at 0.0001–0.001 g, burning for weeks, then coast for months to years.

**What a belt stop replenishes.** Take a ~350 kt ship [C]:

| Drive                | Propellant per hop (1.5 / 3.4 / 4.9 km/s) |
| -------------------- | ----------------------------------------- |
| Steam NTR            | 124 / 220 / 266 kt (not viable)           |
| NEP (vₑ 40 km/s)     | 13 / 29 / 40 kt                           |
| Fusion (vₑ 100 km/s) | 5 / 12 / 17 kt                            |

Life-support make-up is small next to that. At 98% recovery, water losses for 1,000 people are tens of tonnes a year [C]. Running the O₂ loop fully open would cost ~340 t of water a year to electrolyse [C].

## Functions, subsystems and form

| Function             | Subsystem                                                                                | What sizes it                                    | How it shapes the ship                                                                     |
| -------------------- | ---------------------------------------------------------------------------------------- | ------------------------------------------------ | ------------------------------------------------------------------------------------------ |
| Habitation           | Spun drums: cabins, schools, commons                                                     | ~150–200 m³ per person                           | Large radius or counter-rotating pairs, with the spin axis on the thrust axis              |
| Food and air         | Garden or farm, ECLSS                                                                    | m² per person; kW of lighting                    | Inside the drum (gravity helps with water and soil). Lighting is a large share of the heat |
| Medical              | Hospital with surgery, obstetrics, dental, isolation                                     | Population with births                           | In the spun section near the shelter core                                                  |
| Shielding            | Water jacket, tanks, the vault                                                           | t/m² × hull area                                 | Compact habitat volume wrapped in tanks. Static rather than spinning                       |
| Command and industry | Bridge, workshops, refinery                                                              | Ore throughput, MW                               | Static core with decks perpendicular to thrust (the "skyscraper")                          |
| Refinery             | Ice melters and stills, electrolysis, carbonyl metal plant (see `asteroid-resources.md`) | Throughput in t/day, MW                          | Next to the dock at the waist. Gas tanks and piping on show                                |
| Tug operations       | Non-rotating hangar, cradles, cargo bay                                                  | Tugs and traffic                                 | At the centre of mass, away from radiators and the plume                                   |
| Colony payload       | Landers, prefab habitats, ISRU plant, seed and gamete vault                              | ~10–30 t per colonist [S]                        | Landers outboard on the spine. The vault is the most shielded spot aboard                  |
| Power                | Reactors, then shadow shield                                                             | MWe                                              | At the far end of a long spine from the crew. The spine exists for this                    |
| Heat rejection       | Low-T and high-T radiators                                                               | Area from T⁴                                     | Wings along the spine, edge-on, inside the shield's cone                                   |
| Propulsion           | Drive and reaction-mass tanks                                                            | Δv, vₑ, mass                                     | Aft. Tanks sit symmetrically around the centre of mass so it doesn't wander as they drain  |
| Comms                | High-gain dish, optical terminal                                                         | Earth distance (≤ ~31 min one-way at 2.7 AU [C]) | Gimballed masts with a clear view forward                                                  |
| Debris protection    | Bow Whipple shield or ice cap                                                            | Speed through dust                               | A blunt sacrificial nose                                                                   |

## Precedents

| Design                            | People                 | Size                                               | Mass                            | Per person    | Notes                                                                                             |
| --------------------------------- | ---------------------- | -------------------------------------------------- | ------------------------------- | ------------- | ------------------------------------------------------------------------------------------------- |
| ISS                               | 7                      | 109 m span; 1,005 m³ pressurised, 388 m³ habitable | 420 t                           | 60 t, 144 m³  | 75–90 kW [M]                                                                                      |
| NASA Mars Transit Habitat (2023)  | 4                      | ~400 m³ (365 inflatable)                           | 26.4 t dry target               | 6.6 t, 100 m³ | Up to 1,200-day missions, no resupply [M]                                                         |
| Mars DRA 5.0                      | 6                      | 174 days out, 201 days back                        | ~850–1,250 t in low Earth orbit | —             | Low-confidence reading of the table; NTR preferred [M/S]                                          |
| Starship (claimed)                | ≤100                   | ~1,000 m³                                          | 100–150 t payload               | 10 m³         | SpaceX page and 2019 talk [S]                                                                     |
| Janhunen dumbbell (2020)          | 200                    | Two spheres on a 230 m arm, 2 rpm                  | 89 kt                           | 446 t         | 97% of the mass is shield [M]                                                                     |
| Kalpana One (rev.)                | 3,000                  | Cylinder, r 250 m × 325 m, 2 rpm                   | —                               | —             | Placed in LEO to avoid shielding mass [M]                                                         |
| Stanford Torus (1975)             | 10,000                 | 1.8 km diameter, 1 rpm                             | ~10 Mt                          | ~1,000 t      | ~95% shield (1.7 m of lunar soil) [M]                                                             |
| O'Neill Island Three              | millions               | ~8 km × 32 km                                      | —                               | —             | Widely quoted; not re-verified here [S]                                                           |
| Chrysalis (Hyperion winner, 2025) | ~1,500 (up to 2,400)   | 58 km                                              | ~2.4 Gt (press)                 | —             | ~400 years to Proxima b at 0.01c, 0.1 g burns, D–He3 fusion, Antarctic training generations [M/S] |
| Daedalus (1978)                   | probe                  | 190 m                                              | 54 kt (50 kt fuel)              | —             | 450–500 t payload, 0.12c, ~50 years to Barnard's Star [M]                                         |
| Orion starship (Dyson 1968)       | ~20,000 (illustrative) | —                                                  | Payload "a few million tons"    | —             | ~1,000 km/s lower-bound design; ~10,000 km/s gives ~130 years to α Cen [M/S]                      |

The trend is consistent: **with real shielding, colonies run hundreds of tonnes per person**. Small precedents look light only because they are unshielded and carry no colony.

## Scenarios

Assumptions and method are in the sections above. All rows are [C] unless tagged.

|                    | **A. Interplanetary colony transport**                                                                                                                 | **B. Generation ship**                                                                                                                                                                      | **C. Seed ship**                                                                                                |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| Mission            | Earth to an outer-system moon via belt stops, 2–4 years                                                                                                | Proxima or α Centauri, 4.2 ly at 0.01–0.02c, **210–420 years**                                                                                                                              | Interplanetary in months, or interstellar at 0.03–0.05c (**85–140 years**)                                      |
| Aboard             | 1,000 colonists + 100 crew                                                                                                                             | ~1,500 + gamete bank                                                                                                                                                                        | 30–50 awake caretakers; ~1,000 colonists in torpor **or** embryos with artificial wombs and robot nurseries [S] |
| Pressurised volume | ~185,000 m³ (165k spun)                                                                                                                                | Kalpana-class drum, ~64 million m³, ~510,000 m² of floor                                                                                                                                    | ~7,500 m³ crew + ~3,000 m³ torpor bay; vault under 10 m³                                                        |
| Gravity            | Two counter-rotating drums, r ≈ 56 m at 4 rpm (1 g), in a static shell; thrust decks in the core                                                       | Drum r 224–250 m at 2 rpm                                                                                                                                                                   | Short centrifuge (r 25–56 m, 4–6 rpm) for the crew. Sleepers in microgravity, effects unknown [S]               |
| Agriculture        | ~10 m²/person garden; ~2 kt stored food for 3 years                                                                                                    | 100–250 m²/person (150,000–375,000 m²)                                                                                                                                                      | Garden for the crew. The colony farm travels as seed                                                            |
| Power (hotel)      | ~20 MWe (11 people + 2 garden + 5 refinery)                                                                                                            | 50–100 MWe (mostly crop lighting)                                                                                                                                                           | 1–5 MWe                                                                                                         |
| Radiators          | ~13,000 m² at 350 K, plus the drive's                                                                                                                  | 56,000–98,000 m² at 320 K, plus the drive's                                                                                                                                                 | ~1,000–4,000 m²                                                                                                 |
| Shield             | 3–5 t/m² water over ~45,000 m² = **130–220 kt**                                                                                                        | 7–10 t/m² over ~900,000 m² = **6–9 Mt**, plus a bow erosion shield                                                                                                                          | Compact core sphere r 15–20 m at 10 t/m² = **28–50 kt**                                                         |
| Propulsion         | NEP on water: 1.7–3.3 GWe, Δv 15–20 km/s, ~137 kt of water for 17.5 km/s at 250 kt dry, 2–4 years. **Or** fusion: ~48 kt and faster                    | Fusion pulse, vₑ ~10,000 km/s. Mass ratio 1.8 (0.01c) to 3.3 (0.02c) for speeding up and slowing down. Kinetic energy alone is 4.5×10²² J for 10 Mt at 0.01c, **~75 years of world energy** | Interstellar: mass ratio 6 at 0.03c, 20 at 0.05c, so 250 kt–2 Mt of fusion fuel for 50–100 kt dry               |
| Drive radiators    | 18,000–76,000 m² at 1,000–1,200 K (NEP)                                                                                                                | TW-scale drive. Waste heat must leave mostly in the exhaust                                                                                                                                 | Daedalus-class                                                                                                  |
| Mass (departure)   | **~300–450 kt**                                                                                                                                        | **~15–40 Mt**                                                                                                                                                                               | **~50–100 kt dry**; ~0.3–2 Mt fuelled for interstellar                                                          |
| Length             | ~600–900 m; ~120 m hull; 200 m+ radiator span                                                                                                          | 2–5 km (Chrysalis 58 km)                                                                                                                                                                    | 200–500 m                                                                                                       |
| Modules            | Bow ice cap; comms; landers and cargo; 2 drums; static core (command, medical, refinery, hangar); tank farm; radiators; shadow shield; reactors; drive | The same plus biome shells, a fuel stack and a dust shield                                                                                                                                  | Shielded core (sleepers, crew, vault); factory kit; landers; drive                                              |

Takeaways:

- **Scenario A is the Meridian's real-world class.** It is buildable without new physics if you accept a GW-class nuclear-electric slog of years. Faster needs fusion.
- **Scenario B is a civilisation-scale project.** The cost is energy and shielding, not cleverness.
- **Scenario C is the cheapest way to move many colonists**, because the shield wraps a small volume, about 30–50 t per sleeper against 150–450 t per awake person [C]. It is also the least real, since it depends on torpor or artificial wombs.

## Implications for the game

### Keep

- **A water economy.** Ice is reaction mass, shielding and oxygen at once. This is the strongest realism hook the game has.
- **Parked at the edge, tugs do the fetching.** Big ships don't nose into debris fields. Small craft feed a refinery at the waist.
- **Nickel-iron for repairs and fabrication.** It covers hull plate, radiator panels and shield plates. 900 t is a sensible stock.
- **Platinum-group metals as the scarce, deep, slow resource,** reframed as ore (below).
- **The dock near the centre of mass on a non-rotating section.** The current starboard bay at mid-ship is the right place.
- **A "skyscraper" static core** with decks perpendicular to thrust, which is the Expanse look and is physically right for a thrust axis.
- **The 16 m tug with a 60 t hold.** 60 t of ice is ~65 m³, which is plausible.

### Bend

Each bend comes with an in-fiction justification:

- **A water-fed fusion torch** (vₑ ~100 km/s, tens of GW). _"The Meridian's drive is the expedition's reason to exist: the first ship that can hop between belts in months, if it can keep its tanks full."_ Keep stated acceleration modest (~0.0001–0.001 g) and present the departure as **time-lapse**. The server's `DEPART_ACCEL` of 60 m/s² is about 6 g, which would injure a colony.
- **The quotas cover the shortfall, not the bulk.** _"The harvester arms process bulk ice; your tugs bring the clean cuts, the metal and the ore the arms can't reach."_ Optionally add a later "tow the big one" set piece: a 30 m-radius ice rock is ~100 kt, roughly one hop's reaction mass.
- **Rock masses.** In `field.rs` a 10 m-radius ice rock is 12 t; a real one is ~3,900 t [C]. Call the game number _workable tonnage_ (the pre-fractured part a tug can cut), or scale it up and accept that a 60 t hold barely dents a rock.
- **The drums spin at 5 rpm** (one turn every 12 s), above Hall's 2 rpm. _"Colonists did six months of centrifuge conditioning on Luna."_
- **Radiators are folded or feathered while parked in a debris field.** _"Belt protocol: wings in, run on thermal storage."_ This explains short shifts, and punctured panels are a natural iron sink.
- **Stand-in silhouette.** The collision capsule (r 32 m) won't cover radiator wings. Either keep the wings visual-only and let tugs collide with them as hazards, or add simple boxes to the server hull.

### The Meridian

**Verdict.** A 400 m × 64 m hull is about 1.2 million m³ of envelope [C]. That is enough for ~900–1,200 people with gravity and real shielding, as long as most of the ship is water. Fuelled, it would mass ~350 kt, which is a **loaded supertanker** (VLCCs are 200,000–320,000 dwt; Seawise Giant was 458 m × 69 m) [M]. That's a useful anchor for the art. Its mission is **interplanetary colony transport**, not interstellar.

| Item          | Recommended spec                                                                                                                                                                                                                            |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Role          | Expedition and colony transport: Earth, then belt stops, then an outer-system moon (destination still open)                                                                                                                                 |
| Aboard        | ~800 colonists + ~100 crew; a gamete and embryo vault                                                                                                                                                                                       |
| Hull          | 400 m long, 64 m diameter (unchanged). Radiator wings span ~200 m                                                                                                                                                                           |
| Mass          | ~350 kt fuelled: ~70 kt dry, ~180 kt water jacket, ~100 kt reaction-mass water                                                                                                                                                              |
| Habitat       | **Two counter-rotating drums**, each ~60 m long, decks between r 14 and 26 m, inside a static **6 m water jacket** (~6 t/m², ~180 kt over 30,600 m²). At 5 rpm the rim is 0.73 g and the inner deck 0.39 g. ~181,000 m³ (200 m³ per person) |
| Static core   | Bridge, hospital, school annex, refinery, workshops. Decks perpendicular to thrust; used during hard burns                                                                                                                                  |
| Power         | ~20 MWe hotel load from 2–3 fission reactors, plus auxiliary power from the drive                                                                                                                                                           |
| Drive         | Water-fed fusion torch [S], vₑ ~100 km/s, 20–50 GW, 0.0001–0.0003 g. A 4 km/s hop is a 2–6 week burn, then a coast                                                                                                                          |
| Radiators     | ~13,000 m² at 350 K: four white wings, ~20 × 160 m. ~3,000–5,000 m² at 1,200–1,500 K: four short fins near the stern glowing dull orange (assumes ~5% of drive power ends up as heat [S])                                                   |
| Docks         | A non-rotating waist at the centre of mass: the starboard tug bay (as now) and a port lander cradle                                                                                                                                         |
| Per belt stop | Water **~12–17 kt** (fusion) or 29–40 kt (NEP) for a 3.4–4.9 km/s hop, plus jacket top-up. Nickel-iron in the **hundreds of tonnes**. PGMs in **kilograms** of metal                                                                        |

```
  BOW (−Z)                                                                  STERN (+Z)
  0       30         90            150            250   280        340  355  370   400 m
  |        |          |              |              |     |          |    |    |     |
 _______________________________________________________________________________________
/ICE |COMMS| LANDERS  |  DRUM A  <-- |  --> DRUM B  | HUB | WATER    |SHAD|REAC|DRIVE >>>
|CAP | ))) | & CARGO  |  5 rpm       |   5 rpm      |DOCK*| TANK     |OW  |TOR |(magnetic
\____|_____|[VAULT]___|__6 m water jacket (static)__|_____| FARM     |SHLD|____|nozzle)
                                                    |     ==========  ======
                                                    |     ==========  ======
                                       *starboard   |   low-T wings  hot fins
                                        tug bay     |   (white, edge-  (glowing,
                                                    |    on, 350 K)    1,200+ K)
              thrust axis = spin axis = long axis; mirror the wings to port
```

**Visible features that make players read it as real** (in priority order):

1. **Radiator wings.** Big, white, edge-on and ribbed, plus a few hot fins near the stern glowing dull red-orange. Nothing says "real spaceship" faster.
2. **Turning drums.** A collar where the static hull meets the spinning section, with light bands that turn once every 12 s. This reads as "gravity here" without rings that break the collision hull.
3. **A tank farm.** Clustered, frosted, insulated water tanks, symmetric around the spine.
4. **A shadow shield and spine.** A dark disc or cone ahead of the reactor, with clear empty spine between it and everything else. Distance means safety.
5. **A bow ice cap.** A blunt, dirty-white, pitted nose that also says "this ship eats ice".
6. **A working waist.** Lit tug bay, refinery piping, gas bottles and cranes at the centre of mass.
7. **Colony cargo.** Landers nested along the spine and standard containers for scale. An armoured vault hatch labelled ARK is a story hook.
8. **Few windows.** A 6 m water wall rules out portholes, so use a handful of armoured blisters.

**Quotas.**

- **Ice 1,200 t.** Keep the number, but call it clean-cut ice for life support and jacket repair, with bulk reaction mass from the ship's harvesters or a towed rock. Otherwise the realistic figure is 12–40 kt per hop, about 200–700 tug loads.
- **Nickel-iron 900 t.** Keep it.
- **Platinum 240 t.** Rename it **PGM ore**, as `asteroid-resources.md` recommends. At ~50 ppm it yields ~12 kg of PGMs, which is right for catalyst, electrode and thermocouple refits. As refined metal, 240 t is about 1.4 years of world mine supply (~170 t/yr) [M].

## Open questions

- **Destination.** Mars or a Jovian or Saturnian moon (a 2–4 year voyage, Scenario A) is a very different ship from another star (Scenarios B and C). The game currently reads as A.
- **How hard a drive?** A multi-year nuclear-electric slog, or a fusion concession with time-lapse? This decides radiator size and how much ice a stop needs.
- **Is the Meridian alone?** A convoy of 400 m ships spreads risk, and a sister ship could be a later level.
- **The gravity prescription.** Long-term effects of 0.4–0.7 g, and of 5 rpm spin on children, are unknown. That is a story hook as much as a design risk.
- **Radiation for children and pregnancy.** Is 20 mSv/yr the target, or does the colony accept more dose in exchange for less mass?
- **Ethics of a gamete or embryo vault and artificial wombs.** A narrative question as much as a technical one.
- **Not verified in this pass** (the web-search budget ran out): spares-mass models (MIT's Owens and de Weck), O'Neill Island Three figures, and the Chrysalis submission's own mass figure.

## Sources

**Population**

- Salotti, J.-M. (2020). Minimum number of settlers for survival on another planet. _Scientific Reports_. https://www.nature.com/articles/s41598-020-66740-0 ([summary](https://www.universetoday.com/articles/the-bare-minimum-number-of-martian-settlers-110))
- Marin, F. & Beluffi, C. (2018). Computing the minimal crew for a multi-generational space travel towards Proxima Centauri b. _JBIS_ (accepted). https://arxiv.org/abs/1806.03856
- Marin, F. (2017). HERITAGE Monte Carlo code (discusses Moore's 150–180). https://arxiv.org/pdf/1708.08649
- Moore, J. (2002). University of Florida release. https://archive.news.ufl.edu/articles/2002/02/uf-researcher-distant-space-travel-better-conducted-as-family-affair.html
- Smith, C. M. (2014). Estimation of a genetically viable population for multigenerational interstellar voyaging. _Acta Astronautica_ 97. https://stafforini.com/works/smith-2014-estimation-of-genetically/; https://www.centauri-dreams.org/2014/04/08/optimal-worldship-populations/
- i4is, Project Hyperion winners. https://i4is.org/project-hyperion-winners-announced/; https://projecthyperion.org/
- Chrysalis coverage: https://www.centauri-dreams.org/2025/08/12/chrysalis-designing-a-generation-ship/; https://www.livescience.com/space/space-exploration/proposed-spacecraft-could-carry-up-to-2-400-people-on-a-one-way-trip-to-the-nearest-star-system-alpha-centauri

**Gametes and torpor**

- Wakayama, S. et al. (2021). Space radiation and mammalian sperm preserved on the ISS. _Science Advances_ 7(24). https://pmc.ncbi.nlm.nih.gov/articles/PMC8195474
- SpaceWorks NIAC torpor habitat. https://www.nasa.gov/general/torpor-inducing-transfer-habitat-for-human-stasis-to-mars/; Phase II https://ntrs.nasa.gov/citations/20180007195
- ESA hibernation. https://www.esa.int/gsp/ACT/projects/hibernation; https://www.universetoday.com/144051/if-astronauts-hibernated-on-long-journeys-theyd-need-smaller-spacecraft; https://www.space.com/astronaut-hibernation-trials-possible-in-decade

**Life support and habitability**

- Anderson, Ewert & Keener (2018). Life Support Baseline Values and Assumptions Document, NASA/TP-2015-218570/REV1. https://ntrs.nasa.gov/citations/20180001338
- Whitmire et al. (2014). Minimum Acceptable Net Habitable Volume for Long-Duration Exploration Missions. https://ntrs.nasa.gov/api/citations/20140016951/downloads/20140016951.pdf; Kennedy et al. (2016) https://ntrs.nasa.gov/citations/20160014500
- ISS facts and figures. https://www.nasa.gov/international-space-station/space-station-facts-and-figures/
- ISS 98% water recovery (2023). https://phys.org/news/2023-06-nasa-recovery-milestone-international-space.html
- Johnson, Wheeler et al. (2021). Supplemental food production with plants: a review of NASA research. https://www.frontiersin.org/journals/astronomy-and-space-sciences/articles/10.3389/fspas.2021.734343; Wheeler talk https://ntrs.nasa.gov/api/citations/20220006578/downloads/USC%20Talk%20on%20Bioregenerative%20Life%20Support%20April%202022.pdf
- Kusuma, Pattison & Bugbee (2020). LED efficacy. https://pubmed.ncbi.nlm.nih.gov/32257242/
- Yuegong-1 370-day test. https://www.biorxiv.org/content/10.1101/2021.01.12.426282v1
- BIOS-3. https://en.wikipedia.org/wiki/BIOS-3; https://ibp.ru/science/bios3.php
- Biosphere 2 agriculture. https://ecotechnics.edu/?p=189
- MELiSSA pilot plant. https://www.frontiersin.org/articles/10.3389/fspas.2021.750616

**Habitats and settlements**

- NASA Mars Transit Habitat ECLS (2023). https://ntrs.nasa.gov/citations/20230009095
- Mars DRA 5.0. https://ntrs.nasa.gov/citations/20090010571; https://www.nasa.gov/pdf/373669main_2008-12-04_Mars_DRA5_Executive_Summary-Presentation.pdf
- Starship. https://www.spacex.com/vehicles/starship/; https://www.inverse.com/article/59721-spacex-starship-elon-musk-teases-100-person-cargo-bay-destined-for-mars
- Stanford Torus. https://nss.org/stanford-torus-space-settlement/
- Kalpana One. https://settlement.nss.org/Kalpana/KalpanaOne.html
- Janhunen, P. (2020). Shielded dumbbell L5 settlement. https://arxiv.org/abs/2004.02241

**Gravity and radiation**

- Globus & Hall. Space settlement population rotation tolerance. https://space.nss.org/wp-content/uploads/NSS-JOURNAL-Space-Settlement-Population-Rotation-Tolerance.pdf; https://www.artificial-gravity.com/sw/SpinCalc/; https://arxiv.org/pdf/2408.00152
- Zeitlin et al. (2013), MSL RAD cruise dose. https://www.swri.org/newsroom/press-releases/swri-led-team-calculates-the-radiation-exposure-associated-trip-mars
- NASA OCHMO radiation protection brief (600 mSv). https://www.nasa.gov/wp-content/uploads/2023/03/radiation-protection-technical-brief-ochmo.pdf
- Globus & Strout. Orbital space settlement radiation shielding. https://nss.org/wp-content/uploads/Orbital-Space-Settlement-Radiation-Shielding-Globus.pdf; https://highfrontierblog.com/2014/09/14/new-paper-on-radiation-shielding
- NASA thick-GCR-shielding results. https://ntrs.nasa.gov/citations/20170005580; Slaba (2015) https://ccmc.gsfc.nasa.gov/publicData/SWxWorkshops/2015/Slaba1_radhazard_gsfc-swrc_sep2015_tcs.pdf
- ARSSEM (passive vs active shielding). https://arxiv.org/pdf/1209.1907

**Power and propulsion**

- Kilopower / KRUSTY. https://en.wikipedia.org/wiki/Kilopower
- Mason et al. (2021). MW-class NEP power. https://ntrs.nasa.gov/api/citations/20210010243/downloads/NETS-2021-MASON%20final.pdf; NASEM (2021) https://www.nationalacademies.org/read/25977/chapter/5
- Direct Fusion Drive, NIAC Phase I. https://ntrs.nasa.gov/citations/20170003126; https://en.wikipedia.org/wiki/Direct_Fusion_Drive
- ISS External Active Thermal Control System. https://en.wikipedia.org/wiki/External_Active_Thermal_Control_System
- Gas-core reactors (water propellant). https://arxiv.org/pdf/2105.11533
- Project Daedalus. https://en.wikipedia.org/wiki/Project_Daedalus
- Dyson (1968). Interstellar Transport. https://physicstoday.aip.org/features/interstellar-transport; https://www.centauri-dreams.org/2012/07/11/an-interstellar-provocation/

**Scale anchors**

- Tanker size classes. https://en.wikipedia.org/wiki/Tanker_(ship)
- Platinum production. https://en.wikipedia.org/wiki/Platinum
- PGM grades in asteroid material: see `asteroid-resources.md` in this folder.
