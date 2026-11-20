# Research: grounding the game in reality

Seven research notes, compiled 2026-11-19, on how real the EEV Meridian belt-mining game can be and where it should bend for fun. Each note tags its numbers as measured, published estimate, the author's own arithmetic, or recalled. A shared web-search budget ran out near the end of most passes, so a few figures are marked recalled and unverified. Check those before treating them as settled.

| Note                                                         | Question                                                  | Headline                                                                                                                                                                                                                                                                        |
| ------------------------------------------------------------ | --------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [asteroid-belts.md](asteroid-belts.md)                       | What are real belts and asteroids like?                   | The real belt is nearly empty (about 3.4 million km between bodies over 1 km), so a dense field has to be a young debris swarm. Rocks under 200 m are fast-spinning monoliths; larger ones are slow rubble piles. Asteroids are dark (albedo 0.04–0.2).                         |
| [asteroid-resources.md](asteroid-resources.md)               | What can a belt supply, and what would we have to invent? | Water, carbon, iron, nickel and cobalt are easy. Nitrogen is the real bottleneck. Platinum is real but measured in ppm. Rare earths, uranium, lithium and He-3 are effectively absent.                                                                                          |
| [mothership.md](mothership.md)                               | How big must a colony ship be, and what shapes it?        | Shielding, not people, sets the mass. A 400 m Meridian works as an interplanetary colony transport for about 900 people at about 350 kt, mostly water. It is about 100× too light for an interstellar ship.                                                                     |
| [mining-ships-and-flight.md](mining-ships-and-flight.md)     | What would a real mining tug be, and how does it fly?     | Straight-line Newtonian flight is physically correct here. Current thrust is fighter-jet level (3 g, 9 g boosting). A realistic tug manages 0.34 g and still crosses the field in under a minute.                                                                               |
| [threejs-cockpit-fpv.md](threejs-cockpit-fpv.md)             | Can each player fly from a cockpit view?                  | Yes. A two-pass render plus client-side attitude prediction gives a playable cockpit in about a week, with no server changes. A walkable cabin is optional and costs more.                                                                                                      |
| [ship-maintenance.md](ship-maintenance.md)                   | What could players maintain, and how?                     | Real failures start as trends, are diagnosed by isolation, and are fixed with improvisations someone else reads up. It proposes 11 original minigames, with four to build first, all playable from the pilot's seat.                                                            |
| [realism-vs-fun.md](realism-vs-fun.md)                       | What did other games keep, bend and regret?               | Bend scale, never causality. It sets out a realism contract (strict, bent, assists, never) and a ten-question feature checklist.                                                                                                                                                |
| [mining-gameplay.md](mining-gameplay.md)                     | How do Star Citizen and other games make mining fun?      | Keep a band held in real time, a scan that predicts whether your kit can do the job, and equipment trade-offs. Make disturbances readable rather than random, and give the pilot a real job. It proposes three original cutter modes: Kerf Line, Despin and Catch, and Crazing. |
| [laser-mining-physics.md](laser-mining-physics.md)           | How does a laser really mine each material?               | Cracking and spalling are cheap; vaporising costs over 40× more. Optimal bands: Fe-Ni 20–60 m, PGM ore 25–70 m, ice 35–90 m. The push lands on the rock, not the tug, and matters only on freed blocks.                                                                         |
| [time-gate-and-progression.md](time-gate-and-progression.md) | Why must the Meridian leave, and what does surplus buy?   | Fast legs to fixed arrival dates make every day of delay cost water (about +21% a month), and the low-thrust drive gives the window a hard close. It also sets out the departure minimum, a grounded upgrade tree, and failure as the long way round.                           |
| [visual-references.md](visual-references.md)                 | What should the ship, cockpit and screens look like?      | Space is dark because nothing fills the shadows, not because the sun is dim. Displays and labels have fixed colour meanings (quiet/dark, red and amber for alerts only, a second cue always). Seven years out means dust, cracked foil and patches, not rust. B612 for screens. |

## What the notes agree on

**1. Water is the spine of the game.** Ice is reaction mass for the Meridian and, electrolysed, for the tugs. It is also the best radiation shield (about 6–7 t/m² of hull for a colony), the oxygen supply, and the cheapest way to dump laser heat (boiling it off). The README already calls ice "reaction mass". Every note that touches it calls water the strongest realism hook the game has.

**2. One piece of fiction covers most of the bends.** The Meridian is parked beside a **young collisional debris swarm**, like the real P/2010 A2 or P/2013 R3 break-ups. That one premise explains:

