# Mining gameplay

Scope: how other games make ship-based mining fun, with Star Citizen's current system as the main case, and original proposals for the cutter seat of the two-seat Prospector tug. This covers gameplay only. The laser physics is being researched separately, so every number in the proposals is a starting point for that note to confirm. No project code was changed. Compiled 2026-11-19.

Star Citizen is described as of **Alpha 4.10.x** (4.10.2, 9 October 2026). Alpha 4.11 was on the roadmap in August 2026, but I found no notes for it. Labels: **Dev** is something the developer stated or wrote in patch notes. **Players** is community opinion or a third-party guide. **Read** is my interpretation. **[R]** is recalled and not re-checked this session.

## TL;DR

- **Star Citizen's loop:**
  1. Scan a rock and read its mass, resistance, instability and composition.
  2. Throttle the laser to keep the rock's energy in a green window until a fracture meter fills. Overshooting makes it explode.
  3. Tractor in the fragments, inert rock included, and refine them.

  The depth is in the equipment. Laser heads trade window width against charge speed and range. Modules give permanent or limited-use buffs. Hand-placed gadgets change the rock itself.

- **What works there:**
  - one real-time control task with a visible band and a dramatic cliff;
  - a scan that says before you commit whether your kit can break the rock;
  - real equipment trade-offs;
  - big rocks that need several lasers.
- **What doesn't:**
  - The 2015 design's pilot, scanner and cargo-handler jobs collapsed onto one beam operator, so the MOLE pilot mostly parks.
  - Instability is random wobble rather than information you can read.
  - Ore quality has felt like a lottery since 4.7.
  - Players need calculators to know whether a rock is breakable.
  - Refining means real-time waits.
- **Elsewhere:** Elite's core mining (read the fissures, land the charges in a yield band) is the best-liked kind. Shipbreaker's hazards punish carelessness, not chance. EVE's cycle mining is the loop to avoid.
- **Lessons:**
  - Make disturbances readable before they hit.
  - Make failure cost something without wiping the haul.
  - Tie value to choices, not dice.
  - Give the pilot a physical job that the cutter's choices make easier or harder.
- **Proposals:**
  - **Kerf Line:** trace a cut along scanned cracks, holding line energy in the material's spall band while the pilot holds the focal band.
  - **Crazing:** crack ice and brittle stone with timed thermal-shock pulses.
  - **Despin and Catch:** null a freed block's tumble with off-centre ablation pulses while the pilot nets it.
  - **Recommendation:** build Kerf Line plus Despin and Catch first, and add Crazing for the ice stops.

## Star Citizen's mining loop

### How it changed

| Version | Date         | Mining change                                                                                                                                                                                    |
| ------- | ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 3.2     | 2018         | Ship mining arrives with the single-seat Prospector                                                                                                                                              |
| 3.19    | May 2023     | Balance pass. Adds a difficulty forecast for your loadout, a "cluster" property and inert filtering. Several MOLE lasers on one rock get an instability bonus; several Prospectors get a penalty |
| 4.1     | Mar 2025     | Drake Golem: a single-seat starter with an integrated laser                                                                                                                                      |
| 4.5     | 17 Dec 2025  | Engineering: power, heat and coolers, fuses, wear, and a "mining mode" power split. Refining yield cut from about 85% to 45%, with prices raised to compensate                                   |
| 4.7     | 25 Mar 2026  | Ore quality (245–1000) for crafting. Several resources per rock. High-value rocks hold less. Co-op QV Breaker Stations                                                                           |
| 4.8     | 14 May 2026  | Quality snaps to fixed bands. Fixes nodes showing as "Impossible"                                                                                                                                |
| 4.10.x  | Aug–Oct 2026 | Ore containers persist across patches, and a new mining contract giver. No balance changes found                                                                                                 |

### The loop

