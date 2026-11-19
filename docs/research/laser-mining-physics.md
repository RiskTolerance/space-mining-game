# Laser mining physics

Research note for Space Sim, written 2026-11-19. It covers how a high-power laser really removes and breaks ice, nickel-iron, PGM-bearing stony-iron and carbonaceous rock, and what that means for an optimal standoff per material, the force on rocks and tugs, fracture and heat. It builds on [README.md](README.md), [asteroid-resources.md](asteroid-resources.md) §4 and [mining-ships-and-flight.md](mining-ships-and-flight.md), and reuses their numbers: 150 kW (flight note) and 1 MW (resources note) beams, a 30 cm output optic, thermodynamic floors of 3.0 / 8.5 / ~15 MJ/kg for ice / Fe-Ni / silicate, and the Prospector spec. No code was changed.

Tags: **[M]** measured (lab or field data), **[P]** published estimate or model, **[A]** my arithmetic from stated inputs, **[R]** recalled from standard references and not re-verified this session, **[J]** my judgement.

## TL;DR

- **Fracture is cheap; vaporisation is expensive.** Laser spallation of rock costs about 0.5–5 kJ/cm³ [M]. Melting with spatter costs 2–3× more, and vaporisation over 40× more (Anthony et al. 2021) [M]. Cut and capture is the physically right fiction.
- **Each material has its own cheapest route.** Ice cracks at a temperature difference of about 4–6 K [A]. Stony matrix spalls at about 1–15 kW/cm² [M]. Hydrated carbonaceous rock spalls explosively at about 150 W/cm² [M]. Fe-Ni doesn't spall: it must be melted and blown out of the kerf by its own vapour, at about 10⁶ W/cm² [P].
- **Wavelength matters for ice and metal.** A 1.07 µm fibre beam penetrates about 4.7 cm into clear ice, so it heats the volume and cracks it from inside [A][M]. At 2 µm the depth is 0.1 mm, and at about 3 µm about 1 µm [A]. Iron absorbs about 35% at 1 µm but 4% at 10.6 µm [R]. Dark rock absorbs 85–97% at any wavelength [A].
- **Hazard sets the minimum standoff:** optics fouling ∝ 1/L², spatter at tens of m/s, and 1 µm glare off frost. **Intensity sets the maximum only for metal:** at 1 MW the kerf stays above 1 MW/cm² out to about 50–180 m [A]. For ice and stone, optics allow kilometres, and capture and spin set the limit.
- **Proposed bands:** Fe-Ni **20–60 m**, PGM ore **25–70 m**, water ice **35–90 m**, carbonaceous and ammonia ice **50–100 m**. All fit inside the current 80–100 m cap.
- **Push on the rock, per MW [A][P]:** ice 50–120 N (2–3 µm head) or 5–20 N (1 µm); Fe-Ni 5–30 N CW, 20–50 N pulsed; stone 2–10 N spalling, 20–80 N vaporising; carbonaceous 20–100 N. **The cheapest regime pushes least.** The force on the tug (photon recoil 3.3 mN/MW, plume a few N) is negligible.
- **The game's light rocks exaggerate the push.** 60 N on a 10 t game PGM rock adds 35 cm/s per minute and about 0.06 rad/s of spin; on the real 6,500 t rock, 0.06 cm/s [A]. Freed 1–60 t chunks really are pushed away from the cutter.
- **Heat:** a 1 MW beam sheds about 1.2 MW of waste heat: 1,500 m² of 300 K radiator, or 1.5 t/h of sublimated ice. A 2 t water heat sink lasts 7 min at 1 MW, or 46 min at 150 kW [A].

## 1. Removal mechanisms and regimes

**The governing physics.** What happens to a surface depends on the absorbed intensity _q_ = A·I (absorptance × intensity) and the dwell time _t_, set against three losses: reflection, conduction into the rock and re-radiation.

- **Conduction.** The surface temperature rise is ΔT ≈ 2q√t / (√π·e), where e = √(kρc) is the thermal effusivity [P, standard semi-infinite solid].
- **Re-radiation.** It caps a refractory surface at the temperature where σT⁴ ≈ q.
- **Threshold.** Removal starts once ΔT reaches a mechanism's threshold.

Effusivities [A from k, ρ, c]:

| Material                         | Effusivity e (J m⁻² K⁻¹ s⁻½) | Inputs                                       |
| -------------------------------- | ---------------------------- | -------------------------------------------- |
| Ice at 150 K                     | 2,050                        | k ≈ 3.8 [R]                                  |
| Ordinary chondrite               | 2,200                        | k ≈ 2 [R]                                    |
| CM carbonaceous                  | 880                          | k 0.5–1.2, measured on CM2 meteorites [M]    |
| Iron meteorite (Campo del Cielo) | 9,400                        | k 15 W/m·K at 100 K to 27 W/m·K at 300 K [M] |

Fe-Ni therefore needs about 4× the flux of stone, and about 11× that of CM, to reach the same surface temperature in the same time [A].

**Why small lab tests look terrible.** Gibbings ablated olivine in vacuum with a 90 W CW laser at about 2 kW/cm². The spot sat at 4,300–4,750 K, where σT⁴ is about 2 kW/cm², so radiation took nearly all the input. Ablation efficiency was 0.02–0.15%, at 178–1,170 MJ/kg (Gibbings 2014) [M][A]. Efficient vaporisation of silicate needs intensities well above σT⁴ at the vaporisation temperature (≫1 kW/cm²). MW beams in cm-scale spots easily exceed this [A].

