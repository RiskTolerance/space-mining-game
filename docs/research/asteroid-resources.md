# Asteroid resources and mining

Research note for Space Sim, written 2026-11-19. It covers what asteroids are made of, what a colony or expedition ship could realistically get from a belt, how that material is extracted, whether a mining laser is credible, and what the game has to bend to stay fun. It is based on the design in `README.md`, `server/src/game/world.rs`, `server/src/game/field.rs` and `client/src/game/resources.ts` as of this date. No code was changed.

Confidence tags used throughout:

- **[M]** measured (lab assay of meteorites or returned samples, spacecraft data)
- **[P]** published estimate or model
- **[A]** my own arithmetic from the cited inputs (working shown)
- **[J]** my judgement (for example TRL ratings)

The web-search budget ran out partway through. A few figures (comet ice ratios, terrestrial ore grades, carbonyl conditions) come from standard references cited from memory, and they are marked [P] with the reference named. Check them before quoting them anywhere other than the game.

## TL;DR

- **Water is the real prize, and it is plentiful.** CI-type carbonaceous material holds about 17 wt% water-equivalent hydrogen, CM about 10% and CR about 4% [A from Lodders 2021 H contents]. Ryugu's returned sample measured 6.8 wt% water [M]. Ice-rich bodies (Themis family, main-belt comets, Ceres) carry far more.
- **Nickel-iron is the easiest metal anywhere.** Iron meteorites are about 91% Fe, 5–26% Ni and about 0.5% Co, as native metal that needs no smelting [M]. Cobalt in asteroid metal is richer than in most terrestrial cobalt ore.
- **Platinum is real but dilute.** Measured Pt in iron meteorites is about 5–9 ppm in group IIIE, with 13–22 ppm total PGMs [M]. It runs "up to ~50 µg/g" in the richest irons [P], and is estimated at 50–220 ppm precious metals in the sparse metal of LL chondrites [P]. That is roughly 1–10× terrestrial PGM ore (2.5–10 g/t), but **one kilogram of Pt still needs 20–200 t of metal** [A].
- **The game's 240 t platinum quota is about 1.4 years of total world mine supply** (2025: about 173 t) [A from WPIC]. At 10 ppm it would mean refining a solid iron asteroid about 180 m across [A].
- **Nitrogen is the real bottleneck.** It runs about 0.1–0.25 wt% in the best carbonaceous material and tens of ppm in stony and iron types [M]. Ammonia-bearing ices and salts (Bennu, Ceres, comets) are the realistic sources.
- **Effectively unavailable in belts:** rare earths (~2.6 ppm in CI, about 60× below Earth's crust), uranium and thorium (8 and 30 ppb), lithium (1.5 ppm) and helium-3 [M/P]. These have to be imported or designed around.
- **A laser that vaporises rock cannot fill a hold at game speed.** Sublimating ice takes about 3.0 MJ/kg and vaporising Fe-Ni about 8.5 MJ/kg [A]. A 1 MW beam would fill 60 t in about 2 days (ice) or 6 days (Fe-Ni). The game's 5–8 t/s implies **21–42 GW** [A].
- **A laser that cuts chunks loose is credible.** Cutting a 60 t Fe-Ni block (2 m cube) with a 1 cm kerf takes about 0.5–3.6 h at 1 MW [A]. Diffraction is not a problem at 80 m. Power (MWe) and waste heat (~800 m² of radiator) are the real constraints for a 16 m tug.
- **Volume matters for ice and regolith, not metal.** 60 t is 65 m³ of solid ice, ~120 m³ of porous ice, ~50 m³ of loose regolith and 7.6 m³ of Fe-Ni [A].
- **Nobody has mined an asteroid yet.** The best real results are grams of returned sample (Ryugu 5.4 g, Bennu 121.6 g). Planetary Resources and DSI folded in 2018–19, and AstroForge lost Odin in 2025. Valuations like "Psyche is worth $10 quintillion" are hype.

## 1. What asteroids are made of

### Composition by type

Spectral type is linked to meteorite class with varying confidence: Itokawa was confirmed as LL chondrite by Hayabusa, Ryugu and Bennu as CI-like by sample return, and Vesta as the source of the HED meteorites by Dawn. The numbers below are group means from Lodders (2021, Table 1) unless noted [M].

| Asteroid type (where)                                                                   | Meteorite analogue                  | Water / volatiles                                                                                                                                                                                                              | Metal                                                                            | Notable elements                                                                                                                                                                             |
| --------------------------------------------------------------------------------------- | ----------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **C-complex** (dominant in the outer belt and by mass; DeMeo & Carry 2014)              | **CI** (Ryugu, Bennu-like)          | H 1.86 wt% ≈ 16.7% H₂O-eq [A]; Ryugu 6.84 ± 0.34 wt% H₂O measured [M]                                                                                                                                                          | Almost none as metal; Fe 18.6% as magnetite, sulfide, silicate                   | C 4.1%, N 0.25%, S 5.4%, P 978 ppm, K 539 ppm, Na 5,100 ppm, PGM 3.2 ppm                                                                                                                     |
|                                                                                         | **CM**                              | H 1.15% ≈ 10% H₂O-eq [A]                                                                                                                                                                                                       | Little                                                                           | C 2.3%, N 0.11%                                                                                                                                                                              |
|                                                                                         | **CR**                              | H 0.42% ≈ 4% H₂O-eq [A]                                                                                                                                                                                                        | 5–8% metal [P]                                                                   | C 1.3%, N 0.06%                                                                                                                                                                              |
| **S-complex** (inner belt)                                                              | **Ordinary chondrites** H / L / LL  | Dry (H 0.08–0.17%)                                                                                                                                                                                                             | Fe-Ni metal ~15–19% (H), ~4–9% (L), ~1–5% (LL) [P, Jarosewich 1990; Kargel 1994] | Total Fe 27 / 22 / 20%; Ni 1.0–1.7%; Co 480–805 ppm; PGM 2.8–5.3 ppm bulk                                                                                                                    |
| **M-type / metal** (Psyche: 30–60 vol% metal by preflight estimate; Elkins-Tanton 2020) | **Iron meteorites**                 | None                                                                                                                                                                                                                           | ~91% Fe, Ni 5–26% (IVB 16–26%), Co ~0.5%                                         | IIIE measured: Pt 5.0–8.8 ppm, Ru 3–6, Pd 2–4, Rh 1–2, total PGM ~13–22 ppm; P 0.1–0.3% as schreibersite (Chiappe 2022) [M]. Ir spans 0.01–60 ppm across groups (Wasson classification) [M]. |
| **E-type / enstatite**                                                                  | **EH / EL chondrites**, aubrites    | Very dry, highly reduced                                                                                                                                                                                                       | Fe 25–31% total, much of it metal                                                | S 3.3–5.6% (exotic sulfides), N 600–800 ppm, PGM ~4–5 ppm                                                                                                                                    |
| **V-type** (Vesta, Vestoids)                                                            | **HED** (eucrites: basalt)          | Dry                                                                                                                                                                                                                            | Negligible                                                                       | Al ~6–7% (Al₂O₃ ~12%), Ca ~7%, Ti 0.3–0.6% [P, Mittlefehldt 2015]                                                                                                                            |
| **Ice-rich** (Themis family, main-belt comets, Ceres)                                   | Cometary ice; no meteorite survives | Surface frost on Themis (Rivkin & Emery 2010; Campins et al. 2010). Water vapour but no CO₂ at main-belt comet 238P/Read (JWST; Kelley et al. 2023). Ceres: water ice, ammoniated clays, Na-carbonate (De Sanctis et al. 2015) | —                                                                                | Comet ices relative to H₂O: CO 0.2–23%, CO₂ 2–30%, CH₃OH 0.7–6%, NH₃ ~0.1–1%; N₂ strongly depleted (Bockelée-Morvan & Biver 2017; Rubin et al. 2015) [P]                                     |

### Sample-return checks

- **Ryugu (Hayabusa2, 5.4 g):** bulk chemistry matches CI chondrites except for projectile tantalum. The structural (OH) water in clays matches CI levels, but the interlayer water is gone, presumably lost to space (Yokoyama et al. 2023) [M].
- **Bennu (OSIRIS-REx, 121.6 g):** carbon is 4.5–4.7 wt%, higher than any meteorite [M]. The sample contains Mg- and Na-phosphate veins (Lauretta et al. 2024) [M] and a full evaporite sequence from calcite to halite and sylvite: Na-carbonates, sulfates, chlorides, fluorides (McCoy et al. 2025) [M]. Ammonia is "exceptionally high" and there is N-rich soluble organic matter (Glavin et al. 2025) [M]. Bulk density is 1.19 g/cm³ with ~40% macroporosity [M].

**What this means for mining:** the volatile-rich bodies also carry soluble salts (K, Na, P, Cl) and ammonia. These are exactly the things a closed life-support system lacks, and they can be leached with the water you are already extracting.

## 2. Colony needs against belt supply

Feasibility is my judgement [J], based on grade, chemistry and energy. Earth upper-crust values are from Rudnick & Gao (2003) [P].

| Element / material                  | What the Meridian or a colony uses it for                                                   | Best belt source and realistic grade                                                                                                                                                              | Feasibility                                                              |
| ----------------------------------- | ------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| **Water**                           | Drinking, hygiene, agriculture, radiation shielding, reaction mass, feedstock for O₂ and H₂ | Ice bodies (tens of % up to nearly pure); CI 10–17% H₂O-eq; CM ~10%                                                                                                                               | **Easy**                                                                 |
| **O**                               | Breathing, oxidiser                                                                         | Electrolysis of water. Also bound in every silicate (CI 45 wt% O), released by molten-regolith electrolysis                                                                                       | **Easy** from water; hard from rock                                      |
| **H**                               | Propellant, reductant, fuel cells, Sabatier                                                 | Water (11% of its mass)                                                                                                                                                                           | **Easy**                                                                 |
| **C**                               | CO for carbonyl refining, CH₄ propellant, plastics, food chemistry                          | CI 4.1%, Bennu 4.5–4.7%; comet CO and CO₂                                                                                                                                                         | **Easy** from C-types                                                    |
| **N**                               | Buffer gas (78% of breathable air: ~0.9 kg N₂/m³ at 1 atm [A]), proteins, fertiliser, NH₃   | CI 0.15–0.25%; CM 0.11%; Bennu ammonia salts; comet NH₃ ~0.5–1% of water; Ceres ammoniated clays. Ordinary chondrites 34–70 ppm, irons a few ppm                                                  | **Hard: the bottleneck**                                                 |
| **P**                               | Fertiliser, DNA, ATP                                                                        | CI ~0.1% (phosphate veins on Bennu); schreibersite in irons (P 0.1–0.3%). Earth phosphate rock is ~11–15% P                                                                                       | **Medium** (low grade, but leachable and concentrated in veins)          |
| **K**                               | Plant nutrient                                                                              | CI 539 ppm; sylvite (KCl) in Bennu evaporites. Crust is 2.3%                                                                                                                                      | **Medium-hard** (soluble but scarce)                                     |
| **S**                               | Sulfuric acid for leaching, batteries                                                       | CI 5.4%, troilite (FeS) everywhere. Released anyway as SO₂/H₂S when C-types are heated                                                                                                            | **Easy** (and a contaminant to scrub)                                    |
| **Fe**                              | Hull, structure, tools                                                                      | Native Fe-Ni metal: irons ~91%, H-chondrites 15–19% metal                                                                                                                                         | **Easy**                                                                 |
| **Ni**                              | Steel, alloys, catalysts                                                                    | Irons 5–26% (terrestrial Ni ore ~1–3%)                                                                                                                                                            | **Easy** (by-product of Fe)                                              |
| **Co**                              | Superalloys, magnets, batteries                                                             | Irons ~0.5% (measured 0.49–0.57% in IIIE). Terrestrial Co ore is ~0.1–0.5%                                                                                                                        | **Easy** by-product                                                      |
| **PGMs** (Pt, Pd, Rh, Ir, Os, Ru)   | Catalysts, electrical contacts, thermocouples, crucibles, fuel cells                        | Iron metal 13–22 ppm total (IIIE), up to ~50 ppm Pt in the richest irons; LL-chondrite metal 50–220 ppm precious metals [P]. Bushveld ore is ~2.5–10 g/t                                          | **Medium**: native metal and ore-grade, but kilograms only               |
| **Al**                              | Light structure, wiring, mirrors                                                            | Chondrites 0.8–1.7%; V-type basalt ~6–7%. Crust 8.2%                                                                                                                                              | **Hard** (oxide reduction: molten-regolith electrolysis or chlorination) |
| **Si**                              | Solar cells, electronics, glass                                                             | Silicates everywhere (11–19% Si). Reducing it to metal needs ~2,000 °C carbothermal or molten-regolith electrolysis; solar-grade purity is harder still                                           | Silicate easy; **Si metal hard**                                         |
| **Ti**                              | Light high-strength alloys                                                                  | CI 450 ppm, eucrites ~0.3–0.6%. Lunar mare basalts are far richer                                                                                                                                 | **Effectively unavailable** at useful grade                              |
| **Mg**                              | Light alloys, refractories                                                                  | 9.5–15% in olivine and serpentine                                                                                                                                                                 | **Medium-hard** (abundant, energy-intensive to reduce)                   |
| **Cu**                              | Wiring, motors, heat exchangers                                                             | 85–210 ppm in chondrites (crust 28 ppm; ore 0.3–1%); ends up in carbonyl residue                                                                                                                  | **Hard** (by-product only)                                               |
| **Rare earths**                     | Permanent magnets, phosphors, lasers                                                        | CI lanthanides total ~2.6 ppm (crust ~150 ppm, ore 1–10%)                                                                                                                                         | **Effectively unavailable**                                              |
| **U / Th**                          | Fission fuel                                                                                | CI 8 ppb U, 30 ppb Th (crust 2.7 / 10.5 ppm)                                                                                                                                                      | **Effectively unavailable**                                              |
| **Li**                              | Batteries, fusion breeding                                                                  | CI 1.5 ppm (crust ~24 ppm, brine ore 200–1,500 ppm)                                                                                                                                               | **Effectively unavailable** (substitute Na-ion: Na is 0.5% in CI)        |
| **He-3**                            | Aneutronic fusion                                                                           | Solar-wind implant only. Lunar regolith is ppb-level; small asteroids at 2–3 AU get 1/4–1/9 of the flux and keep less fine regolith. Real sources are lunar regolith and giant-planet atmospheres | **Effectively unavailable**                                              |
| **Deuterium**                       | Fusion fuel (D-D, D-T, D-He3)                                                               | Any water: ~35 g D per tonne of water at Earth's D/H [A]; comets and CI are similar or richer                                                                                                     | **Easy-medium** (energy-hungry isotope separation)                       |
| **Regolith as shielding**           | Galactic-cosmic-ray and solar-proton shielding                                              | Any rock. Classic settlement studies use ~4.5 t/m² (NASA SP-413, 1977). Water is a better shield per tonne                                                                                        | **Easy** (mass, not chemistry)                                           |
| **Glass / ceramics / basalt fibre** | Windows, insulation, bricks, composite fibre                                                | Melt silicate regolith; V-type basalt is ideal for fibre                                                                                                                                          | **Easy-medium**                                                          |

**Why nitrogen is the bottleneck.** Nitrogen stayed in the gas phase (N₂, NH₃) in the warm inner solar nebula, so rocky asteroids barely captured it. Even CI material, the most volatile-rich rock, holds only a few kilograms per tonne, locked in insoluble organics and ammonium salts that need heating to release. Ordinary chondrites hold tens of grams per tonne. Earth's nitrogen sits in its atmosphere, which no asteroid has.

To charge or top up a habitat atmosphere you need about 0.9 t of N₂ per 1,000 m³ [A]. Getting **10 t of nitrogen from CI rock at 0.25% and 50% recovery means processing ~8,000 t of rock** [A]. Ammonia-rich ice from a cometary or Ceres-like body is the realistic source. Comet ices carry NH₃ at roughly 0.5–1% of water, so ~1,000 t of ice gives ~4–8 t of nitrogen [A].

## 3. Extraction and processing methods

TRL ratings are my judgement [J]: 9 means flown or industrial, 4–5 means lab or vacuum-chamber demos, 2–3 means concept.

| Method                                                 | What it does                                                                                            | Conditions and energy                                                                                                                                                                                                                                                                                                                                | Maturity                                               |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| **Thermal extraction of water** from hydrated minerals | Stepped heating of C-type regolith in a closed oven                                                     | Thermogravimetric bands (Garenne et al. 2014): <200 °C adsorbed and interlayer water; 200–400 °C oxyhydroxides and sulfates; 400–770 °C phyllosilicate OH; 770–900 °C carbonates (CO₂). Heating rock to 600 °C costs ~0.6 MJ/kg [A], so ~6–10 MJ per kg of water at 10% yield without heat recovery [A]. SO₂, H₂S, CO₂ and organics come off too     | 4–5                                                    |
| **Optical mining** (TransAstra)                        | Concentrated sunlight spalls and heats rock inside a containment bag; volatiles go to a cold trap       | Full-scale 8 kW vacuum demo on CI simulant with no mechanical contact or downforce (NASA NIAC). Later 12 kW solar-concentrator test at White Sands. At 2.7 AU sunlight is 187 W/m², 1/7 of Earth's [A]                                                                                                                                               | 4                                                      |
| **Bagging / enclosure**                                | Wrap a boulder or small rock, then process inside                                                       | No mass-scale demo yet; TransAstra and NASA's old Asteroid Redirect boulder concepts                                                                                                                                                                                                                                                                 | 3–4                                                    |
| **Scooping / drilling**                                | Collect loose regolith                                                                                  | Hayabusa2 and OSIRIS-REx collected grams. Bennu's surface offered almost no resistance: the sampler head sank in and the spacecraft would have kept sinking without thrusters (Lauretta et al. 2022). Hayabusa2's 2 kg impactor made a ~14.5 m crater (Arakawa et al. 2020)                                                                          | 9 for grams, 3 for tonnes                              |
| **Magnetic separation**                                | Pull native Fe-Ni grains from crushed chondrite                                                         | Kamacite and taenite are ferromagnetic; standard in terrestrial mineral processing                                                                                                                                                                                                                                                                   | 9 on Earth, 4 in space                                 |
| **Carbonyl (Mond) process**                            | CO + metal → volatile Ni(CO)₄ / Fe(CO)₅, then decompose to pure metal (can deposit shapes directly)     | Ni(CO)₄ forms at 50–60 °C and decomposes at 220–250 °C. Fe(CO)₅ needs higher temperature and pressure [P]. PGMs, Cu and (at low pressure) Co stay behind as an enriched residue. Ni(CO)₄ is extremely toxic. Proposed for asteroid metal by Lewis (_Mining the Sky_, 1996). AstroForge's Brokkr-1 tried an in-orbit refining demo in 2023 and failed | 9 on Earth (Clydach refinery since 1902), 2–3 in space |
| **Molten regolith electrolysis**                       | Electrolyse molten silicate at ~1,600 °C to get O₂ at the anode and Fe-Si (Al, Ti) alloy at the cathode | Thermodynamic floor ~2.4 kWh per kg O₂ from FeO and ~7.9 kWh/kg from SiO₂ [A], plus holding the melt and losses. Blue Origin's "Blue Alchemist" claims solar cells and wire from lunar simulant (2023)                                                                                                                                               | 4–5                                                    |
| **Water electrolysis**                                 | H₂O → H₂ + O₂                                                                                           | Thermodynamic 15.9 MJ per kg of water [A]. Practical ~5.6–6.2 kWh per kg of water at 50–55 kWh/kg H₂ [A]. Flies on ISS                                                                                                                                                                                                                               | 9                                                      |
| **CO₂ electrolysis** (comparison)                      | MOXIE on Mars                                                                                           | 122 g O₂ over 16 runs, peak 12 g/h at ~300 W and ~800 °C                                                                                                                                                                                                                                                                                             | 7                                                      |
| **Sintering / additive manufacturing**                 | Bricks from regolith; metal parts from Fe-Ni powder or carbonyl vapour                                  | Regolith sintering ~1,000–1,200 °C [P]. A metal printer operated on the ISS in 2024                                                                                                                                                                                                                                                                  | 4–7                                                    |

**Microgravity handling** is the problem most often underestimated [A]:

- **Gravity is almost nil.** A 20 m-radius rubble rock (density 2 g/cm³) has surface gravity ~1×10⁻⁵ m/s² and escape velocity ~2 cm/s. Any chip moving faster than walking pace is gone.
- **Rubble piles have almost no cohesion.** Bennu and Ryugu are rubble piles at ~1.19 g/cm³. You cannot push against them: a tool pressing on the surface pushes the tug away, or sinks in. Anchoring needs harpoons, nets or a bag around the whole rock. Philae's 2014 bounce on comet 67P is the cautionary tale.
- **Dust is a hazard.** Fine dust charges electrostatically, coats optics and radiators, and drifts as a debris cloud.
- **Small rocks spin.** Tracking and cutting must follow the spin; surface speeds are slow (a 20 m rock with a 10-minute period moves ~0.2 m/s at its surface [A]).

## 4. The mining laser question

### Specific energy to remove material

These figures assume all beam energy goes into the material [A], using standard thermodynamic constants (iron: fusion 13.81 kJ/mol, vaporisation 340 kJ/mol, Tm 1811 K, Tb 3134 K; water: fusion 0.334 MJ/kg, vaporisation 2.50 MJ/kg at 0 °C).

- **Water ice from 150 K, sublimated:** 0.20 (heat to 273 K at ~1.6 kJ/kg·K) + 2.835 (sublimation) ≈ **3.0 MJ/kg**.
- **Fe-Ni from 200 K, vaporised:** 1.05 (heat solid) + 0.25 (melt) + 1.08 (heat liquid) + 6.09 (vaporise) ≈ **8.5 MJ/kg**. Melting only: **1.3 MJ/kg**.
- **Silicate or carbonaceous rock, vaporised:** **~15 MJ/kg**. This is an order-of-magnitude figure [P/J]: values of 10–20 MJ/kg are typical of the laser-deflection literature for forsterite and basalt.

### Removal rate and time to fill 60 t

| Beam power absorbed | Ice (3.0 MJ/kg)         | Fe-Ni (8.5 MJ/kg)       | Rock (15 MJ/kg)            |
| ------------------- | ----------------------- | ----------------------- | -------------------------- |
| 100 kW              | 0.033 kg/s; **21 days** | 0.012 kg/s; **59 days** | 0.0067 kg/s; **104 days**  |
| 1 MW                | 0.33 kg/s; **2.1 days** | 0.12 kg/s; **5.9 days** | 0.067 kg/s; **10 days**    |
| 10 MW               | 3.3 kg/s; **5 h**       | 1.2 kg/s; **14 h**      | 0.67 kg/s; **25 h**        |
| Game today          | 8 t/s → **24 GW**       | 5 t/s → **42 GW**       | (platinum 2.5 t/s → 21 GW) |

Real coupling (absorptance, plume shielding, conduction losses) is perhaps 30–50% [J], which multiplies these times by 2–3. Worse, **vapour cannot be captured from 80 m away**: it expands as a hemispherical plume. Ablation also works as a thruster on the rock. Laser-ablation propulsion measures momentum coupling of ~10–100 µN/W (Phipps et al. 2010), so 1 MW gives ~10–100 N. That is enough to push a freed 60 t chunk to ~1 m/s in about 10 minutes [A].

### Cutting instead of vaporising

Free a 60 t block and only vaporise the kerf [A]:

- **Fe-Ni:** 60 t is 7.6 m³, a ~2 m cube. Cutting five faces (19 m²) with a 1 cm kerf removes ~1.5 t: about **3.6 h at 1 MW** if vaporised, or **~33 min** if the melt is blown out by its own vapour recoil.
- **Solid ice:** 60 t is a ~4 m cube. Five faces (81 m²) with a 1 cm kerf removes ~0.74 t: **~38 min at 1 MW**.
- **Loose rubble** (most C-type surfaces, per Bennu and Ryugu) **needs no cutting at all**: scoop or bag it.

### Beam and optics at 80 m

Focused spot diameter is d ≈ 4M²λL/(πD), with λ = 1.07 µm (fibre laser) and L = 80 m [A]:

- **Diffraction is not the limit.** A 30 cm output optic gives a 0.5 mm spot with a near-perfect beam (M² = 1.5) or ~7 mm with a multimode beam (M² = 20). At 1 MW the latter is ~2.4 MW/cm², squarely in industrial cutting territory (10⁶–10⁷ W/cm²).
- **Depth of focus is the issue for deep cuts.** A tight 0.5 mm spot stays focused for only ±15 cm (Rayleigh range). A 7 mm spot stays focused for ±1.9 m, so deep kerfs want a wider beam.
- **Pointing is easy.** Holding a 1 cm kerf at 80 m needs ~125 µrad pointing, within reach of fast steering mirrors.
- **The practical problems** are plume and particle absorption in the beam path, ablation debris coating the output window, and the rock's spin.
- **Power is the big one for a 16 m tug.** 1 MW optical at ~40–50% wall-plug efficiency needs 2–2.5 MWe. Solar would need ~45,000 m² of panels at 2.7 AU [A], so it needs a fission or fusion plant. The ~1.25 MW of waste heat needs **~800 m² of radiator at 350 K** (two-sided, ε = 0.9) [A], or a heat sink and a duty cycle.

### Other uses for the beam

- **Heating to drive off volatiles** is better done with concentrated sunlight inside a bag (optical mining): free energy, and you capture the gas.
- **LIBS assay.** Laser-induced breakdown spectroscopy reads a rock's composition from a laser spark (Curiosity's ChemCam does it at ~7 m). Doing it at tens of metres with bigger optics is a plausible extrapolation [J].

