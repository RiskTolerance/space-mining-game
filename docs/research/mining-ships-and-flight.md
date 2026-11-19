# Mining ships and flight

What a real crewed asteroid-mining tug would need, how those needs shape it, and how such a craft would really fly near small rocks. The aim is to ground the Prospector (16 m tug, 60 t hold, 80 m mining laser) and its flight model in `server/src/game/world.rs` in real engineering, and to mark where the game should bend for fun.

Researched 2026-11-19. Confidence tags: **[P]** published value (see Sources), **[A]** my own arithmetic (shown or reproducible from stated inputs), **[S]** speculation or design judgement, **[R]** recalled from general knowledge and not re-verified this session (the shared web-search budget ran out partway through).

## TL;DR

- **Straight-line Newtonian flight is correct inside a belt cluster.** At 2.7 AU the orbital period is 4.44 years (mean motion n = 4.5×10⁻⁸ rad/s). The Hill/Clohessy–Wiltshire tidal acceleration is 6×10⁻¹² m/s² per km of offset, which adds well under a millimetre of drift per hour. Ignore orbital mechanics. **[A]**
- **Rock gravity is negligible below about 1 km.** Escape velocity from a 30 m stony rock is about 1.8 cm/s, and from a 100 m rock about 6 cm/s. What matters near a small rock is its _spin_: many small asteroids rotate in minutes, and NASA's boulder-capture plan matched the asteroid's spin before descending. **[A][P]**
- **Real proximity speeds are tiny.** OSIRIS-REx touched Bennu at 10 cm/s, ARRM planned less than 5 cm/s at contact, and Philae bounced off a comet at 38 cm/s, just under the 44 cm/s escape speed. The game moves at 50–150 m/s among rocks, roughly 1,000× faster. **[P]**
- **The current accelerations are fighter-jet levels.** The game uses 30 m/s² (3.1 g) as the cruise thrust and 90 m/s² (9.2 g) when boosting. A plausible 150 kN hydrolox tug gets 3.3 m/s² (0.34 g) empty and 1.4 m/s² (0.15 g) with a full hold. **[A]**
- **The field is small enough that realistic thrust still plays well.** A 2 km brachistochrone (accelerate to the midpoint, flip, brake) takes 52 s at 3 m/s² and 89 s at 1 m/s². The current game crosses 2 km in about 40 s. **[A]**
- **Loading cargo matters more than the game shows.** On a realistic tug, 60 t of cargo more than doubles the mass: 45 t becomes 105 t, so acceleration drops to 0.43×. The game's penalty is 1/1.75 = 0.57×. **[A]**
- **Use water as the propellant source.** Water electrolysed on the mothership into LOX/LH2 gives about 450 s Isp. A 2 km haul at 3 m/s² costs about 5.8 t of propellant, so each 60 t ice load returns roughly ten times what it burned. Electric propulsion (2,000–5,000 s) is far too weak: about 6 N per 100 kWe, so a 2 km trip would take over 3 hours. **[A][P]**
- **Mining rates are roughly 10⁵ times too fast.** Sublimating ice takes about 3 MJ/kg, so the game's 8 t/s of ice implies a roughly 24 GW beam. A realistic 150 kW laser sublimates about 180 kg/h. Real mining would be laser-assisted cutting plus grabbing and bagging, done by arms within a few metres of the rock. **[A][P]**
- **Heat, not power, drives the shape.** A laser running on around 350 kWe sheds about 200 kW of low-temperature heat, which needs about 250 m² of 300 K radiator. Dumping it into a water sublimator costs only about 250 kg/h of mined ice. **[A]**
- **Keep** Newtonian motion, flip-and-burn and ignoring rock gravity. **Bend** thrust (2–3× real), flip speed, mining speed and field density. Replace the hidden linear drag with an explicit, in-fiction flight assist. **[S]**

## 1. What a crewed mining tug needs

### Crew station and life support

The Apollo LM is the closest flown analogue: two crew standing, 6.7 m³ cabin, designed for 45 hours and later stretched to 75 hours. On Apollo 13 it kept three people alive for 90 hours. The ascent stage was 2,150 kg dry. **[P]** Consumables for 2 crew × 4 days come to only a few tens of kilograms of O₂, water and food **[R]**, so endurance is limited by power and CO₂ scrubbing, not stores. A tug that returns to the Meridian every few hours needs a **12 h sortie with a 72 h survival reserve**. **[S]** A solar-storm shelter would cost tonnes of water or polyethylene, so tugs would rely on recall to the mothership instead. That makes a natural "storm warning, everyone home" event. **[S]**

### Propulsion and attitude control

Every crewed vehicle splits translation and rotation between a main engine and an RCS. The LM had a 45 kN throttleable descent engine (10–60% throttle, 311 s Isp), a 16 kN ascent engine and sixteen 440 N RCS thrusters in four quads (290 s). **[P]** The Shuttle had two 26.7 kN OMS engines and 44 RCS jets, including verniers for fine pointing. **[P]** The MMU put translation on the left hand controller and rotation on the right, ran 24 nitrogen jets on 11.8 kg of gas for about 33–40 m/s of Δv, and had an automatic attitude hold. **[P]** That is a ready-made control scheme for the game.

Reaction wheels and CMGs give clean, plume-free fine pointing, which suits holding a laser on a spot. They are too weak to flip a 100 t tug quickly. **[A]** With an assumed ~300 N·m CMG **[R]**, a 180° flip of the empty tug takes about 200 s. Two 2 kN RCS jets on 7 m arms do it in about 21 s, and gimballing a 150 kN engine 5° does it in about 12 s (19 s loaded). **[A]** For this estimate the inertia is treated as a 16 m rod: about 1×10⁶ kg·m² empty and up to 2.2×10⁶ loaded.