- the density (the real belt is about 10¹⁷× emptier);
- rocks that sit still relative to each other;
- bright ice, which only survives where fresh fracture faces expose it;
- the ice-then-iron-then-platinum zoning: debris from a differentiated parent keeps its dense core fragments near the swarm's centre;
- a natural level clock, since the swarm drifts apart within weeks.

**3. Local flight physics is simple, and the build already gets most of it right.** At 2.7 AU orbital effects add under a millimetre of drift per hour, and a 30 m rock's escape speed is about 2 cm/s. Straight lines, no gravity and flip-and-burn are all correct. The only things to remove are invented ones: space drag, and an exponential speed cap.

**4. Mining is the biggest bend, and it can be honest.** A laser that vaporises rock to fill the hold is about 10⁴–10⁵× too slow: the game's 8 t/s of ice implies a beam of about 24 GW. A laser that cuts blocks loose, with a grapple, net or catch cone gathering them, is credible. The 80 m range is fine optically. Present it as **cut and capture** and the current rates become plain time compression.

**5. Heat is the hidden real constraint** on the laser, the tug and the Meridian. That makes radiators the most honest visual cue of a real ship, and makes heat management a ready-made maintenance minigame.

**6. Bend scale, rate and time; keep cause and effect.** Players forgive compressed distances and fast mining. They don't forgive drag in vacuum, unexplained caps or numbers on the HUD that aren't the simulation's.

## Where the current build disagrees with reality

The **Agreed fix** column is what all relevant notes agree on. The **Notes** column lists them.

| Item                            | Now                                                                               | Reality                                                                                   | Agreed fix                                                                                                                   | Notes                        |
| ------------------------------- | --------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- | ---------------------------- |
| `LINEAR_DRAG`                   | **Done:** replaced by the velocity-hold flight computer (2026-11-19)              | No drag in vacuum                                                                         | A **velocity hold** assist in the flight computer. It brakes at real thrust, spends propellant, and can be switched off      | flight, realism              |
| `THRUST_ACCEL` / `BOOST_FACTOR` | 30 m/s² (3.1 g); ×3 boost (9.2 g)                                                 | About 3.3 m/s² empty, 1.4 m/s² loaded                                                     | Lower thrust and give the boost a cost. **How far to lower it is a decision** (see below)                                    | flight, realism              |
| `LADEN_PENALTY`                 | **Done:** acceleration now comes from dry, propellant and cargo mass (2026-11-19) | 45 t → 105 t gives ÷2.33                                                                  | Derive acceleration from dry, propellant and cargo mass                                                                      | flight, realism              |
| `TURN_RATE`                     | 180° in under 1 s                                                                 | 12–45 s                                                                                   | A 2–4 s "snap flip", slower when loaded                                                                                      | flight                       |
| `BOUNCE`                        | 30% bounce, no damage                                                             | Contact above about 1 m/s is a crash                                                      | Bounce below about 2 m/s, damage above                                                                                       | flight, realism, maintenance |
| Mining fiction                  | Beam fills the hold from 80 m                                                     | A beam that vaporises rock is about 10⁴× too slow                                         | **Cut and capture**. Keep the rates and the 80 m                                                                             | resources, flight, realism   |
| "Platinum", 240 t quota         | 240 t of platinum                                                                 | About 1.4 years of world mine output                                                      | Rename to **PGM ore**. Keep the quota in tonnes of ore, and show the refined yield (about 12 kg) on the summary screen       | resources, mothership        |
| Ice quota, 1,200 t              | Enough to move on                                                                 | A realistic stop needs 12–40 kt of water                                                  | "The tugs bring the clean cuts. The Meridian's harvesters handle the bulk." A later level could have the crew tow a big rock | mothership                   |
| Rock tonnage (`tonnes_at_10m`)  | A 10 m-radius ice rock is 12 t                                                    | About 3,900 t (ice) to 33,000 t (iron), so 300–2,000× too light                           | Call it **workable tonnage**. The PGM rock is also denser than the iron rock, which is backwards                             | belts, resources, mothership |
| Rock size draw (`field.rs`)     | `u^1.6` bias                                                                      | Power-law size distribution                                                               | Truncated power law with q ≈ 1.8, decorative gravel, and 1–3 rubble-pile landmarks 150–800 m across                          | belts                        |
| Rock looks                      | "Rusty" iron, bright ice, colours possibly too bright                             | No rust without water and oxygen. Main-belt ice sits under dark crust. Albedo is 0.04–0.2 | Warm tarnished stony-iron. Ice bright only on fracture faces. Darker base colours, with high metalness saved for fresh cuts  | belts, resources             |
| `DEPART_ACCEL`                  | 60 m/s² (6 g) for the Meridian                                                    | 0.0001–0.001 g for a fusion ship                                                          | Show the departure as a time-lapse                                                                                           | mothership, flight           |
| HUD                             | Speed only                                                                        | Real rendezvous runs on range and range-rate                                              | Velocity vector, closing speed, stopping distance, a "flip now" cue, and mass and g readouts                                 | flight, realism              |