| Regime                       | What happens                                                                           | Typical absorbed intensity, dwell                                       | Specific energy                                                                                                                                                                                                                                       |
| ---------------------------- | -------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Heat soak                    | Surface stays under threshold; conduction and radiation win                            | Low _q_ or large, cold, conductive mass                                 | Unbounded (no removal)                                                                                                                                                                                                                                |
| **Thermal spallation**       | A thin heated layer, constrained by cold rock, fails along flaws and pops off as chips | Rock 0.5–15 kW/cm², ms–s dwell; flame jets 0.03–0.3 kW/cm² [P]          | **Shale 0.52 kJ/cm³** at 4.2 kW/cm² [M, seen only in a summary of US 7,416,258]; Berea sandstone 4.3–5.2 kJ/cm³ (0.5 s shots), 5.5 for a tunnel [M]; spall-only hole (3 kW, 2.5 cm beam, about 590 W/cm², 62 s, 7.6 cm deep) ≈ 5–14 kJ/cm³ [A from M] |
| Volatile-assisted spallation | Dehydration or ice-pocket gas adds tensile stress; chips blow out                      | About 150 W/cm² concentrated sunlight on CI simulant [M]                | 8 kW excavated about 19 cm² at 0.7 mm/s, so about 6 kJ/cm³ including dehydration at about 2.8 MJ/kg of volatile [A from M; Sercel 2016]                                                                                                               |
| Melt and spatter             | Melt pool, droplets thrown by recoil; a glassy glaze forms on rock                     | Rock above the window; metal ≥ 10⁵–10⁶ W/cm²                            | 2–3× spallation for pyroxene and serpentine [M]; industrial steel fusion cutting about 40 kJ/cm³ (about 5 MJ/kg, roughly 4× the melt enthalpy) [A from M]                                                                                             |
| Vaporisation and ablation    | Vapour jet at 0.5–1.5 km/s; momentum transfer                                          | Rock ≫ 10 kW/cm²; metal ≥ 10⁷–10⁸ W/cm² for gas-free remote cutting [P] | Over 40× spallation [M]; floors 2.75 (ice), 67 (Fe-Ni), about 45–50 (silicate) kJ/cm³ [A]                                                                                                                                                             |

Rotary drilling uses about 1 kJ/cm³, which is the benchmark spallation beats (Laser Focus World, after Gahan et al. 2001) [M].

**Regime depends on intensity and dwell.** The Argonne and GTI programme (Xu, Reed, Gahan, Parker, Batarseh, Graves) found the minimum specific energy in the spalling zone, just before mineral melt. Once absorbed energy outpaces heat diffusion, melt forms and specific energy rises sharply. Pulsed beams beat CW, because the gaps between pulses prevent melting [M]. Long dwell is waste: GTI's 8 s CW fibre shots averaged about 19 kJ/cm³ in sandstone, and overlapping exposures cost 9–13 kJ/cm³. Limestone, which dissociates instead of spalling, cost 30–45 kJ/cm³ [M].

**Mineralogy decides whether rock spalls at all.** Pyroxene spalled at 1.5–6 kW/cm² and serpentine at 13.7 kW/cm². Olivine did not spall at 1.5 kW/cm² and melted at higher intensities (Anthony et al. 2021) [M]. Olivine-rich chondrite matrix may glaze rather than spall [J].

**Ice.** With 500 W, 1,070 nm pulses, slot depth grew by about 3.33 mm per millisecond of pulse, roughly the energy to melt the slot (0.2–0.4 kJ/cm³) [M][A]. Shorter pulses cut better. CW exposure clouded the ice, formed bubbles and penetrated the whole 5 cm sample (Mah, Kurbatov & Talghader 2024) [M]. CO₂ drilling speed rises roughly in proportion to intensity (Sakurai et al. 2016) [M]. Free sublimation at 273 K carries away only about 195 W/cm² (the Hertz–Knudsen limit) [A]. Above that, the surface overheats in vacuum and boils explosively, throwing droplets and grains for less energy than full sublimation [A][J].

**Fe-Ni.** Warm metal is ductile, so it doesn't spall. With no assist gas in vacuum, vapour recoil has to clear the kerf:

- Remote fusion cutting does this in a single pass through sheet over 1 mm thick [P].
- Remote ablation cutting needs about 10⁸ W/cm² and removes only 0.05–0.5 mm per pass [P].
- Even with gas assist, a 6 kW laser cuts 60 mm steel at 35 mm/min but 100 mm at only 5 mm/min [M].

**Most efficient route per material:**

- **Ice:** thermal-shock cracking plus vapour-driven spall (score and snap).
- **Stony matrix and PGM ore:** spallation in the window, with the metal veins melt-cut.
- **Carbonaceous:** volatile-assisted spallation at low intensity, or no laser at all for loose rubble.
- **Fe-Ni:** melt-and-eject kerfs at about 5 MJ/kg of kerf, never vaporisation [A][J].

## 2. Absorption by wavelength

Ice values are from the Warren & Brandt (2008) table, using α = 4πk/λ [A].