### Power

Sunlight at 2.7 AU is 1361/2.7² ≈ **187 W/m²**, giving about 48 W per m² of 30%-efficient array. **[A]** Psyche's 75 m² of array produces about 20 kW at 1 AU but only 2.3 kW at the asteroid, around 3 AU. **[P]** Solar power is therefore only a keep-alive source here. The candidates:

| Source                    | Numbers                                                                                                                              | Fit for a tug                                                                                                   |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------- |
| Solar                     | ~10 kW needs ~210 m² at 2.7 AU **[A]**                                                                                               | Keep-alive only                                                                                                 |
| Fission (Kilopower-class) | ~1,500 kg for 10 kWe (~150 kg/kWe) **[P]**                                                                                           | Too heavy for laser power; needs a shadow shield                                                                |
| H₂/O₂ fuel cells          | Shuttle: three cells, 21 kW continuous, 36 kW peak, product water drunk by the crew **[P]**; about 0.46 kg reactants per kWh **[A]** | **Baseline power.** A 12 h sortie at 15 kW uses about 80 kg of reactants, fed from the propellant tanks **[A]** |
| Batteries                 | ~150 Wh/kg pack **[R]**; 15 minutes of a 350 kWe laser needs about 0.6 t **[A]**                                                     | **Laser bursts**, recharged at the Meridian                                                                     |

### Thermal control

The laser drives thermal design. Fibre and diode lasers run at roughly 40–50% wall-plug efficiency **[R]**, so a 150 kW beam means about 200 kW of waste heat at near room temperature. A two-sided radiator at 300 K (ε = 0.88) rejects about 808 W/m², so that heat needs **about 250 m²**. At 500 K it would need only 32 m². **[A]** For comparison, the ISS's full external system rejects up to 70 kW through six large deployable radiators **[P]**, and that is less than half of one laser tug's load. The way out is the method Apollo used: **evaporate water**. Sublimating ice absorbs 2.83 MJ/kg, so 200 kW boils off about 250 kg/h. **[A]** A tug that mines ice can afford to spend some of it on cooling, and a full ice hold is also a large thermal sink. The fixed radiators then only handle the 15–20 kW baseline load, about 20–25 m² of body-mounted panel. **[A][S]**

### Sensors: what each one tells you about a rock

| Sensor                             | Flown example                              | What it tells a prospector                                                                                                                     |
| ---------------------------------- | ------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| Visible/multispectral cameras      | OCAMS (OSIRIS-REx) **[P]**                 | Shape, boulders and albedo. Dark means carbonaceous (water-bearing); bright means stony or icy                                                 |
| Scanning LIDAR                     | OLA (OSIRIS-REx), ARRM 3D LIDAR **[P]**    | Centimetre-level range and shape, terrain-relative navigation and spin state, which the docking autopilot needs                                |
| Radar                              | **[R]** Rosetta CONSERT radio sounding     | Range and range-rate at kilometres; low-frequency sounding distinguishes a monolith from a rubble pile                                         |
| VNIR spectrometer, 0.4–4.3 µm      | OVIRS **[P]**                              | Minerals, hydrated minerals (the 3 µm water band) and organics, from the top microns of the surface                                            |
| Thermal-IR spectrometer, 4–50 µm   | OTES **[P]**                               | Silicates and carbonates. Thermal inertia separates loose dust from bare rock, which tells you whether you can anchor                          |
| Gamma-ray and neutron spectrometer | Dawn GRaND **[P]**                         | Bulk Fe, Si, Mg, O, K, Th and U, plus **hydrogen (buried ice) down to decimetres or a metre**. Coarse spatial resolution and slow to integrate |
| X-ray fluorescence                 | REXIS, 0.3–7.5 keV, sun-excited **[P]**    | Surface elemental abundances, for example Fe/Ni versus silicate                                                                                |
| LIBS (laser-induced breakdown)     | **[R]** ChemCam reads spots about 7 m away | **The mining laser doubles as a spectrometer**: each pulse reads out the composition of the spot it hits                                       |

Asteroid class correlates with position in the belt. S-types dominate inside 2.5 AU, M-types (metal) peak near 2.7 AU, and C-types dominate the outer belt. **[P]** The game's "ice near, iron middle, platinum deep" layout is a level-design convention rather than belt structure, which is fine.

### Mining tools: what the missions taught