**Verdict.**

- **A vaporising "mining laser" that fills the hold directly is not credible.** It is about four orders of magnitude off, and the vapour can't be caught.
- **A MW-class cutting and fracturing laser plus a grapple, net or bag is credible.** It assumes a compact reactor, a concession The Expanse's tone already makes.
- **The game rate is then a time compression of ~100–300×** compared with a 1 MW cutter (one hold in ~0.5–1 h real time against 7.5–24 s in game) [A].

## 5. Cargo: mass against volume

| 60 t of…                  | Density (t/m³)                                                     | Volume  | As one sphere |
| ------------------------- | ------------------------------------------------------------------ | ------- | ------------- |
| Solid water ice           | 0.92                                                               | 65 m³   | 5.0 m across  |
| Porous or granular ice    | ~0.5                                                               | ~120 m³ | 6.1 m         |
| Loose CI regolith         | ~1.2 (bulk); CI stones ~1.6, grains ~2.4 (Consolmagno et al. 2008) | ~50 m³  | 4.6 m         |
| Fe-Ni metal               | 7.9                                                                | 7.6 m³  | 2.4 m         |
| Pure platinum (for scale) | 21.45                                                              | 2.8 m³  | 1.75 m        |

All [A]. Ice and regolith take 7–16× the volume of metal per tonne. A 16 m tug probably has a hold of ~60–100 m³ [J], so **ice is volume-limited and metal is mass-limited**.

