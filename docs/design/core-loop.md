# Core loop

Design proposal, 2026-11-19. It turns the decisions so far, and three research notes written for them, into one loop:

- [mining-gameplay.md](../research/mining-gameplay.md): Star Citizen and other mining games;
- [laser-mining-physics.md](../research/laser-mining-physics.md);
- [time-gate-and-progression.md](../research/time-gate-and-progression.md).

The research synthesis is [docs/research/README.md](../research/README.md). **Decided** marks the user's calls. Everything else is a proposal to accept, change or reject.

## Decided

- **Setting:** our solar system. The EEV Meridian is a colony transport going from Earth, through a series of belt stops, to **Titan**. There is no FTL, so the user's "jump" is a **departure burn** onto the transfer to the next stop.
- **Crew:** up to four players in **two tugs**. Each tug has **two forward seats: pilot and cutter**. The pilot flies most of the time. The second player mans the cutter or does maintenance. The pilot can switch to the cutter seat, and a solo tug works with automation covering the empty seat.
- **Voyage:** about 6.6 years to Titan, with all five belt stops. Arrival dates are fixed (§8).
- **Time:** no compressed clock. Everything you see runs in real time; days pass only when the docked crew chooses to wait, with a projection of what the drones will bring in (§1).
- **View: first-person only.** There will be no third-person or chase camera. Every player sees the game from their seat in the cockpit (§3). The chase camera is gone (§9, step 3).
- **Cockpit:** a clickable control surface. Aim at switches and screens and click them, with a focus mode for detailed work (§3).
- **Look:** aerospace that wears in, stylised sci-fi screens, a safety orange accent, and an international agency as the builder. See [visual-identity.md](visual-identity.md).
- **Leaving:** a whole-crew vote at the docked board, once every line's floor is met. The window closing overrides any holdout (§1).
- **Rock motion:** freed blocks drift and tumble, pushed by the laser. Parent rocks keep their spin but don't drift, because each has a separate mass for motion, close to its real mass (§4).
- **Propellant:** tracked from the start, and generous. Tugs burn hydrogen and oxygen made from mined water, refuelled at the bay (§3).
- **Water:** tugs crack ice faces open, and the Meridian's harvesters process them into the kilotonnes of water a departure needs. Tugs cut and catch metal and ore by the tonne (§2).
- **Mining:** the laser **pushes** on what it hits, and each material has an **optimal distance**. Star Citizen's mining is the named inspiration.
- **Two pillars:** **the tug** (maintaining, mining, piloting) set against **a time gate**. Each stage has a deadline to leave, and every line on the departure board has a floor (needed to make the trip) and a target (to arrive on time and intact). Anything beyond the targets buys upgrades, and later stages are close to impossible without them.

## Destination: Titan (decided)

Titan is Saturn's largest moon. It suits a colony better than any moon of Jupiter, and it closes the loop on the voyage's scarcest resource:

- **Nitrogen.** The air is about 1.5 bar and about 95% nitrogen, with about 5% methane. Nitrogen is the element the belts can barely supply, so the expedition is carrying its own stock across the solar system to the one place it's abundant.
- **Shielding.** 1.5 bar at Titan's 1.35 m/s² of gravity puts about 110 t of air over every square metre of ground. That is more than ten times the 6–7 t/m² the colony needs. Jupiter's large inner moons sit inside intense radiation belts.
- **Feedstock.** There's a water-ice crust, hydrocarbon lakes and an atmosphere full of carbon and nitrogen for plastics, fertiliser and fuel.
- **Cost.** It's cold (about 94 K), dim under orange haze, low gravity (0.14 g) and far away: Earth is 71–88 light-minutes out.

**The route** follows the real belt gradient outward: inner belt, mid belt, outer belt, Hildas, Jupiter Trojans, then the long fall to Saturn. The time-gate note found that the Trojans suit a Saturn route but not a Jupiter one, since they sit 60° from Jupiter. Saturn's rings are an optional extra stop. They hold the richest ice in the system but cost about 13 km/s more Δv, so only a heavily upgraded Meridian can afford them.

**The ending reads the ledger.** Whatever the Meridian arrives with becomes the colony's starting kit: surplus water and metal, PGMs, nitrogen, shield thickness, spares and upgrades. The epilogue describes the settlement that kit can build. That makes surplus matter even after the last upgrade is bought.

## The loop at a glance

```
CAMPAIGN   stage 1 ──burn──▶ stage 2 ──burn──▶ … ──burn──▶ destination
              │                 ▲
              │   upgrades, ────┘  briefing names the next stage's problem
              ▼
STAGE      arrive ─▶ sorties (real time) ─▶ all docked ─▶ board: WAIT n days / LEAVE ─▶ … ─▶ burn
                      │                                    │
                      ├─ crack ice faces ──────────────────┴─▶ drones work them during waits ─▶ water line (kt)
                      └─ cut and catch blocks ─▶ hold ─▶ bay ─▶ metal / ore lines (tonnes)
                         (faults from all of it ─▶ engineer's minigames)

SORTIE     scan in transit ─▶ approach at material standoff ─▶ cut ─▶ catch ─▶ haul ─▶ unload
(~0.5–2 min per block by material, 2–3 blocks per hold)
```

## 1. The time gate: the burn window

**Why the Meridian has to leave.** Neighbouring belt regions only line up every 16–25 years. The voyage can't afford slow minimum-energy legs, which would add more than 10 years. So it flies fast legs to **fixed arrival dates**, and on a fast leg every day of delay costs more water: about +4% a week, +21% a month and +54% at two months. The Meridian's drive is low-thrust and needs weeks to make the burn, so the window really does close. Two things fix the arrival dates and rule out waiting:

- **The swarm is breaking up.** The current field visibly thins, and so does the next one.
- **Consumables.** About 1.6 t of food a day; the next alignment is 16–25 years away.

Real missions have hit the same limit. Cassini's fallback window would have meant 8.8 years in flight, and Psyche's missed launch moved its arrival from 2026 to 2029.

**Time (decided 2026-11-19): no compressed clock.** An earlier draft ran an expedition clock at 2–3 in-world days per real minute. That can't work in first person, where crewmates move at normal speed beside you. So:

- **Everything you see runs in real time.** A 40-minute sortie is 40 minutes, and the harvester drones fly at their real 0.25 m/s.
- **Days pass only when the crew waits.** While every crewed tug is docked, the crew can choose to wait a block of days. The view cuts to a time-lapse and the days pass at once. Waiting is how the water line fills: the drones work the faces the tugs cracked, and the refinery fills the tanks.
- **The legs between stops** stay months long, shown as a time-lapse between stages.

**The wait screen** sits on the departure board while docked. It runs the harvesters forward for any number of days and shows, before anyone commits:

- the water the drones will bring in, face by face, and when the cracked faces run dry;
- the water target on that day, and the surplus after the wait;
- how much wider the swarm will be;
- the days left in the window.

It offers presets ("until LEAVE lights", "until the faces are worked out") or a number of days. A wait can't run past the window's close.

```
WINDOW TO THE THEMIS SWARM CLOSES IN 31 d
                floor      target     held
Water           17.9 kt    21.4 kt    17.2 kt   target +0.11 kt per day waited
Nickel-iron     600 t      900 t      640 t
PGM ore         160 t      240 t      150 t
Faces: 3 cracked · 9.1 kt · 13 d of drone work
[ WAIT 13 d → water 26.3 kt against 22.9 kt ]     [ LEAVE ] (lights when every floor is met)
```

The numbers are illustrative.

**A floor and a target on every line (decided 2026-11-19).**

- **The floor** is what the trip can't be made without. LEAVE lights once every floor is met.
- **The target** gets the Meridian there on time and intact. Water's target is the on-time requirement. The metal and ore targets are the old minimums.
- **Leaving between floor and target has a price** (§7). Short of water, the Meridian takes the long way round or borrows from its shield. Short of a metal or ore target, the system it feeds runs degraded until a later stop makes up the gap.
- **Missing a floor when the window closes ends the expedition.** The mission projection (§7) warns early, and the crew can abort.

**The water target** follows one formula on every leg: **R(x) ≈ R₀(1 + 0.93x + 2.3x²)**, where x = days late ÷ the leg's flight time. Days late are the days the crew has waited.

**The swarm thins only while the crew waits.** Rocks really do drift apart while nobody is watching, so the next sortie finds the field wider and the drones' trips longer. Each swarm drifts at its own speed, set so that it is about 2.7× wider at its window's close (decided 2026-11-19). A wait then costs about the same share of reach at every stage, and the briefing gives each swarm an age. The Meridian drifts with the debris around it, so every distance, including to the Meridian, grows evenly.

**The push-your-luck decision (decided 2026-11-19): finite faces.** Waiting pays while the drones have cracked faces to work. Once those are worked out, the harvest stops and the rising target eats the surplus. So the surplus peaks when the backlog runs dry, and the wait screen shows where. Cracking more faces moves the peak later. But each ice rock gives only so many faces, and thinning carries the rest farther out after every wait. In a stage 2 model, nine faces cracked 650 m out peak at day 45 (75% of the window) at +7.3 kt.

Metal and ore don't compete with the clock. The field's finite workable tonnage limits them, along with heat, propellant and the crew's patience.

**Waiting and leaving are whole-crew votes (decided).**

- Both happen at the departure board while every crewed tug is docked. Each needs the vote of every connected player, and a vote can be withdrawn until it's unanimous. A vote passes without an idle player after a count of 10 s, which that player can stop with any key. A solo player decides alone.
- Holding out for more surplus is legitimate. A holdout can only delay, though: when the window closes, the Meridian leaves regardless.
- The Meridian burns with everyone aboard, so the old recall and T-minus go away. Uncrewed tugs out in the field are reeled in before a wait or the burn.
- The board shows who has voted, so the push-your-luck call is something the crew talks through.

**Stage 1** (decided 2026-11-19) has no drones and no faces to crack. Its water was carried from cislunar space, so the water row shows as already met and the crew doesn't wait there. Waiting arrives with the drones at stage 2.

| Stage        | Next leg                                    | Water target, day 0 → close | Window |
| ------------ | ------------------------------------------- | --------------------------- | ------ |
| 1 Inner belt | 2.3→2.7 AU                                  | 19 → 27 kt                  | 45 d   |
| 2 Mid belt   | 2.7→3.1 AU                                  | 20 → 31 kt                  | 60 d   |
| 3 Outer belt | 3.1→4.0 AU                                  | 26 → 40 kt                  | 90 d   |
| 4 Hildas     | 4.0→5.2 AU                                  | 29 → 44 kt                  | 110 d  |
| 5 Trojans    | 5.2 AU→Saturn (3 yr), then capture at Titan | 40 → 46 kt                  | 120 d  |

Stage 5 figures are calculated in the time-gate note, §"Stage 5". A 3-year leg to Saturn, then capture at Titan, needs about 11.5 km/s with ideal instant burns (30 kt). The Meridian's low-thrust drive can't take advantage of the close pass by Saturn, so capture costs more: about 15 km/s (**40 kt**) with a few Titan flybys to help, or 18.6 km/s (51 kt) without. **The game uses 40 kt** and treats the arrival as one number; it doesn't model the capture. The leg is long, so lateness costs only about +15% at 120 days (R(x) still fits). Stage 5 is hard because of the size of the target, not its rise. One real option: **spend the shield on arrival.** Titan's atmosphere replaces the water jacket, so the capture burn can use about 22 kt of jacket water. That cuts the water target at the Trojans to about 15 kt, at the cost of that water in the colony's starting kit.