| Material                    | 1.07 µm (Yb fibre)                                                                                                          | 1.5–2.0 µm (Er/Tm fibre)                     | 2.7–3.0 µm (HF, Er)                         | 9.3–10.6 µm (CO₂)                                                                                     |
| --------------------------- | --------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------- | ------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| Clear ice                   | Depth **4.7 cm**, reflects about 2%; volumetric heating, internal clouding and cracking [A][M]                              | 0.27 mm at 1.54 µm, **0.1 mm** at 2.0 µm [A] | **0.4–60 µm** (about 1 µm at 2.94) [A]      | 19 µm at 9.3, 6 µm at 10.6 [A]                                                                        |
| Frost, porous ice           | Diffuse reflectance about 50–80%: most light scatters back [R][A]                                                           | Mostly absorbed [R]                          | Black [R]                                   | Black [R]                                                                                             |
| Fe-Ni                       | A ≈ 0.3–0.4 cold [R]; rises with temperature (Volpp 2023 [M]); 0.6–0.9 effective in a kerf through multiple reflections [R] | About 0.2–0.3 [R]                            | About 0.1 [R]                               | **A ≈ 0.03–0.05** cold, about 0.1–0.15 hot [R]; metals absorb less at 10.6 than 1.06 µm [M]           |
| Dark stony and carbonaceous | 0.85–0.97 (albedo 0.03–0.15) [A]                                                                                            | Same                                         | Same; hydrated minerals add a 3 µm band [R] | High, but silicate reststrahlen bands near 9–11 µm reflect 10–20% [R]                                 |
| NH₃-bearing ice             | Weak, like water ice                                                                                                        | NH₃ bands near 2.0 and 2.25 µm [R]           | Strong N–H stretch [R]                      | NH₃ ν2 umbrella at about 9.0 µm (1,110 cm⁻¹) [P], near CO₂ 9.3 µm lines; at 1–5% NH₃, water dominates |

**What this means for "laser heads"**:

- **Yb fibre (1.07 µm), the all-rounder for stone and metal.** It runs at about 40–50% wall-plug efficiency [R] and is the only type scaled to 100 kW–MW. In 2004, GTI measured 16–20%, against 5–10% for CO₂ [M]. On ice it works in a volumetric **shatter mode**, which breaks blocks but cuts poor kerfs and floods the tug with scattered light.
- **Thulium (about 2 µm), the ice kerf head.** Ice absorbs it within 0.1 mm, and it is safer for eyes. The record is only about 1.9 kW (Fraunhofer IOF 2024) [M], so MW-class is fiction.
- **HF chemical (2.7–2.9 µm), maximum push on ice.** It drives explosive surface ablation. MW chemical lasers have existed: MIRACL [M], although it was DF at about 3.6–4.0 µm [R], where ice still absorbs within 30–45 µm [A]. It burns reagent, but its waste heat leaves with the exhaust [R].
- **CO₂ (10.6 µm), a poor choice.** It barely couples to metal, its plume absorption is about 100× worse than at 1 µm (∝ λ²) [P], and its low efficiency makes it a heat hog.
- **Pulsed modifier.** Pulses improve spallation and ice cutting [M] and roughly double the push on metal [P]. Nanosecond pulses also allow LIBS assay.

## 3. Optimal standoff per material

### What sets the minimum

| Effect                     | Scaling                                                                               | Numbers                                                                                                                                                                                                                                                                                                 |
| -------------------------- | ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Optics deposition          | ∝ cos^n(θ)/L²; Gibbings found the plume more forward-focused than hemispherical [M]   | 64× worse at 10 m than at 80 m; 16× at 20 m [A]. Deposits were loosely bound, the beam self-cleaned its own path, and the model **overestimated** contamination [M]. Frost (ice), metal film (Fe-Ni, the worst: absorbing and bonded) [J], grit and glass (stone), sticky soot and salts (carbonaceous) |
| Ejecta hazard              | Flux ∝ 1/L²; time of flight L/v                                                       | Vapour 0.5–1.5 km/s (olivine plume 1.51 km/s at 4,300–4,750 K [M]; H₂O about 480–600 m/s [A]). Melt spatter several to tens of m/s [P]. Spall chips about 1–10 m/s [A]. Steam-pocket bursts up to 10–95 m/s at 0.1–10 MPa [A]. At 20 m, chips arrive in 2–20 s and spatter in 0.5–5 s                   |
| Scattered 1 µm light (ice) | 0.6·P/(πL²) for Lambertian frost                                                      | 1 MW: **480 W/m² at 20 m**, 30 W/m² at 80 m (sunlight at 2.7 AU is 187 W/m²) [A]. 1.07 µm is a retinal hazard for EVA crew and cameras [R]                                                                                                                                                              |
| Metal back-reflection      | Diffuse return R·Ω/π; specular glint only within the aperture's half-angle (0.15 m/L) | 1 MW diffuse return: 135 W at 10 m, 2 W at 80 m. Glint tolerance 0.86° at 10 m, 0.11° at 80 m [A]. **Keep a few degrees off the surface normal on metal**                                                                                                                                               |
| Thermal IR from the spot   | σT⁴·A/(πL²)                                                                           | A 3,000 K, 1 cm² spot gives 0.4 W/m² at 20 m [A]. **Negligible**                                                                                                                                                                                                                                        |
| Plume pressure on the tug  | Intercepted fraction (n+2)·A_tug/(2πL²)                                               | 25 m² of tug at 20 m intercepts 3–10% of the plume thrust: about 2–6 N at 1 MW [A]. **Negligible** against 2 kN RCS jets                                                                                                                                                                                |