Is it worth modelling?

- **For Level 1: no.** A single mass cap is clear, and the current `LADEN_PENALTY = 0.75` (full hold → acceleration ÷ 1.75) corresponds to a plausible ~80 t dry tug carrying 60 t [A].
- **Later: a volume cap is a nice processing hook.** An onboard melter that turns porous ice (0.5) into tank water (1.0) doubles effective capacity.

## 6. Real programmes and state of the art (as of 2026-11-19)

- **Planetary Resources** (2009/2012–2018): flew only Arkyd test cubesats. It failed to close a round in 2018, ConsenSys took its staff in October 2018, its IP went public-domain in May 2020, and its hardware was auctioned in June 2020.
- **Deep Space Industries** (2013–2019): acquired by Bradford Space on 1 January 2019. Its legacy is the Comet water-propellant thruster, which is still produced.
- **AstroForge:**
  - Brokkr-1 (April 2023) was meant to test refining in orbit and failed through communication problems.
  - Odin rode IM-2 (February 2025) toward M-type NEA 2022 OB5 and was declared lost on 6 March 2025.
  - The next mission, DeepSpace-2 (earlier called Vestri), is meant to land or dock on that metallic asteroid. It rides IM-3, which as of November 2026 is listed as no earlier than Q1 2027.
  - Its funded paper (Cannon et al. 2023) concluded that asteroid PGM grades are _lower_ than older estimates (Kargel used Ir only) but still above terrestrial ore.
