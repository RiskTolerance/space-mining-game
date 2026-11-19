# Asteroid belts

Scope: the physical and astronomical side of real asteroid belts (structure, population, bodies, appearance, environment), and what it means for the Level 1 field. Resource economics and ship engineering are out of scope. Compiled 2026-11-19.

Confidence tags: **[M]** measured (mission or observation), **[E]** published estimate or model, **[C]** my own arithmetic (shown), **[R]** recalled from the literature but not re-checked this session (the web-search budget ran out before every number could be re-sourced).

## TL;DR

- **The real main belt is almost empty.** Total mass is about 2.4 × 10²¹ kg, roughly 4 × 10⁻⁴ Earth masses, and Ceres alone holds 39% of it [M]. Typical spacing is about 3.4 million km between bodies over 1 km and about 0.1–0.2 million km between bodies over 10 m [C]. The game field is about 10¹⁷ times denser than the average belt [C].
- **Random belt objects collide at about 5 km/s** (mean 5.3 km/s, most probable 4.4 km/s) [E]. A field where the rocks sit still relative to each other has to be a co-moving group: a young collisional swarm, a bound multiple system, or a ring.
- **Real dense clusters exist, but they are young or bound.** Examples are fresh disruptions (P/2010 A2), YORP break-ups, asteroid pairs, binaries (about 15% of bodies over 300 m) and Saturn's rings, which are about 10 m thick and made of particles from centimetres to about 10 m [M/E]. These are the in-fiction licence for the game field.
- **Size sets structure.** Bodies under about 200 m are mostly monoliths and can spin in minutes. Bodies from about 200 m to 10 km are rubble piles that cannot spin faster than about 2.2 h, with porosity of 40–50% (Bennu and Ryugu 1.19 g/cm³, Itokawa 1.9 g/cm³) [M]. The game's 14–64 m rocks fall in the monolith class.
- **Gravity is almost nil.** Escape velocity is about 1 cm/s for a 20 m rock, about 5 cm/s for 100 m and about 0.5 m/s for 1 km [C]. Laser ejecta escapes, and OSIRIS-REx met almost no resistance when it touched Bennu [M].
- **Asteroids are dark.** C-types have a geometric albedo of about 0.06, S-types about 0.22, M-types about 0.18, E-types about 0.56 and V-types about 0.3 [M]. Bennu is 0.044. Bright ice is not stable on main-belt surfaces. The places with genuinely bright icy chunks are ring systems (albedo about 0.5, more than 90% water ice).
- **The light is harsh.** At 2.7 AU sunlight is 13.7% of Earth's (187 W/m², about 18,000 lux) and the Sun is 11.8′ across, a sharp point source [C]. Shadows are near-black and razor-edged, which is the Expanse look for free.
- **Composition zones by distance from the Sun:** E-types in the Hungarias (about 1.9 AU), S-types in the inner belt, C-types in the outer belt, P/D-types among the Hildas (4.0 AU) and Trojans (5.2 AU, about two-thirds D-type) [M/E]. Within a 3 km field there is no gradient from the Sun. Zoning that small has to come from how one parent body broke apart.
- **Missions, as of today:** Psyche flew past Mars on 15 May 2026 and arrives in August 2029 [M]. Hera reached Didymos around 4–5 November 2026, with its first detailed images due 25 November [M]. Hayabusa2 flew past Torifune (2001 CC21) on 5 July 2026 [M, thin source]. Lucy found Donaldjohanson to be a bi-lobed body 8 km long (April 2025) [M].

## Kinds of belts

| Belt                             | Where                                                                      | Bodies / mass                                                          | Rel. speed between random members | Composition                                                       | As a mining site                                                                       |
| -------------------------------- | -------------------------------------------------------------------------- | ---------------------------------------------------------------------- | --------------------------------- | ----------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| **Main belt**                    | 2.1–3.3 AU                                                                 | ~1.2 M bodies >1 km (ISO estimate: 1.1–1.9 M) [E]; 2.4×10²¹ kg [M]     | ~5 km/s [E]                       | S inner, C outer, plus V, M, E [M]                                | Varied, but sparse. Every rock needs its own transfer.                                 |
| **Hungarias**                    | 1.78–2.06 AU, i = 16–30° [M]                                               | Small group                                                            | km/s                              | Many E-types (enstatite, high albedo) [R]                         | Bright, dry, closer to Earth                                                           |
| **Hildas**                       | 3:2 resonance, 3.97 AU [C]                                                 | Small                                                                  | km/s                              | D/P, very dark and red [E]                                        | Dark, carbon- and volatile-rich, far                                                   |
| **Jupiter Trojans**              | Jupiter's L4/L5, 5.2 AU                                                    | ~2.6×10⁵ >1 km (2026 estimate; older figures ~10⁶) [E]                 | km/s                              | ~67% D, ~30% X/P; albedo ~0.07 [E]                                | Volatile-rich, far, dim (3.7% of Earth's sunlight)                                     |
| **Near-Earth asteroids**         | Earth-crossing / -approaching                                              | ~41,000 known (Mar 2026) [M]                                           | Not a "field"                     | Fragments of the main belt (S, C, ...)                            | Cheapest to reach from Earth. Hayabusa/OSIRIS-REx targets.                             |
| **Kuiper belt / scattered disk** | 30–50 AU / beyond                                                          | ~0.02 Earth masses [E]; ~4×10⁴ classical KBOs >100 km [E]              | ~1 km/s [R]                       | Ices + organics; red; very low density (Arrokoth ~0.24 g/cm³) [E] | Ice-rich but very far, about 1 W/m² sunlight                                           |
| **Planetary rings (Saturn)**     | 70,000–140,000 km from Saturn                                              | Particles cm to ~10 m (steep cut-off near 20 m), moonlets 0.1–1 km [E] | mm/s [C]                          | >90–95% water ice, albedo ~0.5 [E]                                | The only natural dense, bright, icy field. Deep in a gravity well and radiation belts. |
| **Exo debris disks**             | e.g. ε Eri ~3 AU and ~20 AU belts; Fomalhaut three nested belts (JWST) [E] | ε Eri's 20 AU belt ~20× our belt's mass [E]                            | —                                 | Unknown in detail                                                 | Young systems are more collisionally active, so fresher debris swarms                  |