### What sets the maximum

- **Diffraction and depth of focus don't limit a tug at 100 m.** The spot is d = 4M²λL/(πD). With a 30 cm optic at 1.07 µm it is 0.54 / 1.8 / 7.3 mm at 80 m for M² = 1.5 / 5 / 20, and 6.8 / 23 / 91 mm at 1 km [A]. Depth of focus, z_R = πd²/(4M²λ), depends on spot size, not range: a 1 cm kerf at M² = 20 stays in focus over ±3.7 m [A].
- **Intensity, for metal only.** Kerf clearing needs about 10⁶ W/cm² incident [P]. The maximum range, adding a pointing-jitter blur of 2σL to the diffraction spot, is [A]:

  | Beam   | M² = 5, 20 µrad jitter | M² = 5, 100 µrad | M² = 20, 20 µrad |
  | ------ | ---------------------- | ---------------- | ---------------- |
  | 150 kW | 70 m                   | 20 m             | 33 m             |
  | 1 MW   | 180 m                  | 51 m             | 86 m             |

  Past this range the melt is not expelled, so dross refreezes in the kerf and the rate falls off a cliff.

- **Spallation wants big spots.** The 1–6 kW/cm² window means a 6–11 cm spot at 150 kW and 15–30 cm at 1 MW: a defocused beam at any range, so optics never limit stone [A].
- **Plume and debris absorption.** In vacuum the plume's absorption is concentrated near the spot and barely changes with range [A]. The debris halo matters more. 10 kg of 100 µm grains in a 20 m cloud has an optical depth of about 0.04, and a tonne would make it opaque [A]. It clears in tens of seconds.
- **Spin.** Station-keeping in a rock's rotating frame takes ω²(R+L). For a 90 s spin at 60 m from the centre that is 0.29 m/s², more than a real tug's RCS (0.08–0.18 m/s²) [A]. Far from a fast spinner, the cutter has to work from a fixed position and take one pass per rotation, like a lathe.
- **Capture.** The beam pushes freed pieces _away_ from the tug (§4), so a longer standoff means a longer chase [J].

### Effective rate against range (1 MW; shapes, not fits)

```
rate
 ^   Fe-Ni         ____                    hazard ramp (spatter, metal film, glints)
 |               /     \___                plateau 20-60 m
 |              /          \               cliff at ~50-180 m (intensity < 1 MW/cm2)
 |   Ice          __________________       hazard ramp to ~30 m (frost, 1 um glare)
 |               /                  ``--.. long plateau, slow capture-limited fall
 |   Stone/PGM    _______________          ramp to ~25 m (chips), flat to ~80 m+
 |               /               ``--..    (defocused spall spot; capture limits)
 |   Carbonaceous     _____________        ramp to ~50 m (dust, gas, bursts; cloud
 |                   /             ``--    self-shielding forces pauses)
 +----+------+------+------+------+------> range (m)
      10     20     40     80    150
```

Each curve is removal rate × uptime, where uptime excludes time spent cleaning optics, dodging debris or waiting for the cloud to clear. At 150 kW the metal cliff moves in to about 20–70 m. The other curves barely change, because their spot size is set by defocus.

**Proposed bands [J]:**

- Fe-Ni: 20–60 m (about 20–45 m at 150 kW)
- PGM ore: 25–70 m
- Water ice: 35–90 m
- Carbonaceous and ammonia ice: 50–100 m

**These fit the game's 80 m.** Keep a hard cap of 80–100 m as the beam director's range, put a sweet spot for each material inside it, and add a 15–20 m "too close" zone where uptime collapses. That matches ARRM's 20 m no-plume radius (flight note).

## 4. Forces

**Momentum coupling** (C_m, N/MW = µN/W). A useful bound is C_m ≤ v_exhaust / Q*, the exhaust speed over the energy per kilogram removed [A].

| Material and regime                 | C_m (N/MW of beam)          | Basis                                                                                                                                                                                                                        |
| ----------------------------------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ice, 2–3 µm sublimation and boiling | **50–120**                  | Bound 480 m/s ÷ 3.0 MJ/kg = 150 per absorbed MW [A]; no vacuum measurement found                                                                                                                                             |
| Ice, 1 µm shatter mode              | 5–20                        | Slow fragments, little gas [A][J]                                                                                                                                                                                            |
| Fe-Ni, CW melt cutting              | **5–30** (central about 15) | Phipps' CW calculation: 15 N/MW on Al at 10 MW/m²; "thermal coupling and splashing are terrible for metal targets"; ablation efficiency about 3% [P]. Melt plus 10% vapour gives about 50 per absorbed MW × A ≈ 0.35–0.6 [A] |
| Fe-Ni, pulsed head                  | 20–50                       | 10 µs pulses give 20–50 on many materials; 80 ps on Al gives 30 [M/P, Phipps]                                                                                                                                                |
| Stone, spallation                   | **2–10**                    | 1–10 m/s chips ÷ about 0.4–1.5 MJ/kg [A]                                                                                                                                                                                     |
| Stone, vaporisation                 | **20–80**                   | Measured 0.6–4 at 2 kW/cm² (radiation-limited; Gibbings [M]) and 45 per absorbed W at up to 6 kW/cm² in poor vacuum (Brashears et al. 2015 [M]); models give 100–500, design value 60–80 [P]                                 |
| Carbonaceous                        | 20–100                      | Gas-driven spall; pulsed C_m on CM/CR/CI simulants "several times" aluminium's, but with low specific impulse from slow, large particles (Sloane & Sedwick 2020 [M]) [J]                                                     |

