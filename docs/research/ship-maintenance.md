# Ship maintenance and minigames

Scope: how real spacecraft systems fail and get fixed, what other games teach about making repair fun, and a proposal for original maintenance minigames on the Prospector tug plus the server-side system to drive them. This is a research note only. No project code was changed. Compiled 2026-11-19.

Confidence tags: **[H]** documented by an agency or several reputable outlets; **[M]** reported, but details differ between sources or come from one secondary source; **[L]** unconfirmed; **[C]** my own arithmetic (shown); **[R]** recalled from background knowledge and not re-checked this session. The web-search budget ran out partway through, so a few well-known incidents are [R] (their links are marked ‡ in Sources).

> **Update, later on 2026-11-19.** The crew is now two tugs with two seats each, a pilot and an engineer. This note was written assuming each tug had one pilot. The minigame designs still stand, but the pacing rules in "Maintenance system design" were tuned for a solo pilot: help is never required, no new faults land during a minigame, and maintenance takes 10–20% of play. With a dedicated engineer, faults can come more often and minigames can go deeper. A solo crew keeps the original rates. "Outside Job" no longer needs a second tug. See "Crew" in [README.md](README.md).

## TL;DR

- **Real failures start as trends, not alarms.** Crews notice a slope, diagnose by isolation (close hatches one at a time, fire jets one at a time, switch to the B side) and fix the problem with an improvisation that someone else worked out and read up to them: Apollo 13's taped scrubber, Apollo 17's fender made from maps, tea leaves to find a leak. That arc (notice, isolate, improvise, with help) is the game.
- **The best hooks for a mining tug** are laser optics fouled by the ablation plume, the laser's waste heat, hull leaks from ejecta and micrometeoroids, thrusters overheating during fine station-keeping (Starliner, 2024), dust in seals and mechanisms (Apollo), bit-flips during solar events, and ore shifting the centre of mass.
- **A small cabin bleeds fast.** In 12 m³, a 2 mm hole takes about 2.8 h to reach 70 kPa, a 1 cm hole about 7 min and a 2.5 cm hole about 1 min [C]. That is minigame time.
- **A fault must force a decision, not a chore:** fix it, work around it, push your luck or go home. Diagnosis is the fun part; keep the fix short.
- **Build these first:** Clean Optics, Heat Budget, Breaker Board and Pressure Hunt. All four work from the pilot's seat, and all tie wear to how the player mines.
- **On the server,** each ship gets a `ShipSystems` struct (wear from 0 to 1, staged faults, consumables). A fault director caps how many faults run at once, and clients act through a small `Maintain` command set. Everyone's sensor telemetry goes in the shared snapshot, which is what makes "read my gauges for me" co-op possible.

## Real failure modes

Five patterns recur, and they matter more for design than any single incident:

1. **A trend comes before the alarm.**
2. **Isolation is the main diagnostic tool.**
3. **Someone else holds the procedure.** The ground designs and tests the fix, then reads it up.
4. **Coupled systems cascade.**
5. **Sensors fail or lie too.**

### Life support