**Main-belt structure.** Jupiter's mean-motion resonances clear the Kirkwood gaps: a = 5.203 AU × (p/q)^(2/3) gives 2.50 AU (3:1), 2.82 AU (5:2), 2.96 AU (7:3) and 3.28 AU (2:1) [C, matching published values]. The same resonances pile up groups where they protect bodies instead: the Hildas at 3:2 and the Trojans at 1:1. **Collisional families** are clusters in orbital-element space left by past break-ups. Vesta's family (V-type basaltic fragments from the Rheasilvia impact) is one. Others are Flora (S-type, inner belt, where P/2010 A2 sits), Themis (C-type, where surface frost was detected) and Karin (5.75 Myr old, inside the Koronis family). **A family is not a visible swarm.** Its members share similar orbits but are spread around the whole Sun, often by millions of km.

## Population and spacing

**Size–frequency distribution.** The cumulative number follows N(>D) ∝ D^−q:

- q is steep above about 100 km and shallow from about 100 km down to about 1 km (Bottke et al. 2005) [E].
- JWST found 138 main-belt asteroids of about 10 m and larger. The debiased slope is q = 0.97 ± 0.14 above about 100 m and q = 2.66 ± 0.60 below about 100 m. The authors read this as a collisional cascade, with the decameter objects coming from the Nysa, Polana and Massalia families [M/E].
- Collisional equilibrium gives q ≈ 2.5 (O'Brien & Greenberg) [E].
- With q < 3 the mass is dominated by the largest bodies [C].

**Counts and spacing.** Belt volume is about π(3.3² − 2.1²) AU² × 0.7 AU ≈ 14 AU³ ≈ 4.8 × 10²⁵ km³. I assumed a full thickness of about 0.7 AU from typical inclinations; the result is good to a factor of about 2 [C]. Mean spacing is (V/N)^⅓:

| Size    | N (main belt) | Basis                          | Mean spacing [C]                         |
| ------- | ------------- | ------------------------------ | ---------------------------------------- |
| >100 km | ~200–230      | [R]                            | ~60 million km                           |
| >1 km   | ~1.2×10⁶      | ISO/Tedesco [E]                | ~3.4 million km (9 Earth–Moon distances) |
| >100 m  | ~10⁷–10⁸      | extrapolation with q = 1–2 [C] | ~0.7–1.6 million km                      |
| >10 m   | ~5×10⁹–5×10¹⁰ | JWST slope below 100 m [C]     | ~100,000–200,000 km                      |
| >1 m    | ~10¹²–10¹³    | extrapolation [C]              | ~17,000–36,000 km                        |

The figure of "600,000 miles between asteroids" that turns up in the popular press uses some size cut-off near 1 km. NASA's Bill Cooke's version is about 1.1 million km for a million objects.

**What you would see standing in the belt.** Black sky, a small bright Sun and Jupiter. A 1 km asteroid (albedo 0.1, H ≈ 18.1) seen from 10⁶ km at 2.7 AU shines at about magnitude 9.4, far below what the naked eye can see. Ceres seen from 0.5 AU is about magnitude 4, so it looks like a star [C]. **Collision risk is negligible.** With the main-belt intrinsic collision probability of about 3 × 10⁻¹⁸ km⁻² yr⁻¹ [E], a 20 m ship expects about 3 × 10⁻¹² hits per year from bodies over 10 m and about 3 × 10⁻⁹ from bodies over 1 m [C].

**Relative velocities.** Random main-belt pairs meet at a mean of 5.3 km/s (most probable 4.4 km/s) [E]. Within a pair or young cluster, members separate at roughly the parent's escape speed, centimetres per second to metres per second. Asteroid pairs come from rotational fission, need a mass ratio under 0.2, and separate gently [M/E]. Larger families have ejection speeds of tens of m/s [R].

**Legitimately dense configurations (the in-fiction licence):**

- **Fresh disruptions.** P/2010 A2 is a ~120–140 m body in the Flora region that shed an X-shaped debris trail of dust and gravel, probably after a metre-scale impactor hit it (Hubble, 2010) [M]. P/2013 R3 broke into about ten fragments, up to about 200 m, drifting apart at well under 1 m/s, probably by YORP spin-up [R].
- **Young families.** Datura is 450–600 kyr old with 17 known members. Karin is 5.75 Myr old. A 2025 survey added 63 young families [M/E]. They are compact in orbital elements but already spread around the orbit.
- **Binaries, triples and moonlets.** About 15 ± 4% of near-Earth asteroids over 300 m are binaries, and the fraction among small main-belt bodies is at least as high [E]. Dinkinesh's moon Selam is itself a contact binary of two ~220 m lobes [M]. Didymos (761 m) and Dimorphos (151 m) orbit about 1.2 km apart [M/R].
- **Rings around small bodies.** Chariklo, Haumea and Quaoar all have rings [R]. Saturn's rings pack cm-to-10 m ice particles into a layer about 10 m thick [M]. A thickness of 10 m with an orbital frequency Ω ≈ 1.5 × 10⁻⁴ s⁻¹ implies random speeds of about 1.5 mm/s [C].
- **Active asteroids.** About 42 are known, about 15 of them sublimation-driven main-belt comets (2025) [E]. Bennu ejects centimetre particles at 0.1–3 m/s [M].

**How long a cluster stays a cluster.** Fragments separating at 0.1 m/s drift about 8.6 km per day. In orbit, a tangential Δv of 0.1 m/s at 2.7 AU shifts the semi-major axis by Δa = 2aΔv/v ≈ 4,500 km, which turns into about 42,000 km of along-track drift per orbit [C]. **A km-scale field of mutually unbound rocks lasts hours to weeks.** It persists only if the rocks are bound to something, as in a binary or a swarm orbiting inside a large body's Hill sphere. The Hill radius is r_H = a(m/3M☉)^⅓, which is about 220 km for a 1 km body and about 2,300 km for a 10 km body at 2.7 AU [C].

## Sizes, shapes, structure

- **Spin barrier.** Almost no body larger than about 150–300 m spins faster than about 2.2 h (Pravec & Harris 2000). That is the break-up spin of a gravity-bound aggregate [E]. The critical period is √(3π/Gρ): 2.4 h at ρ = 1.9 g/cm³ and 1.2 h for solid iron [C]. Only two or so bodies over 300 m are known to beat it [E]. Smaller bodies routinely do: 2026 surveys report dozens rotating in under 10 minutes and several in under 5 minutes [E]. They need tensile strength, so they are monoliths or cohesive.
- **Rubble piles.** Most bodies from about 200 m to 10 km are gravity-bound aggregates with large porosity (Walsh 2018 review) [E]. Bennu: 1,190 ± 13 kg/m³, 40–50% macroporosity [M]. Ryugu: 1.19 ± 0.02 g/cm³, more than 50% porosity [M]. Itokawa: 1.9 ± 0.13 g/cm³, about 40% [M].
- **Spinning tops.** Ryugu and Bennu have equatorial ridges, and Ryugu's slopes suggest it once spun twice as fast [M/E]. Didymos spins in 2.26 h, at the barrier [R].
- **Contact binaries.** Itokawa (535 × 294 × 209 m, "head and body") [M], Donaldjohanson (8 × 3.5 km, bi-lobed, ridged neck) [M] and Arrokoth (36 km, very low density of 235 kg/m³, 1σ range 155–600) [E]. Selam is a contact-binary moon [M].
- **Tumblers.** Toutatis rotates about its long axis every 5.38 d while that axis precesses every 7.42 d (Chang'e-2 flyby, 770 m from the surface) [M]. Small, slow rotators are often tumbling [R].
- **Surfaces.** Ryugu has about 4,400 boulders over 5 m on 2.7 km² of surface, and twice Itokawa's density of boulders over 20 m [M]. Bennu has more than 200 boulders over 10 m, with sizes from 1 to 58 m [M]. Itokawa's largest boulder is about 50 m [M]. Dimorphos looked like a boulder pile, and DART ejected 104 tracked boulders [M].
- **Loose surfaces.** OSIRIS-REx's TAG met almost no resistance and was sinking when it fired thrusters to back away. The near-subsurface has near-zero cohesion and loose packing (Walsh et al. 2022) and left an elliptical crater about 8 m long [M]. Hayabusa2's 2 kg impactor at 2 km/s dug a 14.5 m crater whose size was controlled by gravity, not strength [M].
- **Differentiated bodies.** Vesta has an iron core of radius 107–113 km [M]. Psyche (about 220 km across [R]) is estimated at 3.4–4.1 g/cm³, i.e. 30–60 vol% metal, not the pure-iron core once assumed [E].

**Gravity table** [C]. Spheres with g = (4/3)πGρR, v_esc = √(2GM/R). "Hop" is the height a 1 m/s jump reaches if it doesn't escape; "escapes" means it is above escape speed.

| Diameter              | ρ (kg/m³) | Mass        | Surface g                 | Escape v | Orbit v at surface | 1 m/s hop  |
| --------------------- | --------- | ----------- | ------------------------- | -------- | ------------------ | ---------- |
| 10 m (stony monolith) | 2,600     | 1.4×10⁶ kg  | 3.6×10⁻⁶ m/s² (4×10⁻⁷ g₀) | 6 mm/s   | 4 mm/s             | escapes    |
| 10 m (iron)           | 7,800     | 4.1×10⁶ kg  | 1.1×10⁻⁵                  | 1 cm/s   | 7 mm/s             | escapes    |
| 100 m (rubble)        | 1,900     | 1.0×10⁹ kg  | 2.7×10⁻⁵                  | 5 cm/s   | 3.6 cm/s           | escapes    |
| 1 km (rubble)         | 1,900     | 1.0×10¹² kg | 2.7×10⁻⁴                  | 0.5 m/s  | 0.36 m/s           | escapes    |
| 1 km (Psyche-like)    | 4,000     | 2.1×10¹² kg | 5.6×10⁻⁴                  | 0.75 m/s | 0.53 m/s           | escapes    |
| 10 km                 | 2,200     | 1.2×10¹⁵ kg | 3.1×10⁻³                  | 5.6 m/s  | 3.9 m/s            | 160 m apex |

A rock 20 m across spinning once every 90 s (the fastest spin in the game) has a centripetal acceleration at its equator about 6,700 times its gravity. Anything loose flies off, so it must be bare, solid rock [C].

## Appearance

**Albedo by class** (AKARI mean geometric albedo, Tholen classes [M]):

| Class          | p_v            | Look                                                                    | Meteorite analogue                      |
| -------------- | -------------- | ----------------------------------------------------------------------- | --------------------------------------- |
| C (B, F, G)    | 0.06 (B ~0.1)  | Charcoal-black, neutral to faintly blue/red                             | Carbonaceous chondrites; hydrated clays |
| S (A, K, L, Q) | 0.21 (Q ~0.35) | Grey-tan to brownish, reddened by space weathering                      | Ordinary chondrites                     |
| M              | 0.18           | Neutral to slightly red grey, featureless; radar-bright when metal-rich | Irons, enstatite chondrites             |
| E              | 0.56           | Very bright, nearly white                                               | Aubrites (enstatite)                    |
| V              | 0.29           | Grey with bright/dark patches; strong pyroxene bands                    | HEDs (basalt)                           |
| P              | 0.05           | Very dark, slightly red                                                 | Organic-rich?                           |
| D              | 0.06           | Very dark, distinctly red-brown                                         | Tagish Lake-like; Trojans and Hildas    |

Missions confirm the range. Bennu has an albedo of 0.044 (0.049 after cross-calibration) and Ryugu 0.041 [M], both darker than fresh asphalt. Itokawa is about 0.23 [M]. Albedo splits into two groups on either side of about 0.1. The dark group dominates the middle and outer belt, while the inner belt is about evenly split [M].

**Ice.** Exposed water ice sublimates quickly at main-belt temperatures. Themis shows a thin frost thought to be fed from buried ice [M/E]. Ceres reaches only about 235 K at noon at 2.77 AU [M]. In the main belt, water mostly lives in hydrated minerals and buried ice under dark crusts. Bright ice surfaces belong to ring particles (albedo about 0.5) and fresh fracture faces.

**Light** [C]. Flux falls as 1/r² and the Sun's angular diameter as 1/r:

| Distance            | Sunlight       | Illuminance  | Sun's diameter | Dark-body noon temp            |
| ------------------- | -------------- | ------------ | -------------- | ------------------------------ |
| 1 AU                | 1,361 W/m²     | ~128,000 lux | 32.0′          | ~400 K                         |
| 2.2 AU (inner belt) | 281 W/m² (21%) | ~26,000 lux  | 14.5′          | ~270 K                         |
| 2.7 AU (mid belt)   | 187 W/m² (14%) | ~18,000 lux  | 11.8′          | ~243 K (Ceres: 235 K measured) |
| 3.3 AU (outer belt) | 125 W/m² (9%)  | ~12,000 lux  | 9.7′           | ~220 K                         |
| 5.2 AU (Trojans)    | 50 W/m² (3.7%) | ~4,700 lux   | 6.1′           | ~175 K                         |
| 45 AU (Kuiper belt) | 0.7 W/m²       | ~60 lux      | 0.7′           | ~60 K                          |

Even at 5 AU, sunlight is brighter than an office (about 500 lux), so eyes and cameras adapt. With no atmosphere there is no sky fill, so the only fill light is bounce from nearby bodies and ships. At 2.7 AU a shadow cast by an edge 10 m away blurs over only about 3.4 cm, so every shadow is effectively a hard terminator. An exposure set for a sunlit dark rock leaves the stars invisible. Night sides cool to roughly 100 K or below [R].

## Taxonomy by distance (zoning)

DeMeo & Carry (2014, from Sloan photometry of bodies down to about 5 km) found that every class appears throughout the belt, so the belt is mixed. The bulk trends hold, though: E-types are concentrated in the Hungarias. S-types dominate the inner belt (2.1–2.5 AU) and V-types cluster there as Vesta's family. C-types dominate from about 2.8 AU outward, P- and D-types take over beyond about 3.3 AU, and Hildas and Trojans are mostly D/P [M/E]. M-types are scattered at a few percent [R]. This sorting happens over AU scales. A 3 km field would look like one or two parent bodies plus interlopers.

## Formation and evolution

- **Origin.** Planetesimals formed in the solar nebula. Jupiter's early growth stirred and depleted the belt region, leaving less than 0.1% of the mass expected there [R]. The **Grand Tack** model (Walsh et al. 2011) has Jupiter migrate inward and then back out, emptying the belt and refilling it with dry S-types from inside and water-rich C-types from beyond Saturn. The **Nice model** adds a later giant-planet instability. Both are models with open problems, such as matching inclinations and explaining inner-belt D-types [E].
- **Collisional evolution.** Over 4.5 Gyr the belt has ground itself into families, rubble piles and a collisional-cascade size distribution [E].
- **Differentiation.** Bodies that formed early were melted by ²⁶Al and separated into crust, mantle and core: Vesta, the source of HED meteorites, and metal-rich bodies like Psyche. Shattered cores become M-type and iron-meteorite material [M/E].
- **Aqueous alteration.** In C-type parents, ice melted and turned rock into clays. That is why Ryugu and Bennu samples are hydrated [M/R].
- **Yarkovsky and YORP.** Uneven thermal re-emission pushes small bodies. Bennu's semi-major axis drifts by −284 m/yr [M], and its spin is speeding up by about 1 s per century [E]. YORP spins bodies up to fission, which makes pairs, binaries and top shapes [E].

## Environment and hazards

- **Micrometeoroids.** The Grün et al. (1985) flux model at 1 AU gives about 1.5 impacts per m² per year from grains over 1 µg (about 90 µm) and about 6 × 10⁻⁴ per m² per year from grains over 1 mg (about 1 mm) [C, my evaluation of the published formula]. A tug with about 300 m² of cross-section takes about one millimetre-class hit every 5 years. Juno's star-tracker detections of dust impacts peaked around the asteroid belt and pointed to a dust source near Mars, so the flux inside the belt is uncertain to within a factor of a few [M/E].
- **Dust and gravel near bodies.** Bennu-style ejection events loft particles up to about 6 cm, about 70% of which fall back [M]. Mining sites will be far dustier than the natural background.
- **Radiation.** Galactic cosmic rays in cruise deliver about 1.8 mSv/day (Curiosity's RAD instrument), with solar particle events adding about 5% on average but coming in spikes [M]. Solar-wind and solar-particle fluxes fall off with distance (about 1/r² for the wind [C]), but cosmic rays barely do [R].
- **Thermal swings.** Noon to night ranges from about 240 K to about 100 K at 2.7 AU (see the light table). Rotation periods of minutes on small rocks average this out [C/R].
- **Electrostatic dust.** At the day/night terminator, charge differences can loft micron-sized grains, which may explain Eros's smooth "ponds". This remains an open question [E].
- **Anchoring.** Escape speeds are mm/s to cm/s, so a 0.1 m/s bump bounces a tug off a 100 m rock for good. Philae and MASCOT both bounced, and Hayabusa2's rovers moved by hopping [R]. Rubble surfaces give way like a ball pit [M].
- **Mining ejecta.** Any chip faster than about 1 cm/s leaves a 20–60 m rock, so mining makes an expanding cloud around the work site. Laser ablation also produces thrust, which slowly pushes small rocks [C/R].
- **Rotating surfaces.** On the game's rocks the equator moves at up to about 2 m/s (0.07–2.2 m/s across today's sizes and spins), so a ship must match that speed to touch down [C].

## Implications for the game

### Keep

1. **Co-moving field, low relative speeds.** Rocks drifting at mm/s to cm/s relative to each other is exactly what a young swarm or ring looks like. The danger is the player's own speed, not the rocks'.
2. **Hard single-source light.** One small, intense sun, black shadows with a sharp terminator, no ambient light, and only the ship's floodlights and bounce from bright ice as fill. Real physics and the Expanse look line up here.
3. **Microgravity behaviour.** Ejecta escapes and drifts as debris that persists for a while. Bumping a rock pushes it (or the tug). Small rocks spin fast. These all play well.
4. **Dark rocks dominate.** Most of the field should be near-black and grey-tan, so the valuable bright or glinting things stand out.
5. **Spin reveals structure.** A fast spinner is solid rock, while a slow, lumpy, boulder-covered body is rubble. That is a real diagnostic a player could learn.

### Bend (each with an in-fiction justification)

| Bend                                    | Real value                                                                                                             | Justification                                                                                                                                                                                                                                                                                                                          |
| --------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Field density ~10¹⁷× belt average       | Spacing of 10⁵ km (>10 m)                                                                                              | The Meridian is parked at a **young collisional swarm**: a fresh break-up spotted by survey and still co-moving, or a swarm bound to a 5–20 km parent body (Hill radius ~2,000 km). The briefing can say: "it'll be gone in a month".                                                                                                  |
| Bright ice rocks                        | Main-belt ice is buried under dark crust                                                                               | Either (a) **fresh fracture faces** from the break-up, still frosted, with the ice bright where it's cut, or (b) the level's belt is a **ring system or lies beyond the snow line** (around another star or a gas giant).                                                                                                              |
| Zoning ice → iron → platinum over ~2 km | Sorting in the real belt happens over AU                                                                               | **Stratified debris from a differentiated parent.** Dense core fragments leave with the lowest speeds and stay near the swarm's centre of mass, while mantle and icy crust fragments fly faster and further. The Meridian waits at the edge. (My extrapolation from the general rule that smaller, faster fragments disperse further.) |
| Rocks static in world space             | Bound swarms orbit their parent at 1–3 m/s                                                                             | Fine for a level of about 30 minutes. Optionally add mm/s drift.                                                                                                                                                                                                                                                                       |
| "Rusty" nickel-iron                     | No liquid water or O₂, so no rust. M-types are neutral grey; S-types are tan from space weathering.                    | Use **warm tan-bronze stony-iron** (mesosiderite- or pallasite-like) with metallic glints on fresh cuts instead of orange rust.                                                                                                                                                                                                        |
| Platinum as a visible vein              | Platinum-group metals sit in metal grains at ppm levels [R]                                                            | Dark carbonaceous host with bright **metal nodules/veins** (like CB/CH metal-rich chondrites [R]). The current look is defensible; the "platinum" label is shorthand for metal rich in platinum-group metals.                                                                                                                          |
| Rock tonnage                            | A 10 m radius rock at 12–30 t implies 3–7 kg/m³, about 1,000× too light. Real: ~3,800 t (porous ice), ~33,000 t (iron) | Treat `tonnes` as **recoverable product yield**, not rock mass, or show rock mass and yield separately.                                                                                                                                                                                                                                |

### Procedural field recipe

Concrete parameters, with notes on how they differ from `server/src/game/field.rs` today:

1. **Swarm envelope.** A triaxial ellipsoid sheared along the orbit, about 4 × 2 × 0.6 km (along-track × radial × normal). Today's slab is about 2.3 × 2.4 × 0.28 km and could become this shape. Density rises toward the core with a Gaussian σ of about 0.35 of each semi-axis.
2. **Landmark parents (new).** 1–3 rubble piles 150–800 m across: spinning-top or contact-binary shapes, covered in boulders, with periods of 2.3–8 h (static on screen) and albedo 0.05–0.2. They are not mined whole but are good navigation landmarks and cover. The largest one sits at the swarm's core.
3. **Minable rocks.** Sample diameter by inverse transform: D = D_min·(1 − u·(1 − (D_min/D_max)^q))^(−1/q), with **q ≈ 1.8 for gameplay** (real slope below 100 m is about 2.5–2.7). Keep today's per-resource diameter ranges (28–64 m ice, 20–48 m iron, 14–26 m platinum). This replaces `u^1.6`, which is not a power law. With q < 3 the few big rocks hold most of the mass, so they become the motherlodes.
4. **Gravel (new, visual).** 0.5–5 m pieces with q ≈ 2.5–3, a few thousand drawn with instancing, drifting at 1–10 mm/s. No collision, or soft collision only. Add more near recently mined rocks.
5. **Shape by size.**
   - Under 200 m: angular monolithic fragments with planar fracture facets and axis ratios of 1.2–2.5. Few craters, and none on rocks under 50 m.
   - 200 m and up: rubble aggregates with surface boulders, ridged tops and bilobes.
   - Today every rock is a lumpy, cratered sphere. Keep the craters for the landmarks.
6. **Spin by size.**
   - Under 200 m: spin period drawn log-uniform from 1 min to 2 h. Today's 0.01–0.07 rad/s (90–630 s) sits at the fast end, which is fine. About 15% tumble (two-axis precession).
   - 200 m and up: periods of at least 2.3 h.
7. **Multiplicity.** About 15% of rocks over 30 m get a satellite at 2–5 primary radii with a diameter ratio of 0.2–0.4. About 10% of rocks are contact binaries.
8. **Colour and reflectance by type.** Linear diffuse reflectance ≈ 1.5 × p_v. Use low metalness on weathered surfaces and reserve high metalness and brightness for faces the laser has cut fresh.

| Resource          | Real analogue                    | Base reflectance (linear)                   | Tint                       | Metalness (weathered → fresh cut) |
| ----------------- | -------------------------------- | ------------------------------------------- | -------------------------- | --------------------------------- |
| Ice               | Ring particle / frosted fracture | 0.55–0.75 (fracture faces); crust 0.08–0.12 | Blue-white; grey dust      | 0                                 |
| Nickel-iron       | M-type / stony-iron              | 0.2–0.3                                     | Neutral to warm tan-bronze | 0.1 → 0.9                         |
| Platinum host     | Metal-rich carbonaceous          | 0.07–0.1, metal veins 0.6–0.8               | Charcoal; silver veins     | 0.05 → 0.9 (veins)                |
| Background rubble | C/S mix                          | 0.07–0.33 (2:1 dark to bright)              | Grey / grey-tan            | 0                                 |

If `asteroids.ts` colours are linear, today's iron (about 0.38) and platinum host (about 0.2) are 1.5–3× too bright compared with these targets. The ice emissive term has no physical basis; keep it only as a stand-in for floodlight fill.

9. **Lighting.** Direct sunlight at 14% of 1 AU (2.7 AU), compensated by exposure. Ambient below 2% of the key light. Optional bounce from ice rocks. Stars only in views tuned for shadow.
10. **Mining feedback.** Ejecta leaves the rock at 1–50 cm/s and forms a slowly expanding cloud. Small rocks under about 15 m get a gentle push from the laser (ablation thrust).

**Scale cheat-sheet** [C]: Meridian 400 m ≈ Dimorphos (151 m) × 2.6 ≈ Itokawa's length (535 m) × 0.75. A tug's 60 t hold holds about a 2.5 m-radius ice boulder or a 1.2 m-radius iron boulder.

## Open questions

- **Which star and which kind of belt?** A main belt at Sol argues for a dark field with ice exposed in cuts. A ring system or cold outer belt argues for bright ice everywhere. Decide per level, or make it a generator parameter.
- **Is the swarm bound?** If it orbits a parent body, rocks should drift slowly around it. A fresh break-up instead implies an expiry timer, which could serve as a level clock.
- **Should `tonnes` mean rock mass or yield?** This affects how the quota is scaled and how rocks shrink as they're mined.
- **Unverified figures.** The small-body population below 10 m is uncertain by about 10×, and the micrometeoroid flux inside the belt by a factor of a few. Psyche's true metal fraction will be known around 2029–2030. Hera's results on Dimorphos's post-impact shape and density are due from late November 2026.
- **Thin sources.** The Torifune flyby details (closest approach of about 800 m from the centre at about 5 km/s) come from a single news item and need checking against JAXA.

## Sources

- Pitjeva & Pitjev 2018, masses of the main belt and Kuiper belt: https://arxiv.org/pdf/1811.05191
- Solar System mass inventory (2026 compilation; Ceres 39%): https://arxiv.org/pdf/2603.17561
- ESA, ISO Deep Asteroid Search (1.1–1.9 M >1 km): https://www.esa.int/Our_Activities/Space_Science/New_study_reveals_twice_as_many_asteroids_as_previously_believed
- Burdanov et al. 2024, JWST decameter main-belt asteroids (Nature): https://arxiv.org/abs/2502.01744
- Bottke et al. 1994, velocity distributions of colliding asteroids: https://boulder.swri.edu/~bottke/Abstracts/veldist_abs.html
- Cibulková et al. 2014, collisional model (intrinsic probabilities): https://arxiv.org/pdf/1407.6143
- Bottke et al. 2005 discussion (SFD): https://arxiv.org/pdf/2012.15300
- Walsh 2018, Rubble Pile Asteroids (ARA&A): https://arxiv.org/abs/1810.01815
- Spin barrier and fast rotators: https://arxiv.org/pdf/0906.3339 · https://arxiv.org/pdf/1512.07088 · https://arxiv.org/pdf/2602.18562 · https://arxiv.org/pdf/2610.07584
- Bennu density and porosity (Nature Astronomy 2019): https://www.nature.com/articles/s41550-019-0721-3
- Walsh et al. 2022, Bennu near-zero cohesion (Science Advances): https://www.science.org/doi/10.1126/sciadv.abm6229 · NASA SVS: https://svs.gsfc.nasa.gov/14179
- Lauretta, Hergenrother et al. 2019, Bennu particle ejection: https://experts.arizona.edu/en/publications/episodes-of-particle-ejection-from-the-surface-of-the-active-aste/ · Bottke et al. 2020: https://www.boulder.swri.edu/~bottke/Reprints/Bottke_2020_JGR_125_2019JE006282_Meteoroid_Impacts_Bennu.pdf
- Chesley et al. 2014, Bennu orbit, Yarkovsky drift: https://arxiv.org/abs/1402.5573 · Bennu spin-up: https://www.space.com/asteroid-bennu-spin-mysteriously-speeding-up.html
- Watanabe et al. 2019, Ryugu: https://elib.dlr.de/128400/
- Michikami et al. 2019, Ryugu boulders: https://storre.stir.ac.uk/handle/1893/29777
- JAXA, SCI crater on Ryugu: https://www.hayabusa2.jaxa.jp/en/topics/20200320_science/
- Ryugu/Bennu albedo cross-calibration: https://arxiv.org/pdf/2306.13321
- Fujiwara et al. 2006, Itokawa (Science): https://ieeemilestones.ethw.org/w/images/8/82/Reference_E_3_2006Fujiwara_Rubble-Pile_Asteroid_Itokawa_Science.pdf · boulders: https://meetings.copernicus.org/www.cosis.net/abstracts/COSPAR2006/02672/COSPAR2006-A-02672.pdf
- Daly et al. 2023, DART (Nature): https://www.nature.com/articles/s41586-023-05878-z · Raducan et al. 2024: https://www.nature.com/articles/s41550-024-02200-3 · DART ejecta boulders: https://arxiv.org/pdf/2506.16694
- Hera arrival (Nov 2026): https://www.smithsonianmag.com/smart-news/europes-hera-spacecraft-has-begun-its-close-up-investigation-of-the-asteroid-system-nasa-intentionally-hit-in-2022-180989871/ · ESA first light: https://www.esa.int/Space_Safety/Hera/First_light_Hera_resolves_two_asteroids_instead_of_one
- JPL, Psyche Mars flyby (2026): https://www.jpl.nasa.gov/news/nasas-psyche-mission-aces-mars-flyby-targets-metal-rich-asteroid/
- Elkins-Tanton et al. 2020, Psyche pre-flight assessment: https://escholarship.org/uc/item/4vn3489b · Cantillo et al. 2021: https://news.arizona.edu/news/asteroid-16-psyche-might-not-be-what-scientists-expected
- Hayabusa2 Torifune flyby (news): https://www.gktoday.in/hayabusa2-performs-torifune-asteroid-flyby/ · extended mission: https://arxiv.org/pdf/2104.08660
- Lucy at Donaldjohanson: https://www.universetoday.com/articles/nasas-lucy-probe-snaps-closeup-of-a-weirdly-shaped-asteroid · Selam: https://www.sciencedaily.com/releases/2024/05/240529144217.htm
- Keane et al. 2022, Arrokoth density (summary): https://www.centauri-dreams.org/2022/08/26/arrokoth-the-unbearable-lightness-of-being/
- Toutatis rotation from Chang'e-2: https://arxiv.org/pdf/1511.04357
- Usui et al. 2013, AKARI albedos by class: https://arxiv.org/abs/1211.2889
- DeMeo & Carry 2014 (Nature): https://arxiv.org/abs/1408.2787
- Hungarias: https://arxiv.org/pdf/2110.11745 · JPL main-belt histogram: https://ssd.jpl.nasa.gov/diagrams/mb_hist.html
- Jupiter Trojan counts: https://arxiv.org/html/2603.16485v1 · Trojan colours/albedos: https://www.aanda.org/articles/aa/full_html/2025/10/aa55999-25/aa55999-25.html
- Trujillo, Jewitt & Luu 2001, Kuiper belt population: https://arxiv.org/abs/astro-ph/0104104
- ESA NEO newsletter, March 2026: https://neo.ssa.esa.int/documents/d/guest/newsletter-march-2026
- Pravec et al. 2006, binary NEAs: https://hal-ensta-paris.archives-ouvertes.fr/UPMC/hal-03692201v1 · Margot et al. 2015 (Asteroids IV): https://seti.ucla.edu/jlm/publications/Margot15.AIV.BinariesTriplesPairs.pdf
- Pravec et al. 2010, asteroid pairs by rotational fission: https://arxiv.org/abs/1009.2770
- Young families: Datura https://arxiv.org/pdf/1705.10903 · review https://arxiv.org/pdf/2205.06340 · 63 new young families https://arxiv.org/pdf/2508.00753
- JPL, P/2010 A2: https://www.jpl.nasa.gov/news/suspected-asteroid-crash-leaves-odd-debris-trail/
- Active asteroid count (CSST review): https://arxiv.org/pdf/2507.04618 · Sonnett et al. 2011: https://arxiv.org/pdf/1108.3095
- Themis ice: https://www.jpl.nasa.gov/news/scientists-say-ice-lurks-in-asteroids-cold-heart/
- Saturn's ring composition: https://arxiv.org/pdf/2311.17344 · propellers: https://arxiv.org/pdf/0710.4547 · NASA Saturn facts (10 m thickness): https://science.nasa.gov/saturn/facts/
- Fomalhaut with JWST: https://www.astronomy.com/science/jwst-finds-new-planet-forming-rings-around-fomalhaut/ · Backman et al. 2009, ε Eridani: https://arxiv.org/abs/0810.4564
- Grand Tack: https://www.boulder.swri.edu/~kwalsh/GrandTack.html · origin of the asteroid belt (review): https://arxiv.org/pdf/2012.07932
- Russell et al. 2012, Dawn at Vesta: https://www.usgs.gov/publications/dawn-vesta-testing-protoplanetary-paradigm
- Ceres temperatures from Dawn: https://ui.adsabs.harvard.edu/abs/2015EGUGA..1711960T
- Curiosity RAD cruise dose: https://www.universetoday.com/articles/human-voyages-to-mars-pose-higher-cancer-risks
- Juno dust impacts: https://www.swri.org/node/6484371
- Electrostatic dust and asteroid surfaces: https://arxiv.org/pdf/2203.01397 · https://arxiv.org/pdf/1503.01931
- NASA MEM 3 (context for the Grün 1985 flux model): https://arxiv.org/pdf/1909.05947
