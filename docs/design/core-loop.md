# Core loop

Design proposal, 2026-11-19. It turns the decisions so far, and three research notes written for them, into one loop:

- [mining-gameplay.md](../research/mining-gameplay.md): Star Citizen and other mining games;
- [laser-mining-physics.md](../research/laser-mining-physics.md);
- [time-gate-and-progression.md](../research/time-gate-and-progression.md).

The research synthesis is [docs/research/README.md](../research/README.md). **Decided** marks the user's calls. Everything else is a proposal to accept, change or reject.

## Decided

- **Setting:** our solar system. The EEV Meridian is a colony transport going from Earth, through a series of belt stops, to **Titan**. There is no FTL, so the user's "jump" is a **departure burn** onto the transfer to the next stop.
- **Crew:** up to four players in **two tugs**. Each tug has **two forward seats: pilot and cutter**. The pilot flies most of the time. The second player mans the cutter or does maintenance. The pilot can switch to the cutter seat, and a solo tug works with automation covering the empty seat.
- **Voyage:** about 7–8 years to Titan, with all five belt stops.
- **View: first-person only.** There will be no third-person or chase camera. Every player sees the game from their seat in the cockpit (§3). Today's build still has the chase camera until the cockpit replaces it (§9, step 3).
- **Cockpit:** a clickable control surface. Aim at switches and screens and click them, with a focus mode for detailed work (§3).
- **Look:** aerospace that wears in, stylised sci-fi screens, a safety orange accent, and an international agency as the builder. See [visual-identity.md](visual-identity.md).
- **Leaving:** a whole-crew vote, once every minimum is met. The window closing overrides any holdout (§1).
- **Rock motion:** freed blocks drift and tumble, pushed by the laser. Parent rocks keep their spin but don't drift, because each has a separate mass for motion, close to its real mass (§4).
- **Propellant:** tracked from the start, and generous. Tugs burn hydrogen and oxygen made from mined water, refuelled at the bay (§3).
- **Water:** tugs crack ice faces open, and the Meridian's harvesters process them into the kilotonnes of water a departure needs. Tugs cut and catch metal and ore by the tonne (§2).
- **Mining:** the laser **pushes** on what it hits, and each material has an **optimal distance**. Star Citizen's mining is the named inspiration.
- **Two pillars:** **the tug** (maintaining, mining, piloting) set against **a time gate**. Each stage has a deadline to leave and a minimum resource requirement for the departure. Anything beyond the minimum buys upgrades, and later stages are close to impossible without them.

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
STAGE      window opens ─▶ tugs work the swarm ─▶ departure board ─▶ Leave / window closes
(25–40 min)                 │
                            ├─ crack ice faces for the harvesters ─▶ water line (kilotonnes)
                            └─ cut and catch blocks ─▶ hold ─▶ bay ─▶ metal / ore lines (tonnes)
                               (faults from all of it ─▶ engineer's minigames)

SORTIE     scan in transit ─▶ approach at material standoff ─▶ cut ─▶ catch ─▶ haul ─▶ unload
(~1.5 min per block, 2–3 blocks per hold)
```

## 1. The time gate: the burn window

**Why the Meridian has to leave.** Neighbouring belt regions only line up every 16–25 years. The voyage can't afford slow minimum-energy legs, which would add more than 10 years. So it flies fast legs to **fixed arrival dates**, and on a fast leg every day of delay costs more water: about +4% a week, +21% a month and +54% at two months. The Meridian's drive is low-thrust and needs weeks to make the burn, so the window really does close. Two things fix the arrival dates and rule out waiting:

- **The swarm is breaking up.** The current field visibly thins, and so does the next one.
- **Consumables.** About 1.6 t of food a day; the next alignment is 16–25 years away.

Real missions have hit the same limit. Cassini's fallback window would have meant 8.8 years in flight, and Psyche's missed launch moved its arrival from 2026 to 2029.

**What players see:** a **departure board**:

```
WINDOW TO THE THEMIS SWARM CLOSES IN 31 d  (14 min)
Water to leave today   21.4 kt  (+0.11 kt/day)
Water in tanks         17.2 kt  ▲
Nickel-iron   640 / 900 t     PGM ore   150 / 240 t
[ LEAVE ] (lights when every line is met)
```

- The **expedition clock** runs about 2–3 in-world days per real minute; flight stays real-time.
- The requirement follows one formula on every leg: **R(x) ≈ R₀(1 + 0.93x + 2.3x²)**, where x = days late ÷ the leg's flight time.
- The swarm drifts apart at about 1 mm/s, thinning about 6× over 30 days. That is a stated bend: a real break-up separated at 0.33 m/s.
- The current Recall phase becomes the T-minus to the burn.

**The push-your-luck decision.** Staying longer always adds metal and ore. Water surplus grows only while the harvest rate beats the rising requirement, and the thinning swarm slows the harvest. For a good crew the best moment to leave falls around 70–85% of the window.

**Leaving is a whole-crew vote (decided).**

- The **Leave** button lights once every line on the board is met. Any crew member can then vote to leave.
- The burn needs every connected player's vote, and a vote can be withdrawn at any time. A solo player decides alone.
- Holding out for more surplus is legitimate. A holdout can only delay, though: when the window closes, the Meridian leaves regardless, and a missed minimum triggers the failure options (§7).
- Once the vote is unanimous, the T-minus starts. Tugs have to dock before the burn, and any still out are reeled in, as the current recall timer does.
- The board shows who has voted, so the push-your-luck call is something the crew talks through.

| Stage        | Next leg                                    | Water to leave, day 0 → close | Window | Real time |
| ------------ | ------------------------------------------- | ----------------------------- | ------ | --------- |
| 1 Inner belt | 2.3→2.7 AU                                  | 19 → 27 kt                    | 45 d   | 25 min    |
| 2 Mid belt   | 2.7→3.1 AU                                  | 20 → 31 kt                    | 60 d   | 30 min    |
| 3 Outer belt | 3.1→4.0 AU                                  | 26 → 40 kt                    | 90 d   | 35 min    |
| 4 Hildas     | 4.0→5.2 AU                                  | 29 → 44 kt                    | 110 d  | 40 min    |
| 5 Trojans    | 5.2 AU→Saturn (3 yr), then capture at Titan | 40 → 46 kt                    | 120 d  | 40 min    |

Stage 5 figures are calculated in the time-gate note, §"Stage 5". A 3-year leg to Saturn, then capture at Titan, needs about 11.5 km/s with ideal instant burns (30 kt). The Meridian's low-thrust drive can't take advantage of the close pass by Saturn, so capture costs more: about 15 km/s (**40 kt**) with a few Titan flybys to help, or 18.6 km/s (51 kt) without. **The game uses 40 kt** and treats the arrival as one number; it doesn't model the capture. The leg is long, so lateness costs only about +15% at 120 days (R(x) still fits). Stage 5 is hard because of the size of the minimum, not its rise. One real option: **spend the shield on arrival.** Titan's atmosphere replaces the water jacket, so the capture burn can use about 22 kt of jacket water. That cuts the minimum at the Trojans to about 15 kt, at the cost of that water in the colony's starting kit.

## 2. Two lines of work

**The scale problem.** A departure needs about 20 kt of water, and a tug's hold carries 60 t. Hauling the water line by hand would take over 300 loads, and the realism contract rules out faking the number.

**The answer (decided): tugs prepare and the Meridian processes.** Bulk water comes from the Meridian's harvesters, drones that scoop and bag broken ice at the rate the refinery allows. They can only work ice that a tug has already **cracked open**. Ice cracks under a temperature difference of only 4–6 K, so a cutter can shatter a whole face cheaply. That gives the crew two lines of work that pull against each other:

| Line                                   | Tug's job                                                                                                                             | Scale                                     | Limited by                                                                       |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------- | -------------------------------------------------------------------------------- |
| **Water** (departure minimum)          | Prospect an ice rock, then **crack a face** (the Crazing mode, §4). It becomes a harvest site worth a few kilotonnes (a tuning value) | Kilotonnes, real                          | Refinery throughput (about 0.7 kt/day at the start); a backlog of prepared faces |
| **Clean cuts** (minimums and upgrades) | Cut and catch blocks of nickel-iron, PGM ore and clean ice; haul them to the bay                                                      | Tonnes; today's 1,200 / 900 / 240 t lines | Tug time, heat, the cutter's skill                                               |

- **The water line is about keeping the refinery fed.** If the refinery runs out of cracked faces, the line stalls while the requirement keeps rising.
- **The clean-cut lines** cover the metal and ore minimums. Everything past them is upgrade material.
- **Every stage poses the same question:** is the refinery fed enough to go back to cutting metal?

**Stage 1 is the tutorial.** The first leg's water was carried from cislunar space, so stage 1 has only clean-cut lines. Cracking faces starts at stage 2. The current Level 1 content (mid belt) becomes stage 2.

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
| **Pilot**                        | Navigation, approaches inside speed limits, holding standoff and angle while cutting, keeping out of the plume, catching blocks, docking | Debris dodging, a stuck jet, recalls                                             |
| **Cutter**, usually the engineer | Scanning in transit, planning cuts, running the beam, managing heat and power                                                            | The maintenance minigames (Clean Optics, Breaker Board, Pressure Hunt and so on) |

**Each seat changes the other's job:**

- **Focus.** A tight spot cuts metal fast but narrows the distance band the pilot must hold.
- **Plume and debris.** Cutting close fouls the optics and throws spatter at the hull. Sitting on the beam line puts the tug in the plume.
- **Push.** Every cut shoves the freed block away from the tug, and an off-centre cut also sets it spinning. That chase belongs to the pilot.
- **Heat and power.** The engineer's heat and power budget limits how long the pilot can stay at the rock and when they can boost.

**Solo.** The autopilot holds standoff with a wider tolerance, and an auto-cutter runs mid-band at about 60% speed. Players switch seats at natural pauses: plan, cut, catch. Nothing ever needs two pairs of hands at once.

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
- **Refuelled at the bay, from the water line.** Tug propellant comes out of the same water as the departure minimum: about 2 t per haul, well under 1% of a stage's water across both tugs. It's small, but it's true, and it shows on the departure board.
- **Running dry means a tow.** A small cold-gas reserve keeps attitude control and a slow crawl home. The other tug or the Meridian's arm can tow the rest of the way.
- **HUD:** propellant in tonnes, Δv remaining at the current mass, and a "bingo" mark (just enough to get home). All are true numbers.
- **Upgrades:** tankage, engine efficiency, and the existing thrust upgrade.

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
- **Fast spinners are cut like a lathe.** Holding position 60 m out from a rock that spins every 90 s takes about 0.29 m/s², more than a tug's thrusters can give. The cutter works one pass per rotation instead, and spin-matching applies only to slow rocks.

**Pacing:** about 1.5 minutes per block: 5–10 s planning, 40–70 s cutting, 10–20 s catching. Two or three 20–30 t blocks fill a hold.

## 5. Maintenance in the loop

Cutting produces the engineer's work, so faults follow the crew's choices:

| Cause                                                       | Physical basis                                                                                          | Minigame      |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- | ------------- |
| Cutting close                                               | Fouling ∝ 1/distance²                                                                                   | Clean Optics  |
| Long duty                                                   | About 1.2 W of waste heat per W of beam. A 2 t water heat sink lasts 46 min at 150 kW and 7 min at 1 MW | Heat Budget   |
| Pushing power on a hot loop or dirty optics                 | Current spikes                                                                                          | Breaker Board |
| Spatter, steam bursts, and flying through teammates' debris | Fragments at tens of m/s                                                                                | Pressure Hunt |
| Fine station-keeping                                        | Overheated small thrusters, as on Starliner                                                             | Stuck Jet     |

**Fault rates.** With a dedicated engineer, the fault director can run more often and minigames can go deeper than in the maintenance note's solo-pilot pacing. A solo tug falls back to that pacing.

## 6. Progression

**The departure minimum** has four lines:

- **water** for the next leg (rising daily);
- **nickel-iron** for repairs (radiators, bumpers, hull);
- **PGM ore** for refinery catalysts (about 12 kg of metal from 240 t of ore);
- **from stage 3, carbon** (for metal refining), and **from stage 4, nitrogen** (air and the garden).

**Surplus buys three things:**

- **Water is time.** A faster next leg arrives earlier at a denser swarm with a longer window. Surplus water can also thicken the radiation shield.
- **Metal and ore are parts.**
- **New materials unlock fabrication tiers.**

Things the belt can't supply, such as laser crystals, electronics and superconductors, come from a finite **spares** stock, so some upgrades also spend spares.

| Tug upgrades                                                                                                            | Meridian upgrades                                                           |
| ----------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| Cutter power, from 150 kW toward 1 MW. Needs heat upgrades to use                                                       | Refinery throughput: more water per day                                     |
| 2 µm head for clean ice kerfs; 3 µm head for maximum push (fictional at MW scale); pulsed mode                          | Volatiles still: unlocks carbon and nitrogen                                |
| Optics package: shutters, cover slides, self-cleaning                                                                   | Fabrication tiers: machining, then carbonyl parts, then glass and fibre     |
| Heat sink and radiators: longer duty                                                                                    | Drive efficiency: less water per leg. Drive thrust: the window closes later |
| Catch cone and net, a sealed volatile hold                                                                              | Tankage, shielding, spares and tug bay                                      |
| Thrust, tankage and engine efficiency, sensors and floodlights, laser-spark assay range, cab shielding, solo automation |                                                                             |

**Why later stages need upgrades:**

- **Light** falls from 14% of Earth's to 1–4%: floodlights and lidar.
- **Cold** makes iron brittle and stone slow to work: more cutter power and heat.
- **Tumbling metal-rich rocks:** thrust and automation.
- **Volatile rubble:** the 3 µm head, nets and a sealed hold.
- **Longer legs need more water:** refinery and drive upgrades.
- **Radiation:** cab shielding.

Each briefing **names the next stage's problem**, so players spend with a goal. Aim for 14–18 upgrades, of which a crew can afford about two-thirds, and give each one an honest trade-off (more power, more heat).

## 7. Failure

**Proposed:** missing the minimum never ends the run by itself. The crew chooses one of two penalties, and the summary shows the debt carried forward:

- **The long way round:** a cheaper, slower transfer that arrives about 70 days late per 60 days of slip, at a thinner swarm.
- **A shield loan:** water drawn from the radiation shield, repaid as extra minimum at the next stop.

**Two misses in a row**, or a debt the crew can't service, end the expedition.

**Inside a stage:**

- A lost tug is replaced by a spare, at a cost in nickel-iron.
- The worst mining failure is a lost block plus damage.
- Partial progress always counts.

## 8. Campaign shape

| Stage              | Content                                                                                                       | Length |
| ------------------ | ------------------------------------------------------------------------------------------------------------- | ------ |
| 1 Inner belt       | Tutorial: clean cuts only                                                                                     | 25 min |
| 2 Mid belt         | Today's Level 1; ice faces start                                                                              | 30 min |
| 3 Outer belt       | Carbonaceous rubble, carbon                                                                                   | 35 min |
| 4 Hildas           | Dark, volatile, nitrogen                                                                                      | 40 min |
| 5 Jupiter Trojans  | Darkest and most volatile-rich; fills the tanks for the long fall to Saturn                                   | 40 min |
| (6 Saturn's rings) | Optional. Bright ice everywhere, but it costs about 13 km/s extra and passes through Saturn's inner radiation | 40 min |
| Arrival at Titan   | Epilogue: the ledger becomes the colony's starting kit                                                        | —      |

That makes about three hours per campaign, saved between stages.

**Voyage length.** The legs are 300 + 180 + 180 + 300 + 365 days. Add about 415 days of stops and a 2–3-year leg from the Trojans to Saturn, and the voyage comes to about **7–8 years**. The mothership note assumed 2–4. That's still plausible: stored food for about 900 people over 7.5 years is about 4.5 kt, and a garden matters more over a voyage that long.

**Decided: accept 7–8 years and keep all five stops**, including the inner-belt tutorial. What follows from that:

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
   - **HUD.** Tugs refuel in the delivery zone. The HUD shows tonnes, Δv, speed against the limit, and a bingo mark (the propellant needed to get home).
   - **One interim.** Refuelling draws on the Meridian's stores, counted as "propellant issued" on the mission panel. It moves to the water line with the burn window (step 4).
3. **Cockpit** (the cutter and maintenance work build on it):
   - stages 0–2 of the cockpit note: a `Cockpit` empty and a two-seat interior model, the cockpit camera **replacing** the chase camera (no view toggle), the two-pass render, and client-side prediction of the ship's attitude;
   - external camera feeds and the helmet HUD, moved forward from stage 4, since without a chase view they're needed from the start;
   - then stage 4: screens, the reticle raycast, focus mode, the UI action channel and `ClientMsg::Interact`.
4. **Burn window:**
   - expedition clock and R(x) on the server;
   - departure board in `Ui`;
   - `ClientMsg::VoteLeave`;
   - the Recall phase becomes the T-minus to the burn.
5. **Rocks:**
   - a dynamic mass alongside workable tonnage;
   - face maps (cracks, grains) generated from the seed on both sides, so they never cross the wire;
   - per-rock cut state on the server.
6. **Cutter:**
   - `ClientMsg::Cutter { spot, power, speed, focus }` from the cutter seat;
   - a canvas panel on the laser camera feed for Kerf Line.
7. **Blocks:** a `Chunk` entity with linear and angular velocity, ablation impulses and a capture test.
8. **Harvesters:** prepared faces feed the refinery, and the water line integrates the refinery's throughput.
9. **Maintenance:** `ShipSystems` and the fault director (maintenance note).
10. **Campaign:** upgrade and spares state saved between stages, plus a stage generator per belt region.

## 10. Accepted fiction

The game is grounded, but not a simulation. These are the bends this design depends on. Each has its real value, so the bend is always deliberate, and the in-world explanation the game gives where there is one. Anything not listed is meant to be real; new bends get added here.

| Fiction                                                                                      | Reality                                                                                                 | In the game                                                                                                                                                                                                                                                                                                               |
| -------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **The Meridian's drive.** A water-fed fusion torch, exhaust speed about 100 km/s, tens of GW | Nothing like it exists. The best real option is nuclear-electric at about 30–50 km/s and GW-class power | The expedition's premise: "the first ship that can hop between belts in months". Burns are shown as time-lapse                                                                                                                                                                                                            |
| **Dense debris swarms** drifting at about 1 mm/s                                             | The belt averages about 10⁵ km between 10 m bodies. A real break-up drifted apart at 0.33 m/s           | Each stop is a young, partly bound swarm, and the briefing says it's thinning                                                                                                                                                                                                                                             |
| **Expedition clock**                                                                         | Days pass while flight stays real-time                                                                  | 2–3 days per real minute, shown on the departure board                                                                                                                                                                                                                                                                    |
| **Mining speed**                                                                             | A 1 MW cutter takes about 0.5–1 h per hold; a 150 kW one takes far longer                               | One mining time scale, 600× (decided 2026-11-19), for everything the beam does: cut, push, waste heat and fouling. A stock block comes off in about a minute. Never shown as a rate                                                                                                                                       |
| **Heat sink and radiators**                                                                  | A 2 t water sink holds about 0.5 GJ; a stock block's real heat is about 5 GJ                            | Sized on the mining time scale: a stock tug cuts about four blocks, then cools for about 2½ min. A 1 MW head needs heat upgrades                                                                                                                                                                                          |
| **2–3 µm laser heads at MW scale**                                                           | The record for thulium fibre lasers is about 1.9 kW                                                     | Upgrade heads; the stock 1 µm head is real                                                                                                                                                                                                                                                                                |
| **Tug handling**                                                                             | 0.34 g main drive; flips take 12–45 s; real approach speeds are cm/s to m/s                             | About 2× thrust; no automatic turns, for first-person comfort (user, 2026-11-19): jets on every face brake, reverse and strafe, the laser turret aims itself within 100° of the nose (so it can't fire through the hull), and the nose only follows the pilot's aim while thrusting forward; approach limits 30–100× real |
| **Workable tonnage**                                                                         | A 14–64 m rock weighs 10³–10⁵ t                                                                         | Yield is "workable tonnage". A separate, near-real mass handles motion                                                                                                                                                                                                                                                    |
| **Harvester drones**                                                                         | An extrapolation of bagging and optical mining (TransAstra), not yet flown                              | They process cracked faces at refinery-limited rates                                                                                                                                                                                                                                                                      |
| **Stage 5 arrival**                                                                          | Low-thrust capture with a designed Titan flyby tour                                                     | One number (15 km/s, 40 kt)                                                                                                                                                                                                                                                                                               |
| **Spin gravity at 5 rpm**                                                                    | Above the 2 rpm comfort guideline                                                                       | "Colonists did six months of centrifuge conditioning"                                                                                                                                                                                                                                                                     |
| **Simplified orbits**                                                                        | Real eccentricities, inclinations and dates move these numbers by about 10%                             | Coplanar circular orbits throughout                                                                                                                                                                                                                                                                                       |

## Open questions

None. Every design question raised so far is decided.