| Stage           | Player action                                                                                       | What matters                                                                                                                                                                                                  |
| --------------- | --------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Find**        | Ping in mining mode, then scan up close                                                             | Mass, resistance (power needed), instability (how erratic the charge is) and composition (percent per element, the rest inert). Also a difficulty rating against your loadout and, since 4.7, quality per ore |
| **Fracture**    | Fire and throttle the beam. While the energy level sits in the green band, the fracture meter fills | Above the band, a catastrophic charge builds and the rock explodes, destroying the ore and possibly the ship. Instability makes the level surge                                                               |
| **Range**       | Stand off from the rock                                                                             | Each head has an optimal and a maximum range (about 3× optimal). Lancet MH2: 45/135 m. Helix I: 15/45 m. The old official guide says closer is denser and stronger, but the falloff curve isn't documented    |
| **Extract**     | When a fragment turns purple, switch to the extraction beam                                         | It pulls in everything, inert included. Filtering trades away extraction speed                                                                                                                                |
| **Haul/refine** | Fill the Prospector's 32 SCU and fly to a refinery                                                  | Refining methods trade speed, cost and yield. Jobs run in real-time hours [R]                                                                                                                                 |

**Equipment** (wiki data, 4.10.x):

- **Heads.** The Arbor widens the window 40%. The Lancet narrows it 60% but charges 40% faster and filters inert; the wiki calls it a group-mining support laser. The Klein cuts resistance 45% but adds 35% instability.
- **Modules.** Passive modules trade permanently, such as more power for a narrower window. Active modules are timed and limited-use, for example +30% window for 30 s, six uses.
- **Gadgets** are placed by hand on the rock. One cuts instability 70% but raises resistance; another doubles the window but slows charging. Stacking gadgets risks a catastrophic explosion.

**Crew and multi-ship.**

- **The MOLE** carries a pilot and three operators on separate turret heads. The heads can split across rocks or converge on one big rock, and their power adds. Only the mining seats can fire, and per the official Q&A it's possible but not effective to fly solo.
- **4.7's Breaker Stations** are the newest co-op layer. Crews restore a derelict station, craft focus lenses from mined crystals and set them in alignment slots. The station's laser then cracks a giant asteroid, and more lenses go deeper.
- **Engineering (4.5)** applies to mining ships generically. I found no laser-specific heat model.

### Developers and players

**Dev:**

- **Design Notes: Mining (c. 2015)** promised that no step would let a player press a button and wait. It planned:
  - a pilot who chooses the approach, may rotate the asteroid and flees when it's about to blow;
  - a scan operator who hand-guides probe missiles;
  - a beam operator who chooses between scalpel and sledgehammer;
  - a cargo operator who steers fragments by judging their centre of mass;
  - hazards from volatile chain reactions, seismic tremors that add up, and gas pockets.
- **3.19** aimed to make multi-crew worthwhile and more materials worth mining. Its post-mortem reported a very positive reception and several viable strategies.

**Players:**

- **Like:** the bar's tension, the loadout puzzle and group cracking.
- **Dislike:**
  - **Quality.** A Spectrum thread calls 4.7 quality luck rather than skill and asks for it to follow extraction performance. Others complained about inventory bloat, which 4.8's bands partly answered.
  - **Hidden numbers.** Calculators (Regolith, BreakPoint, a breakability chart) exist because the in-game readout doesn't settle whether your heads can crack a rock.
  - **Context.** A Spectrum post calls mining underwhelming unless it feeds something bigger.
  - **Newcomers** find it overwhelming.
  - **Bugs** made rocks always explode (3.18) or show as impossible (4.8).
  - **Short trips.** One common-ore rock can fill a Prospector.

**Read:** Keep the bar, but make its disturbance something you read ahead rather than noise. Group mining works because the rule is simple (powers add) and big rocks need it. The 2015 roles beyond the beam operator mostly didn't ship, and that gap is the opening for a two-seat tug.

## Other games

**Elite Dangerous.** Elite has three ways to mine:

- **Laser mining.** A prospector drone reads a rock, lasers knock fragments off and collector drones gather them. It's skill in choosing rocks, then holding the trigger.
- **Sub-surface deposits.** A displacement missile is fired into the deposit and detonated at the right moment [R].
- **Core mining (2018).** Find the core rock's fissures and place seismic charges, with strength set by how long you hold the trigger. Keep the total in a blue yield band. An overshoot is fixed by disarming a charge, not by an explosion.