Phipps notes that vacuum C_m data for CW beams barely exist [P]. Treat everything above about 5 N/MW as uncertain by a factor of 2. **The cheapest regime pushes least.** Spallation removes the most mass per joule but throws it slowly. Vaporisation wastes energy but works like a rocket.

**Forces on the tug** are negligible. Photon recoil (P/c) is 0.5 mN at 150 kW and 3.3 mN at 1 MW. Plume impingement is 3–10% of the plume's thrust at 20 m and under 1% beyond 40 m [A]. The real hazard is impacts: spatter and steam-burst fragments at tens of m/s.

**Push and spin on the rock.** Thrust F, aimed with a lever arm of R/2, on a solid sphere [A]:

| Rock               | Mass: real / game | Δv per minute at 60 N: real / game | Spin added per minute (rad/s): real / game | Time to add 0.01 rad/s (a 10 min period): real / game |
| ------------------ | ----------------- | ---------------------------------- | ------------------------------------------ | ----------------------------------------------------- |
| 14 m PGM (r = 7 m) | 6,500 t / 10 t    | 0.06 / **35 cm/s**                 | 1×10⁻⁴ / **0.06**                          | 1.7 h / **10 s**                                      |
| 20 m Fe-Ni         | 33,000 t / 16 t   | 0.01 / 22 cm/s                     | 1×10⁻⁵ / 0.03                              | 12 h / 21 s                                           |
| 48 m Fe-Ni         | 457,000 t / 221 t | ≈0 / 1.6 cm/s                      | 4×10⁻⁷ / 8×10⁻⁴                            | 17 days / 12 min                                      |
| 64 m ice (solid)   | 126,000 t / 393 t | ≈0 / 0.9 cm/s                      | 1×10⁻⁶ / 4×10⁻⁴                            | 6 days / 28 min                                       |

Divide by about 7 for 150 kW. At real masses the laser never visibly moves a rock. At game masses it shoves small rocks, and doubles the fastest game spin (0.07 rad/s) within a minute. Either give rocks a separate **dynamic mass** (real, or at least about 50× the workable tonnage) or treat this as deliberate exaggeration.

**Freed chunks are what really move.** At 60 N, a 1 t chunk gains 3.6 m/s per minute and a 60 t chunk 6 cm/s [A]. Ablation thrust always points away from the laser, so the cutter pushes what it frees away from the tug.

**Fragment speeds against escape speed.** Escape speed is about 1–5 cm/s for the real rocks and under 0.1 cm/s at game masses [A].

| Source                                      | Speed             | Basis                            |
| ------------------------------------------- | ----------------- | -------------------------------- |
| Thermal-stress fragments                    | 0.3–3 m/s         | Strain-energy bound, σ/√(Eρ) [A] |
| Spall chips                                 | 1–10 m/s          | [A][P]                           |
| Melt spatter                                | Several–tens m/s  | [P]                              |
| Steam bursts                                | Tens of m/s       | [A]                              |
| Pieces released by a cut on a spinning rock | ωr ≈ 0.02–1.4 m/s | [A]                              |

**Everything escapes**, and slow material builds an expanding debris halo.

**What the pilot counters, and on what timescale:**

- Real rock masses: nothing from the beam itself. The pilot's work is spin matching, station-keeping against ω²(R+L), and catching chunks that drift off at mm/s²–cm/s² within 10–60 s.
- Game masses: also rock drift and spin-up within tens of seconds.

## 5. Fracture

- **Thermal shock.** A heated layer cracks when the temperature difference exceeds ΔT_c = σ_t(1−ν)/(Eα) [P, standard]:
  - **Ice:** about 4–6 K, from σ_t about 1.5 MPa, E 9.3 GPa and α about 2–3×10⁻⁵ /K [R][A]. K_IC is about 0.1 MPa√m, rising to 0.14 at 100 K [P]. Cold debris ice is the easiest material to crack by far; the work is in making the cracks run where you want.
  - **CM:** about 15 K, but with low conductivity and volatiles [A].
  - **Ordinary chondrite:** about 25 K for tensile cracking, using Chelyabinsk's σ_t of 8.2 MPa against a compressive 372 MPa [M][A]. Practical spallation needs a surface at 400–800 °C, the value measured in sandstone [M].
  - **Fe-Ni:** about 120 K on paper, but warm metal yields instead of cracking.