- **Karman+:** $20 M seed round (February 2025). Its "High Frontier" demo, targeted for 2027, will test autonomous navigation and regolith excavation for water and will return no material.
- **TransAstra:** optical mining went through NASA NIAC Phases I, II and III. It has done 8 kW vacuum and 12 kW solar-concentrator tests on CI simulant, and a Phase III capture-bag flight demo is planned. No flight results yet.
- **Science missions:**
  - Hayabusa2 and OSIRIS-REx confirmed water-bearing clays, carbon, ammonia, phosphates and salts (see §1).
  - Psyche launched in October 2023, flew past Mars on 15 May 2026, and arrives in August 2029. It will settle whether Psyche is ~30–60% metal.
  - China's Tianwen-2 reached Kamoʻoalewa in July 2026, is sampling through April 2027, and returns its capsule in November 2027.
  - NASA's MOXIE (122 g O₂) is the only flown oxygen-ISRU result.
- **Economics:**
  - Elvis (2014) estimates that only ~1% of near-Earth objects are PGM-rich, about 10 near-Earth asteroids are PGM-ore-bearing, and ~18 water-ore-bearing NEOs are larger than 100 m.
  - "Psyche is worth $10 quintillion" multiplies spot prices by the mass of a body that may be half silicate, at prices that would collapse under that supply. Cannon calls it unrealistic.
  - The 2025 platinum market was about 173 t mined (5,551 koz) and about 224 t total with recycling (WPIC).