**Players** rank core mining the most engaging. Some find aiming at a spinning rock painful. Surface mining from the Rhino buggy arrived in September 2026; early reports say it's fun to drive, but hotspots are hard to find again. **Read:** read the rock, commit to a plan and land in a band. A recoverable overshoot beats an instant cliff.

**Space Engineers (and SE2).** Drill blocks chew through voxel asteroids, and an ore detector marks deposits. The skill is in building the ship (thrust against load) and flying a heavy rig. The chore is holding a drill to stone, then hauling. SE2 is in alpha: basic drilling arrived in 2025, and VS2.3 (July 2026) reworked ore distribution. **Read:** mass makes cargo matter, but drilling itself isn't a skill.

**Hardspace: Shipbreaker.** You cut derelicts apart at marked cut points with a precise point mode and a wide line mode, then sort the pieces [R]. Pressurised rooms, fuel lines, live wiring and reactors punish carelessness, never chance. The skill is knowing what to cut and in what order. Reviews love the satisfaction and fault the unexplained mechanics and the repetition. **Read:** this is the best model for precise cutting with learnable hazards. A rock face should read like a ship's cut points.

**Deep Rock Galactic.** Mining takes a few pick swings. The work is reaching the ore with class tools: drilling, grappling, platforms and ziplines. **Dev:** the aim is roughly half exploring and half fighting, with mining counted as exploring, under a "co-op first" motto. **Read:** keep extraction short and put the co-op into getting there.

**EVE Online.** Lasers mine locked rocks in timed cycles, and AFK and bot mining have long been concerns. The 2021–22 waste mechanic drew protests. In 2025 CCP called it only half a mechanic, admitted that spreading value across small rocks added labour without reward, and said it was exploring core mining gameplay. **Read:** if the best play is to look away, it isn't gameplay.

**ΔV: Rings of Saturn.** A top-down Newtonian miner. Thrust pushes debris, the reactor is cooled by propellant, and lasers show only where something scatters them. The skill is flying precisely among drifting debris and choosing equipment trade-offs. One review says it may wear thin after a weekend. **Read:** the closest match in tone, with physics as both the toy and the hazard.

**Astroneer.** Its creator describes the terrain tool as an airbrush rather than a chisel. Nodes shatter into flakes that get sucked up, and upgrades let you choose what you collect. There's little skill, but it feels good. **Read:** feel and feedback matter as much as the rules.

## Lessons for a two-seat tug

**What creates skill and tension:**

1. **Read, then commit.** The best moments follow a scan that sets up a plan: SC's forecast, Elite's fissures, Shipbreaker's cut points. A scan should change what you do.
2. **One continuous task with a visible band,** and disturbances you can see coming. SC proves the band. Its noise-driven instability is the weak part.
3. **Kit that trades one quality for another,** such as window against speed or range against power, so loadout is a choice, not a ladder.
4. **Failure that costs and teaches.** Shipbreaker's hazards can be learned. SC's explosion is all or nothing, and a co-op crew shouldn't lose a haul to one twitch.

**What makes it a chore:**

- waiting, as in EVE's cycles and SC's refinery;
- dice overriding skill, as with SC's quality;
- spreadsheet numbers;
- cleanup with no decisions;
- a crewmate with nothing to do (the MOLE pilot);
- every rock playing the same.

**Involving the pilot.** The physics gives the pilot real jobs, best when they're coupled to the cutter's choices:

- **Focal band.** A tighter spot cuts faster but stays focused over a shorter distance. So the cutter's focus sets how tightly the pilot must hold the standoff.
- **Angle and plume.** Glancing angles waste power. Sitting on the beam line puts the tug in the plume, which fouls the optics.
- **Push and spin.** Ablation shoves the rock, and off-centre hits add spin. A freed block drifts off tumbling, and catching it is the pilot's moment.
- **Two tugs.** Two tugs on opposite faces cancel each other's push, which gives them a physical reason to share a rock.

