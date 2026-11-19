# Realism vs fun

Design research for the EEV Meridian belt-mining game: how other space, mining and co-op games traded scientific realism against fun, and the "realism contract" that follows for this project. Other files in this folder cover the science itself (asteroids, resources, ship design, maintenance). This one covers which realism to keep, which to bend and how to present the bends.

Date: 2026-11-19. Sources are developer talks, interviews, patch notes, reviews and, where nothing better turned up, community threads. Each one is labelled. Throughout, **Said** marks something a developer or creator stated (paraphrased) and **Read** marks my interpretation. The web-search budget ran out before I could cover Elite Dangerous's official flight-model rationale, Juno: New Origins, Rogue System/DCS-style cockpits, Avorion, EVE mining or The Expanse: Osiris Reborn, so those are thin or missing (see Open questions).

## TL;DR

- **Bend scale, keep the hands honest.** Successful games freely bend distance, density, time and rates (KSP's home planet is a tenth of Earth's radius) but keep what you feel on the stick: momentum, mass, flip-and-burn. Players forgive bent numbers, not fake-feeling controls.
- **Put a flight-assist layer between the player and raw physics** (flight assist, dampeners, match-velocity, autopilot), and present it as ship software, so turning it off feels like more control rather than a hard mode.
- **Real-time flight games all cap speed. Tie the cap to the fiction.** Star Citizen sets its cap by how hard the ship can brake (thrust ÷ mass). Space Engineers' engine-limit cap has drawn complaints for a decade.
- **Realism is fun when it creates readable decisions** (Shipbreaker's cutting, Subnautica's oxygen, KSP's failures). It kills fun when it costs real time or distance, or demands knowledge the interface hides (Ostranauts, Starbase).
- **Co-op pressure works when runs are short and failure is survivable.** Shipbreaker's timer became optional after player requests. Lethal Company's quota works in three-day cycles. DRG pays 25% on a failed mission and counts it a win if one dwarf gets out.
- **Sound:** no airborne sound in vacuum. Everything you hear comes through the cabin, the hull, contact, comms or the ship's computer. That's Gravity's and Shipbreaker's rule, and The Expanse's sound team shows how to make it rich.
- **For the current build:** remove the space drag, derive handling from mass, add a flight-computer layer with a velocity vector and stopping distance, and reframe the laser as cut-and-capture.

## Case studies

| Game                     | Kept honest                                    | Bent                                                                        | How the bend is presented                                            | Reception lesson                                                                                                                                 |
| ------------------------ | ---------------------------------------------- | --------------------------------------------------------------------------- | -------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| Kerbal Space Program     | Orbits, delta-v, staging, aero heating         | Patched conics (no n-body); planets ~1/10 scale and ~10× density; time warp | Fictional system and cartoon Kerbals, so nothing to compare against  | Very well received (Metacritic 88); failure is the teacher                                                                                       |
| KSP2                     | Same core                                      | Same, plus planned interstellar travel                                      | n/a                                                                  | Early Access in Feb 2023 went badly over performance, bugs and thin content. Studio closed in 2024. Realism was never the problem; execution was |
| Children of a Dead Earth | Nearly everything (N-body, textbook equations) | Very little                                                                 | n/a                                                                  | Respected niche; one critic said it gave up drama for accuracy                                                                                   |
| ΔV: Rings of Saturn      | Newtonian 2D flight, propellant                | Ring density, 2D plane                                                      | Autopilot as an option; manual flying saves fuel                     | Physics is the main draw; the mining loop is called meditative or thin                                                                           |
| Space Engineers          | Newtonian, mass, thrust per side               | ~100 m/s cap                                                                | Inertial dampeners toggle. Cap admitted to be technical              | Players have asked to raise the cap for years                                                                                                    |
| Elite Dangerous          | Momentum in combat feel                        | Speed caps, the "blue zone" best-turn speed, supercruise                    | Flight Assist on/off                                                 | No official in-fiction reason found; forums argue about it endlessly                                                                             |
| Star Citizen             | Mass, thrusters, g-limits                      | SCM speed cap                                                               | IFCS control law: cap = how fast you can brake                       | Cap is explainable; players still dislike how it bleeds speed                                                                                    |
| Outer Wilds              | Momentum, orbits, oxygen                       | Tiny solar system, exaggerated gravity, 22-minute loop                      | Match velocity, lock-on autopilot, death resets the loop             | Loved (2M+ sold by 2021); some critics found the difficulty unfair                                                                               |
| Hardspace: Shipbreaker   | Mass, momentum, decompression, cutting         | Salvage economics, a work-shift timer                                       | The debt and the shift explain the clock. Open Shift mode removed it | Praised for its labour theme; IGN disliked the intentional tedium                                                                                |
| Deep Rock Galactic       | Nothing literal                                | Everything (it's a fantasy)                                                 | Corporate Mission Control explains the quotas and extraction         | 8M+ sold by Jan 2024; the co-op benchmark                                                                                                        |
| Lethal Company           | Nothing literal                                | n/a                                                                         | "The Company" explains the escalating quota                          | ~10M sold (estimate); quota pressure plus humour                                                                                                 |
| Subnautica               | Oxygen, depth, pressure                        | Biology and scale                                                           | Oxygen as the timer; no guns                                         | Fear comes from the depths, not from combat                                                                                                      |
| Sea of Thieves           | Sailing as shared labour                       | Physics (cartoon)                                                           | "Tools not rules"; ship controls split across the crew               | Crew play is the core strength; quiet sailing is part of the design                                                                              |
| Barotrauma               | Pressure, power, reactor, flooding             | Lots                                                                        | Fixed crew roles                                                     | Emergent crew stories; steep learning curve and heavy reliance on wikis                                                                          |
| Ostranauts               | Atmosphere, wiring, pressure                   | Little                                                                      | Terminals and interfaces                                             | Admired simulation; previews called the interface unfriendly                                                                                     |
| Starbase                 | Ship building to the bolt                      | Little                                                                      | Engineering UI                                                       | Early Access stalled; players blame wiped work and a steep ship designer                                                                         |

### Space flight

**Kerbal Space Program.** **Said:** Squad shrank Kerbin to about 600 km radius for gameplay, raised densities more than tenfold to compensate, and uses patched conics instead of n-body gravity (community analysis adds that this keeps high time warp stable). Falanghe, talking about a later game, said he aims for better-than-average realism, not 1:1, because chasing accuracy drains the fun. **Read:** bending scale, density and time goes unnoticed as long as the controls and orbits behave. Failure teaches: IGN's reviewer failed often enough to quit any other game and kept going, and KerbalEdu and NASA/ESA tie-ins followed. **KSP2** (Early Access 2023) was reviewed mostly negatively for performance, bugs and missing content. Its studio closed in 2024. Nobody blamed the realism.

**Children of a Dead Earth.** Textbook equations, N-body trajectories, lasers invisible apart from a flash. **Read:** maximal realism ends up respected, niche and dry.

**ΔV: Rings of Saturn.** **Said** (store copy): let the autopilot fly, or save fuel flying manually. Reviews credit the physics for satisfying piloting and the autopilot for easing newcomers in. **Read:** an autopilot that costs fuel makes skill an economic choice without blocking anyone, which fits our ice-as-reaction-mass loop.

**Space Engineers.** Newtonian, with toggleable inertial dampeners and a cap of about 100 m/s. **Said:** a Keen developer (2019) said the engine can't compute block damage above roughly 100 m/s. Requests to raise the cap on Keen's tracker go back nearly a decade. **Read:** a technical cap with no in-world explanation becomes a permanent complaint. The dampener toggle is the model to copy.

**Elite Dangerous.** Newtonian underneath, with a fly-by-wire layer, per-ship caps, a best-turn "blue zone", optional Flight Assist off, and supercruise for crossing a system. I found no primary Frontier rationale for the caps. **Read:** separating flight (assisted) from travel (a dedicated mode) works, but the unexplained caps are still argued about a decade on. Its 2018 core mining (read the seismic data, place the charges) is good skill-based extraction that players also call tedious when repeated.

**Star Citizen.** **Said** (2015 design notes): the flight computer sets the combat-speed cap from the ship's ability to brake to zero, as acceleration times a time constant. Cargo mass therefore lowers top speed, so every ship is faster empty. CIG says the cap is for gameplay and technical reasons, not physics. **Read:** the best in-world justification for a cap in the genre: it's a flight-computer safety law that follows from F = ma. Players still dislike it bleeding off speed, so a cap should limit commanded speed, never act as drag.

**Outer Wilds.** Exaggerated Newtonian physics in a tiny system. **Said:** Alex Beachum says the maths is simple but the player experience isn't, so the team did a lot of work to make it easier. The tools: a lock-on autopilot that won't land for you, a held match-velocity button, a 22-minute loop where only knowledge survives death, and ship parts that break on impact and are repaired by hand outside. **Read:** match-velocity is the key assist for any game about rendezvousing with rocks, and hold-to-repair is the right weight for a first maintenance minigame.

**The Expanse: A Telltale Series.** Magboot and zero-g traversal split reviewers: Shacknews called it a plus, GameSpot called it the biggest flaw. **Read:** first-person zero-g is hard to get right (Digital Trends found Shipbreaker's nauseating too), so it's a risk for any EVA feature.

### Work in space and mining

**Hardspace: Shipbreaker.** Physics salvage with decompression, live wiring and reactors that melt down if you're slow. **Said** (GDC 2020): the game went from cosmic horror to an action game the team compared to Fruit Ninja, then settled on a blue-collar fantasy of tearing apart derelicts. Tools should feel like heavy industrial equipment, so a weapon-like tool was cut, and hand-built ships gave way to procedural ones for replay. In July 2020, citing community feedback, Blackbird added Open Shift, with no countdown and no oxygen drain. **Read:** framing it as a job (debt, shifts, a company) makes the constraints read as fiction. When the timer still annoyed people, the fix was to make it optional, and some players argued to keep the oxygen drain for tension.

**Astroneer.** Oxygen comes from tethers you lay out from base. Per a UI analysis, the line also maps your way home. **Read:** a survival constraint turned into a friendly, visible tool, a pattern that would suit propellant or a tow line.

**Deep Rock Galactic.** Four classes with interlocking tools (grapple, platforms, drill, shield), procedurally generated destructible caves, ore deposited into a walking robot, and a drop pod with a 3–5 minute countdown. Per the wiki, missions show their length up front, succeed if one dwarf extracts, and pay 25% even on failure. **Said** (GDC 2023): the Early Access feedback loop shaped the game. **Read:** this is the pacing model to copy: a known shape, a deposit-and-extract rhythm, a closing countdown and generous failure. Community estimates put a mission at 10–40 minutes, about 20 once a group is practised.

**Lethal Company.** The profit quota rises every three-day cycle. The ship leaves at midnight, all scrap is lost if nobody makes it back, and a missed quota ends the run. **Read:** harsh quotas survive in co-op because runs are short, the tone is gallows humour and the loss is shared. Borrow the clear, rising quota and leave out the wipe.

**Subnautica.** **Said:** Charlie Cleveland left guns out from the start, and names oxygen, slow movement and the deep as what make the ocean hard to master. **Read:** without combat, tension has to come from the environment. That's our situation too.

**Sea of Thieves.** **Said:** Rare split the ship's controls so the crew must cooperate, and partly blocks the helm's view so the helmsman relies on callouts. Joe Neate has said that even boredom is an intended emotion. **Read:** interdependence comes from splitting the controls and the information. Downtime stays social only if it's short.

**Barotrauma / Pulsar.** Role-based crews on a shared vessel. Reviews praise the emergent stories and fault the learning curve, the reliance on wikis, and seats with little to do (Pulsar's captain). **Read:** prefer roles chosen by tool that can be swapped at the Meridian.

**Ostranauts / Starbase.** Simulation down to the wire or bolt. Previews called Ostranauts' interface unfriendly. Starbase's player count collapsed, and players blame wiped progress and a steep ship designer. **Read:** opaque systems and fragile progress are the two ways realism kills fun.

## Patterns

### What works

1. **Bend scale, never causality.** KSP's scale, Outer Wilds' tiny system, DRG's caves: nobody minds. People mind when a cause produces the wrong effect, such as a ship slowing without thrust or a cap with no reason.
2. **An assist layer presented as ship software.** Flight Assist, IFCS, dampeners, match-velocity, autopilot. Default on, can be turned off, never takes over the core verb. Players who turn it off feel skilled rather than punished.
3. **Caps that come from a control law.** Tie the speed cap to braking ability (thrust ÷ mass), so it teaches F = ma and laden ships are visibly slower.
4. **Relative-motion HUD aids.** A velocity vector, target-relative velocity, a lock-on, and time or distance to stop. KSP's navball and Outer Wilds' match-velocity make Newtonian space learnable.
5. **Failure that's recoverable and readable.** KSP explosions, Outer Wilds resets, DRG's 25% payout. The player understands why it happened and is back in within a minute.
6. **Constraints wearing a job's clothes.** Debt and shifts in Shipbreaker, Mission Control in DRG, the Company in Lethal Company. A quota from an employer reads as fiction, not as the designer's thumb on the scale.
7. **Pressure that's opt-in or short.** Shipbreaker made its timer optional. DRG's closing pressure is a 3–5 minute countdown at the end, not a clock on the whole mission.
8. **Teaching real concepts.** KSP became a classroom tool, and Outer Wilds' autopilot doubles as a demonstration of how to fly. Players learn the concept because the game needs it.

### Where realism made it fun, and where it didn't

| Realism that created fun                                  | Why                                               | Realism that killed fun                                                                              | Why                                             |
| --------------------------------------------------------- | ------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| Momentum (Shipbreaker, ΔV, Outer Wilds)                   | Every throw or burn has consequences you can read | Real distances (CoaDE, the reason supercruise exists)                                                | Empty minutes of travel                         |
| Careful cutting and decompression (Shipbreaker)           | Skill and planning; mistakes are spectacular      | Real time (orbital transfers, real mining rates)                                                     | Waiting isn't play                              |
| Oxygen as the clock (Subnautica, Astroneer)               | A timer that lives in the world                   | Hidden systems (Ostranauts' terminals, Barotrauma's wiki dependence)                                 | Players can't reason about what they can't see  |
| Mass changes handling (Star Citizen cargo, our laden tug) | A full hold is felt, not just shown               | Losing hours of work (Starbase)                                                                      | Realistic loss with no recovery path            |
| Failure as teacher (KSP)                                  | Explosions are funny and informative              | Total silence (The Expanse dropped it for battles; Cuarón judged a fully silent film would alienate) | Drama flattens out without a substitute channel |

### Co-op specifics

- **What realism adds:** split information and controls create callouts (Sea of Thieves). Complementary tools create rescue moments (DRG's platforms and grapples). Real constraints like mass, heat and oxygen give the team something to manage together.
- **What frustrates groups:** one player waiting with nothing to do, punishment that falls on everyone for one person's mistake, and systems that only the veteran understands (Barotrauma).
- **Patterns that fix it:** keep any single player's downtime short. Pay out partially on failure. Count the mission as successful if one crew member extracts, with no one carrying a personal loss. Make roles a tool choice rather than a seat, and make rescue an action a teammate can take.
- **Session length:** the norm for a run is 15–40 minutes, with a visible shape. DRG missions run about 20 minutes once a group is practised and show length up front. An Outer Wilds loop is 22 minutes. Lethal Company's cycle is three short in-game days. At current tuning our level is roughly 39 deliveries of 60 t (2,340 t of quota). With four tugs at about 1–2 minutes a round trip, that's a 10–20 minute belt plus recall and departure, which is on target.

### Sound

What the sources did:

- **The Expanse (TV).** **Said:** supervising sound editor Nelson Ferreira says season 1 started from the premise that space has no sound, with Gravity as the reference. Showrunner Naren Shankar confirmed they tried to keep ships silent. Sound designer Dave Rose later pushed battles to sound bigger and brighter. The rules that survived: build from real recordings, keep the tech low-tech, default to metal, process helmet dialogue with impulse responses recorded inside the prop helmets, and let helmet-to-helmet contact carry a voice as vibration.
- **Gravity.** **Said:** Glenn Freemantle designed the sound around touch: vibration, contact and the air inside the suit. Cuarón has said they honoured silence as far as they could, but keeping it up for the whole film would have alienated the audience (paraphrased from 2013 coverage). The score filled the gap.
- **Away (Netflix)** found fully silent spacewalks flat and added small contact sounds. **Dead Space** mutes almost everything in vacuum, so a shotgun lands as a distant thud, and the contrast is the horror.
- **Hardspace: Shipbreaker.** **Said** (GDC audio talk, Audiokinetic write-up): it has strict rules for how sound passes between spaces and no airborne sound in vacuum. Hazards stay audible through resynthesised, slightly imperfect cues. **Space Engineers** offers realistic (silent vacuum) and arcade modes per world.

**Read:** total silence isn't sustainable, but nobody needed fake airborne sound to fix that. The working pattern is four channels: your own cabin and hull, contact conduction through the hull or suit, comms, and synthetic cues from the ship's computer. That's enough for a rich mix that stays honest, and the contrast when sound drops out becomes a tool.

### Presenting concessions so nobody feels cheated

- **Hide what has no real reference.** Use a fictional system or a generated belt, and never show a scale comparison.
- **Explain what players can check** with an in-world system: the flight computer, safety limits, a company rule, the refinery.
- **Never put a false number on the HUD.** Every displayed value should be the sim's real value. Bend the inputs, not the readouts.
- **Make costly realism optional,** as Shipbreaker's Open Shift and Space Engineers' sound modes do, but pick one canonical default.

## Realism contract

### Strict: simulated honestly because it's fun

| Rule                                                                                                              | Why it's fun                                                                             | Current build                                                                         |
| ----------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| **No drag in space.** Velocity persists unless something applies force                                            | Momentum is the genre's core pleasure, and flip-and-burn is The Expanse's signature move | `LINEAR_DRAG` 0.6/s is space friction. Move settling into the flight computer (below) |
| **F = ma from real masses.** Dry mass plus cargo sets acceleration and turn rate. Show mass and g on the HUD      | A full hold feels heavy; deciding when to go home is a real choice                       | `LADEN_PENALTY` is a flat factor. Derive it from tonnes                               |
| **The main drive brakes.** Braking means flipping and burning; manoeuvring thrusters are weak                     | Approach planning is a skill; it reads as Expanse                                        | Already flips. Keep it                                                                |
| **Conservation of mass when mining.** The rock loses exactly what you took                                        | Already true and tested                                                                  | Keep                                                                                  |
| **Collision energy scales with relative speed squared**                                                           | Speed near rocks matters; careful flying pays                                            | Currently a 30% bounce with no damage                                                 |
| **Rocks have negligible gravity.** Nothing orbits a 30 m rock                                                     | True, and conveniently simple                                                            | Keep                                                                                  |
| **Reaction mass is a budget, and ice refills it**                                                                 | Ties the resources to flight; the README already calls ice reaction mass                 | Not modelled. Keep it generous                                                        |
| **One hard sun.** Real shadows, softened only by light bouncing off rocks or the hull, plus the tug's floodlights | The Expanse look; floodlights become useful                                              | Rendering decision                                                                    |

### Bent: concessions and how to present them

| Bend                   | Real                                                                              | Game                                  | Presentation                                                                                                                                                    |
| ---------------------- | --------------------------------------------------------------------------------- | ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Field density**      | Belt bodies are typically far apart (see the asteroid research)                   | Rocks within ~3 km, 18 m minimum gap  | In fiction: a fresh collisional debris swarm or a drone-surveyed cluster, given in one briefing line. Never show a "this is the asteroid belt" scale claim      |
| **Mining rate**        | Laser ablation removes grams per second                                           | 2.5–8 t/s                             | Reframe the laser as **cut and capture**: it scores fracture lines and the tug grapples or nets the freed chunks. The rate goes invisible behind that animation |
| **Ore grade**          | Platinum-group metals are trace elements                                          | Tonnes of "platinum" from a 10 m rock | Call it platinum-group ore or concentrate and never quote ppm. Invisible                                                                                        |
| **Speed**              | Nothing in vacuum stops a tug at 50 m/s; propellant allowing, it could reach km/s | 50 m/s cruise, 150 m/s on a hard burn | A flight-computer **approach limit**: the cap is set by stopping distance at current thrust ÷ mass, so a laden tug is slower. Can be exceeded with assists off  |
| **Acceleration**       | 3 g sustained, 9 g on a hard burn is brutal for crew                              | Keep for feel                         | Hard burn as a short, costed action (propellant or g-fatigue) with a vignette and g-meter, in the spirit of The Expanse's juice                                 |
| **Unload rate**        | —                                                                                 | 30 t/s                                | Clamps and conveyor animation. Invisible                                                                                                                        |
| **Time between belts** | Months to years                                                                   | A cutscene and summary                | Transit or cryo cut, as now                                                                                                                                     |
| **Rock spin**          | Small rocks often tumble fast                                                     | Slow or none at first                 | Introduce tumbling rocks as a later hazard tier                                                                                                                 |
| **Visible laser**      | An infrared beam is invisible in vacuum                                           | Must be readable                      | Show the hot spot, the vapour plume and a faint HUD overlay line, never a solid sci-fi beam                                                                     |
| **Losing a tug**       | A lost vehicle                                                                    | Respawn                               | The Meridian launches a spare and repairs cost nickel-iron already delivered. The loss is shared, survivable and in-fiction                                     |

### Assists: layered and owned by the flight computer

Default on, switched with one key. In fiction they're the tug's flight-control system, and they burn a little reaction mass through visible thruster puffs so the fiction holds up.

1. **Manual:** raw Newtonian flight. No damping.
2. **Attitude assist:** holds orientation and performs the flip for braking (today's auto-turn).
3. **Velocity hold (default):** dampeners null drift when you let go, capped at the approach limit.
4. **Target-relative:** lock on to a rock or the bay, **match velocity**, and an approach autopilot to a stand-off range. Mining and docking stay manual-ish: the autopilot stops at the edge and never mines for you.

HUD aids: velocity vector and retrograde markers; target-relative closing speed and time to contact; a stopping-distance ring or "burn now" cue; a short predicted path; mass, acceleration, g and propellant. In a cockpit view these appear as diegetic displays, with the same numbers in both views.

### Never

- **No airborne sound in vacuum.** You hear only (a) your own cabin and hull, (b) things your hull or suit touches (grapple, laser cut, impacts), (c) comms, and (d) ship-computer cues that are clearly synthetic: proximity tones and sonified sensor data. Another tug flying past is silent unless your computer gives it a tone. This is the Gravity and Shipbreaker rule, and The Expanse's sound rules show how to make it rich.
- **No billowing fireballs.** Use flashes, venting vapour and debris.
- **No space friction or unexplained caps.** Every limit belongs to a system the player can name.
- **No false HUD numbers.**
- **No single player's mistake erasing the crew's run.**
- **No tractor beams or force fields.** Use tethers, grapples, nets and clamps.
- **No aliens, energy weapons or artificial gravity on tugs.** The Meridian has thrust or spin gravity only.
- **No hidden-state systems in maintenance.** Every fault is visible, diagnosable and fixable in under a minute.

### Checklist for new features

1. **Hands:** does it respect momentum, mass and cause and effect?
2. **Kind of bend:** does it bend scale, rate or time (fine) or causality (rework)?
3. **Presentation:** is the bend explained in-world or invisible? If neither, rework it.
4. **Learnable:** can a novice succeed with assists on? Does assists-off feel like more control rather than more punishment?
5. **Failure:** is it recoverable within about a minute for the individual, and is its cost shared rather than run-ending?
6. **Co-op:** does it give players a reason to talk or help without leaving anyone idle for more than about 30 seconds?
7. **Truth:** is every number it shows the simulation's real number?
8. **Tone:** does it pass the Never list, especially sound, fire and beams?
9. **Budget:** does it fit a 15–30 minute belt?
10. **Teaching:** could a player explain the real concept afterwards?

## Open questions

- **Setting:** is the Meridian in the Sol belt or travelling between systems? A generated, extrasolar belt makes the density bend invisible. In Sol, it needs the debris-swarm framing.
- **Reaction mass:** model it now (ice → propellant loop), or later? It's the cheapest way to make the assist layer and hard burn cost something.
- **Damage and loss:** what does a collision do, and what does a lost tug cost the crew?
- **Roles with single-seat tugs:** interdependence needs either tool roles (cutter, hauler with a big hold, surveyor with ore-grade scans, tug with tow lines) or shared tasks on the Meridian. Which one?
- **Cockpit view:** view only, or an input surface? Clickable cockpits (DCS, Rogue System) appear to serve a small niche (not researched in depth). Digital Trends found Shipbreaker's first-person zero-g nauseating, and GameSpot called the Telltale Expanse's zero-g movement its biggest flaw.
- **Maintenance minigames:** start with Outer Wilds-weight hold-to-repair, and Sea of Thieves-style tasks a teammate can help with (patching, venting heat).
- **Research gaps:** I didn't find Frontier's own rationale for Elite's speed caps, and didn't cover Juno: New Origins, Avorion, EVE's mining design or The Expanse: Osiris Reborn, because the web-search budget ran out.

## Sources

- KSP: [Wikipedia: Kerbal Space Program](https://en.wikipedia.org/wiki/Kerbal_Space_Program) (scale, patched conics, KerbalEdu, reception); [Game Informer: The story of KSP (2013)](https://www.gameinformer.com/games/kerbal_space_program/b/pc/archive/2013/09/01/the-story-of-kerbal-space-program.aspx); [Shacknews: Falanghe on realism (KitHack Model Club)](https://shacknews.com/article/139226/kithack-model-club-dev-interview-realism-rc-vehicles); [KSP forum: patched conics vs n-body](https://forum.kerbalspaceprogram.com/topic/45228-on-newtonian-trajectories-vs-patched-conics/page/4)
- KSP2: [Wikipedia: Kerbal Space Program 2](https://en.wikipedia.org/wiki/Kerbal_Space_Program_2); [PC Gamer: "Too early access for early access"](https://pcgamer.com/too-early-access-for-early-accessplayers-react-to-kerbal-space-program-2-launch)
- Children of a Dead Earth: [Steam page](https://store.steampowered.com/app/476530); [TV Tropes summary](https://tvtropes.org/pmwiki/pmwiki.php/Videogame/ChildrenOfADeadEarth)
- ΔV: [GOG page](https://www.gog.com/en/game/dv_rings_of_saturn); [GamingOnLinux review](https://www.gamingonlinux.com/2023/07/dv-rings-of-saturn/page=1/); [Bonus Stage review](https://www.bonusstage.co.uk/archives/167655)
- Space Engineers: [Steam thread with Keen developer on the 100 m/s cap (2019)](https://steamcommunity.com/app/244850/discussions/0/1636417554422510705/); [Keen support: raise the cap](https://support.keenswh.com/spaceengineers/pc/topic/24907-potential-increases-to-top-speed-limits-to-them); [Marek Rosa blog, Jan 2014 (sound design, realistic/arcade modes)](https://blog.marekrosa.org/2014/01)
- Elite Dangerous: [Fan wiki: Flight Model](https://elite-dangerous.fandom.com/wiki/Flight_Model); [Frontier forum: "ED does not do what Newton's laws say"](https://forums.frontier.co.uk/threads/ed-does-not-do-what-newtons-laws-say.627770/page-2); [Out of Lives: deep core mining (2018)](https://outoflives.net/2018/12/20/detonation-imminent)
- Star Citizen: [Design Notes: Flight Model Changes in Alpha 2.0 (2015)](https://robertsspaceindustries.com/en/comm-link/engineering/15031-Design-Notes-Flight-Model-Changes-In-Star-Citizen-Alpha-20) ([mirror](https://starcitizen.tools/Comm-Link:Design_Notes_-_Flight_Model_Changes_in_Star_Citizen_Alpha_2.0))
- Outer Wilds: [Wikipedia](https://en.wikipedia.org/wiki/Outer_Wilds); [Vice: how Mobius made space physics fun](https://www.vice.com/en/article/how-outer-wilds-developers-mobius-digital-made-space-physics-fun); [Game Developer: Live, die, repeat](https://www.gamedeveloper.com/design/live-die-repeat-how-i-outer-wilds-i-piques-curiosity-in-an-ambivalent-solar-system); [Steam thread on match velocity](https://steamcommunity.com/app/753640/discussions/0/3110266679785540459); [GDC 2020: 4D level design of Outer Wilds](https://gdconf.com/news/see-4d-level-design-outer-wilds-deconstructed-gdc-2020)
- The Expanse games: [GameSpot review](https://Gamespot.com/reviews/the-expanse-a-telltale-series-review-choices-that-matter/1900-6418098/); [Shacknews review](https://shacknews.com/article/137270/the-expanse-a-telltale-series-is-a-safe-but-reliable-comeback)
- Hardspace: Shipbreaker: [Wikipedia](https://en.wikipedia.org/wiki/Hardspace:_Shipbreaker); [Game Developer: GDC 2020 development talk](https://www.gamedeveloper.com/production/inside-the-twisting-turning-development-of-i-hardspace-shipbreaker-i-); [Official X post on Open Shift (Jul 2020)](https://x.com/ShipbreakerGame/status/1280909516662595584); [PC Gamer: Open Shift](https://www.pcgamer.com/hardspace-shipbreaker-is-adding-a-new-mode-with-no-time-limit); [Focus Entertainment news (Aug 2020)](https://www.focus-entmt.com/en/news/hardspace-shipbreaker-expands-early-access-content-with-new-game-mode-and-more); [Steam thread on Open Shift](https://steamcommunity.com/app/1161580/discussions/0/2577697791647395166/); [GDC Vault: Breaking the Silence, the sound of Shipbreaker](https://gdcvault.com/play/1027227/Breaking-the-Silence-The-Sound); [Audiokinetic: Sound in the silence of space](https://www.audiokinetic.com/en/sound-in-the-silence-of-space-the-systems-of-hardspace-shipbreaker/)
- Astroneer: [Wikipedia](https://en.wikipedia.org/wiki/Astroneer); [Game Developer: Astroneer UI analysis](https://gamedeveloper.com/business/an-analysis-of-astroneer-s-ui-system)
- Deep Rock Galactic: [Wikipedia](https://en.wikipedia.org/wiki/Deep_Rock_Galactic); [DRG wiki: Mission](https://deeprockgalactic.wiki.gg/wiki/Mission); [Game Developer: GDC 2023 live-game talk](https://www.gamedeveloper.com/marketing/developing-a-live-game-that-never-truly-left-early-access-with-deep-rock-galactic); [Steam thread on mission lengths](https://steamcommunity.com/app/548430/discussions/1/601891926086565671)
- Lethal Company: [Wikipedia](https://en.wikipedia.org/wiki/Lethal_Company); [Game Developer: ~10M sold estimate](https://gamedeveloper.com/business/lethal-company-sold-an-estimated-10-million-copies)
- Subnautica: [Motherboard on Subnautica](https://motherboard.vice.com/en/article/qkvy47/there-arent-many-underwater-games-but-subnautica-proves-thats-a-mistake); [Kotaku on the no-guns decision](https://kotaku.com/1768973476); [Game Developer: GDC 2019 design of Subnautica](https://www.gamedeveloper.com/design/video-inside-the-design-of-i-subnautica-i-)
- Sea of Thieves: [MCV: When We Made Sea of Thieves](https://mcvuk.com/development-news/when-we-made-sea-of-thieves/); [Fandom: Why Sea of Thieves wants players to be bored](https://www.fandom.com/articles/sea-of-thieves-wants-players-bored); [Xbox Wire: Tools Not Rules](https://news.xbox.com/en-us/?p=191429)
- Barotrauma / Pulsar: [Gert Lush review](https://gertlushgaming.co.uk/barotrauma-review-steam/); [Vaporlens review summary](https://vaporlens.app/app/602960/barotrauma); [Co-optimus on Pulsar](https://www.co-optimus.com/article/11553/pulsar-features-cooperative-space-exploration-with-a-side-of-permadeath.html)
- Ostranauts / Starbase: [Worthplaying preview of Ostranauts (2020)](https://worthplaying.com/article/2020/10/29/previews/122619-pc-preview-ostranauts/); [MMOs.com on Starbase's decline](https://mmos.com/news/starbase-slow-development-low-player-count)
- Sound: [A Sound Effect: The Expanse](https://www.asoundeffect.com/the-expanse-sound/); [GeekWire: The Expanse's one big exception](https://www.geekwire.com/2018/science-expanse-tv-show-sticks-space-realities-one-big-exception/); [NPR on The Expanse](https://www.npr.org/sections/13.7/2017/03/28/521748974/the-expanse-how-great-science-fiction-preps-us-for-the-future); [British Cinematographer: Glenn Freemantle on Gravity](https://britishcinematographer.co.uk/glenn-freemantle-gravity/); [No Film School: Cuarón on Gravity's sound](https://nofilmschool.com/2013/10/alfonso-cuaron-discusses-approach-to-sound-in-gravity); [Senses of Cinema: sound and realism in Gravity](https://www.sensesofcinema.com/2014/feature-articles/there-is-nothing-to-carry-sound-defamiliarization-and-reported-realism-in-gravity/); [Space.com: the sound of Away](https://www.space.com/netflix-away-hilary-swank-sound-design.html); [PC Gamer: Dead Space's sound](https://www.pcgamer.com/one-of-dead-spaces-scariest-sounds-is-san-franciscos-public-transportation); [Bloody Disgusting: Dead Space 2 audio](https://bloody-disgusting.com/news/121516/bd-exclusive-the-sound-and-music-of-dead-space-2-2/)