| System                                                 | What happened                                                                                                                                                                                                                                                                                                                              | Lesson for the Prospector                                                                       |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------- |
| **Philae harpoons, ice screws and hold-down thruster** | Harpoons designed to fire at 70 m/s did not fire. The cold-gas thruster had failed its pre-separation check. The ice screws hit surface too hard to penetrate. Philae rebounded at 38 cm/s (escape ≈ 44 cm/s), flew for about 2 h up to about 1 km high, and ended up tilted in shadow. **[P]**                                            | Never trust one anchoring method. Expect surfaces both harder and softer than predicted         |
| **OSIRIS-REx TAGSAM**                                  | Head on a 3.35 m arm, contact at 10 cm/s for under 5 s, nitrogen burst to fluidise regolith, 121.6 g collected. The head sank about 0.5 m: Bennu's surface behaved "like a ball pit", and the spacecraft might have kept sinking. **[P]**                                                                                                  | Rubble surfaces offer almost no resistance. Contact forces are tiny, and you push yourself away |
| **Hayabusa2**                                          | A 5 g tantalum bullet fired at 300 m/s into a sampler horn. The Small Carry-on Impactor (2.5 kg copper, 4.5 kg HMX charge) dug a crater about 10–14 m across. **[P]**                                                                                                                                                                      | Kinetic excavation is cheap in microgravity                                                     |
| **ARRM Option B** (cancelled 2017)                     | Two 7-DOF arms with JPL microspine grippers ("hundreds of fishhook-like spines"), three 3-DOF contact legs on linear actuators that absorb the landing and push off afterwards, and a drill for final anchoring. About 1 N of net thrust held it down during work. Boulder up to about 20 t. **[P]**                                       | The best real template for the Prospector's tool end                                            |
| **ARRM Option A**                                      | A 15 m inflatable bag to swallow a whole asteroid up to 8 m across and about 500 t, assumed to spin as fast as once every 2 minutes. **[P]**                                                                                                                                                                                               | Bags handle tumbling, low-strength targets                                                      |
| **TransAstra Mini, Honey and Queen Bee**               | "Optical mining": concentrated sunlight spalls rock and drives out water inside an inflatable bag. Mini Bee is about 250 kg; Honey Bee and Queen Bee would take 10 m and 40 m asteroids. The APIS study proposed 100 t of water from one Falcon 9 launch. **[P]**                                                                          | Beamed heat plus containment is a real, funded concept                                          |
| **Laser ablation lab work**                            | Strathclyde ablated olivine in vacuum with a 90 W laser. Ablation products deposit on the optics. **[P]**                                                                                                                                                                                                                                  | Standoff distance and optics protection shape the laser end                                     |
| **AstroForge**                                         | Odin launched 26 Feb 2025 toward asteroid 2022 OB5 and was lost after about 20 hours. Vestri is meant to land on the same body to assess platinum-group metals and was slated to ride Intuitive Machines' IM-3. Its status as of November 2026 is not confirmed. **[P]**                                                                   | Commercial platinum-group-metal prospecting is still pre-first-contact                          |
| **DSI and Planetary Resources**                        | DSI planned FireFly (25 kg prospector), DragonFly (sample return) and Harvestor (mining) in 2013. Its later Prospector-1 used the Comet steam thruster (about 175–185 s, 17 mN). Planetary Resources planned Arkyd-100, -200 and -300 ("Rendezvous Prospector") and flew Arkyd-6, a 6U cubesat with a mid-wave IR imager, in 2018. **[P]** | The name "Prospector" has real heritage (DSI)                                                   |

**Mining energy [A].** Ice needs about 3.05 MJ/kg (warming from 150 K plus 2.83 MJ/kg sublimation). Iron needs about 1.2 MJ/kg to melt and about 8.3 MJ/kg to vaporise. A 150 kW beam therefore sublimates about 180 kg/h of ice, and a full hold would take about 340 h. Cutting kerfs to free whole blocks (ablating about 3% of the block) brings that down to roughly 10 h. The game's 8 t/s implies about 24 GW. Real tugs would cut, anchor, grab and bag at arm's reach. The 80 m beam that delivers ore straight to the hold is the least realistic part of the current loop, after field density.

### Cargo handling, docking and comms

- **Hold volume.** 60 t of nickel-iron rubble is about 13 m³, but 60 t of ice rubble is **about 110 m³** (at 0.55 t/m³). **[A]** Ice sets the size of the hold. Metal sets the structural strength and the CoM shift.
- **Hold types.** An internal hold keeps the CoM on axis but is dead mass when empty. An external bag or pod is light and swappable but moves the CoM. A towed load on a tether brings snap and slack dynamics that make every burn a hazard. **[S]** The best compromise is a **rigid, swappable ore cassette** slung on the thrust axis and exchanged by the mothership's arm.
- **Berthing.** Canadarm2 is 17.6 m long with 7 DOF and is rated for 116 t payloads. Its latching end effector snares a grapple pin, which is how Dragon, Cygnus and HTV were captured. **[P]** A loaded Prospector of about 105 t is within that class.
- **ISS approach rules.** A 4 × 2 × 2 km approach ellipsoid, inside which trajectories must stay passively safe for 24 h, and a 200 m keep-out sphere that needs explicit clearance to enter. **[P]** In an early profile, Dragon held at about 250 m, 30 m and 10 m before the arm grappled it. **[P]**
- **Comms.** Earth is 1.7–3.7 AU away, a 14–31 minute one-way light delay **[A]**, so the Meridian is mission control. Locally, rocks can block line of sight between tug and mothership. **[S]**

## 2. How the functions shape the form

1. **The thrust line runs through the loaded CoM.** The main engine gimbals to trim. Each 0.5 m of lateral cargo offset in a 105 t tug moves the CoM about 0.29 m and needs about 2° of gimbal at 150 kN. **[A]** Ore therefore sits **on the axis**, in compartments or a cassette, never in a side pod. Uneven fill of loose rubble shifts mid-burn, so the tug needs a "settle the load" pulse before a hard burn. **[S]**
2. **The CoM moves along the axis as the hold fills.** This is harmless for main thrust but changes the RCS lever arms. Put the RCS quads on **outriggers at the nose and tail** for maximum leverage, as the LM's four quads were. **[P][S]**
3. **The tool end is a work envelope**: a laser turret, two arms and contact legs, all at the nose. Booms keep the arms clear of the hull and give the sensors a view of the work face. ARRM mounted its wide-angle camera and LIDAR on the nadir deck facing the boulder, and its narrow-field cameras on a 2-axis gimbal. **[P]**
4. **The cab sees the work, not the stars.** The LM dropped heavy windows and seats and gave a standing crew small triangular windows angled at the landing site. **[P]** A mining cab gets forward and downward windows over the arm envelope, offset from the beam line, with shutters against spall and plume. Everything else is seen through cameras. **[S]**
5. **Radiators sit edge-on to the work face**, because a laser-heated rock is a hot infrared source. Sunlight at 2.7 AU is weak enough to matter little. Without a reactor there is no shadow shield, so the cab can sit forward near the work. **[S]**
6. **Liquid hydrogen is bulky.** 18 t of hydrolox occupies about 50 m³, compared with about 22 m³ for methalox. **[A]** Saddle tanks of LH₂ along the hold also act as micrometeoroid and radiation side-shielding. **[S]**
7. **No streamlining. Everything is trusses, tanks and blocky modules**, the Expanse look for real reasons.