**Solo.** The autopilot's station-keeping should cover the empty seat less well, never not at all: a wider dead band, slower response and no dodging of outbursts. Seat switches should land at natural pauses (plan, cut, catch). Each design needs a lower-pressure way to play, and nothing should need two pairs of hands at once.

## Proposals

**Shared basis** (game behaviour proposed for the physics note to check):

- Lab tests find rock removal cheapest in the **spallation zone just before melting**, and pulsed beams with rest time beat continuous ones (Gahan et al., DOE).
- Thermal cycling cracks boulders on Bennu (Molaro et al. 2020).
- Ablation pushes at about 10–100 µN/W (asteroid-resources §4), scaled here by the same time compression as cutting, so a freed block leaves at about 0.1–0.5 m/s.
- Plume deposits foul the optics (ship-maintenance).

| Material           | Under the beam                                    | Spall band                                                                                                | Standoff (proposed)   | Fouling       |
| ------------------ | ------------------------------------------------- | --------------------------------------------------------------------------------------------------------- | --------------------- | ------------- |
| Water ice          | Conducts poorly; cracks and sublimates            | Low and wide. Overdriving sends out a steam jet, which shoves the rock and frosts the optics              | Far, about 60–80 m    | Frost         |
| Nickel-iron        | Conducts fast; ductile, so it needs melt-and-blow | High and narrow. Too little and heat runs off. Too much and the plume blocks the beam and shoves the rock | Close, about 25–40 m  | Metal film    |
| PGM stony-iron     | Silicate spalls; metal grains soak heat up        | Medium. Absorbed power jumps from grain to grain                                                          | Middle, about 40–60 m | Grit and film |
| Later: C-rubble    | Loose; heat drives off water                      | No cutting needed                                                                                         | Despin and Catch only | Dust          |
| Later: ammonia ice | Volatile; prone to outbursts                      | Very low; suits Crazing                                                                                   | Far                   | Frost         |

### 1. Kerf Line (recommended core)

**Loop.**

1. On the laser-camera view of a face, the scan overlay shows existing cracks, inherited from the swarm's break-up, and a grain map.
2. The engineer draws a kerf that links cracks to outline a block of the size and grade they want. Cutting along a crack is quick; cutting across solid rock is slow.
3. The pilot settles at the material's standoff.
4. The cutter traces the line. Progress depends on **line energy** (power ÷ traverse speed) staying in the material's spall band, shown on a gauge, and passes deepen the kerf.
5. When the outline breaks through, the block releases and play moves to capture.

**Inputs.**

- **Cutter:** spot steering (snapped to the line within a tolerance), power, traverse speed, and focus (tight, medium or loose).
- **Pilot:** hold the standoff inside the focal band, keep incidence under about 30°, and stay out of the plume cone.

**Scan reveals:**

- **Cracks**, from radar sounding.
- **The grain map**, from multispectral imaging, sharpened by an optional low-power LIBS pass along the line that costs time.
- **Thermal inertia**, which sets band width and how quickly the face soaks heat.
- **Volatile-pocket odds**, from the neutron spectrometer.
- **Block grade.** Where you cut decides what you get, not a roll.

A metal grain shows on the map before the spot reaches it, so the cutter can ease off in time.

**Failure modes** (no failure destroys the rock):

- **Under-driving:** the face soaks heat and the band creeps up and narrows. The laser's waste heat feeds Heat Budget.
- **Overdriving:** stone glazes, sealing the segment and forcing a bypass. Iron plume-stalls and shoves the rock. Ice jets steam. Current spikes feed Breaker Board.
- **Pilot drift:** the beam defocuses.
- **Plume:** fouling that scales roughly as 1/standoff² feeds Clean Optics.
- **Too close:** ejecta feeds Pressure Hunt.
- **Fine station-keeping:** the small pulses feed Stuck Jet.
- **Volatile breach:** the rock's spin gets kicked.

**Co-op hooks.**

- Focus is a negotiation: tight is fast for the cutter and hard for the pilot.
- The cutter calls grains ahead.
- Opposite-face tugs cancel each other's push.
- A third player reads scans from the Meridian.