The notes also confirm several things to keep: the 60 t hold, the 16 m tug, the 80 m range, flip-and-burn, current rock spin rates (realistic for small monoliths), conservation of mass when mining, and the docking bay at the Meridian's mid-ship.

## Where the notes disagree

- **How hard to cut thrust.**
  - The flight note recommends about 6 m/s² main drive, a ×2 boost and about 1 m/s² manoeuvring thrusters. It shows that a 2 km crossing would then take about 52 s, against about 40 s today.
  - The realism note would keep 3 g for feel and make the boost cost propellant or cause g-fatigue.
  - **My read:** try the flight note's numbers first. It's a few constants, and the arithmetic says they still play.
- **Laser power.**
  - The flight note assumes 150 kW from a battery and cooled by boiling off ice.
  - The resources note assumes a 1 MW cutter on a compact reactor.
  - Both conclude cut-and-capture with heat as the limit. The power figure only changes how much time compression is being admitted, and the game never has to show it.
- **Crew per tug.** The flight note recommends **two seats** (pilot and mining tech, flyable solo). The cockpit and realism notes assume one pilot per tug. Two seats would give four players real interdependence (two tugs, split roles), which the realism note flags as the weak point of single-seat co-op. This is a design decision (below).
- **Shielding per m².** The resources note quotes the 1970s figure of 4.5 t/m². The mothership note shows it's too low for a colony with children and uses 6–7 t/m² of water. Use the mothership figure.

## Setting: our solar system (decided 2026-11-19)

The Meridian is an interplanetary colony transport, Scenario A in the mothership note. It sails from Earth, makes a series of belt stops, and ends at **Titan** (decided 2026-11-19: see "Destination" in [the core-loop design](../design/core-loop.md)). It carries about 900 people. The mothership note assumed a 2–4 year trip, but the planned stops make it about 6.6 years with fixed arrival dates, which is accepted (decided 2026-11-19). Here is what the decision settles, drawn from the notes.

**The belts move outward, and their composition changes with them.** Real asteroids sort by distance from the Sun, so each later level can be a real region with its own resource mix rather than a reskin:

| Stop                     | Distance     | Real composition                                                                  | Sunlight vs Earth | Suggested level role                                                                                                                                                       |
| ------------------------ | ------------ | --------------------------------------------------------------------------------- | ----------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Inner belt               | 2.1–2.5 AU   | S-types: dry stony rock with metal grains. Vesta's basalt family                  | 21%               | Metal-heavy, little ice                                                                                                                                                    |
| Mid belt                 | about 2.7 AU | S- and C-types mixed; metal-rich M-types a few percent                            | 14%               | Level 1 as built. Exposed ice still needs the debris-swarm framing                                                                                                         |
| Outer belt               | 2.8–3.3 AU   | C-types: hydrated clays, carbon, salts. Surface frost on Themis; main-belt comets | 9–13%             | Water and carbon, plus the first nitrogen-bearing material                                                                                                                 |
| Hildas / Jupiter Trojans | 4.0 / 5.2 AU | Dark red, volatile-rich D- and P-types                                            | 6% / 3.7%         | Volatiles and ammonia ice: nitrogen as the scarce target                                                                                                                   |
| Saturn's rings           | 9.5 AU       | Over 90% water ice; particles from centimetres to about 10 m                      | 1.1%              | The one place a dense field of bright ice is natural. Deep in Saturn's gravity well and radiation belts. An optional stop on the way to Titan, costing about 13 km/s extra |

**Other consequences:**