- **Pre-existing cracks control it.** Spall theory uses a Weibull distribution of flaws (Rauenzahn & Tester; Wilkinson & Tester 1993) [P]. Internal cracks make the same chondrite conduct heat differently across different faces (Opeil et al. 2020) [M]. More flaws give lower thresholds and bigger, less predictable pieces.
- **Monolith against rubble.** The game's 14–64 m rocks are monoliths with MPa tensile strength. Spin stress at game spins is only ρω²R²/2 ≈ 0.07–3 kPa [A], but rubble-pile cohesion is about 25–100 Pa [R]. A rubble pile or deeply cracked rock that is cut free at a 90 s spin falls apart, and each piece leaves at its tangential speed.
- **Volatile pockets.** Driving out volatiles absorbs about 2.8 MJ/kg of volatile [P], but trapped gas breaks rock apart. A lizardite block fractured explosively with a jet of gas, and a CI simulant spalled completely within 60 s, then glazed once its volatiles were gone (Sercel 2016) [M]. Ammonia-water ice starts melting at its eutectic of about 176 K [R], so it turns to slush and boils early.
- **Metal** melts rather than spalls. One possibility is unverified for meteorite metal: body-centred cubic iron becomes brittle when cold. Vacuum-melted iron turns brittle somewhere between −122 and −48 °C, depending on loading rate [M], so Fe-Ni at 150 K might crack under thermal stress [J]. High-nickel metal stays tougher [M].

**Defensible game variables:**

| Variable               | Physical meaning                                                                                                                                                                                                        | Values                                                                                                                                                                                      |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Fracture threshold** | Surface ΔT a mechanism needs: about 5 K (ice crack), about 400–800 K (rock spall), about 1,600 K (Fe-Ni melt). Charging is ΔT(t) = 2q√t/(√π·e). Over-charge past melt glazes rock, which seals cracks and wastes energy | At 1 kW/cm² absorbed, rock reaches 400 K in 6 ms, CM in 1 ms and Fe-Ni in 0.11 s. Fe-Ni reaches melt in 1.8 s at 1 kW/cm², or 18 ms at 10 kW/cm² [A]                                        |
| **Resistance**         | Effusivity ÷ absorptance at the head's wavelength, plus toughness                                                                                                                                                       | e/A: CM about 900; ice (2 µm) about 2,200; chondrite about 2,500; Fe-Ni about 27,000 at 1 µm and about 240,000 at 10.6 µm [A]. K_IC: ice 0.1, rock about 1, steel-like metal ≥ 50 MPa√m [R] |
| **Instability**        | Stored energy that throws pieces: volatile content (steam pressure), flaw density (Weibull), spin (ωr, and ρω²R² against cohesion)                                                                                      | Carbonaceous and ammonia ice high; fresh ice medium (flaws); stony medium; Fe-Ni low                                                                                                        |

## 6. Heat back on the tug

Absorbed heat from the rock is negligible (§3). What comes back is waste heat from the laser, plus scattered beam light from ice.

| Beam   | Efficiency (head)     | Waste heat | Ice sublimated | Radiator, 300 K | Radiator, 450 K |
| ------ | --------------------- | ---------- | -------------- | --------------- | --------------- |
| 150 kW | 45% (Yb fibre)        | 183 kW     | 230 kg/h       | 230 m²          | 45 m²           |
| 150 kW | 15% (CO₂ or Tm class) | 850 kW     | 1.1 t/h        | 1,050 m²        | 210 m²          |
| 1 MW   | 45%                   | 1.22 MW    | 1.5 t/h        | 1,500 m²        | 300 m²          |
| 1 MW   | 30%                   | 2.3 MW     | 3.0 t/h        | 2,900 m²        | 570 m²          |

Efficiencies are [R]. Ice sublimated assumes 2.84 MJ/kg; radiators are two-sided with ε = 0.88. All results [A].

- **Heat costs ice.** Freeing a 60 t Fe-Ni block (about 1.5 t of kerf at about 5 MJ/kg) takes about 2 h at 1 MW and sublimates about 3 t of ice for cooling. An ice block costs about 1 t [A].
- **Duty cycle.** A 2 t water heat sink warmed by 60 K stores 0.5 GJ: 46 min at 150 kW, 7 min at 1 MW [A]. The 25 m² fixed radiators cover only the 20 kW baseline load.
- **Optics.** A film absorbing 0.1% on the output window takes 1 kW at 1 MW, so dirty optics overheat before they block the beam [A]. This is the Clean Optics failure path. 1 µm glare off frost (§3) loads radiators and sensors too.

## From physics to mechanics