**Solo.** Cut while the autopilot holds the standoff with a wider dead band, which pushes you toward loose focus. Or fly while an auto-cutter runs mid-band at about 60% speed with no look-ahead, glazing now and then.

**Cost: medium, about two weeks to a prototype.**

- Face maps are generated from the rock's seed on both client and server, so they never cross the wire.
- The server keeps per-cut state: segments, depth and face temperature.
- A new `ClientMsg::Cutter { spot, power, speed, focus }` message.
- A Svelte canvas panel (no three.js in `ui/`).
- V1 works on today's static rocks (standoff, angle, plume). Following a pushed rock waits for rock motion.

**Upgrades between stages:**

- a bigger aperture, for the same spot from further off;
- adaptive focus, which suits solo play;
- a pulsed mode, which widens the band;
- LIBS look-ahead;
- more cover slides and purge gas;
- absorber darts, a consumable that darkens bright ice or metal for one segment and widens the band;
- more power, which is faster but narrows the margin on ice.

### 2. Crazing (ice and brittle stone)

**Loop.** The face is a grid. The cutter fires short pulses at chosen cells. Heat spreads by conduction and fades by radiation. Stress builds where hot meets cold, and a crack grows where that stress beats the local toughness; existing microcracks lower it. The aim is to join cracks around a block. Over-pulsing warms the whole area and kills the gradient. Waiting too long lets the hot spot fade. So the rhythm is: pulse, let the gradient peak, pulse the neighbour.

**Inputs.** Cell, pulse energy, and a quench jet: meltwater sprayed on a hot cell sharpens its gradient, spending water, the game's spine, as a tool.

**Scan reveals:** thermal inertia, microcrack density, volatile pockets, and the dark crust over the ice.

**Failure modes:**

- heat soak;
- a volatile outburst that spins the rock and sprays debris (Pressure Hunt);
- a crack that runs the wrong way, splitting the rich zone or freeing a block too big for the hold;
- frost on the optics.

**Pilot.** Keep the face presented, since edge pulses add torque. Move to a second face when a crack needs another angle. Be in position at the "release imminent" cue, when stored stress pops the block free.

**Co-op.** The cutter plans and the pilot provides the angles. Two tugs can heat opposite faces.

**Solo.** The calmest of the three: little time pressure, the autopilot holds, and you switch seats at the release cue.

**Cost: low to medium, about one to one and a half weeks.** A server-side diffusion grid of about 24×24 cells and a grid UI.

**Upgrades:** finer pulse timing, a better thermal camera, more quench water, and sharper radar crack maps.

Crazing is poor on nickel-iron, which is ductile and won't craze. That's welcome: materials play differently.

### 3. Despin and Catch (finale; rubble stage)

**Loop.** A freed block, or a loose boulder at a rubble stop, tumbles away. The cutter fires low-power ablation pulses at chosen points. Each pulse pushes along the surface normal where it hits, adding drift and torque (r × F), and a ghost preview shows the result. The pilot closes, matches velocity and centres the catch cone or net. Capture succeeds below about 0.5 m/s of relative speed and a spin limit.

**Inputs.** Cutter: aim point and pulse. Pilot: rendezvous.

**Scan reveals:** LIDAR shape, spin state and centre of mass. The estimate sharpens with tracking time.

**Failure modes:**

- an overpush, which means a propellant-costly chase;
- spinning it up;
- a hit on the parent rock that shatters the block, losing part of it;
- a hit on the tug (Pressure Hunt);
- plume on the optics from close pulses;
- an off-axis catch (Trim the Hold).

**Co-op.** Each step leaves the next player a harder or easier job: a clean cut releases a calm block, and a sloppy one releases a tumbler. The other tug can catch while you cut the next.

**Solo.** Despin from the cutter seat, then switch seats. Or rely on a net auto-capture that tolerates a slower tumble.

**Cost: low to medium, about one week.** A `Chunk` entity kind with linear and angular velocity, an impulse per pulse, and a capture test. This is also the whole loop for carbonaceous rubble.