## Implications for the game

### Keep

- **The three-resource loop and its ordering.** Ice close and easy, metal in the middle, rare precious metal deep and slow; mining rates in the order ice > iron > platinum are physically right.
- **The mass-limited 60 t hold and laden handling** (implies a plausible ~80 t dry tug).
- **Nickel-iron as structural metal**: native metal with Ni and Co as bonuses, the most defensible resource in the game.
- **Water ice as water, O₂ and reaction mass** (plus ~35 g deuterium per tonne if the drive is fusion).
- **The 80 m range**: optics allow it.

### Augment (concessions with in-fiction justifications)

1. **Mining speed (~100–300× time compression).** In fiction the laser is a MW-class _cutter_ fed by the tug's compact fusion plant: it scores and fractures the rock, and a short-range grapple or net reels the freed chunks in. The 8 t/s is compressed time, like the travel distances. Optional: a heat bar that fills while cutting and drains through radiators or into the ice cargo.
2. **A dense, mineable cluster.** The field is debris from a geologically recent collision, so rocks sit close together, broken open, with fresh ice and core metal exposed. That also justifies _bright_ ice, which doesn't last at 2–3 AU unless freshly uncovered or the belt is farther out (or round a cooler star).
3. **"Rusty" iron rocks.** Metal can't rust without water and oxygen, but M-types have red-sloped spectra and space-weathered surfaces, so a warm, tarnished metallic look is defensible. Avoid the orange rust read.
4. **"Dark rocks with bright veins".** Real look-alikes exist: _shock-darkened ordinary chondrites_ (black, with metal-sulfide veinlets) and _mesosiderites_ (stony-irons about half metal). Put the concession in the grade, not the look: vein metal enriched to ~50–100 ppm PGM, at the top of Kargel's 50–220 ppm range for LL-chondrite metal, and the tug carries **PGM-bearing ore**, not platinum.
5. **Rock mass.** Game rocks hold ~1/300 (ice) to ~1/2,000 (iron) of a solid body's real mass [A]: a 10 m-radius iron rock is 16 t in game but ~33,000 t real. Call the tonnage **recoverable yield** (the loose or fractured surface a tug can work), or shrink rocks less and scar them more.
6. **Onboard refining (optional).** Tugs do crude separation (magnetic sorting, melting ice); the Meridian does the chemistry.