## 3. Mass and propulsion budget

### Dry mass estimate (all [S], anchored on the LM, Dragon and ARRM)

| Item                                                                      | t        |
| ------------------------------------------------------------------------- | -------- |
| Pressurised cab for 2 crew, life support, avionics, windows, docking port | 5.0      |
| Spine truss, contact legs, grapple fixture                                | 4.0      |
| Ore cassette or hold, about 110 m³, insulated, with auger                 | 3.0      |
| Main engine and gimbal, hydrolox tankage (LH₂ tanks are heavy)            | 3.5      |
| RCS: 16 × 2 kN, plus feed                                                 | 0.6      |
| Power: 3 × 10 kW fuel cells, 250 kWh battery, power distribution          | 2.6      |
| Laser (150 kW beam) with turret and optics                                | 2.0      |
| Thermal: about 25 m² radiators, pumps, sublimator                         | 0.6      |
| Two 6 m 7-DOF arms, microspine grippers, 4 harpoon anchors                | 1.0      |
| Sensors (LIDAR, radar, spectrometers, cameras)                            | 0.3      |
| Margin (about 15%)                                                        | 4.4      |
| **Dry**                                                                   | **≈ 27** |

For scale: the ARRM vehicle, with no crew and 11 t of xenon capacity, was about 5 t dry plus RCS propellant. **[P]**

### Tsiolkovsky table [A]

Dry 27 t, 18 t propellant, 60 t cargo. The reference haul is 2 km out empty and 2 km back loaded, each leg a 3 m/s² brachistochrone (155 m/s) plus 20 m/s for manoeuvring: about **350 m/s per round trip**.

| Drive                                 | Isp (s)     | Δv empty   | Δv loaded    | Propellant per haul | Hauls per tank | Note                                                                                                                             |
| ------------------------------------- | ----------- | ---------- | ------------ | ------------------- | -------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| Cold gas N₂                           | 70          | 351        | 129          | >18 t               | <1             | Fine-work RCS only (MMU)                                                                                                         |
| Water electrothermal or solar-thermal | 180         | 902        | 332          | 13.8 t              | 1.3            | Comet: 17 mN, a cubesat thruster **[P]**                                                                                         |
| Hypergolic                            | 315         | 1,578      | 581          | 8.1 t               | 2.2            | Storable, but must come from Earth                                                                                               |
| NTR on water                          | 320         | 1,603      | 590          | 8.0 t               | 2.3            | Modelled at 320 s **[P]**, no better than chemical, and adds a reactor                                                           |
| Methalox                              | 360         | 1,803      | 664          | 7.2 t               | 2.5            | Needs carbon from C-type rocks                                                                                                   |
| **Hydrolox from water**               | **450**     | **2,254**  | **830**      | **5.8 t**           | **3.1**        | Made by electrolysing mined ice (about 5 kWh per kg of water **[A]**)                                                            |
| NTR on hydrogen                       | 900         | 4,509      | 1,660        | 2.9 t               | 6.2            | Solid-core 850–1,000 s. NERVA was 334 kN and about 6.8 t. DRACO was cancelled in 2025 **[P]**                                    |
| Hall or ion                           | 2,000–5,000 | 10–25 km/s | 3.7–9.2 km/s | 0.5–1.3 t           | 14–34          | **About 62 mN per kW** (Psyche SPT-140: 280 mN at 4.5 kW) **[P]**. 100 kWe gives 6 N, 6×10⁻⁵ m/s² loaded, and **3.2 h** for 2 km |

**Speed costs ice** (hydrolox, 2 km each way) **[A]**:

| Acceleration                       | Round-trip time | Propellant |
| ---------------------------------- | --------------- | ---------- |
| 1 m/s²                             | 179 s           | 3.7 t      |
| 3 m/s²                             | 103 s           | 5.8 t      |
| 10 m/s²                            | 57 s            | 9.8 t      |
| 30 m/s² (the game's cruise thrust) | 33 s            | 15.8 t     |

**Accelerations with a 150 kN main engine [A]:** 3.3 m/s² (0.34 g) empty with full tanks, 5.2 m/s² near-dry, and **1.4 m/s² (0.15 g) loaded**. RCS at 4 × 2 kN per axis gives 0.18 m/s² empty and 0.08 m/s² loaded.

## 4. Flight dynamics near asteroids

**Local frame [A].** Period at 2.7 AU is 4.44 yr, n = 4.49×10⁻⁸ rad/s, and orbital speed is 18.1 km/s. The tidal term 3n²x is 6×10⁻¹² m/s² at 1 km and adds about 0.04 mm of drift in an hour. The Coriolis term at 150 m/s adds about 24 mm over 60 s. Solar radiation pressure on 100 m² is about 10⁻⁴ N. The Clohessy–Wiltshire equations apply to small separations from a circular reference orbit **[P]**, and at these scales the solution is simply a straight line.

**Asteroid gravity [A]** (spheres, density in g/cm³):

| Diameter | Stony (2.5): surface g | Escape velocity | Fall 10 m from rest |
| -------- | ---------------------- | --------------- | ------------------- |
| 10 m     | 3.5×10⁻⁶ m/s²          | 0.6 cm/s        | 40 min              |
| 30 m     | 1.0×10⁻⁵               | 1.8 cm/s        | 23 min              |
| 100 m    | 3.5×10⁻⁵               | 5.9 cm/s        | 13 min              |
| 1 km     | 3.5×10⁻⁴               | 59 cm/s         | 4 min               |
| 10 km    | 3.5×10⁻³               | 5.9 m/s         | 1.3 min             |

Icy rubble at 1.2 g/cm³ gives about 0.7× these speeds, metal at 5.0 about 1.4×. An orbit at twice the radius takes **4–9 h whatever the size**, so tugs hover rather than orbit. Gravity only matters for rocks of a kilometre and up, and even then mostly for loose debris.

**Spin.** Bodies larger than about 150–200 m rarely spin faster than about 2.2 h (the rubble-pile spin barrier). Smaller ones often do, with hundreds spinning in under 5 minutes, and some slow rotators tumble. **[P]** ARRM assumed periods as short as 2 minutes for small targets, and its vehicle matched the asteroid's spin at a waypoint before descending. **[P]** For a 20 m rock **[A]**:

| Spin period | Surface speed | Acceleration needed to co-rotate 40 m off the surface |
| ----------- | ------------- | ----------------------------------------------------- |
| 2 min       | 0.5 m/s       | 0.14 m/s²                                             |
| 10 min      | 0.1 m/s       | 5×10⁻³ m/s²                                           |
| 2.2 h       | 0.008 m/s     | 3×10⁻⁵ m/s²                                           |

Matching spin is cheap in thrust but demanding in control, which makes it a good assist mode.

**Brachistochrone, t = 2√(d/a) and v_peak = √(ad) [A]:**

| Distance | 0.1 m/s²     | 1 m/s²      | 3 m/s²      | 10 m/s²    | 30 m/s²    |
| -------- | ------------ | ----------- | ----------- | ---------- | ---------- |
| 100 m    | 63 s / 3 m/s | 20 s / 10   | 12 s / 17   | 6 s / 32   | 4 s / 55   |
| 1 km     | 200 s / 10   | 63 s / 32   | 37 s / 55   | 20 s / 100 | 12 s / 173 |
| 2.5 km   | 316 s / 16   | 100 s / 50  | 58 s / 87   | 32 s / 158 | 18 s / 274 |
| 10 km    | 632 s / 32   | 200 s / 100 | 115 s / 173 | 63 s / 316 | 37 s / 548 |

**Plume impingement.** ARRM forbade thrusting toward the surface below 20 m "to prevent pluming contamination and debris creation". It let the contact legs absorb the arrival, and at Itokawa expected a residual velocity under 5 cm/s. **[P]** OSIRIS-REx kept thruster firings minimal before contact to limit hydrazine contamination. **[P]** With escape velocities of centimetres per second, any regolith the exhaust kicks up either leaves for good or hangs around in hours-long orbits, fouling optics, windows and radiators. **[A][S]**

**Realistic speeds near a rock.** ARRM's survey flybys passed at about 1 km, slowing from 1.0 m/s to 0.1 m/s; it descended from a 20 m hold, and contact was a few cm/s. **[P]** Real pilots would use 1–10 m/s in open space within a cluster, less than 1 m/s inside 100 m, and centimetres per second at contact. **[S]**

**Human factors.** Untrained but motivated subjects tolerated about 20 g for under 10 s, 10 g for 1 min and 6 g for 10 min in ±Gx (chest-to-back) (NASA TN D-337). A typical person blacks out around 5 g in +Gz (head-to-foot), or 9 g with a g-suit, and tolerates only 2–3 g of −Gz. **[P]** NASA-STD-3001 sets sustained limits by axis (V2 6064) and vibration limits (V2 6093) **[P]**. I could not extract the tabulated values. A work vehicle should therefore seat the crew so burns are eyeballs-in, cruise at 0.5 g or less so crew can still work controls and arms, and allow up to about 1.5 g for minutes. The game's 3 g cruise and 9 g boost are far outside working comfort. At 9 g a loaded tug's thrust structure would also carry about 9 MN instead of about 0.15 MN. **[A][S]** Windows give the cab its view of the work, and cameras plus LIDAR give everything else, which justifies the third-person view as a composited hull-camera feed. **[S]**

**Piloting aids that exist.** MMU attitude hold **[P]**. ISS approach ellipsoid, keep-out sphere and hold points **[P]**. Range and range-rate as "the dominant parameters" of visiting-vehicle safety **[P]**. Shuttle-era range/range-rate braking gates **[R]**. ARRM's home point at 5 km, matched-spin hold, vertical descent to a 20 m waypoint and no-plume final descent **[P]**.

## Implications for the game

### Keep

- **Straight-line Newtonian motion, no orbits, no rock gravity.** This is physically correct at these scales. **[A]**
- **Flip-and-burn braking** with the drive turning behind the thrust. This is how a main engine works.
- **A full hold makes the tug sluggish.** It is real, and should be stronger (see below).
- **60 t hold and 16 m tug.** Plausible, as long as the hold is about 110 m³ for ice.
- **80 m mining range.** It is not a diffraction limit: a 30 cm aperture focuses to under a millimetre at 80 m. **[A]** Present it as the beam director's focus range and the ejecta-safe standoff.
- **Third-person camera.** In fiction it is a composite of hull cameras and LIDAR, which is how real arm operators work.

### Bend (each with in-fiction justification)

- **Field density.** The real belt averages about 966,000 km between bodies. **[P]** _Fiction:_ the Meridian parked beside a young rotational-breakup swarm like P/2013 R3, which split into 13 or more pieces drifting apart at 0.2–0.5 m/s. **[P]** Optionally give rocks deterministic slow spin and drift, which is cheap to compute on both server and client.
- **Thrust about 2× real on the main drive, 5–10× on RCS.** Main drive 6 m/s² empty (0.6 g), RCS translation about 1 m/s². _Fiction:_ a two-engine cluster and uprated RCS jets. Still learnable, and still under a minute per 2 km.
- **Hard burn (Shift).** 2× rather than 3×, about 12 m/s² (1.2 g) empty, with heavier propellant use if propellant is tracked. _Fiction:_ overthrottle at 120% plus RCS assist; crew rated to 1.5 g for minutes. Add camera shake and vibration.
- **Flips in 2–4 s instead of 15–45 s.** _Fiction:_ gimbal-plus-RCS "snap flip". Scale flip time with the load (about 1.5× slower when full).
- **Mining time-compressed by about 5,000× (kerf-cutting) to 10⁵× (pure sublimation).** _Fiction:_ the laser spalls rather than vaporises and a catch-cone gathers the ejecta. The game simply skips the cut-anchor-bag hours. Alternatively, make mining a "park and anchor" activity at arm's reach, which is more real and opens co-op roles (one tug holds the rock's spin, another cuts).
- **Proximity speeds about 30–100× real.** See the speed-gate assist below.
- **Collisions.** Bounce below about 2 m/s, damage above. (At 50 m/s a 45 t tug carries about 56 MJ. **[A]**)
- **Unloading.** Change it from 2 s to a 10–15 s cassette swap by the Meridian's arm. _Fiction:_ the Canadarm2-class arm grapples the tug and swaps the pod.