**Upgrades:** a bigger net or cone, better LIDAR, and grapple arms for faster tumbles.

### Recommendation

Build **Kerf Line plus Despin and Catch** as v1: about three weeks, cut then catch.

- **Kerf Line keeps SC's best structure,** a band held in real time, but makes the band physical (spallation against melting) and the disturbances readable.
- **It couples the seats:** the cutter's focus sets the pilot's tolerance.
- **Despin and Catch** gives the pilot a skill moment and makes the cut's quality matter.
- **Crazing follows** as the mode for the ice and ammonia stops.

Starting pacing:

- planning: 5–10 s (scanning happens in transit);
- cutting: 40–70 s;
- catching: 10–20 s.

That's about 1.5 minutes per block, with two or three 20–30 t blocks per 60 t hold.

## Open questions

1. **Rock motion.** Following a pushed rock and spin-matching need the rock spin and drift that the README defers. When does that come?
2. **Latency.** The cutter spot is client-predicted against server-authoritative thermal state. How far should bands widen to absorb about 100 ms?
3. **Physics numbers.** The spall band per material, depth of focus against spot size, the push exaggeration and the standoffs are for the physics note to set.
4. **Quotas and grade.** Retune quotas for about 1.5 minutes per block. Should grade vary within a rock?
5. **Auto-cutter.** May a crewed tug fall back to the auto-cutter?
6. **Worst case.** Is the worst failure a lost block plus optics damage, never an exploding rock?
7. **Star Citizen.** Re-check once the 4.11 notes are out, and look for the undocumented range falloff.

## Sources

**Star Citizen: official**

- Design Notes: Mining (c. 2015): https://api.star-citizen.wiki/comm-links/14522
- Alpha 3.19.0 patch notes (17 May 2023): https://api.star-citizen.wiki/comm-links/19295
- Alpha 3.18 & 3.19 Post Mortem: https://api.star-citizen.wiki/comm-links/19471
- Q&A: ARGO MOLE: https://robertsspaceindustries.com/comm-link/engineering/17403-Q-A-ARGO-MOLE
- Q&A: Drake Golem: https://api.star-citizen.wiki/comm-links/20509
- Industrial Gameplay Guide (updated 2026): https://api.star-citizen.wiki/rsi/comm-links/20050
- Engineering Gameplay Guide: https://api.star-citizen.wiki/comm-links/20935
- Alpha 4.7: Welcome to the Rock: https://api.star-citizen.wiki/comm-links/21038

**Star Citizen: wiki and community**