### Recommended resource set

| Resource                                  | Rock look                               | Real analogue                                       | Realism                              | Concession note                                                                             | When               |
| ----------------------------------------- | --------------------------------------- | --------------------------------------------------- | ------------------------------------ | ------------------------------------------------------------------------------------------- | ------------------ |
| **Water ice**                             | Bright, frosty                          | Themis-family or main-belt-comet ice fragments      | High (composition), Medium (exposed) | Freshly exposed by collision                                                                | L1 (keep)          |
| **Nickel-iron**                           | Tarnished warm-metallic                 | Iron meteorite / M-type fragment                    | High                                 | Time-compressed cutting                                                                     | L1 (keep)          |
| **PGM ore** (rename from "Platinum")      | Dark stony-iron with bright metal veins | Shock-darkened chondrite, mesosiderite              | Medium look, Low-medium grade        | Enriched veins (~50–100 ppm); quota in tonnes of ore, PGM reported in kg                    | L1 (keep, reframe) |
| **Carbonaceous regolith**                 | Black, crumbly rubble                   | CI/CM, Ryugu/Bennu                                  | High                                 | Bag or scoop, no laser. Yields 10–17% water, 4% C, salts, P. Residue becomes shielding      | L2                 |
| **Volatile ice / ammonia ice** (nitrogen) | Dirty grey ice, outgassing              | Cometary or Ceres-like ice with NH₃, CO₂, CO        | Medium                               | NH₃ fraction higher than typical (~1–5%). Nitrogen as the life-support bottleneck           | L2–L3              |
| **Shielding mass**                        | Any rubble                              | Regolith (~4.5 t/m² for settlement-grade shielding) | High                                 | A ~3,800 m² habitat drum needs ~17,000 t, about 280 tug loads [A]. Good as a big co-op haul | L3                 |
| **Cobalt, copper, phosphorus**            | (no new rock)                           | By-products of metal and regolith refining          | High                                 | Shown as refinery outputs, not separate rocks                                               | L2+                |
| **Basalt (Al, glass, fibre)**             | Grey-green, fine-grained                | V-type / eucrite                                    | High                                 | For construction levels                                                                     | Later              |
| Rare earths, U/Th, Li, He-3               | **Don't make mineable**                 | Effectively absent                                  | —                                    | Use as story imports, or as reasons the Meridian must reach a moon or planet                | Never (or story)   |

### How this differs from `world.rs` / `field.rs` today