## 2. Two lines of work

**The scale problem.** A departure needs about 20 kt of water, and a tug's hold carries 60 t. Hauling the water line by hand would take over 300 loads, and the realism contract rules out faking the number.

**The answer (decided): tugs prepare and the Meridian processes.** Bulk water comes from the Meridian's harvesters, drones that scoop and bag broken ice at the rate the refinery allows. They can only work ice that a tug has already **cracked open**. Ice cracks under a temperature difference of only 4–6 K, so a cutter can shatter a whole face cheaply. That gives the crew two lines of work that pull against each other:

| Line                                       | Tug's job                                                                                                                             | Scale                                     | Limited by                                                                       |
| ------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------- | -------------------------------------------------------------------------------- |
| **Water** (departure floor and target)     | Prospect an ice rock, then **crack a face** (the Crazing mode, §4). It becomes a harvest site worth a few kilotonnes (a tuning value) | Kilotonnes, real                          | Refinery throughput (about 0.7 kt/day at the start); a backlog of prepared faces |
| **Clean cuts** (floors, targets, upgrades) | Cut and catch blocks of nickel-iron, PGM ore and clean ice; haul them to the bay                                                      | Tonnes; today's 1,200 / 900 / 240 t lines | Tug time, heat, the cutter's skill                                               |

- **The water line is about keeping the refinery fed.** If the drones run out of cracked faces during a wait, the line stalls while the target keeps rising. That is where the surplus peaks (§1).
- **The clean-cut lines** cover the metal and ore floors and targets. Everything past the targets is upgrade material.
- **Every stage poses the same question:** have we cracked enough faces, close enough, to wait on, and is it time to go back to cutting metal?

**Faces are finite (decided 2026-11-19).** An ice rock gives one face per patch about 35 m across: one or two on a small rock, up to six or eight on a big one. A cracked face can't yield clean blocks, but the rock's other sides still can. A face's ice follows how thoroughly the cutter crazed it (§4).

**Clean ice the tugs haul** counts toward the water line (decided 2026-11-19). A hold of it is about 0.06 kt, so it's a top-up, not a strategy.

**Stage 1 is the tutorial.** The first leg's water was carried from cislunar space, so stage 1's water row shows as already met and there is no waiting (decided 2026-11-19). Cracking faces starts at stage 2. The current Level 1 content (mid belt) becomes stage 2.

## 3. The tug: two seats, three jobs

```
        ┌──────────── canopy ────────────┐
        │  PILOT seat     CUTTER seat     │   both face forward over the tool end
        │  flight, nav,   laser camera,   │   maintenance panels reachable from both
        │  docking        cut, scan,      │   (seated first; walking later)
        │                 engineering     │
        └─────────────────────────────────┘
```

| Seat                             | Continuous work                                                                                                                          | Spikes                                                                           |
| -------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| **Pilot**                        | Navigation, approaches inside speed limits, holding standoff and angle while cutting, keeping out of the plume, catching blocks, docking | Debris dodging, a stuck jet, docking                                             |
| **Cutter**, usually the engineer | Scanning in transit, planning cuts, running the beam, managing heat and power                                                            | The maintenance minigames (Clean Optics, Breaker Board, Pressure Hunt and so on) |

**Each seat changes the other's job:**

- **Focus.** A tight spot cuts metal fast but narrows the distance band the pilot must hold.
- **Plume and debris.** Cutting close fouls the optics and throws spatter at the hull. Sitting on the beam line puts the tug in the plume.
- **Push.** Every cut shoves the freed block away from the tug, and an off-centre cut also sets it spinning. That chase belongs to the pilot.
- **Heat and power.** The engineer's heat and power budget limits how long the pilot can stay at the rock and when they can boost.

**Solo.** The autopilot holds standoff with a wider tolerance. An auto-cutter runs mid-band at about 60% speed, and an auto-crazer cracks ice faces at about the same pace (decided 2026-11-19). Players switch seats at natural pauses: plan, cut, catch. Nothing ever needs two pairs of hands at once.

### Propellant (decided: tracked from the start, and generous)

The tug burns hydrogen and oxygen made by splitting mined water aboard the Meridian. The flight note's engine has an exhaust speed of about 4.4 km/s.

- **One number per tug: propellant, in tonnes.**
  - Every burn spends it at the real rate: flow = thrust ÷ exhaust speed.
  - The tug's total mass (dry, propellant and cargo) sets its acceleration. A full hold is sluggish, and a tug lightens as it burns. This replaced the old flat `LADEN_PENALTY` (done).
- **Speed costs propellant without a special rule.**
  - Faster flight means more Δv to reach speed and more to stop. In the flight note, a 2 km round trip costs about 3.7 t of propellant at 1 m/s² and 15.8 t at 30 m/s².
  - Boost burns faster per second but not per unit of Δv. Its cost is the higher speed it lets you reach.
  - Assists that brake for you, such as velocity hold, spend propellant visibly too.
- **Generous tanks.** The tug carries 18 t: about 2,250 m/s of Δv empty and 830 m/s with a full hold, at hydrogen-oxygen's real exhaust speed. Under the flight computer's speed limit a haul costs about 1 t each way, so a tank lasts many hauls. Running dry takes sustained boosting or long flying with the assist off.
- **Refuelled at the bay, from the water line.** Tug propellant comes out of the same water as the departure's water line: about 2 t per haul, well under 1% of a stage's water across both tugs. It's small, but it's true, and it shows on the departure board.
- **Running dry means a tow.** A small cold-gas reserve keeps attitude control and a slow crawl home. The other tug or the Meridian's arm can tow the rest of the way.
- **HUD:** propellant in tonnes, Δv remaining at the current mass, and a "bingo" mark (just enough to get home). All are true numbers.
- **Upgrades:** tug tankage and engine (decided 2026-11-19).