- Patch summaries: [4.5](https://starcitizen.tools/4.5), [4.7](https://starcitizen.tools/4.7), [4.8](https://starcitizen.tools/4.8), [4.10.0](https://starcitizen.tools/Star_Citizen_Alpha_4.10.0)
- Wiki pages: [Mining](https://starcitizen.tools/Mining), [Guide:Mining](https://starcitizen.tools/Guide:Mining) (3.8.1), [Ore quality](https://starcitizen.tools/Ore_quality), [Mining gadget](https://starcitizen.tools/Mining_gadget), [QV Breaker stations](https://starcitizen.tools/QV_Breaker_stations), [Golem](https://starcitizen.tools/Golem)
- Laser heads: [Lancet MH2](https://starcitizen.tools/Lancet_MH2_Mining_Laser), [Arbor MH1](https://api.star-citizen.wiki/items/arbor-mh1-mining-laser), [Helix I](https://api.star-citizen.wiki/items/helix-i-mining-laser)
- EXPCARRY, laser and module guide (4.10.2): https://expcarry.com/star-citizen-mining-lasers-modules-guide
- Calculators: [Breakability chart](https://mort13.github.io/BreakabilityChart/), [BreakPoint](https://breakpoint-cxz.pages.dev/)
- Spectrum, 4.7 quality feedback (title read; contents via search summary): https://robertsspaceindustries.com/spectrum/community/SC/forum/4/thread/feedback-4-7-quality-system-inventory-bloat-1-1000
- Spectrum, "gets more boring": https://robertsspaceindustries.com/spectrum/community/SC/forum/4/thread/wow-star-citizen-gets-more-boring-patch-after-patc
- Scopique on the 4.8 PTU (now 404; via search summary): https://scopique.github.io/scopique_blog/posts/2026/04/30/rock-on-mining-updates-in-star-citizen-4-8-ptu/
- Reddit, Prospector efficiency (mirror): https://lr.us.psf.lt/r/starcitizen/comments/1je0f2g/prospector_mining_efficiency
- Massively OP, 4.11 roadmap: https://massivelyop.com/2026/08/14/star-citizen-tentatively-lists-planet-generation-updates-new-sandbox-missions-and-new-gear-for-alpha-4-11/

**Other games**

- Elite Dangerous:
  - [Chapter Four announcement](https://frontier.co.uk/node/903)
  - [Deep core mining guide (Reddit mirror)](https://reddit.birdcat.cafe/r/EliteDangerous/comments/a8dhju/elite_deep_core_mining_guide)
  - [Frontier forum on mining](https://forums.frontier.co.uk/goto/post?id=7253929)
  - [Rhino preview](https://massivelyop.com/2026/08/27/elite-dangerous-takes-a-quick-look-at-the-rhino-vehicle-surface-mining-and-a-new-operation-arriving-september-2/)
  - [Rhino impressions](https://forums.frontier.co.uk/threads/using-the-rhino-and-surface-mining-first-impressions.649461/)
- Space Engineers 2:
  - [Dev diary, 29 May 2025](https://blog.marekrosa.org/2025/05/mareks-dev-diary-may-29-2025.html)
  - [VS2.3](https://support.keenswh.com/spaceengineers2/pc/announcement/space-engineers-2-alpha-vs2-3-drive-automate-detonate)
- Hardspace: Shipbreaker:
  - [PC Gamer review](https://www.pcgamer.com/hardspace-shipbreaker-review)
  - [GameWatcher review](https://www.gamewatcher.com/reviews/hardspace-shipbreaker-review/13188)
  - GDC framing in [realism-vs-fun.md](realism-vs-fun.md)
- Deep Rock Galactic:
  - [GamingBolt interview](https://gamingbolt.com/deep-rock-galactic-interview-heigh-ho-off-to-plunder-we-go)
  - [Unreal spotlight](https://www.unrealengine.com/en-US/spotlights/how-ghost-ship-games-found-success-with-deep-rock-galactic)
- EVE Online:
  - [CCP Okami, Equinox mining (28 Feb 2025)](https://concord-killmail.eveonline.com/news/view/equinox-mining-balance-philosophy-and-learnings)
  - [Autoevolution on the 2021 changes](https://www.autoevolution.com/news/eve-onlines-controversial-mining-and-industry-changes-go-live-and-not-everyone-is-happy-176083.html)
- ΔV: Rings of Saturn:
  - [Steam page](https://store.steampowered.com/app/846030/DV_Rings_of_Saturn)
  - [WhatIfGaming review](https://whatifgaming.com/?p=4997)
- Astroneer:
  - [PopSci](https://www.popsci.com/is-astroneer-next-minecraft/)
  - [Terrain Tool wiki](https://astroneer.wiki.gg/wiki/Deform_Tool)

**Physics anchors**

- [Gahan et al., specific energy for pulsed laser rock drilling](https://www.osti.gov/biblio/949511)
- [DOE, Laser Drilling Phase 1](https://www.osti.gov/biblio/924031)
- [Molaro et al. 2020, thermal breakdown on Bennu](https://www2.boulder.swri.edu/~bottke/Reprints/Molaro_2020_Nature_Comm_Thermal_Breakdown_Rocks_Bennu.pdf)
- In this folder:
  - [asteroid-resources.md](asteroid-resources.md) §4: ablation coupling and spot size
  - [mining-ships-and-flight.md](mining-ships-and-flight.md): tug spec, sensors and assists
  - [ship-maintenance.md](ship-maintenance.md): plume fouling, and the minigames referenced above