- **It gets darker as the game goes on.** Sunlight falls from 14% of Earth's at Level 1 to under 4% at Jupiter and about 1% at Saturn. It never goes black, since even 5 AU is brighter than office lighting once eyes adapt. But fill and bounce light fade, which suits the darker art direction and gives the tugs' floodlights a growing job.
- **Each hop has a real cost.** Moving between belt regions takes 1.5–5 km/s, about 5–17 kt of water with a water-fed fusion drive. The leg out to Saturn is about 7.7 km/s. This is what the ice quota stands for.
- **Earth is 14–31 light-minutes away.** There is no real-time help from home, so the Meridian is mission control. That is the co-op structure the maintenance note builds on: the crew notices, the Meridian reads up the procedure.
- **Space weather is local.** Solar particle events give a natural "storm warning, everyone home" event. They weaken with distance from the Sun, but cosmic rays don't, so shielding always matters.
- **Real history can be the backstory.** Hayabusa2, OSIRIS-REx, Psyche (arriving 2029) and Hera are this world's past. A generated swarm can sit in a real asteroid family, such as a fresh break-up in the Themis family, without claiming to be a real object.
- **Some resources are ruled out.** Rare earths, uranium, lithium and He-3 aren't mineable in real belts, and neither are invented exotic materials. They stay story imports, or reasons to stop at a planet or moon.

## Crew: two tugs, two seats each (decided 2026-11-19)

The crew of up to four flies **two tugs, each with a pilot and an engineer**. The pilot flies most of the time. The engineer keeps the ship running through the maintenance minigames and handles other tasks. Real practice supports this: the flight note's Prospector spec is already a two-seat cab ("pilot and mining tech, flyable solo"), and the Apollo lunar module flew a crew of two.

**Stations (decided).** The cab has **two forward seats: the pilot seat and a dedicated cutter seat** that runs the mining laser. The engineer mans the cutter or works maintenance. The pilot can move to the cutter seat, for example when flying solo, while the tug holds station on autopilot. The laser's use **pushes on the rock**, and each material has an **optimal cutting distance**. The user named **Star Citizen's current mining system** as inspiration for the cutter. The design takes its structural ideas but grounds the variables in real laser physics, using its own names and UI. This settles the earlier "beam vs anchor" question in favour of a standoff beam. Anchor-and-arm work remains a possible later tool. Research: [mining-gameplay.md](mining-gameplay.md) and [laser-mining-physics.md](laser-mining-physics.md).

### The second seat needs continuous work

The realism note's main co-op warning is to never leave a player idle for more than about 30 seconds. At the maintenance note's planned rate of one fault per 2–3 hauls, an engineer who _only_ fixes faults would spend most of the game waiting. So the engineer seat should own the ship's running systems, with faults as spikes on top. This list ranks candidate engineer jobs by how much of the time they fill:

1. **Running the cutter** from the second forward seat (decided). Aim cuts, hold the beam in its working window and duty-cycle it against heat. This makes mining itself a two-person job.
2. **Prospecting in transit.** Scan rocks with the spectrometers, including laser-spark assays, to find rich ones and mark them for the pilot. This fills the travel time and gives ore grade a reason to vary per rock.
3. **Power and heat.** Allocate the power budget between laser, scrubbers and drive. Keep the coolant loop and radiators in their working rhythm (the normal-running half of Heat Budget).
4. **Faults.** The maintenance minigames: Clean Optics, Breaker Board, Pressure Hunt and so on.
5. **Cargo.** Trim the hold and settle the load before a hard burn.
6. **Outside Job.** Spacewalk to fix what the seats can't reach while the pilot holds the tug steady. With two people aboard this no longer needs a second tug, so it becomes a realistic showpiece much earlier.
7. **Comms.** Coordinate with the other tug and the Meridian, and read the other tug's telemetry when its engineer is busy.

The pilot's continuous work is navigation, approaches inside the speed limits, station-keeping and spin-matching while cutting, debris avoidance and docking. **Each seat makes work for the other:**

- Sloppy station-keeping ruins cuts and overheats the manoeuvring jets.
- Cutting close fouls the optics.
- Boosting adds heat and shifts the cargo.
- The engineer's heat and power budget limits how long the pilot can stay at the rock and when they can boost.

### Player counts

Seats are swappable at any time, since "pilot most of the time" isn't "pilot always". The ship must work with one person aboard, with the ship computer covering the empty seat less well than a person would: automatic duty-cycling, station-keeping hold and slower fault diagnosis.

| Players | Suggested layout                                                                                                         |
| ------- | ------------------------------------------------------------------------------------------------------------------------ |
| 4       | Two full tugs                                                                                                            |
| 3       | One full tug and one solo tug. Alternatively, a Meridian "flight controller" role, an option the maintenance note raised |
| 2       | One full tug (the co-op experience) or two solo tugs (players choose)                                                    |
| 1       | One solo tug, leaning on automation                                                                                      |

### Knock-on effects in the notes