| Failure                           | Presents as                                                                                                    | Diagnosis and fix                                                       | Timescale                                               | Incident                                                                                                                                                                                                                                        |
| --------------------------------- | -------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| CO2 removal (CDRA, Vozdukh, LiOH) | ppCO2 creeps up. Headaches at 2.8–4.5 mmHg; fatigue and poor sleep above that. CO2 pools where airflow is poor | Regenerate the beds or swap canisters. CDRA zeolite dust fouls seals    | Hours to days. NASA's limit is 3 mmHg averaged over 1 h | ISS headache risk fell from about 3.3% to 1.6% per week once CO2 was held at or below 4 mmHg [H]. Apollo 13 peaked at 14.9 mmHg until the crew built the ground-designed "mailbox" adapter from canisters, a bag liner, hoses and duct tape [H] |
| O2 generator (electrolysis)       | Trips, smells                                                                                                  | Shut it down, ventilation off, masks, charcoal filter, parts from cargo | Days, buffered by tanks                                 | 2006: Elektron leaked KOH and an overheated gasket set off the smoke alarm. The crew masked up, ventilation was shut off, and the unit was repaired with parts from Progress [H]                                                                |
| O2 candle                         | Ignites                                                                                                        | Fire response                                                           | Seconds                                                 | 1997 Mir fire: a torch about 1 m long, masks, several extinguishers. Accounts of its duration vary from 90 s to 14 min [M]                                                                                                                      |
| Water recovery                    | Distiller output falls, brine floods it                                                                        | Fix the chemistry, replace the assembly                                 | Days to weeks                                           | 2009: gypsum (calcium from the crew's bone loss plus sulfate from the acid pretreatment) clogged the urine processor. Recovery was cut to 70% and the pretreatment changed [H]                                                                  |
| Humidity and microbes             | Condensate behind panels, mould                                                                                | Clean, dry, swap filters                                                | Weeks                                                   | Fungal growth on late-era Mir [R]                                                                                                                                                                                                               |
| Contaminants and false alarms     | Alarm or smell                                                                                                 | Mask up, isolate, then check the sensor                                 | Minutes                                                 | 2015: the US segment was evacuated over an ammonia alarm that turned out to be false [R]                                                                                                                                                        |

### Pressure and hull

Leaks come from micrometeoroids, defects and fatigue cracks. Crews find them from the pressure trend, close hatches and watch which side drops, sweep with an ultrasonic detector, and watch loose particles drift. They patch with Kapton tape, then sealant. The last resort is giving up the compartment.

- **Soyuz MS-09 (2018).** The ground saw a small pressure drop. The cause was a 2 mm drilled hole, which Prokopyev covered with Kapton tape and then epoxy on gauze [H].
- **Zvezda PrK (2019–2026).**
  - **2020 hunt.** Crews closed hatches module by module over weekends while the ground watched the pressures, swept window seals ultrasonically, then released tea leaves that drifted to a crack 2–3 cm long [H].
  - **2024.** The rate doubled to just over 2 lb/day, with an Inspector General figure of 3.7 lb/day (about 1.7 kg/day) at the April 2024 peak, and NASA rated it its top risk [H].
  - **2026.** Reported stopped in January [M]. It returned in June while Progress 95 was unloaded. On 5 June the US crew sheltered in Dragon while cosmonauts cut near a suspected crack, a method NASA said risked the structure [M].
  - **Current status.** RussianSpaceWeb reported on 27 Oct 2026 that Roscosmos will permanently close the PrK hatch. As of that date neither agency had confirmed it [L].
- **Mir Spektr (1997).** After a collision the crew cut the cables through the hatchway and sealed the module off [R].
- **The scale of the problem.** About 1 kg/day is equivalent to a hole about 0.3 mm across [C]. The hard part is finding it.

**Depressurisation arithmetic [C].** Flow through a hole into vacuum is choked: ṁ = Cd·A·p·√(γ/RT)·(2/(γ+1))^((γ+1)/(2(γ−1))). For air at 293 K that is Cd·A·p × 0.00236 s/m. With cabin mass m = pV/RT, pressure decays as p(t) = p₀·e^(−t/τ), where τ = V / (Cd·A × 198.6 m/s). With Cd = 0.7, τ = V / (139·A).

Example: V = 12 m³ (assumed cockpit plus small cabin) and a 1 cm hole, so A = 7.85 × 10⁻⁵ m². Then τ = 12 / (139 × 7.85 × 10⁻⁵) ≈ 1,100 s, and the time to reach 70 kPa is 1,100 × ln(101.3/70) ≈ 407 s, or 6.8 min. For scale, 70 kPa is about 3,000 m altitude, where aircraft rules start requiring oxygen. 47 kPa is about 6,100 m, where useful consciousness lasts minutes [R]. The model assumes constant temperature, so treat the times as ±30%.

| Hole   | τ       | to 70 kPa | to 47 kPa | In play                                 |
| ------ | ------- | --------- | --------- | --------------------------------------- |
| 0.3 mm | 14 d    | 5.2 d     | 10.9 d    | PrK-class: drains consumables           |
| 1 mm   | 30.5 h  | 11.3 h    | 23.5 h    | A slope on a graph                      |
| 2 mm   | 7.6 h   | 2.8 h     | 5.9 h     | MS-09-sized. Starts at about 100 mmHg/h |
| 5 mm   | 73 min  | 27 min    | 56 min    | An urgent hunt                          |
| 1 cm   | 18 min  | 6.8 min   | 14 min    | A race                                  |
| 2.5 cm | 2.9 min | 65 s      | 2.3 min   | Grab the helmet                         |
| 10 cm  | 11 s    | 4 s       | 8 s       | Suit or nothing                         |

The same 2 mm hole in the roughly 1,000 m³ ISS starts at about 1.2 mmHg/h. Volume buys time, and a tug has very little. A make-up gas tank turns a small leak into a consumables drain, which is a useful lever.

### Thermal, power, propulsion and avionics

| Incident                                                | Failure and how it presented                                                                                                                                                                    | Diagnosis and fix                                                                                                            | Takeaway                                                         |
| ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| ISS pump module, 2010 [H]; P6 leak, 2013 [R]            | 2010: a breaker tripped on a current spike and cooling Loop A went down. 2013: the crew saw ammonia "snowflakes" venting                                                                        | 2010: ran on Loop B, then three EVAs, because frozen ammonia jammed a quick-disconnect. 2013: emergency EVA to swap the pump | Stuck fittings make the job grow; leaks can be seen from outside |
| Soyuz MS-22, 2022 [H]                                   | A micrometeoroid hole in the radiator loop sprayed out the coolant                                                                                                                              | The cabin could have reached about 40 °C, so the Soyuz flew home empty and a replacement was sent                            | Thermal loss can retire a vehicle                                |
| Starliner CFT, 2024 [H/M]                               | Back-to-back RCS pulses overheated thrusters in their enclosed "doghouse". Teflon poppets swelled and thrusters dropped out; five helium leaks developed                                        | Hot-fire tests recovered most of the thrusters. The crew came home on a Dragon                                               | Fine manoeuvring heats thrusters                                 |
| Skylab, 1973 [R]                                        | Lost its sun shield at launch and the cabin overheated                                                                                                                                          | Parasol deployed through an airlock. A jammed solar wing was freed with cable cutters on EVA                                 | Improvised shade                                                 |
| Apollo 13, 1970 [H]                                     | Thermostats rated for 28 V got 65 V on the ground and welded shut. The gauge only read up to 80 °F, so nobody saw the overheating. In flight a stir-fan short started a fire in the oxygen tank | Lost oxygen, power and water within about 3 h, which then caused the CO2 problem                                             | The canonical cascade, and a sensor that lied                    |
| Apollo 11 and 12 [R]                                    | A broken breaker; lightning knocked out the fuel cells                                                                                                                                          | Aldrin pushed the breaker in with a felt-tip pen. Aaron called "SCE to AUX"                                                  | One obscure switch can be the fix                                |
| STS-120, 2007 [H]                                       | Solar array tore about 80 cm during redeployment                                                                                                                                                | Parazynski rode the arm and boom out and fitted "cufflinks" made on board                                                    | Hand-made parts                                                  |
| Hubble, 2021 [H]                                        | Payload computer halted. Memory looked guilty, but swapping it and even the computer failed                                                                                                     | The real fault was an upstream power unit. Switched to the B side                                                            | The suspect can sit downstream of the cause                      |
| Gemini 8, 1966 [H]                                      | Thruster stuck on; roll approached 1 rev/s                                                                                                                                                      | Shut the system down and used the re-entry thrusters. Mission aborted                                                        | Seconds to act                                                   |
| Voyager 1, 2002 and 2024 [H]                            | Thruster tubes clogging with silicon dioxide                                                                                                                                                    | Swapped thruster sets after budgeting heater power to warm the old ones                                                      | Switch branches                                                  |
| Psyche, 2025 [H]                                        | Xenon pressure fell from 36 to 26 psi                                                                                                                                                           | A valve fault. Switched to an identical backup line                                                                          | Redundant lines                                                  |
| Akatsuki, 2010 [H]                                      | A valve jammed, probably on salt; the engine burned oxidiser-rich and was damaged                                                                                                               | Reached Venus orbit five years later on attitude thrusters                                                                   | A workaround can beat the repair                                 |
| Juno, 2016; Hubble gyros, 2024; Kepler wheels, 2013 [H] | Slow valves; a saturating gyro; failed reaction wheels                                                                                                                                          | Accepted a degraded mode: the long orbit, one-gyro operation, K2                                                             | Living with less is a choice                                     |
| Voyager 1 memory, 2023–24 [H]                           | A memory chip failed and the data turned to nonsense                                                                                                                                            | Code split across the remaining memory                                                                                       | Patch around dead hardware                                       |
| JunoCam, 2023 [H]                                       | Radiation damage                                                                                                                                                                                | Annealed with the heater at maximum; the noise later came back                                                               | Heat as a repair tool                                            |
| Apollo 11 1202; Spirit 2004; Curiosity 2013 [R]         | An overload alarm; a flash reboot loop; corrupted A-side memory                                                                                                                                 | The ground called "go"; ran in a reduced mode; swapped to the B side                                                         | Alarm triage                                                     |

**Radiation in brief [H].** A single-event upset (SEU) is a particle flipping a bit. A single-event latch-up (SEL) is a particle switching on a parasitic path that draws high current until the power is cycled, or the part burns out. Spacecraft handle both with current sensing, fast power cycling, memory scrubbing and voting. The May 2024 storm put ICESat-2 into safe hold through atmospheric drag rather than bit flips [H].

**Heat for a laser [C].** A radiator rejects εσT⁴: about 410 W/m² per side at 300 K and about 1.3 kW/m² at 400 K. A high-power laser is about 30–50% efficient [R], so a 100 kW beam produces 100–230 kW of waste heat, which would need hundreds of square metres of radiator. A tug realistically needs a heat sink and duty cycling, which is a ready-made mechanic.

### Mining-specific (extrapolated)

- **Dust.** NASA's review of Apollo dust (Gaier, 2005) lists obscured vision, false readings, coating, lost traction, clogging, abrasion, thermal problems, failed seals and inhalation. Countermeasures failed against clogging, abrasion and heat rejection, and ground tests underestimated the problem [H]. On Apollo 17 the tape wouldn't stick to dusty surfaces, so Houston designed a fender from maps and clamps overnight [H].
- **Dust on solar panels.** Shaking InSight's panels did nothing. Dribbling sand beside them so the wind could scour the dust off gained about 30 Wh per sol [H].
- **Drills and probes.** Curiosity's drill feed brake faulted on 1 Dec 2016, probably from debris, and drilling only resumed on 22 May 2018 [H]. InSight's heat probe stalled at about 35 cm in cemented soil [H].
- **Anchoring.** Philae's harpoons didn't fire and neither did its hold-down thruster. It bounced twice and ended up in shadow with about 90 min of sun per 12.4 h day [H].
- **Containment.** Rocks wedged open OSIRIS-REx's sample flap and material escaped. The team cancelled the mass-measurement spin and stowed early [H].
- **Laser optics.** Studies of deflecting asteroids by ablation find that ablated material condensing on the optics is a leading limit (Kahle et al., 2006) [M]. Industrial laser cutters protect their optics with gas purges and sacrificial cover slides [R].
- **Centre of mass.** Falcon 1 Flight 2 (2007): LOX slosh coupled into the control loop and set off a roll [R]. National Airlines Flight 102 (2013): loose cargo shifted aft and the aircraft crashed [R]. In freefall, ore floats until thrust packs it against a wall.

### Human factors

- **CO2.** At spacecraft levels the documented effects are headaches and discomfort, and NASA found no cognitive decline in astronaut-like subjects [H]. Model it as discomfort, not impaired thinking.
- **Procedures and the ground.** Crews work from checklists, and fixes are read up from the ground [H]. The ground sees trends over hours, while the crew has eyes, ears and a nose: **the crew is the sensor, the ground is the memory.** That split is a ready-made co-op structure.

## Design lessons from other games

| Game                             | What its repair or maintenance does                                                                             | Lesson                                                                        |
| -------------------------------- | --------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| FTL                              | A few systems with visible power pips; damage forces re-allocation mid-fight                                    | Make allocation the decision, and make state legible                          |
| Barotrauma                       | A leak floods rooms, flooding shorts electrics, shorts start fires; background wear sends crew on repair rounds | Cascades make stories; constant decay becomes chores                          |
| Sea of Thieves                   | Visible holes, the water level as the gauge; anyone can plank or bail, and partial bailing helps                | Make faults physical and legible, with partial progress anyone can contribute |
| Keep Talking and Nobody Explodes | One player has the device, the others have the manual                                                           | Splitting the information makes communication the gameplay                    |
| Among Us                         | Tasks are trivial on their own                                                                                  | A minigame without stakes or company is a chore                               |
| Space Station 13                 | A deep atmosphere simulation produces emergent disasters                                                        | Expose a shallow slice of a deep model                                        |
| Objects in Space                 | Diegetic consoles, components that wear                                                                         | Tactile panels make routine actions satisfying                                |
| Hardspace: Shipbreaker           | Hazards are puzzles you scan and read before acting                                                             | Give a diagnostic tool and let players plan                                   |
| Lovers in a Dangerous Spacetime  | You run between stations and can't man them all                                                                 | Maintenance should cost attention you'd rather spend flying                   |
| Deep Rock Galactic               | Complementary roles; called-in resupply                                                                         | Make supply a co-op act                                                       |
| Outer Wilds                      | Damage comes from your own crashes; repair is a quick hold-to-fix                                               | Self-inflicted, readable damage feels fair                                    |
| Lethal Company                   | The quota turns risk into choice                                                                                | Push your luck: keep mining on a degraded system                              |
| Ostranauts                       | Component-level upkeep                                                                                          | Deep upkeep turns into spreadsheet chores for most players                    |

**Principles:**

1. Every fault has at least two answers with different costs.
2. Symptoms come before alarms.
3. Wear follows player choices.
4. Cascades run on a visible fuse.
5. Diagnosis is the game and the fix is short. Minigames can be interrupted to fly, and progress persists.
6. Help speeds things up but is never required.
7. Faults are events, not noise.
8. No death spirals. The worst case is a tow home.

## Minigame proposals

| #   | Minigame           | System                | Mining-loop trigger                            | Where             | Fun             | Realism | Cost               |
| --- | ------------------ | --------------------- | ---------------------------------------------- | ----------------- | --------------- | ------- | ------------------ |
| 1   | Clean Optics       | Laser                 | Cutting time and range, rock type              | Seat              | High            | Med     | Low                |
| 2   | Heat Budget        | Thermal               | Laser duty, boosting, sun, radiator hits       | Seat              | Med-high        | High    | Low-med            |
| 3   | Breaker Board      | Power                 | Laser current spikes, latch-ups, chafed wiring | Seat              | High            | High    | Low                |
| 4   | Pressure Hunt      | Hull                  | Ejecta and micrometeoroids, collisions         | Seat (walk later) | High            | High    | Med / High walking |
| 5   | Stuck Jet          | RCS                   | Close-in station-keeping                       | Seat              | High            | High    | Low                |
| 6   | Scrubber Swap      | Life support          | Time since docking                             | Seat              | Med             | High    | Low                |
| 7   | Bit Flip           | Avionics              | Solar particle event                           | Seat              | Med-high        | High    | Low                |
| 8   | Trim the Hold      | Cargo                 | Uneven fill, laden boosts                      | Seat              | Med             | Med     | Low-med            |
| 9   | Grit               | All (wear multiplier) | Cutting close, rubble rocks                    | Seat              | Low alone       | High    | Low                |
| 10  | Smoke in the Cabin | Fire                  | Escalation from another fault                  | Seat              | Med-high (rare) | High    | Med                |
| 11  | Outside Job        | External              | Faults the seat can't reach                    | Walk/EVA          | High            | High    | High               |

**1. Clean Optics.**

- **Basis:** plume fouling (Kahle), dust coatings and their heat effects (Gaier), cover slides, InSight.
- **Trigger:** cutting time, with fouling scaling roughly as 1/range². Each resource fouls differently: ice frosts the window, iron lays down an absorbing metal film, rubble throws grit.
- **Presents:** the t/s rate dips, the beam blooms, the emitter temperature creeps up, then "OPTICS TEMP" goes amber.
- **Play:** match the remedy to the contaminant.
  - A purge clears grit and uses gas.
  - Running at low power warms off frost.
  - Indexing the cover-slide carousel clears anything, but takes 3 s with the laser off and uses one of about 8 slides.
- **Duration:** 3–15 s.
- **If ignored:** rate loss, then a hot spot, then a cracked window. The laser is out until the window is replaced at the Meridian.
- **Co-op:** slides are a shared Meridian stock. Two tugs cutting one rock from opposite sides can each stand further off.

**2. Heat Budget.**

- **Basis:** the 2010 pump, the 2013 snowflakes, MS-22, Starliner, radiator physics.
- **Trigger:** laser duty, boosting, radiators facing the sun, ejecta hitting a panel, pump wear.
- **Presents:** loop temperature climbs, a pump whine wavers, coolant slowly falls, and flakes vent from a panel before any caution.
- **Play:** normal running is a rhythm of duty-cycling the laser and turning radiators edge-on to the sun. When a fault hits, the loop schematic shows three panels and pumps A/B. Close valves to find the leaking panel from the coolant trend, swap pumps, top up. A stuck valve becomes an Outside Job.
- **If ignored:** the laser derates, then trips. The cabin heats toward MS-22's 40 °C and the electronics throttle, which feeds Minigames 3 and 7.
- **Co-op:** teammates often see your vent plume first. The Meridian supplies coolant.

**3. Breaker Board.**

- **Basis:** the 2010 ISS breaker trip, Aldrin's pen, "SCE to AUX", Hubble 2021, Apollo 13.
- **Trigger:** laser current spikes (worse with dirty optics or a hot loop), latch-ups, wiring chafed by collisions.
- **Presents:** lights flicker, a system goes dark, a breaker pops and the bus voltage sags.
- **Play:** a physical breaker panel with a finite amp budget, so load-shed between laser, scrubber, heaters and nav. If a breaker trips again the short is real: bring loads back one at a time to isolate it. In some variants the fault is upstream and the fix is the B bus. A broken breaker can be jumpered, with some risk.
- **Duration:** 10–45 s.
- **If mishandled:** repeatedly re-closing onto a short leads to Smoke in the Cabin.
- **Co-op:** a teammate reading your telemetry can make the John Aaron call.

**4. Pressure Hunt.**

- **Basis:** MS-09, the PrK hunt, Kapton then epoxy, Spektr.
- **Trigger:** ejecta and micrometeoroids, with risk scaling with speed through debris (thicker near active cutting, including teammates'); collisions; hull fatigue.
- **Presents:** a falling pressure slope and rising make-up gas flow, then a faint hiss and an ear-pop, then "CABIN ΔP".
- **Play:**
  - **Seat version:** the ship has three zones (cockpit, cabin, cargo tunnel). Close hatches and watch which zone drops. Then sweep that zone's hull-panel grid with the ultrasonic detector, whose pitch rises near the leak. Patch with Kapton (instant, cuts the leak by about 80%), then epoxy (30 s to cure).
  - **Walkable version:** a handheld detector, and a smoke pen whose particles drift toward the hole.

  Hole sizes come from the depressurisation table.

- **Duration:** 30–120 s.
- **If ignored:** make-up gas runs out and the helmet goes on (narrower view, suit O2 timer), forcing a return. A big hole goes straight to the helmet.
- **Co-op:** the Meridian calls your "time to helmet". A teammate's floodlight can spot frost venting from outside. Sealing off the cargo tunnel saves the cabin but loses the hold.

**5. Stuck Jet.**

- **Basis:** Gemini 8, Starliner, Voyager, Psyche.
- **Trigger:** many short pulses in a short time (close-in station-keeping, fiddly docking) heat the jets.
- **Presents:** a failed-off jet shows as drift and one hot jet on the RCS page. A failed-on jet shows as a growing roll.
- **Play:** if a jet fails on, you have a few seconds to close the right manifold. Then run a pulse test (fire jets one at a time and read the rates) and deselect the bad jet. A hot-fire can recover it at some risk, or switch to manifold B with less authority.
- **Duration:** 2–5 s urgent, then 20–40 s of diagnosis.
- **Co-op:** a teammate can grapple you out of a tumble.

**6. Scrubber Swap.**

- **Basis:** CDRA, LiOH, NASA's 3 mmHg limit, Apollo 13.
- **Trigger:** time since docking. Regeneration draws heater power that competes with the laser.
- **Presents:** ppCO2 climbs. Around 3–5 mmHg a faint headache vignette pulses, it grows above 8, and the master alarm sounds at 15.
- **Play:** swap a canister (pull, twist, seat; limited stock), or run an ordered regeneration sequence: isolate, vent, heat, close, return. Getting it out of order dumps cabin air. If canisters run out, the Meridian reads up a "mailbox" improvisation.
- **Co-op:** canisters can be handed over on a rendezvous pass.

**7. Bit Flip.**

- **Basis:** SEU and SEL, Voyager, JunoCam, Apollo 11's alarms.
- **Trigger:** a solar particle event announced 60–90 s ahead that lasts 2–3 min. Severity depends on exposure.
- **Presents:** garbled displays, phantom targets, spurious alarms, current spikes on cards.
- **Play:**
  - Power-cycle a latched card within about 3 s or lose it.
  - Scrub memory (nav goes offline for 15 s) or live with the glitches.
  - Swap a bad card to its B side.
  - Shelter behind a rock or the Meridian, or turn the ice-filled hold to face the Sun, since water shields.
- **Co-op:** this is a team event. The crew huddles in the Meridian's shadow while one player watches everyone's telemetry for latch-ups.

**8. Trim the Hold.**

- **Basis:** Falcon 1, National 102, OSIRIS-REx's flap.
- **Trigger:** uneven fill, hard boosts with a full hold.
- **Presents:** the ship pulls off-axis and RCS duty climbs, which feeds Stuck Jet. The centre-of-mass marker drifts, and "DOOR NOT LATCHED" comes on while tonnage slowly bleeds away.
- **Play:** drag ore between bins, tension the nets, clear the door seal. Or trim with the drive gimbal at some efficiency cost.

**9. Grit.**

- **Basis:** Gaier, Apollo 17, the ISS MBSU bolt cleaned with an improvised toothbrush tool [R].
- **Effect:** raises wear everywhere and makes a gauge disagree with its twin.
- **Play:** short housekeeping: swap a filter (the fan's ΔP shows the result), wipe a sensor, brush a gimbal, cross-check a gauge. It's the glue between systems rather than a headline.

**10. Smoke in the Cabin.**

- **Basis:** the Mir fire, the Elektron response, Apollo 13.
- **Trigger:** only as an escalation from another fault.
- **Play:** an ordered checklist: mask on, fans off, kill the suspect circuit, extinguisher, charcoal filter. Getting the order wrong costs time. The Meridian can read the checklist.

**11. Outside Job.**

- **Basis:** STS-120, the 2010 quick-disconnect, Skylab, Apollo 17.
- **Trigger:** a fault the seat can't reach: a stuck valve, a cracked laser window, a jammed hold door.
- **Play:** a teammate parks alongside, EVAs to your hull and does a short tool task within tether and reach limits. This is the co-op showpiece, and it needs EVA or a walkable mode.

## Maintenance system design

**Systems (v1: five).** Optics, Thermal, Power, Cabin (pressure plus CO2) and RCS; Avionics and Hold come in v2. Each system has:

- **`wear`**, from 0 to 1. It accumulates with use and only service at the Meridian brings it down.
- **Physical state:** contamination, temperatures, coolant, breakers, zone pressures, CO2, jet temperatures.
- **Active faults.**
- **Consumables:** patches, slides, canisters, coolant, spares.

**How player choices feed wear:**

| Player choice                                     | Feeds                                                                     |
| ------------------------------------------------- | ------------------------------------------------------------------------- |
| Laser on-time                                     | Heat, optics fouling, current spikes                                      |
| Cutting under about 30 m                          | 2–3× fouling; ejecta risk to your own hull                                |
| Rock type                                         | Ice: frost. Iron: film and heavy ejecta. Platinum: deep, so long exposure |
| Boost (Shift), especially when laden              | RCS heat, cargo shift, hull stress                                        |
| Speed through debris, including teammates' ejecta | Hull leaks, radiator hits                                                 |
| Collisions (the existing bounce)                  | Hull fatigue, chafed wiring                                               |
| Time since docking                                | CO2, filters, grit                                                        |
| Exposure during a solar particle event            | Upsets and latch-ups                                                      |

**Fault lifecycle.** Latent → Symptomatic (trend only; its length is the lead time) → Caution (amber) → Warning (red, master alarm) → Failed (degraded or offline). A failure can spawn a cascade in a coupled system. A **workaround** (Kapton, a deselected jet) halts progression but leaves a penalty. A **fix** clears the fault.

**Hazard and director.** Per tick, P(fault) = base × (0.3 + wear) × situation × dt, drawn from an RNG seeded by the level seed so it is deterministic and testable. The director gates that:

- Each ship has at most one major and one minor fault active.
- The crew has at most two majors at once, except during scripted events such as a solar particle event.
- No faults in the first 2–3 minutes of a level, and 60–90 s of grace after any fix.
- No new faults on a ship already in a minigame, unless the player caused the cascade.
- The target on Normal is about one fault per 2–3 hauls per player, with maintenance taking 10–20% of play time.

**Difficulty knobs:**

- Lead time.
- Diagnosis help. On Easy the culprit is highlighted after the first isolation step; on Hard there are only symptoms, and sensors can lie.
- Consumables per sortie.
- Base rates.
- Cascade chance.
- Automatic protection, such as the laser derating itself.

**Surfacing.**

- **Diegetic first:** a SYS page on a multi-function display with trend graphs, master caution and master warning lights with distinct tones, audio (hiss, pump whine) and visuals (beam bloom, frost plume, haze).
- **Third-person fallback:** a five-icon systems strip in `ShipPanel.svelte`.
- **Rules:** the symptom itself names the system, so never show a generic "REPAIR" prompt. Every audio cue needs a visual twin.

**Co-op layer.**

- **Telemetry for everyone.** All ships' sensor values go in the shared snapshot, so any player can open a teammate's SYS page. The owner has the hands; everyone has the gauges and the procedure library.
- **Supply.** The Meridian restocks and repairs while you're docked, and teammates can hand over spares on a close pass.
- **Rescue.** A disabled tug is towed home.
- **Optional:** spares cost delivered ore (iron for patches, platinum for cards), so repairs trade against the quota.

**Build first: Clean Optics, Heat Budget, Breaker Board and Pressure Hunt.**

- Optics sits on the core verb, so every haul gets a small push-your-luck call, and it's the cheapest to build.
- Heat gives the laser a rhythm and makes boosting a real choice.
- The breaker panel introduces the raycast cockpit-switch tech everything else reuses, and it's where cascades meet.
- Pressure Hunt makes the stories and has the best co-op hooks. Build its seat version first.

Next: Stuck Jet, then Scrubber Swap and Bit Flip, then Outside Job once EVA or a walkable cabin exists.

**What the server tracks** (a new `server/src/game/systems.rs`, owned by `World` and stepped in the tick):

```rust
struct ShipSystems {
    wear: [f32; SystemKind::COUNT],
    optics: Optics { grit: f32, film: f32, frost: f32, window_temp: f32, slides: u8 },
    thermal: Thermal { loop_temp: f32, coolant_kg: f32, pump_b: bool, panel_open: [bool; 3] },
    power: Power { breakers: [Breaker; 8], bus_b: bool },
    cabin: Cabin { zone_kpa: [f32; 3], hatches: [bool; 2], makeup_kg: f32, pp_co2: f32, lioh: u8 },
    rcs: Rcs { jets: [Jet; 12], manifold_b: bool },
    faults: Vec<Fault>, // kind, stage, hidden site, stage timer
}
```

- **Effects in the tick.** The mining rate is multiplied by the optics and power factors. Thrust authority and off-axis torque come from the jets and the centre of mass. Each zone integrates p −= p·Cd·A·198.6/V·dt, while the make-up valve adds gas back.
- **Protocol.** Add `ClientMsg::Maintain(MaintAction)` in `protocol.rs`, for example `ToggleBreaker(u8)`, `SetValve{..}`, `SetHatch{..}`, `Patch{zone, panel, kind}`, `IndexSlide`, `Purge`, `PulseJet(u8)`, `DisableJet(u8)`, `SwapCanister` and `PowerCycle(card)`. Drags and holds stay on the client, and only the outcomes are sent. The server checks preconditions, for example that the laser is off before a slide index.
- **Snapshots.** `PlayerState` gains a compact `SystemsState` holding only what the sensors would show: zone pressures, not the hole's position. An ultrasonic sweep is a request, and the server answers with a signal strength for the probed panel. That keeps diagnosis honest, stops players reading the answer out of devtools, and keeps the "serialize once" snapshot design.
- **Tests.** Seeded cargo tests, for example that a 1 cm hole in 12 m³ reaches 70 kPa in about 407 s.

## Open questions

- **Cabin atmosphere:** 101 kPa air or a lower, oxygen-enriched pressure? It changes the time to each threshold and the fire risk.
- **What powers the Prospector?** Batteries, fuel cells or a small reactor. The answer reshapes Breaker Board.
- **Is reaction mass water-derived?** If so, ice mining could feed propellant quality and with it RCS faults.
- **What does failure cost?** A tow and lost cargo, or more?
- **Telemetry access:** shared with teammates by default, or does someone have to "patch in"?
- **Who is the Meridian's voice?** An NPC "Flight" reading procedures, or an optional fifth, non-flying role?
- **Camera and solo play:** do minigames need to work as overlays in the chase view? How do fault rates scale for a solo player?
- **Balance:** real fouling and heat numbers are far harsher than fun allows. Treat them as flavour and tune in playtests.

## Sources

Live ISS leak and pressure:

- Gizmodo, "After Years of Air Leaks, Russia Is Reportedly Closing Off Part of the ISS for Good" (27 Oct 2026): https://gizmodo.com/after-years-of-air-leaks-russia-is-reportedly-closing-off-part-of-the-iss-for-good-2000831227
- Ars Technica via aggregator, "After half a decade, the Russian space station segment stopped leaking" (2 Jan 2026): https://tagteam.harvard.edu/hub_feeds/3415/feed_items/17162487/content
- SpaceDaily on the June 2026 Dragon shelter: https://spacedaily.com/sd-five-astronauts-just-spent-hours-hiding-inside-a-dragon-capsule-while-the-iss-leaked-and-the-real-story-isnt-the-hole-its-the-argument-nasa-had-with-roscosmos-over-a-saw/
- Universe Today, tea leaves (2020): https://www.universetoday.com/articles/the-crew-of-the-iss-has-found-the-source-of-the-stations-air-leak
- Space.com, 2020 leak hunt and hatch isolation: https://www.space.com/nasa-investigates-air-leak-on-space-station.html
- ScienceAlert, leak compartment located: https://www.sciencealert.com/we-finally-know-which-compartment-the-new-leak-in-the-iss-is-coming-from
- Spaceflight Now, Soyuz MS-09 plug: https://spaceflightnow.com/2018/08/30/cosmonauts-plug-small-air-leak-on-the-international-space-station/
- Spaceflight Now, MS-09 cause: https://spaceflightnow.com/2018/09/04/russians-investigate-cause-of-soyuz-leak-focus-on-human-error/

Life support:

- NASA OCHMO technical brief, carbon dioxide: https://www.nasa.gov/ochmo-tb-004-carbon-dioxide-2/
- ScienceDaily on Law et al. (2014), ISS CO2 and headaches: https://www.sciencedaily.com/releases/2014/05/140501100922.htm
- Apollo Flight Journal, the "mailbox": https://www.nasa.gov/history/afj/ap13fj/15day4-mailbox.html
- Spaceflight Now, Elektron (2006): https://spaceflightnow.com/station/exp13/060918elektron.html
- BBC Science Focus, Linenger on the Mir fire: https://www.sciencefocus.com/space/fire-in-space-jerry-linenger
- Wikipedia, Mir EO-23: https://en.wikipedia.org/wiki/Mir_EO-23
- NASA NTRS, UPA precipitation (2017): https://ntrs.nasa.gov/citations/20170008985
- NASA NTRS, UPA precipitation (2011): https://ntrs.nasa.gov/citations/20110023178

Thermal and power:

- NASASpaceflight, 2010 pump module EVA: https://www.nasaspaceflight.com/2010/08/live-second-eva-with-pump-module-changeout/
- NASA NTRS, ISS ATCS pump failure: https://ntrs.nasa.gov/api/citations/20150004079/downloads/20150004079.pdf
- Spaceflight Now, MS-22: https://spaceflightnow.com/2023/03/28/damaged-russian-soyuz-capsule-returns-to-earth-without-a-crew/
- Space.com, MS-22: https://www.space.com/leaky-soyuz-spaceraft-departs-space-station-return-to-earth
- Space.com, Starliner thrusters: https://www.space.com/boeing-starliner-iss-hot-fire-thruster-troubleshoot
- The Space Review, Starliner: https://thespacereview.com/article/4842/1
- NSSDC, Apollo 13 accident: https://nssdc.gsfc.nasa.gov/planetary/lunar/ap13acc.html
- ESA, STS-120 array tears: https://esa.int/ESA_Multimedia/Images/2007/11/Two_tears_appeared_in_one_of_the_P6_solar_arrays_during_deployment
- Spaceflight Now, STS-120 repair: https://spaceflightnow.com/shuttle/sts120/071101fd10/index2.html
- NASA, Hubble payload computer (2021): https://www.nasa.gov/feature/goddard/2021/operations-underway-to-restore-payload-computer-on-nasas-hubble-space-telescope-0

Propulsion and avionics:

- Smithsonian, Gemini VIII: https://airandspace.si.edu/stories/editorial/spinning-out-control-gemini-viii
- NASA JPL, Voyager 1 thruster swap: https://www.jpl.nasa.gov/news/voyager-1-team-accomplishes-tricky-thruster-swap/
- NASA, Psyche backup fuel line: https://science.nasa.gov/blogs/psyche/2025/05/28/nasas-psyche-spacecraft-using-backup-fuel-line
- Wikipedia, Akatsuki: https://en.wikipedia.org/wiki/Akatsuki_(spacecraft)
- Wikipedia, Juno: https://en.wikipedia.org/wiki/Juno_(spacecraft)
- Wikipedia, Kepler: https://en.wikipedia.org/wiki/Kepler_space_telescope
- NASA, Hubble gyro issue: https://science.nasa.gov/missions/hubble/nasas-hubble-pauses-science-due-to-gyro-issue/
- The Register, Voyager 1 memory fix: https://www.theregister.com/2024/04/23/voyager_1_engineering_updates/
- The Register, JunoCam annealing: https://www.theregister.com/2025/07/22/nasa_juno_annealing_camera_fix/
- IEEE, single-event latch-up: https://technav.ieee.org/topic/single-event-latchup/
- NASA NTRS, SEL testing: https://ntrs.nasa.gov/api/citations/20110015262/downloads/20110015262.pdf
- NASA, May 2024 storm effects: https://science.nasa.gov/science-research/heliophysics/what-nasa-is-learning-from-the-biggest-geomagnetic-storm-in-20-years

Dust, drilling and small bodies:

- Gaier, NASA/TM-2005-213610: https://ntrs.nasa.gov/citations/20050160460
- ALSJ, Apollo 17 fender: https://www.nasa.gov/history/alsj/a17/A17NewFender.html
- Smithsonian, Apollo 17 fender: https://airandspace.si.edu/stories/editorial/duct-tape-auto-repair-moon
- JPL, InSight power boost: https://www.jpl.nasa.gov/news/nasas-insight-mars-lander-gets-a-power-boost/
- JPL, InSight mole: https://www.jpl.nasa.gov/news/nasas-push-to-save-the-mars-insight-landers-heat-probe/
- Wikipedia, Curiosity: https://en.wikipedia.org/wiki/Curiosity_(rover)
- Wikipedia, Philae: https://en.wikipedia.org/wiki/Philae_(spacecraft)
- Wikipedia, OSIRIS-REx: https://en.wikipedia.org/wiki/OSIRIS-REx
- Kahle et al. (2006), "Physical limits of solar collectors in deflecting Earth-threatening asteroids", _Aerospace Science and Technology_. DOI resolved; abstract not readable (403): https://doi.org/10.1016/j.ast.2005.12.004

‡ Background, not re-fetched this session:

- Spektr: https://en.wikipedia.org/wiki/Spektr
- Skylab: https://en.wikipedia.org/wiki/Skylab
- Apollo 12: https://en.wikipedia.org/wiki/Apollo_12
- Apollo Guidance Computer (1202 alarms): https://en.wikipedia.org/wiki/Apollo_Guidance_Computer
- Spirit: https://en.wikipedia.org/wiki/Spirit_(rover)
- Falcon 1: https://en.wikipedia.org/wiki/Falcon_1
- National Airlines Flight 102: https://en.wikipedia.org/wiki/National_Airlines_Flight_102
- Also from background: the 2013 P6 ammonia leak, the 2015 ammonia false alarm, the 2012 MBSU toothbrush tool, and Apollo 11's felt-tip pen.

Games, from general knowledge of their mechanics (no claims beyond publicly known features):

- FTL: https://subsetgames.com/ftl.html
- Barotrauma: https://barotraumagame.com/
- Sea of Thieves: https://www.seaofthieves.com/
- Keep Talking and Nobody Explodes: https://keeptalkinggame.com/
- Deep Rock Galactic: https://www.deeprockgalactic.com/
- Also Among Us, Space Station 13, Objects in Space, Hardspace: Shipbreaker, Lovers in a Dangerous Spacetime, Outer Wilds, Lethal Company and Ostranauts.