- **`mining_rate`** (ice 8, iron 5, platinum 2.5 t/s): fine as time-compressed _cutting and grappling_, but implies 21–42 GW if read as vaporisation. Describe the laser as a cutter in-fiction. Spilled chunks that drift (ablation recoil) would be a realistic, visual touch.
- **`BASE_QUOTA.platinum = 240 t`**: 1.4 years of world platinum supply, or a 180 m iron asteroid fully refined at 10 ppm. Rename it **PGM ore**. At 50 ppm, 240 t of ore yields **~12 kg** of PGMs, which is realistic for catalysts and contacts. Show that kg figure on the summary screen. No gameplay change is needed.
- **`tonnes_at_10m`** (12 / 16 / 30): the PGM rock is denser per volume than the iron rock, but a real stony-iron (~4–5 t/m³) is _less_ dense than iron (7.9). It's harmless as "yield density", but if yields are ever tied to density, iron should be the densest.
- **`MIN_ROCK_SCALE` shrinkage**: in reality a 60 t hold removes a 2.4 m chunk (metal) or 5 m chunk (ice) from rocks 14–64 m across, so rocks barely change size. Visible scarring is more honest than shrinking.
- **`CARGO_CAPACITY` is mass-only**: correct for Level 1.

### A processing chain the Meridian could plausibly run

1. **Volatiles plant:** distil melted ice (stripping NH₃, CO₂, SO₂, organics) into **water**; electrolyse it into **O₂** and **H₂**; separate deuterium; keep NH₃ as **nitrogen** and CO₂/CO as **carbon**.
2. **Regolith ovens:** stepped heating of C-type rubble (<200 °C, then 400–770 °C) for water, hotter for CO₂ and nitrogen compounds; leach salts for P and K; sinter the residue into **shielding blocks**.
3. **Metal refinery:** crush and magnetically separate Fe-Ni, then run the **carbonyl process with CO made from C-type carbon**. Ni and Fe carbonyls distil off and decompose straight onto moulds as **parts**; the residue concentrates **Co, Cu and PGMs** (the "platinum").
4. **Fabrication:** metal printing, carbonyl vapour-deposited shells, glass and basalt fibre.

**Gameplay hooks [J]:** cross-resource dependencies (the refinery needs CO from carbonaceous rock); a refinery power budget; a laser LIBS pulse that assays a rock's grade before you commit; ore grade varying per rock (most PGM rocks poor, a few rich veins); toxic carbonyl and ammonia hazards; debris clouds from cutting; and nitrogen as the scarce volatile that replaces platinum as the "deep, rare" target in a later belt.

## Open questions