- **Pacing:** half the tugs means half the hauling rate. The current level is about 39 loads, which four tugs finish in about 10–20 minutes; two tugs would take 20–40 minutes before maintenance overhead. Tune the base quotas for two tugs; the planned "PGM ore" reframing is a chance to do it.
- **Maintenance:** the pacing rules in the maintenance note assumed a solo pilot ("help is never required", "no new faults on a ship already in a minigame"). With a dedicated engineer the fault director can run hotter and minigames can go deeper. A solo crew falls back to the original rates.
- **Cockpit:** a walkable interior now earns its place, since the cockpit note said walking adds nothing _until_ there are multi-crew ships. Still build seated stations first: a pilot seat, and an engineer station with clickable panels. Add walking between them later. Each client renders the interior of the tug it's aboard, with the crewmate as an avatar in ship coordinates (cockpit note, §6). This decision also pushes the cockpit question below toward a clickable cockpit, at least at the engineer's station.
- **Ship spec:** the flight note's Prospector (16 m, 27 t dry, 60 t hold, two seats facing forward) fits as-is. The Blender model needs a two-seat interior and wider glass.

### Code changes this implies

Today `world.rs` gives each player exactly one ship: `add_player` spawns it, `remove_player` deletes it, cargo lives on `Player`, and one `ClientMsg::Input` carries both thrust and the mining target. The test `players_own_exactly_one_ship_and_the_crew_is_capped` enforces this. The change:

- **Tugs exist independently of players.** Two tugs spawn with each level at the bay; an empty tug stays docked. Cargo moves from `Player` to `Ship`. Paint follows the tug, not the player.
- **Seats.** `PlayerState` gains `seat: Pilot | Engineer`, and a new `ClientMsg::TakeSeat { ship, seat }` handles boarding and swapping. `MAX_PLAYERS` stays at 4.
- **Inputs by seat.** Thrust and boost are accepted only from the pilot. The cutter target comes from whoever holds the cutter (the engineer if crewed, otherwise the pilot). Maintenance actions come from anyone aboard.
- **Client.** "Own ship" becomes "the tug I'm aboard", and the floating origin follows it. Input sending depends on seat, and the UI shows the seat.

## Stage loop (decided 2026-11-19)

The game balances two core parts:

1. **The tug:** maintaining the ship, mining and piloting.
2. **A time gate.** Each stage has a set time before the Meridian must leave. There's no FTL in this setting, so the "jump" is a departure burn onto the transfer to the next stop. The departure needs **a minimum amount of resources**. **Anything mined beyond the minimum buys upgrades** for later stages, and later stages should be close to impossible without them.

**The design proposal that ties this together is [docs/design/core-loop.md](../design/core-loop.md).** Decided there since: Titan, the 7–8 year voyage, and the water model, where tugs crack ice faces open for the Meridian's harvesters. It covers the burn window, the two lines of work, the seats, the cutter modes, maintenance, progression, failure and campaign shape. Its build order supersedes the list below from step 2 on.

## Still open

None. Every decision is recorded in [docs/design/core-loop.md](../design/core-loop.md). The cockpit is a clickable control surface (decided 2026-11-19).

## Suggested order of work

1. **Cheap realism, no protocol change:**
   - rename to PGM ore and add the briefing line about the debris swarm;
   - replace the drag with a velocity-hold assist;
   - retune thrust, load handling and turning;
   - add the HUD aids;
   - darken the rock colours and use one hard sun.
2. **Crew model:** tugs that exist independently of players, seats, inputs routed by seat, and cargo on the ship (see "Code changes this implies" above). Do this before the cockpit and maintenance work, which both build on "the tug I'm aboard" and "my seat".
3. **Cockpit view, stages 1–2:** about a week. Camera, V to toggle, two-pass render, then client-side attitude prediction. Bloom has since been removed from `view.ts`, so the two passes are now plain `renderer.render` calls with a `clearDepth()` between them (see the update at the top of the cockpit note).
4. **Maintenance v1:**
   - a server-side `ShipSystems` with a fault director;
   - the four seat-based minigames: Clean Optics, Heat Budget, Breaker Board, Pressure Hunt;
   - clickable cockpit panels (cockpit stage 4) or Svelte overlays.
5. **Belt and Meridian pass:**
   - the field recipe (power-law sizes, shape and spin by size, gravel, landmarks);
   - a Meridian model with radiator wings, turning drums, a tank farm, a shadow shield and a bow ice cap.
6. **Later:** propellant loop, rock spin and drift, walkable cabin or EVA (the "Outside Job" minigame), WebXR.