### Cockpit (decided: a clickable control surface)

The cockpit is a real control surface: switches, breakers, valves and screens you aim at and click. The approach comes from the cockpit note ([threejs-cockpit-fpv.md](../research/threejs-cockpit-fpv.md)).

- **Interaction is ray-based** from a centre reticle under pointer lock. Clickable parts are tagged meshes in the interior model. The same ray maps onto VR controllers later.
- **Screens are drawn by the game** as canvas textures, from the same HUD data the Svelte UI reads. Svelte never imports three.js.
- **Focus mode for detailed work.** Clicking a panel eases the camera square onto it and releases pointer lock. A Svelte panel then renders the minigame or the Kerf Line cut view exactly over the 3D screen. This needs one addition to the UI bridge: a small channel for actions going back to the game. The server receives only outcomes, through `ClientMsg::Interact` and the cutter and maintenance messages.
- **First-person only (decided).** There is no chase camera to fall back on, so the cockpit has to show the pilot and cutter everything they need:
  - a canopy wide enough to fly by (today's `Glass` band is too narrow);
  - external camera feeds on the screens: the laser camera for the cutter, and hull cameras for docking and for the blind spots under the nose and behind the drive;
  - the marker layer, recast as the helmet HUD.

  Panels live on their cockpit screens; focus mode is the only time a Svelte panel takes over the screen area. Thrust and targeting follow the pilot's gaze, as the cockpit note describes. When the tug is stowed in the bay, the player stays in their seat, and the screens carry the Meridian's external feeds.

- **Seated first.** Both seats reach their panels by turning to face them. Walking around the cabin comes later.

## 4. Mining: the cutter

**From Star Citizen, keep** a band held in real time, a scan that tells you before you commit whether your kit can do the job, equipment trade-offs, and big jobs that reward teamwork. **Change four things:**

1. Every variable is physical.
2. Disturbances are **readable in advance**, not random wobble.
3. **Failure never destroys the rock or the haul.**
4. The pilot has a real job instead of just parking.

All names, UI and numbers are our own.

**The physical charge window.** Surface temperature rises as ΔT ≈ 2q√t/(√π·e), where q is absorbed intensity, t is dwell time and e is the material's thermal effusivity. Too little and the rock just soaks the heat away. In the window it cracks or spalls. Too much and it glazes (rock) or spatters (metal). The rock variables a scan reveals:

| Variable              | Physical meaning                                                                                 | Range                                                                                    |
| --------------------- | ------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------- |
| **Resistance**        | Effusivity ÷ absorptance at the head's wavelength, plus toughness                                | Carbonaceous about 900 · ice (2 µm) about 2,200 · stone about 2,500 · Fe-Ni about 27,000 |
| **Instability**       | Stored energy: volatile pockets, flaw density, spin stress. Shown on the scan as a map, not dice | Carbonaceous and ammonia ice high · ice medium · stone medium · Fe-Ni low                |
| **Cracks and grains** | Existing fractures (radar) and metal veins (multispectral, sharpened by laser-spark assay)       | They decide where a cut goes and what grade the block is                                 |

**Per material** (stock cutter: 150 kW, 1 µm fibre laser, 30 cm optic):

| Material             | Optimal band | How it comes off                                                                        | Push on a freed block                           | Hazards that feed maintenance                                     |
| -------------------- | ------------ | --------------------------------------------------------------------------------------- | ----------------------------------------------- | ----------------------------------------------------------------- |
| Water ice            | 35–90 m      | Cracks at a few K. The stock head shatters it from inside; a 2 µm head cuts clean kerfs | 5–20 N/MW stock, 50–120 N/MW with a 2–3 µm head | Frost on optics; glare off frost at under 30 m                    |
| Nickel-iron          | 20–45 m      | Doesn't spall. Melt-and-eject kerf, tight focus; an intensity cliff past the band       | 5–30 N/MW                                       | Metal film on optics (the worst); spatter; glints off the surface |
| PGM ore              | 25–70 m      | Wide focus spalls the stone; tight focus melts through the veins                        | 2–10 N/MW                                       | Chips at 1–10 m/s; grit; dust halo                                |
| Carbonaceous (later) | 50–100 m     | Volatile-driven spalling at low power; loose rubble needs no laser                      | 20–100 N/MW                                     | Sticky dust; steam bursts                                         |

**The three modes**, from the gameplay note:

- **Kerf Line**, the core, for clean blocks. The cutter traces a cut linking scanned cracks while keeping line energy (power ÷ traverse speed) in the material's band. The pilot holds standoff inside the focal band.
- **Despin and Catch**, the finale. A freed block drifts off spinning. The cutter fires off-centre pulses to stop the spin, and the pilot rendezvouses and nets it at under 0.5 m/s.
- **Crazing**, for ice faces. The cutter places timed heat pulses on a grid so that thermal-stress cracks join up. This is the **water-line verb** (§2), and later the main mode at ammonia-ice stops.

**Two physics fixes the game needs** (rock motion decided: freed blocks drift and tumble; parent rocks keep their spin but don't drift):

- **Rock mass for motion.** At today's workable tonnage, the laser's push is exaggerated 300–2,000×: it would shove a 10 t game rock 35 cm/s per minute. Give each rock a separate **dynamic mass** close to its real mass, so parent rocks don't visibly move. Keep workable tonnage as the yield. The push then lands where it's real, on freed 1–60 t blocks, which is what makes Despin and Catch work.
- **Fast spinners are cut like a lathe.** Holding position 60 m out from a rock that spins every 90 s takes about 0.29 m/s². While the beam fires, the tug can hold station only on its fine-pointing thrust, about 0.15 m/s², because harder jet firing shakes the beam off the spot (decided 2026-11-19). On faster rocks the cutter works one pass per rotation instead; spin-matching applies only to slow rocks. About one rock in six is a lathe rock. Flying is unaffected.

**Pacing:** cut times follow the physics (decided 2026-11-19): ice and ore come off in seconds, nickel-iron in about a minute and a half. Absorptance matters as much: dark ore takes 0.9 of the beam, metal 0.35. A stock cut takes about 17 s for 25 t of ice, 22 s for 20 t of veined PGM ore and 87 s for 25 t of nickel-iron, plus 5–10 s planning and 10–20 s catching. Caught blocks go straight into the hold (decided), and two or three 20–30 t blocks fill it.

**Grade counts (decided 2026-11-19).** The board counts contained tonnes, mass × grade, so a rich veined block is worth its slower cut. Targets are restated so a typical grade gives the old numbers.

**Crack quality counts too (decided).** A face counts as cracked at 75% loose. Its yield follows the loose share when the cutter calls it done, up to about a third more at 100%, for more beam time and heat.

## 5. Maintenance in the loop

Cutting produces the engineer's work, so faults follow the crew's choices:

| Cause                                                       | Physical basis                                                                                                                                                                  | Minigame      |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------- |
| Cutting close                                               | Fouling ∝ 1/distance²                                                                                                                                                           | Clean Optics  |
| Long duty                                                   | About 1.2 W of waste heat per W of beam. On the cut-rate bend, heat is metal's problem: a stock sink holds under two nickel-iron blocks, and ice and ore never fill it at stock | Heat Budget   |
| Pushing power on a hot loop or dirty optics                 | Current spikes                                                                                                                                                                  | Breaker Board |
| Spatter, steam bursts, and flying through teammates' debris | Fragments at tens of m/s                                                                                                                                                        | Pressure Hunt |
| Fine station-keeping                                        | Overheated small thrusters, as on Starliner                                                                                                                                     | Stuck Jet     |

**Fault rates.** With a dedicated engineer, the fault director can run more often and minigames can go deeper than in the maintenance note's solo-pilot pacing. A solo tug falls back to that pacing, and the computer points to the likely culprit when a fault stays open about a minute.

**Decided 2026-11-19:**

- **Anyone aboard** can work any panel.
- **Telemetry:** each tug sees its own pages; seeing the other tug's takes a deliberate patch-in. Most talk happens over voice chat outside the game, or an in-game text chat (to be designed).
- **Bay repairs** take a short turnaround alongside (about 30–60 s) for restocking and minor fixes. A burnt-out part spends nickel-iron or a finite spare. Anything heavier is done during a wait.
- **Stage 1 scripts its faults** (dirty optics, then a tripped breaker, then a slow leak). Random faults start at stage 2.
- **Gauges tell the truth** for now. Sensors that lie come later, as a hazard tier (radiation-hit electronics at the Trojans).
- **Tug power:** a compact reactor feeds the bus. Power isn't a budget; heat is.

## 6. Progression

**The departure board** has up to five lines, each with a floor and a target (§1):

- **water** for the next leg (rising daily);
- **nickel-iron** for repairs (radiators, bumpers, hull);
- **PGM ore** for refinery catalysts (about 12 kg of metal from 240 t of ore);
- **from stage 3, carbon** (for metal refining), and **from stage 4, nitrogen** (air and the garden).

**Two tiers of progression (decided 2026-11-19): research costs time, the shop costs resources.** Both are in the game since 2026-12-24, with the eight upgrades and five projects that do something at the mid belt ([campaign.md](systems/campaign.md#in-the-game)).

- **Research** is know-how: processes, techniques and control software. It costs no material, only days. It advances on every in-world day, the legs between stops and the crew's waits alike, one project at a time from a queue the crew sets. Arrival dates are fixed, so days spent waiting come out of the next leg, but a day waited at a stop is worth two days of research (decided 2026-11-19): at a stop the lab works on fresh samples and live trials with the whole crew to hand. Waiting is then sometimes worth it for research, and the wait screen shows what a wait would finish. The calendar gives about 1,025 days before the Trojans' shop, and waiting to every close adds at most 260 more, against 1,800 for all six projects, so research never all fits and order matters. The long way round adds days; hurrying takes them away. A finished project takes effect from the next stage, once the crew has installed it and trained on it during the leg.
- **The shop** is hardware, bought with surplus metal, ore, water and finite spares between stages. Research gates it, the way the fabrication tiers always did.

**Surplus still buys three things:**

- **Water is time.** A faster next leg arrives earlier at a denser swarm with a longer window, at the cost of research days. Surplus water can also thicken the radiation shield.
- **Metal and ore are parts.**
- **Carbon feeds the fabrication tiers' hardware**, once research has unlocked them.

Things the belt can't supply, such as laser crystals, electronics and superconductors, come from a finite **spares** stock, so some upgrades also spend spares. The Meridian's workshop can strip a few more out of her own equipment at a painful price, and always one when the stores hold none, so a broken cutter is never dead for good.

| Research (time)                | Unlocks or does                                                       |
| ------------------------------ | --------------------------------------------------------------------- |
| Machining (fabrication tier 1) | Cutter 400 kW, 2 µm head, heat sink, refinery, drones, tankage, still |
| Carbonyl chemistry (tier 2)    | 1 MW cutter, sealed hold, cab shielding, refinery +10 MW              |
| Glass and fibre (tier 3)       | 3 µm head                                                             |
| Pulsed mode                    | Pulse-shaped laser driver: a wider charge window, harder pushes       |
| Adaptive focus                 | Wavefront control: metal's focal band 4× wider                        |
| Drive tuning                   | Water per leg ×0.83, windows ×0.9                                     |

| Shop: tug                                                                         | Shop: Meridian                                                                        |
| --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| Cutter power, from 150 kW toward 1 MW. The 1 MW head needs the heat sink          | Refinery throughput: more water per day. Drone flight: more drones, bought separately |
| 2 µm head for clean ice kerfs; 3 µm head for maximum push (fictional at MW scale) | Volatiles still: makes carbon and nitrogen spendable (not needed to meet the lines)   |
| Optics package: shutters, cover slides, self-cleaning                             | Drive thrust: the window closes later                                                 |
| Heat sink and radiators: longer duty                                              | Thicker jacket                                                                        |
| Catch cone and net, a sealed volatile hold, floodlights and lidar, cab shielding  |                                                                                       |
| Tug tankage and engine                                                            |                                                                                       |

**The 400 kW cutter's cooler diodes (decided 2026-12-27).** Heat sets the pace of nickel-iron. A block sheds the same waste heat at any beam power, and the stock radiators carry that heat away at one rate, so a 400 kW beam on the stock diodes cut a hold of nickel-iron no faster than the stock beam did. The 400 kW cutter therefore comes with cooler pump diodes: 52% wall-plug efficiency against 45%, so a watt of beam sheds 0.92 W of waste heat rather than 1.22 W, and a tonne of metal a quarter less. The real range for fibre lasers is about 40–50%, so 52% is a small step past today's best. The 1 MW cutter drives the same diodes past their best current, back to 45%, so 1 MW still needs the heat sink. The stock tug is unchanged, because the stages' targets are tuned to it.

`measure_cuts` in `server/src/game/world/cut_pace.rs` measures the pace. Each figure is an average over eight belts, from a cold heat sink, with the tug at rest at the block's best distance and a fresh cover slide whenever the window's light comes on. Trip times count only the cutting and the waits for the heat sink.

| Nickel-iron            | Auto-cutter: first 25 t | Auto-cutter: 56 t trip | Skilled hand: first 25 t | Skilled hand: 56 t trip |
| ---------------------- | ----------------------- | ---------------------- | ------------------------ | ----------------------- |
| Stock                  | 4.1 min                 | 10.7 min (5.3 t/min)   | 1.6 min                  | 5.3 min (10.6 t/min)    |
| 400 kW, stock diodes   | 3.9 min                 | 10.7 min (5.3 t/min)   | 1.4 min                  | 5.0 min (11.4 t/min)    |
| **400 kW, as decided** | 2.4 min                 | 7.1 min (7.9 t/min)    | 0.6 min                  | 3.0 min (18.5 t/min)    |
| Heat sink              | 2.7 min                 | 6.1 min (9.3 t/min)    | 1.6 min                  | 3.6 min (15.6 t/min)    |
| 400 kW and heat sink   | 1.0 min                 | 2.3 min (24.5 t/min)   | 0.6 min                  | 1.4 min (41.4 t/min)    |
| 1 MW and heat sink     | 0.5 min                 | 1.3 min (43.8 t/min)   | 0.3 min                  | 0.6 min (94.1 t/min)    |

Heat never holds up ice or PGM ore, so their pace follows the beam's power: the auto-cutter clears 36 t of PGM ore a minute at stock, 96 t at 400 kW and 240 t at 1 MW, and 50, 133 and 332 t of ice. The auto-cutter works at 60% of a skilled hand's pace but fires at full power, so each tonne of metal costs the auto-cutter 1.67 times the heat.

**Why later stages need upgrades:**

- **Light** falls from 14% of Earth's to 1–4%: floodlights and lidar.
- **Cold** makes iron brittle and stone slow to work: more cutter power and heat.
- **Tumbling metal-rich rocks:** thrust and automation.
- **Volatile rubble:** the 3 µm head, nets and a sealed hold.
- **Longer legs need more water:** refinery and drive upgrades.
- **Radiation:** cab shielding.

Each briefing **names the next stage's problem**, so players spend with a goal. Aim for a crew to afford about two-thirds of the shop and finish about two-thirds of the research before stage 5, and give each item an honest trade-off (more power, more heat). The shop has 17 items, inside the original 14–18 aim; a crew on the research curve affords 11 (65%) before stage 5, with nickel-iron the binding line. Research has 6 projects, 1,800 days in all. Queued in briefing order, a crew that never waits knows 4 by the Trojans' shop and one that waits most of each window knows 5. All 6 are done only by Titan.

## 7. Failure

**Decided 2026-11-19: a floor and a target on every line** (§1). A line's floor is a prerequisite for the trip, not something the crew can owe. What leaving below a target costs:

- **Water.** The crew picks one:
  - **The long way round:** a cheaper, slower transfer that arrives late, at full physics. Every day late comes off the next window, and the swarm there starts as spread as it really would be.
  - **A shield loan:** water drawn from the radiation jacket around the habitat (180 kt, floor 150 kt), refilled at the next stop. One loan takes at most 10 kt (decided 2026-11-19), so water's floor, R₀ less one loan, bites at every stop: 9.6 kt at the mid belt up to 30.5 kt at the Trojans.
- **Metal and ore.** The Meridian flies the leg with the system that line feeds running degraded, until a stop makes up the gap:
  - nickel-iron: damage left unrepaired, such as a radiator panel down;
  - PGM ore: catalyst runs low, so the refinery is slower;
  - carbon: slower refining and fabrication;
  - nitrogen: air and garden on rations.

  At Titan, whatever is still short shows in the colony's starting kit.

- **A floor missed at the window's close ends the expedition.** The Meridian diverts to a rescue rendezvous. Nothing else ends it; the old "two misses in a row" rule is gone.

**Forgiveness comes from upgrades, not softened physics.** Refinery, drones, drive efficiency and the rest are how a crew digs out of a bad stop.

**The mission projection.** A campaign screen projects the stops still ahead from the ledger, any lateness, open gaps and owned upgrades. A crew can see a run it can't recover, and **abort** early by unanimous vote.

**Inside a stage:**

- A lost tug is replaced by a spare, at a cost in nickel-iron.
- The worst mining failure is a lost block plus damage.
- Partial progress always counts.

## 8. Campaign shape

| Stage              | Content                                                                                                       |
| ------------------ | ------------------------------------------------------------------------------------------------------------- |
| 1 Inner belt       | Tutorial: clean cuts only, scripted faults                                                                    |
| 2 Mid belt         | Today's Level 1; ice faces, drones and waiting start                                                          |
| 3 Outer belt       | Carbonaceous rubble, carbon                                                                                   |
| 4 Hildas           | Dark, volatile, nitrogen                                                                                      |
| 5 Jupiter Trojans  | Darkest and most volatile-rich; fills the tanks for the long fall to Saturn                                   |
| (6 Saturn's rings) | Optional. Bright ice everywhere, but it costs about 13 km/s extra and passes through Saturn's inner radiation |
| Arrival at Titan   | Epilogue: the ledger becomes the colony's starting kit                                                        |

**Play length.** With no compressed clock, a stop lasts as long as its sorties take. The old targets of 25–40 minutes per stage now guide how much work each stage asks for, not a timer. The campaign is saved after every change: a server that restarts in the shop returns to the shop, and one that restarts during a stop starts that stop again.

**Voyage length (decided 2026-11-19): about 6.6 years.** The legs are 300 + 180 + 180 + 300 + 365 days, then 3 years from the Trojans to Saturn. Arrival dates are fixed, so days spent waiting at a stop shorten the next leg rather than delaying arrival. Only the long way round adds days. The mothership note assumed 2–4 years. 6.6 is still plausible: stored food for about 900 people over 6.6 years is about 4 kt, and a garden matters more over a voyage that long.

What follows from that:

- **Food.** The Meridian carries stored food plus a substantial garden. The mothership note found a full farm only pays off over about a decade, so stored food stays the backbone.
- **Children.** Some are born on the way, which is a story thread.
- **Time between stages.** Each leg is months long, so briefings can show what changed aboard in the meantime.
- **The ending.** The colony at Titan includes people who never saw Earth.

## 9. What it changes in the code

In rough build order:

1. **Crew model** (done): tugs that exist independently of players, two seats, inputs by seat, cargo on the ship. Tab switches seats in a tug and T changes tugs at the Meridian. Until an autopilot exists, a player alone in a tug works both seats.
2. **Propellant, mass and velocity hold** (done):
   - **Propellant and mass.** Each tug carries propellant at hydrogen-oxygen's real exhaust speed, and acceleration comes from its total mass.
   - **Flight computer.** It is on by default, and X toggles it. It holds the commanded velocity, brakes when the pilot lets go, and caps speed at what full thrust can stop in about 1.7 s, so a laden tug is slower. All of that spends propellant. `LINEAR_DRAG` is gone, and with the computer off, momentum carries.
   - **Attitude** (2026-12-26). The nose follows the pilot's line of sight while they thrust ahead, or while they hold the right mouse button or Z, which turns the tug where it is. Q and E roll it at up to 60°/s, eased over 0.4 s, and any quick tap rolls it by the same 1.5°. Turning spends no propellant. A tug nobody has rolled comes level with the world as it turns; once the pilot rolls it, the roof is theirs until the next launch.
   - **HUD.** Tugs refuel in the delivery zone. The HUD shows tonnes, Δv, speed against the limit, and a bingo mark (the propellant needed to get home).
   - **The water line pays.** Refuelling a tug takes the propellant's water out of the Meridian's tanks (step 4).
3. **Cockpit** (the cutter and maintenance work build on it):
   - stages 0–2 of the cockpit note (**done**, on whitebox models until the final tug lands): a two-seat whitebox cab, the seat camera **replacing** the chase camera (no view toggle), mouse look under pointer lock with the head clamped in the seat, thrust toward the line of sight, the cab drawn in its own pass, client-side prediction of the tug's attitude (`Rules.turnRate`, `Rules.rollRate`), and Hermite smoothing of snapshot positions. Departure is now watched from the seat inside the bay until the feeds exist;
   - external camera feeds and the helmet HUD, moved forward from stage 4, since without a chase view they're needed from the start;
   - then stage 4: screens and `ClientMsg::Interact`. The reticle raycast, focus mode and the UI action channel are **done** ([cockpit-ui.md](cockpit-ui.md)), and wait for the tug model's named switches and screens.
4. **Burn window** (done 2026-12-24): R(x), floors and targets, waits and votes on the server, and the departure board with the wait preview. Recall is gone: the Meridian burns with everyone aboard. A crew choice between the shield loan and the long way round is still to come. See [burn-window.md](systems/burn-window.md#in-the-game).
5. **Rocks** (done 2026-11-21, ahead of the burn window): a dynamic mass alongside workable tonnage, spin turned in step on every client, scars where blocks came off, and worked-out rocks that stay. Face maps cross the wire in the scan (a few kilobytes, sent only when it changes) rather than being generated on both sides. See [rocks.md](systems/rocks.md).
6. **Cutter** (done 2026-11-21, Crazing 2026-12-24): `ClientMsg::Cutter` from the cutter seat and `ClientMsg::CutterJob`, with the auto-cutter for a tug's lone crew. The panels are Svelte HUD panels for now; the laser camera's canvas comes with the cockpit's screens. See [cutter.md](systems/cutter.md).
7. **Blocks** (done 2026-11-21): `EntityKind::Block` with spin, pushed by the cutter's impulses, despun and caught on the cargo deck.
8. **Harvesters** (done 2026-12-24): cracked faces feed the refinery, in real time and through every wait, and the client draws the drones and the loose ice. Metal and ore still have interim targets. See [harvesters.md](systems/harvesters.md#in-the-game).
9. **Maintenance** (done 2026-12-24, ahead of the harvesters): each tug's systems, the fault director, the four minigames as Svelte panels, bay turnarounds and an overhaul on every wait. Stuck Jet is still a plain switch. See [maintenance.md](systems/maintenance.md#in-the-game-2026-12-24).
10. **Campaign** (shop, research and saves done 2026-12-24): still to come are a stage generator per belt region, the mission projection, the crew's choice below a water target, and the arrival at Titan. See [campaign.md](systems/campaign.md#in-the-game).

## 10. Accepted fiction

The game is grounded, but not a simulation. These are the bends this design depends on. Each has its real value, so the bend is always deliberate, and the in-world explanation the game gives where there is one. Anything not listed is meant to be real; new bends get added here.

| Fiction                                                                                      | Reality                                                                                                                                           | In the game                                                                                                                                                                                                                                                                                                               |
| -------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **The Meridian's drive.** A water-fed fusion torch, exhaust speed about 100 km/s, tens of GW | Nothing like it exists. The best real option is nuclear-electric at about 30–50 km/s and GW-class power                                           | The expedition's premise: "the first ship that can hop between belts in months". Burns are shown as time-lapse                                                                                                                                                                                                            |
| **Dense debris swarms** drifting at mm/s                                                     | The belt averages about 10⁵ km between 10 m bodies. A real break-up drifted apart at 0.33 m/s                                                     | Each stop is a young, partly bound swarm. Each drifts at its own speed, so it's about 2.7× wider at its window's close; the briefing gives its age                                                                                                                                                                        |
| **A ringed giant next door**                                                                 | The belt has no giant planet: Saturn is about three and a half times as far from the Sun. Its moons and tides would also pull a loose swarm apart | A giant after Saturn fills the sky below the mid belt's swarm (stage 2), its rings behind the rocks. The user picked the giant over Ceres for its look (2026-12-24). The giant is scenery: always the same face under the same sun, with no gravity, and no tug can reach it                                              |
| **Cut rate**                                                                                 | A 1 MW cutter takes about 0.5–1 h per hold; a 150 kW one takes far longer                                                                         | The cutter works about 600× faster than physics allows (the cut-rate bend, decided 2026-11-19), for everything the beam does: cut, push, waste heat and fouling. A skilled hand frees a stock block in 17–87 s by material, in the physical ratios. Never shown as a rate                                                 |
| **Parents ignore the push**                                                                  | On the cut-rate bend, the beam would push the smallest parent rocks a few cm/s per block                                                          | Parent rocks never move under the beam; only freed blocks do                                                                                                                                                                                                                                                              |
| **Heat sink and radiators**                                                                  | A 2 t water sink holds about 0.5 GJ; a stock nickel-iron block's real heat is about 9.6 GJ                                                        | Sized on the cut-rate bend, and heat is metal's problem (decided 2026-11-19): a stock tug cuts under two nickel-iron blocks, then cools for about 2½ min; ice and ore never fill it at stock. A 1 MW head needs the heat upgrades for metal. The Thermal page shows shares of the sink, never watts                       |
| **Tug reactor**                                                                              | Flown space reactors are kW-class; MW-class concepts weigh tens of tonnes with their radiators                                                    | A compact reactor feeds a 27 t tug's 0.3–2 MW bus. Power is never a budget                                                                                                                                                                                                                                                |
| **2–3 µm laser heads at MW scale**                                                           | The record for thulium fibre lasers is about 1.9 kW                                                                                               | Upgrade heads; the stock 1 µm head is real                                                                                                                                                                                                                                                                                |
| **Tug handling**                                                                             | 0.34 g main drive; flips take 12–45 s; real approach speeds are cm/s to m/s                                                                       | About 2× thrust; no automatic turns, for first-person comfort (user, 2026-11-19): jets on every face brake, reverse and strafe, the laser turret aims itself within 100° of the nose (so it can't fire through the hull), and the nose only follows the pilot's aim while thrusting forward; approach limits 30–100× real |
| **Workable tonnage**                                                                         | A 14–64 m rock weighs 10³–10⁵ t                                                                                                                   | Yield is "workable tonnage". A separate, near-real mass handles motion                                                                                                                                                                                                                                                    |
| **Harvester drones**                                                                         | An extrapolation of bagging and optical mining (TransAstra), not yet flown                                                                        | They process cracked faces at refinery-limited rates                                                                                                                                                                                                                                                                      |
| **Stage 5 arrival**                                                                          | Low-thrust capture with a designed Titan flyby tour                                                                                               | One number (15 km/s, 40 kt)                                                                                                                                                                                                                                                                                               |
| **Spin gravity at 5 rpm**                                                                    | Above the 2 rpm comfort guideline                                                                                                                 | "Colonists did six months of centrifuge conditioning"                                                                                                                                                                                                                                                                     |
| **Simplified orbits**                                                                        | Real eccentricities, inclinations and dates move these numbers by about 10%                                                                       | Coplanar circular orbits throughout                                                                                                                                                                                                                                                                                       |

## Open questions

None. Every design question raised so far is decided.