| Material                        | Optimal band (in-game)            | Best head                                                                    | Push (N per MW)                 | Dominant regime                                                 | Fracture behaviour                                                            | Hazards                                                                                               |
| ------------------------------- | --------------------------------- | ---------------------------------------------------------------------------- | ------------------------------- | --------------------------------------------------------------- | ----------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| **Water ice** (fresh, cold)     | 35–90 m                           | 2 µm (kerfs) or 2.8 µm (push); 1 µm as "shatter mode"                        | 50–120 (2–3 µm); 5–20 (1 µm)    | Thermal-shock cracking plus vapour-driven spall                 | Cracks at a few K; big blocks split along flaws; low instability unless dirty | Frost on optics, 1 µm glare and eye hazard, a gas cloud                                               |
| **Nickel-iron**                 | 20–60 m (to about 45 m at 150 kW) | 1 µm fibre, tight focus, M² ≤ 5; pulsed option                               | 5–30 CW, 20–50 pulsed           | Melt-and-eject kerf (≥ 10⁶ W/cm²)                               | Doesn't spall; cut, don't crack (cold brittleness speculative)                | Molten spatter, metal film on optics (worst), specular glints, an intensity cliff at range            |
| **PGM ore** (dark stony-iron)   | 25–70 m                           | 1 µm: wide defocus on the matrix, tight focus on veins                       | 2–10 spalling, 20–60 vaporising | Matrix spallation (olivine-rich parts glaze); vein melt-cutting | Spalls in a window; over-charging glazes                                      | Chips at 1–10 m/s, grit and glass on optics, a dust halo                                              |
| **Carbonaceous** (CI/CM blocks) | 50–100 m                          | Any; low intensity (about 100s of W/cm²); loose rubble needs no laser at all | 20–100 (very uncertain)         | Volatile-assisted spallation                                    | Explosive pops, crumbles; high instability                                    | Sticky dark dust and salts on optics and radiators, self-shielding cloud, steam bursts at tens of m/s |
| **Ammonia ice**                 | 50–100 m                          | 2–3 µm (9 µm CO₂ isn't selective at a few % NH₃)                             | 50–150                          | Slush (176 K eutectic) and boiling                              | Weak and gassy; high instability                                              | NH₃ frost (toxic once aboard), violent outgassing                                                     |

**Levers a cutter operator controls:**

- **Power** sets intensity, and so the regime, plus heat. Above the regime window it only adds melt (rock) or spatter (metal).
- **Focus (spot size)** is the main regime selector at fixed power: tight for metal kerfs, wide for spallation.
- **Wavelength head** sets absorptance, absorption depth and efficiency (heat).
- **Pulsed or CW:** pulses limit conduction and melt, improve ice cuts, push metal harder and enable LIBS.
- **Dwell (charge):** surface ΔT ∝ q√t. Too short just soaks heat; in the window the surface spalls or cracks; too long glazes or melts. **This is the physical charge window.**
- **Standoff** trades hazard and fouling (∝ 1/L²) against intensity (metal), capture distance and co-rotation cost.
- **Aim against the centre of mass:** aimed through the centre of mass the beam pushes; off-centre it also spins (torque F·d).
- **Incidence angle:** glancing angles avoid metal glints and steer the plume off the tug.
- **Duty and pauses** let the debris halo clear and the heat sink and window cool.

**Confidence and compression.** Solid: ice optics, metal reflectivity trends, the ordering of spallation, melt and vaporisation, thermal-shock arithmetic and heat loads. Uncertain: CW momentum coupling at MW scale in vacuum, coupling for ice, anything carbonaceous, spall windows for real meteorites, and cold Fe-Ni brittleness. Gameplay has to compress or exaggerate four things:

- mining time, by about 100–300×;
- push on game-mass rocks, which is 300–2,000× too strong without a dynamic mass;
- spall windows, which are fuzzy and depend on mineralogy (use one window per rock type, with per-rock noise for flaw density);
- MW-class 2–3 µm heads, which are fiction.

## Open questions

- No vacuum CW momentum-coupling data exist at kW–MW (Phipps). Gibbings (0.6–4 N/MW) and Brashears (about 45 N/MW absorbed) differ by 10×.
- Laser spallation thresholds for real chondrite and mesosiderite samples, and whether olivine-rich matrix spalls at all.
- Does 150 K kamacite crack under laser thermal shock?
- Laser ablation of ice and ammonia ice in vacuum: coupling, droplet speeds, frost deposition rates.
- Optical depth of the spallation debris halo, and how fast it clears around a spinning rock.
- Wall-plug efficiency of MW-class 2 µm and 3 µm sources (Tm values here are recalled).
- No laser data on frozen ground or permafrost turned up in this pass.

## Sources

Laser rock drilling and spallation

- [Laser Focus World, "Drilling rock" (summarises Gahan et al. 2001, SPE 71466; O'Brien et al. 1999; Xu & Reed 2002)](https://www.laserfocusworld.com/industrial-laser-solutions/article/14215360/drilling-rock) · [NETL project summary, laser drilling specific energies](https://netl.doe.gov/node/3671) · [US 7,416,258, "Methods of using a laser to spall and drill holes in rocks" (scanned; read only as a summary)](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/7416258)
- [Xu, Reed et al. 2003, "Specific energy for pulsed laser rock drilling", J. Laser Appl. 15:25 (OSTI 949511)](https://www.osti.gov/biblio/949511) · [GTI/Argonne feasibility report (OSTI 924031)](https://www.osti.gov/biblio/924031)
- [Gahan & Batarseh 2006, GTI "Laser Drilling" annual report, 5.34 kW fibre laser (OSTI 894903)](https://www.osti.gov/servlets/purl/894903)
- [Anthony et al. 2021, "Laser-induced spallation of minerals common on asteroids", Acta Astronautica 182:325](https://doi.org/10.1016/j.actaastro.2021.02.018) · [Anthony et al., EPSC2020-860](https://meetingorganizer.copernicus.org/EPSC2020/EPSC2020-860.html)
- [Wilkinson & Tester 1993, flame-jet and laser spallation surface temperatures](https://link.springer.com/doi/10.1007/BF01019868) · [Walsh, Lomov & Roberts 2012, grain-scale thermal spallation (SGW)](https://gdr.openei.org/files/175/WalshLomovRoberts_SGW_2012.pdf)
- [Sercel 2016, NIAC Phase I final report, optical mining](https://www.nasa.gov/sites/default/files/atoms/files/niac_sercel_phase_i_final_report_tagged.pdf) · [Dreyer et al. 2016, Optical Mining Subscale Testing](https://scholarsmine.mst.edu/geosci_geo_peteng_facwork/609)

Ablation, momentum coupling and plumes

- [Gibbings 2014, PhD thesis, Laser ablation for deflection, exploration and exploitation of NEAs (Glasgow)](https://theses.gla.ac.uk/5219/1/2014GibbingsPhD.pdf) · [Gibbings et al. 2013, Acta Astronautica 90:85](https://strathprints.strath.ac.uk/id/eprint/43207) · [Vasile et al. 2014, improved ablation model](https://strathprints.strath.ac.uk/id/eprint/48471)
- [Brashears, Lubin et al. 2015, Directed energy deflection laboratory measurements](https://www.deepspace.ucsb.edu/wp-content/uploads/2013/09/Brashears_etal_PDC2015_DirectedEnergyDeflectionLaboratoryMeasurements_v22.pdf)
- [Phipps, laser ablation propulsion with CW and FEL beams (UCLA workshop talk)](https://conferences.pa.ucla.edu/high-efficiency-free-electron-lasers/talks/phipps.pdf)
- [Sloane & Sedwick 2020, J. Propul. Power 36:551](https://doi.org/10.2514/1.B37566) · [Sloane 2019 thesis abstract](https://drum.lib.umd.edu/handle/1903/21920)
- [Inverse-bremsstrahlung λ² scaling, CO₂ against YAG (LIA, secondary)](https://lia.org/node/12094)
- [Spatter and plume speeds in laser powder-bed fusion (2019 high-speed imaging study)](https://pmc.ncbi.nlm.nih.gov/articles/pmid/30700736)

Ice and wavelength

- [Warren & Brandt 2008, ice optical constants (data table)](https://atmos.uw.edu/ice_optical_constants/)
- [Mah, Kurbatov & Talghader 2024, cutting ice with a Yb fibre laser, Cold Reg. Sci. Tech. 228:104335](https://par.nsf.gov/servlets/purl/10554583)
- [Sakurai et al. 2016, melting ice with a CO₂ laser for ice drilling](https://icedrill.org/library/studies-melting-ice-using-co2-laser-ice-drilling)
- [Hudson et al. 2022, NH₃ ice IR optical constants](https://ael.gsfc.nasa.gov/691/cosmicice/reprints/Hudson-2022-2895.pdf) · [Spitzer c2d NH₃ ice band positions](https://lassie.u-cergy.fr/Documents/apj10-c2d-nh3.pdf)
- [Physics Today, "Ice fracturing" (K_IC)](https://physicstoday.aip.org/features/ice-fracturing)

Metals

- [Volpp 2023, laser absorption of high-temperature metal surfaces, Heliyon](https://pmc.ncbi.nlm.nih.gov/articles/PMC10597851) · [Sainte-Catherine et al. 1991, dynamic absorptivity at 10.6 and 1.06 µm](https://typeset.io/pdf/study-of-dynamic-absorptivity-at-10-6-um-co2-and-1-06-um-nd-347ona2u17.pdf)
- [High-power fibre laser cutting of 60–100 mm steel for decommissioning (Nucl. Eng. Technol. 2017)](https://doaj.org/article/34f7a083264e4f9a89d202ec2c628bad)
- [Remote laser cutting without assist gas (Mater. Sci. Forum 854)](https://www.scientific.net/MSF.854.237.pdf) · [Remote fusion cutting with solid-state lasers (TU Dresden)](<https://fis.tu-dresden.de/portal/en/publications/laser-remotefusion-cutting-with-solidstate-lasers(078077f4-c200-4858-a4ed-35f8e1c30fa6).html>)
- [Ductile–brittle transition of vacuum-melted iron (Tetsu-to-Hagané)](https://www.jstage.jst.go.jp/article/tetsutohagane1955/60/14/60_14_2145/_article) · [Micro-tensile tests on Canyon Diablo kamacite and taenite](https://link.springer.com/article/10.1038/s41598-021-83792-y)
- [Fraunhofer IOF 2024, 1.91 kW thulium fibre laser](https://idw-online.de/en/news850484)

Meteorite properties

- [Opeil et al. 2010, thermal conductivity of meteorites, Icarus](https://stars.library.ucf.edu/facultybib2010/611) · [Opeil et al. 2020, CM chondrite thermal properties, MAPS](https://www.bc.edu/content/dam/bc1/sites/opeil/pdf/65%20Opeil%20MAPS%202020.pdf) · [Noyes et al. 2022, low-temperature properties of iron meteorites](https://cosmochemistry-papers.com/2022/07/29/low-temperature-thermal-properties-of-iron-meteorites/)
- [Pohl & Britt 2020, strengths of meteorites, MAPS](https://cosmochemistry-papers.com/2020/05/11/strengths-of-meteorites-an-overview-and-analysis-of-available-data/) · [Chelyabinsk LL5 under compression and tension](https://karmaka.de/?p=26607)

Recalled, not re-verified this session: Fe and Ni absorptance values (Steen, _Laser Material Processing_); snow near-IR albedo (Wiscombe & Warren 1980); ice tensile strength and thermal expansion (Petrovic 2003); rubble-pile cohesion (Scheeres et al. 2010; Rozitis et al. 2014); the NH₃–H₂O eutectic; laser wall-plug efficiencies; MIRACL's DF wavelength.