### Flight-assist modes to add

1. **Two-tier thrust.** WASD/QE fire RCS translation in any direction without turning; Shift lights the main drive, so the tug turns its tail to the burn. _Fiction:_ every real crewed craft splits main engine and RCS (LM, Shuttle, Dragon).
2. **Rate damping and attitude hold**, on by default. _Fiction:_ the MMU's automatic attitude hold.
3. **Velocity hold ("kill-rel") instead of LINEAR_DRAG.** With no input, the computer nulls velocity relative to the current reference (target rock, mothership, or the field's mean frame) at **RCS or main acceleration, not exponentially**, and spends propellant doing it. It can be toggled off for pure Newtonian flight. _Fiction:_ station-keeping autopilot.
4. **Brake-to-target.** Computes when to flip and burn to stop at the standoff and draws a ghost trajectory with a "flip now" marker. _Fiction:_ range/range-rate guidance.
5. **Speed gates.** Maximum closing speed scales with range, for example 30 m/s beyond 200 m, 10 m/s at 200–50 m, 3 m/s at 50–10 m and 1 m/s at contact. Real equivalents are about 1, 0.1–0.3 and 0.05 m/s. Override with Shift and a warning tone. _Fiction:_ the Meridian's ops rules, built on ISS-style gates.
6. **Spin-match.** Locks the reference frame to the rock's rotation so the work face stays still. _Fiction:_ ARRM's matched-spin hold.
7. **No-plume zone.** Within about 20 m of the surface, the computer refuses to fire the main drive at the rock. Doing it anyway raises a dust cloud that blinds sensors and cuts mining yield for a while. _Fiction:_ the ARRM rule and Bennu's "ball pit" surface.
8. **Mothership approach corridor.** A 200 m keep-out sphere around the Meridian needing clearance, hold points at about 30 m and 10 m, then arm capture. _Fiction:_ ISS approach ellipsoid and keep-out sphere, Dragon's hold points.
9. **Cargo trim indicator.** Shows the gimbal trim angle. An uneven fill causes slight yaw during hard burns until it is trimmed. _Fiction:_ gimballed engine trim.

### Prospector spec

|                     | Recommended                                                                                                                                                           |
| ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Crew                | 2 seats (pilot and mining tech), flyable solo; seats face the tool end so burns are eyeballs-in                                                                       |
| Size                | 16 m long × about 8 m wide over the saddle tanks; radiators body-mounted                                                                                              |
| Mass                | 27 t dry, 45 t wet (18 t hydrolox), **105 t loaded** (60 t ore)                                                                                                       |
| Main drive          | 1 × 150 kN LOX/LH₂ (450 s), throttle 20–100%, ±6° gimbal; propellant electrolysed from ice on the Meridian                                                            |
| RCS                 | 16 × 2 kN gaseous O₂/H₂ on nose and tail outriggers **[S]**; CMGs for fine laser pointing                                                                             |
| Acceleration (real) | Main: 3.3 m/s² empty, 1.4 m/s² loaded. RCS: 0.18 / 0.08 m/s²                                                                                                          |
| Acceleration (game) | Main: 6 m/s² empty, about 2.6 m/s² loaded. Hard burn ×2. RCS about 1 m/s²                                                                                             |
| Δv                  | 2.25 km/s empty, 0.83 km/s loaded; about 3 hauls of 2 km per tank                                                                                                     |
| Power               | 3 × 10 kW fuel cells (baseline 15 kW), 250 kWh battery for the laser, small solar wings for keep-alive (about 2–3 kW)                                                 |
| Thermal             | About 25 m² of radiator for the baseline load; open-cycle water sublimator for laser waste heat (about 250 kg/h at full beam)                                         |
| Endurance           | 12 h sortie, 72 h survival; solar storms mean recall to the Meridian                                                                                                  |
| Sensors             | LIDAR, radar (with sounding), multispectral cameras, VNIR and thermal-IR spectrometers, gamma-ray/neutron spectrometer, LIBS through the mining laser, XRF on the arm |
| Tools               | 150 kW cutting laser (80 m focus range), 2 × 6 m 7-DOF arms with microspine grippers, 3 contact legs, 4 harpoon anchors (redundant initiators)                        |
| Cargo               | 60 t, about 110 m³ swappable ore cassette on the thrust axis                                                                                                          |
| Docking             | Dorsal grapple fixture for the Meridian's arm, and a docking port above the cab                                                                                       |

Layout, nose (−Z) to tail (+Z):

```
 -Z  NOSE / TOOL END
 ┌────────────────────────────────────────────────────────────┐
 │ laser turret + LIDAR/LIBS telescope (2-axis gimbal)        │  ← work face
 │ arms (2× 7-DOF) │ contact legs ×3 │ harpoons ×4 │ RCS quad │
 ├────────────────────────────────────────────────────────────┤
 │ CAB: 2 seats facing −Z, windows forward + down over arms,  │
 │      shutters; dorsal docking port + grapple pin           │
 │ fuel cells · battery · avionics · water sublimator         │
 ├──────────┬──────────────────────────────────┬──────────────┤
 │ LH2      │  ORE CASSETTE ~110 m³ (on axis)  │       LH2    │  ← CoM here
 │ saddle   │  swapped by Meridian's arm       │     saddle   │    (empty and
 │ tank     │  radiators on outer faces, edge- │       tank   │     loaded)
 │          │  on to the work face             │              │
 ├──────────┴──────────────────────────────────┴──────────────┤
 │ LOX tank (on axis) · keep-alive solar wings (folded)       │
 │ RCS quad on outriggers                                     │
 │ 150 kN gimballed main engine                               │  ← Drive
 └────────────────────────────────────────────────────────────┘
 +Z  TAIL
```

### Current constants vs reality

| Constant (world.rs)       | Game                           | Realistic                                        | Recommendation                                                                 |
| ------------------------- | ------------------------------ | ------------------------------------------------ | ------------------------------------------------------------------------------ |
| `THRUST_ACCEL`            | 30 m/s² (3.1 g)                | 3.3 m/s² main (empty); RCS 0.18                  | **Change** to about 6 main and about 1 RCS (two tiers)                         |
| `BOOST_FACTOR`            | 3 (90 m/s², 9.2 g)             | Hard burn ≤ about 1.5 g                          | **Change** to 2                                                                |
| `LINEAR_DRAG`             | 0.6/s (top speed 50 / 150 m/s) | None                                             | **Replace** with velocity-hold assist at finite deceleration, plus speed gates |
| `LADEN_PENALTY`           | 0.75 (÷1.75)                   | 105/45 → ÷2.33                                   | **Change** to 1.33, or derive from masses                                      |
| `TURN_RATE`               | 4/s (95% of a turn in 0.75 s)  | 180° in 12–45 s                                  | **Bend**: 2–4 s flips, slower when loaded                                      |
| `SHIP_RADIUS`             | 6 m                            | About 8 m bounding sphere for a 16 m hull        | Keep, or 7 m                                                                   |
| `BOUNCE`                  | 0.3 at any speed               | Contact more than about 1 m/s is a crash         | Keep below about 2 m/s, damage above                                           |
| `MINING_RANGE`            | 80 m                           | Arms reach under 10 m; laser could reach farther | **Keep** (in-fiction focus range)                                              |
| `mining_rate`             | 8 / 5 / 2.5 t/s                | About 0.00005 t/s ice (150 kW)                   | Keep (concession), maybe halve                                                 |
| `CARGO_CAPACITY`          | 60 t                           | Plausible                                        | **Keep**                                                                       |
| `DELIVERY_RATE`           | 30 t/s                         | Minutes per pod swap                             | Bend to a 10–15 s swap                                                         |
| `DEPART_ACCEL` (Meridian) | 60 m/s² (6 g)                  | A 400 m ship would manage well under 1 g         | Flag for the mothership study                                                  |

## Open questions

- Should propellant be tracked? It is the most "real" loop available (speed costs ice, and ice is fuel), but it adds bookkeeping.
- Mining fiction: keep the 80 m beam, or move to anchor-and-arm mining for more co-op depth?
- Should rocks spin and drift? This is realistic and visually rich, and only needs deterministic per-rock spin and drift parameters, but it affects targeting, collisions and the "field sent once" protocol.
- How strong should the default assist be: velocity hold on by default with a "Newtonian" toggle, or the reverse?
- Values I could not verify this session: NASA-STD-3001 tabulated g-limits, ISS final-approach and contact velocities, Shuttle braking-gate values, CMG torque, LIBS range, and laser spallation versus ablation efficiency.

## Sources

- [NASA: Asteroid Redirect Robotic Mission, Robotic Boulder Capture Option Overview (Mazanek et al., 2015)](https://ntrs.nasa.gov/api/citations/20150001241/downloads/20150001241.pdf)
- [Asteroid Redirect Mission (Wikipedia)](https://en.wikipedia.org/wiki/Asteroid_Redirect_Mission)
- [Apollo Lunar Module (Wikipedia)](https://en.wikipedia.org/wiki/Apollo_Lunar_Module)
- [Manned Maneuvering Unit (Wikipedia)](https://en.wikipedia.org/wiki/Manned_Maneuvering_Unit)
- [Mobile Servicing System / Canadarm2 (Wikipedia)](https://en.wikipedia.org/wiki/Mobile_Servicing_System)
- [Space Shuttle orbiter (Wikipedia)](https://en.wikipedia.org/wiki/Space_Shuttle_orbiter)
- [OSIRIS-REx (Wikipedia)](https://en.wikipedia.org/wiki/OSIRIS-REx)
- [Univ. of Arizona: Taking asteroid sample was like punching a ball pit (2022)](https://news.arizona.edu/news/osiris-rex-scientists-taking-asteroid-sample-was-punching-ball-pit)
- [Space.com: Asteroid Bennu nearly swallowed NASA's spacecraft](https://www.space.com/asteroid-bennu-nearly-ate-osiris-rex)
- [Hayabusa2 (Wikipedia)](https://en.wikipedia.org/wiki/Hayabusa2)
- [ESA: Earth vs. asteroids, humans strike back (Hayabusa2 SCI)](https://www.esa.int/Space_Safety/Hera/Earth_vs._asteroids_humans_strike_back)
- [Philae (Wikipedia)](<https://en.wikipedia.org/wiki/Philae_(spacecraft)>)
- [ESA: Rosetta and Philae one year since landing](https://www.esa.int/About_Us/ESAC/Rosetta_and_Philae_one_year_since_landing_on_a_comet)
- [NASA: Where did the Visiting Vehicle Requirements come from (Lane, 2015)](https://ntrs.nasa.gov/api/citations/20150018591/downloads/20150018591.pdf)
- [New Space Economy: How do spacecraft dock with the ISS](https://newspaceeconomy.ca/2024/09/05/how-do-spacecraft-dock-with-the-international-space-station/)
- [Spaceflight Now: Dragon rendezvous profile](https://spaceflightnow.com/falcon9/003/rendezvous.html)
- [G-force: human tolerance (Wikipedia, citing NASA TN D-337)](https://en.wikipedia.org/wiki/G-force)
- [NASA OCHMO technical brief: Acceleration](https://www.nasa.gov/sites/default/files/atoms/files/acceleration_technical_brief_ochmo.pdf)
- [NASA TM-20205008196: Artemis sustained translational acceleration limits](https://ntrs.nasa.gov/citations/20205008196)
- [Clohessy–Wiltshire equations (Wikipedia)](https://en.wikipedia.org/wiki/Clohessy%E2%80%93Wiltshire_equations)
- [Pan-STARRS extreme asteroids / spin barrier (arXiv 1810.11668)](https://arxiv.org/pdf/1810.11668)
- [Walsh, Rubble Pile Asteroids (arXiv 1810.01815)](https://arxiv.org/pdf/1810.01815)
- [P/2013 R3 (Wikipedia)](https://en.wikipedia.org/wiki/P/2013_R3)
- [Asteroid belt (Wikipedia)](https://en.wikipedia.org/wiki/Asteroid_belt)
- [Prettyman et al., GRaND at Vesta and Ceres (Caltech)](https://resolver.caltech.edu/CaltechAUTHORS:20180622-080449020)
- [Nuclear thermal rocket (Wikipedia)](https://en.wikipedia.org/wiki/Nuclear_thermal_rocket)
- [ANS Nuclear Technology: alternative-propellant NTR (water 320 s)](https://ans.org/pubs/journals/nt/article-52261)
- [NASA Kilopower media charts (2018)](https://www.nasa.gov/wp-content/uploads/2017/12/kilopower-media-event-charts-final-011618.pdf)
- [JPL: Psyche spacecraft](https://www.jpl.nasa.gov/press-kits/psyche/mission/spacecraft/)
- [Psyche (Wikipedia)](<https://en.wikipedia.org/wiki/Psyche_(spacecraft)>)
- [External Active Thermal Control System (Wikipedia)](https://en.wikipedia.org/wiki/External_Active_Thermal_Control_System)
- [Bradford/DSI: Performance of the Comet water propulsion system (SmallSat 2022)](https://static1.squarespace.com/static/603ed12be884730013401d7a/t/626bcf7265e32e1812caae98/1651490903933/SP2022_252+Performance+and+Capabilities+of+the+Comet+Water+Propulsion+System.pdf)
- [Spaceflight Now: Deep Space Industries fleet (2013)](https://spaceflightnow.com/news/n1301/22dsi/)
- [SatNews: Prospector-1 (2016)](https://satnews.com/2016/08/09/interplanetary-mining-mission-making-impressive-headway/)
- [Planetary Resources (Wikipedia)](https://en.wikipedia.org/wiki/Planetary_Resources)
- [eoPortal: Arkyd-6](https://www.eoportal.org/satellite-missions/arkyd-6)
- [NASA NIAC: Mini Bee prototype (TransAstra)](https://www.nasa.gov/general/mini-bee-prototype-to-demonstrate-the-apis-mission-architecture-and-optical-mining-technology)
- [NASA NIAC: APIS, 100 t of water from a single Falcon 9](https://www.nasa.gov/directorates/stmd/niac/niac-studies/apis-asteroid-provided-in-situ-supplies-100mt-of-water-from-a-single-falcon-9)
- [Universe Today: Robotic asteroid mining spacecraft wins NASA grant](https://www.universetoday.com/142524/robotic-asteroid-mining-spacecraft-wins-a-grant-from-nasa)
- [Strathclyde: Experimental analysis of laser-ablated plumes (Gibbings, Vasile et al.)](https://strathprints.strath.ac.uk/id/eprint/43207)
- [Space.com: Hope all but lost for Odin](https://www.space.com/space-exploration/private-spaceflight/hope-is-all-but-lost-for-private-asteroid-probe-in-deep-space-the-chance-of-talking-with-odin-is-minimal)
- [The Space Review: AstroForge](https://thespacereview.com/article/4955/1)