- **Which star and how far out?** Ice survival, sunlight for optical mining (1/7 of Earth's at 2.7 AU) and the C-/S-type mix all depend on it. A belt beyond ~3 AU (or around a K/M dwarf) makes bright ice rocks easier to justify.
- **What powers the tugs and the Meridian?** A fusion plant justifies the MW laser and deuterium as a resource. Fission makes U/Th imports a story point.
- **Should Level 1 report PGMs in kilograms?** That is the most realistic fix and costs nothing in gameplay.
- **Volume caps for ice and regolith in later levels?**
- **Group-level Pt data.** Pt for IVB and IIAB irons, the richest groups, wasn't retrieved here (search budget). Walker et al. (2008) and Cook et al. (2004) have the tables.
- **CI nitrogen.** Lodders (2021) gives 2,500 ppm; a 2025 revision (Lodders, Bergemann & Palme) lowers it. The exact value wasn't checked.

## Sources

Meteorite and asteroid composition

- Lodders, K. (2021). Relative atomic solar system abundances… and compositions of the major chondritic meteorite groups. _Space Sci. Rev._ 217:44. https://doi.org/10.1007/s11214-021-00825-8 (open copy: https://par.nsf.gov/biblio/10642789)
- Chiappe, E. M. (2022). Genetics, ages and chemical compositions of the group IIIE iron meteorites. MS thesis, Univ. Maryland (HSE and LA-ICP-MS tables). https://drum.lib.umd.edu/bitstreams/c722dcd6-49c1-4af6-8463-6a14ff1e161b/download
- Iron meteorite chemical classification (Ni, Ir ranges by group). https://en.wikipedia.org/wiki/Iron_meteorite
- Poole, G. M. et al. (2022). _J. Anal. At. Spectrom._ (Pt in iron meteorites up to ~50 µg/g). https://pubs.rsc.org/en/content/articlelanding/2022/ja/d1ja00468a
- Kargel, J. S. (1994). Metalliferous asteroids as potential sources of precious metals. _JGR_ 99(E10):21129. https://doi.org/10.1029/94JE02141 (abstract: https://stafforini.com/works/kargel-1994-metalliferous-asteroids-potential/)
- Cannon, K. M., Gialich, M., Acain, J. (2023). Precious and structural metals on asteroids. _Planet. Space Sci._ 225:105608. https://doi.org/10.1016/j.pss.2022.105608 ; coverage: https://www.universetoday.com/articles/how-much-are-asteroids-really-worth
- Elvis, M. (2014). How many ore-bearing asteroids? _Planet. Space Sci._ 91:20. https://arxiv.org/abs/1312.4450
- DeMeo, F. E., Carry, B. (2014). Solar System evolution from compositional mapping of the asteroid belt. _Nature_ 505:629. https://doi.org/10.1038/nature12908
- Nakamura, T. et al. (2011). Itokawa dust particles: a direct link between S-type asteroids and ordinary chondrites. _Science_ 333:1113. https://doi.org/10.1126/science.1207758
- Elkins-Tanton, L. T. et al. (2020). Observations, meteorites, and models: a preflight assessment of the composition and formation of (16) Psyche. _JGR Planets_. https://doi.org/10.1029/2019JE006296 ; https://en.wikipedia.org/wiki/16_Psyche
- Garenne, A. et al. (2014). The abundance and stability of "water" in type 1 and 2 carbonaceous chondrites. _GCA_ 137:93. https://doi.org/10.1016/j.gca.2014.03.034
- Consolmagno, G. J., Britt, D. T., Macke, R. J. (2008). The significance of meteorite density and porosity. _Chemie der Erde_ 68:1. https://doi.org/10.1016/j.chemer.2008.01.003
- Rudnick, R. L., Gao, S. (2003). Composition of the continental crust. _Treatise on Geochemistry_ 3:1. https://doi.org/10.1016/B0-08-043751-6/03016-4
- Jarosewich, E. (1990). Chemical analyses of meteorites. _Meteoritics_ 25:323 (ordinary chondrite metal fractions; cited from memory).
- Mittlefehldt, D. W. (2015). Asteroid (4) Vesta: I. The HED clan of meteorites. _Chemie der Erde_ 75:155 (eucrite composition; cited from memory).

Sample return and ice-rich bodies

- Yokoyama, T. et al. (2023). Samples returned from the asteroid Ryugu are similar to Ivuna-type carbonaceous meteorites. _Science_ 379:eabn7850. https://doi.org/10.1126/science.abn7850 ; summary data: https://en.wikipedia.org/wiki/162173_Ryugu
- Lauretta, D. S., Connolly, H. C. et al. (2024). Asteroid (101955) Bennu in the laboratory. _Meteorit. Planet. Sci._ https://doi.org/10.1111/maps.14227 (preprint: https://arxiv.org/abs/2404.12536); https://en.wikipedia.org/wiki/101955_Bennu
- McCoy, T. J. et al. (2025). An evaporite sequence from ancient brine recorded in Bennu samples. _Nature_ 637:1072. https://doi.org/10.1038/s41586-024-08495-6
- Glavin, D. P. et al. (2025). Abundant ammonia and nitrogen-rich soluble organic matter in samples from asteroid (101955) Bennu. _Nature Astronomy_. https://doi.org/10.1038/s41550-024-02472-9
- Lauretta, D. S. et al. (2022). Spacecraft sample collection and subsurface excavation of asteroid (101955) Bennu. _Science_ 377:285. https://doi.org/10.1126/science.abm1018
- Arakawa, M. et al. (2020). An artificial impact on the asteroid (162173) Ryugu. _Science_ 368:67. https://doi.org/10.1126/science.aaz1701
- OSIRIS-REx mission summary. https://en.wikipedia.org/wiki/OSIRIS-REx
- Rivkin, A. S., Emery, J. P. (2010). Detection of ice and organics on an asteroidal surface. _Nature_ 464:1322. https://doi.org/10.1038/nature09028
- Campins, H. et al. (2010). Water ice and organics on the surface of the asteroid 24 Themis. _Nature_ 464:1320. https://doi.org/10.1038/nature09029
- Kelley, M. S. P. et al. (2023). Spectroscopic identification of water emission from a main-belt comet. _Nature_. https://doi.org/10.1038/s41586-023-06152-y
- De Sanctis, M. C. et al. (2015). Ammoniated phyllosilicates with a likely outer Solar System origin on (1) Ceres. _Nature_ 528:241. https://doi.org/10.1038/nature16172
- Bockelée-Morvan, D., Biver, N. (2017). The composition of cometary ices. _Phil. Trans. R. Soc. A_ 375:20160252. https://doi.org/10.1098/rsta.2016.0252
- Rubin, M. et al. (2015). Molecular nitrogen in comet 67P/Churyumov-Gerasimenko indicates a low formation temperature. _Science_ 348:232. https://doi.org/10.1126/science.aaa6100

Processing, lasers and physical constants

- NASA NIAC: Optical Mining (Sercel / TransAstra). https://www.nasa.gov/directorates/spacetech/niac/2017_Phase_I_Phase_II/Sustainable_Human_Exploration
- TransAstra solar-beam test at White Sands (coverage). https://www.leonarddavid.com/?p=4938
- Mond (carbonyl) process. https://en.wikipedia.org/wiki/Mond_process
- MOXIE results. https://en.wikipedia.org/wiki/MOXIE
- Blue Origin, Blue Alchemist (molten regolith electrolysis; page not retrieved, rate-limited). https://www.blueorigin.com/news/blue-alchemist-powers-our-lunar-future
- Phipps, C. et al. (2010). Review: laser-ablation propulsion. _J. Propulsion & Power_ 26:609. https://doi.org/10.2514/1.43733
- Iron thermodynamic data. https://en.wikipedia.org/wiki/Iron
- Water and ice properties. https://en.wikipedia.org/wiki/Properties_of_water
- Lewis, J. S. (1996). _Mining the Sky_. Addison-Wesley (carbonyl refining of asteroid metal; background, not re-read).
- Johnson, R. D., Holbrow, C. (eds.) (1977). _Space Settlements: A Design Study_, NASA SP-413 (shielding mass per area; cited from memory).

Industry and programmes

- WPIC Platinum Quarterly Q4 2025. https://platinuminvestment.com/files/473349/WPIC_Platinum_Quarterly_Q4_2025.pdf
- Southern Palladium Bengwenyama assays (UG2 and Merensky grades). https://www.engineeringnews.co.za/article/southern-palladium-buoyed-by-positive-exploration-results-2023-03-10
- AstroForge. https://en.wikipedia.org/wiki/AstroForge ; Odin loss: https://www.space.com/space-exploration/private-spaceflight/hope-is-all-but-lost-for-private-asteroid-probe-in-deep-space-the-chance-of-talking-with-odin-is-minimal ; IM-3 status: https://en.wikipedia.org/wiki/IM-3
- Karman+ seed round and 2027 demo. https://aviationweek.com/space/commercial-space/karman-raises-20m-asteroid-mining-demo-2027 ; https://techcrunch.com/2025/02/19/karman-digs-up-20m-to-build-an-asteroid-mining-autonomous-spacecraft
- Planetary Resources. https://en.wikipedia.org/wiki/Planetary_Resources
- Deep Space Industries. https://en.wikipedia.org/wiki/Deep_Space_Industries
- Psyche mission status. https://en.wikipedia.org/wiki/Psyche_(spacecraft)
- Tianwen-2 status. https://en.wikipedia.org/wiki/Tianwen-2
