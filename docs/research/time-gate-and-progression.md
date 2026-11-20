# Time gate and progression

Research note for the EEV Meridian, compiled 2026-11-19. It asks two questions. What physically forces the Meridian to leave each stop by a deadline? And how should the materials mined beyond the departure minimum turn into upgrades that later stages depend on? It builds on `mothership.md` (Δv tables, the Meridian spec), `asteroid-belts.md` (swarm dispersal) and `asteroid-resources.md` (resource set, processing chain).

A note on words: there is no FTL in this setting, so the user's "jump" is a **departure burn** onto a transfer orbit. The deadline is the **burn window**.

Tags: **[P]** published value. **[C]** my arithmetic (method shown; the transfer figures come from a coplanar circular-orbit Lambert solver with impulsive burns, validated against the Hohmann values). **[R]** recalled, not re-checked in this pass. **[D]** a design proposal, not a fact.

## TL;DR

- **The deadline is real if the arrival date is pinned.** Belt-to-belt synodic periods are 16–25 years [C]. On a slow Hohmann transfer that makes the window months wide: leaving 3 months late costs only about 10% more Δv on the 2.7→3.1 AU hop [C]. The Meridian can't fly Hohmann legs (they take 2–5 years each), so it flies fast legs to fixed arrival dates. Then lateness bites: **about +4% Δv per week, +21% at a month, +54% at two months** on a 180-day hop [C]. A low-thrust drive also gives the window a hard edge, because the burn needs time.
- **Recommended combination:** (1) a **burn window** whose water requirement rises every day, closing when the drive can no longer make the rendezvous; (2) **swarm dispersal**, the visible pressure as the field thins; (3) **consumables**, which explain why nobody waits 16–25 years for the next alignment. Storms and solar conjunction are in-stage events, not the gate.
- **Show it as two lines:** "water to leave today" (rising) against "water in tanks" (rising as the crew works). The countdown is the close. One fit covers every leg: **requirement ≈ R₀(1 + 0.93x + 2.3x²)**, with x = days late ÷ nominal flight time [C].
- **Time compression:** about 2–3 in-world days per real minute. A 60-day window becomes a 30-minute stage. _Superseded 2026-11-19: there is no compressed clock; days pass only when the docked crew chooses to wait (core loop §1)._
- **The minimum** is reaction water for the next leg: about 19–20 kt at the first stops, 26–29 kt at the outer belt and Hildas, and 43–71 kt for a 2–3 year leg to Saturn (vₑ 100 km/s) [C]. Add fixed clean-cut quotas: Fe-Ni for repairs, PGM ore for electrolyser catalysts, and later carbon and nitrogen.
- **Surplus buys three things:** water as time (a faster next leg, so an earlier arrival at a denser swarm), metal and PGM as parts, and new materials as fabrication tiers. Every upgrade answers a named physical problem from a later stage.
- **Failure:** physics hands you a graded penalty. Miss the minimum and you take **the long way round**, a cheaper, slower transfer that arrives about 70 days late per 60 days of slip [C], or you borrow from the shield jacket. The run ends only on a second consecutive miss.

## Why the Meridian has to leave

### Transfer windows

Orbital period is a^1.5 years. Synodic period is 1/|1/T₁ − 1/T₂| [C]:

| Leg                    | Synodic period | Hohmann Δv / time | Fast leg (Δv for the stated time)              |
| ---------------------- | -------------- | ----------------- | ---------------------------------------------- |
| Earth → 2.3 AU         | 1.4 yr         | 9.7 km/s, 1.1 yr  | 11.3 km/s in 300 d                             |
| 2.3 → 2.7 AU           | 16.3 yr        | 1.5 km/s, 2.0 yr  | 7.5 km/s in 180 d; 5.4 in 240 d                |
| 2.7 → 3.1 AU           | 23.7 yr        | 1.2 km/s, 2.5 yr  | 7.5 km/s in 180 d; 5.6 in 240 d                |
| 3.1 → 4.0 AU (Hildas)  | 17.2 yr        | 2.0 km/s, 3.3 yr  | 10.1 km/s in 300 d                             |
| 4.0 → 5.2 AU (Jupiter) | 24.6 yr        | 1.8 km/s, 4.9 yr  | 11.1 km/s in 365 d                             |
| Hildas → Saturn 9.5 AU | 11.0 yr        | 5.0 km/s, 8.8 yr  | 24.9 km/s in 2 yr; 15.8 in 3 yr                |
| Jupiter ↔ Saturn       | 19.9 yr        | —                 | Gravity-assist alignments recur on this period |

(Fast-leg Δv is rendezvous Δv, departure plus arrival, at the best phase [C].)

**Two regimes.** On a Hohmann leg, phase drifts at 360° per synodic period, about 1.3° a month for 2.7→3.1, so the window is broad. Leaving 1 month late costs +1%, 3 months +10% and 6 months +40% [C]. That is too slow to be a stage clock. But the Hohmann legs alone would add up to more than 10 years, so a 2–4-year (or even 5-year) voyage has to fly **fast legs to fixed arrival dates**. Here the porkchop is steep:

| Days late | 2.3→2.7 (180 d) | 2.7→3.1 (180 d)    | 3.1→4.0 (300 d)   | 4.0→5.2 (365 d)   |
| --------- | --------------- | ------------------ | ----------------- | ----------------- |
| 0         | 7.45 km/s       | 7.54 km/s, 19.6 kt | 10.05 km/s, 26 kt | 11.13 km/s, 29 kt |
| 7         | +4%             | +4%, 20.4 kt       | +2%               | +2%               |
| 14        | +9%             | +9%, 21.4 kt       | +5%               | +4%               |
| 30        | +22%            | +21%, 23.9 kt      | +12%, 30 kt       | +9%, 32 kt        |
| 60        | +56%            | +54%, 30.7 kt      | +27%, 34 kt       | +21%, 36 kt       |
| 90        | +114%           | +109%, 42.6 kt     | +48%, 40 kt       | +35%, 41 kt       |

Arrival date fixed, impulsive, water at vₑ = 100 km/s for a 250 kt dry-plus-jacket Meridian [C]. Normalised by the leg's flight time, all four legs collapse onto **R(x) ≈ R₀(1 + 0.93x + 2.3x²)**, x = days late ÷ nominal flight time, good to about 5% up to x = 0.5 [C, fitted]. That is the formula to put in the server.

**Low thrust: soft start, hard edge.** At the Meridian's 0.0003 g (about 51 GW of jet power at 350 kt [C], matching the mothership note), 7.5 km/s takes about 30 days of burning; at 0.0001 g it takes about 89 days, so a 0.0001 g Meridian can't fly 180-day legs at all [C]. Low-thrust trajectories absorb small slips: Dawn's departure from Vesta slipped from 26 August to 4 September 2012 after a reaction-wheel fault, and the team said ion propulsion made it easy to absorb [P]. A DART study likewise found low thrust widened the trajectory options [P]. But as the days left shrink, the Δv the drive can deliver in the remaining time falls while the requirement climbs. On the 180-day hop the two meet somewhere around **75–90 days late** [C, rough: impulsive Δv against thrust × remaining time]. That is the honest "window closed", and **drive thrust is an upgrade that moves it**.

**Real precedents for rising cost, then a long wait.** Cassini's primary window ran 6 October to 4 November 1997. A contingency to 15 November needed extra propellant and arrived later. Past that, the next option arrived in 2006 after 8.8 years of flight [P]. Lucy had a 21–23-day launch period fixed by Earth flybys and Trojan encounters [P]. Psyche missed its August–October 2022 period, and its 2023 launch arrives in 2029 instead of 2026 [P]. Closest to the Meridian, OSIRIS-REx at Bennu could not leave until the Earth-return window opened, then picked the date that minimised fuel, and burned 265 m/s on 10 May 2021 [P]. A porkchop plot charts exactly this: required energy over departure and arrival dates, with the minimum at the centre [P].

**Gravity assists add fixed dates.** If the campaign ends at Saturn, a powered Jupiter flyby is the natural master deadline. Jupiter–Saturn alignments recur every 19.9 years [C], and Voyager's 1977 opportunity was the classic one [P]. Every belt window then back-plans from that flyby.

### Swarm dispersal

The real break-up of P/2013 R3 separated at **0.33 ± 0.03 m/s** [P], about 28 km a day, so unbound fragments are spread over 800+ km within a month [C]. A workable multi-week field therefore needs dispersal at mm/s, as from a gently disrupted or partly bound swarm (the belts note's Hill-sphere case). From a 3 km core [C]:

| Drift speed | Field radius at 10 / 30 / 60 days | First halving of density |
| ----------- | --------------------------------- | ------------------------ |
| 1 cm/s      | 12 / 29 / 55 km                   | ~1 day                   |
| 3 mm/s      | 6 / 11 / 19 km                    | ~3 days                  |
| 1 mm/s      | 4 / 6 / 8 km                      | ~9 days                  |

**Use about 1 mm/s.** The field thins about 6× over 30 days and 20× over 60 [C]: visible, real and tunable. Dispersal justifies short stops and no return trips, and it is the reason the next stop's **arrival date** is fixed. It pins the porkchop.

### Consumables

For about 900 people, stored food at 1.8 kg per person per day (with packaging, from the mothership note's BVAD figures) is **1.6 t a day, about 49 t a month**. A 3-year stock is about 1.8 kt [C]. Oxygen is 0.74 t/day before recycling [C]. A month's slip costs about 3% of the stock. That is noticeable but not a stage clock. What it does settle is that **waiting for the next alignment (16–25 years) is impossible**, so a missed window means leaving anyway on a worse trajectory.

### Other candidates

| Candidate                             | Numbers                                                                                                                                                                                  | Verdict                                                                                                                          |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| CME / solar storm                     | CMEs travel 100–3,500 km/s and reach 1 AU in 1–7 days [P], so 2.7 AU in about 3–19 days [C]. SEP fluence falls roughly as r^−1.4 to r^−2.7 [P]. Particles arrive in minutes to hours [R] | **Mid-stage event** ("storm in 6 hours: everyone home"), not the gate. Weaker outward                                            |
| Solar conjunction                     | Mars missions pause commanding for about 2 weeks [P]. It recurs every 1.3 yr at 2.7 AU [C]                                                                                               | Flavour: Earth goes silent. One-way light time grows from 14–31 min at 2.7 AU to 35–52 min at 5.2 AU and 71–88 min at 9.5 AU [C] |
| The Meridian's orbit drifting it away | It is co-orbital with the swarm. Keplerian shear across 3 km at 2.7 AU is about 0.2 mm/s [C]                                                                                             | **Reject.** Station-keeping costs mm/s                                                                                           |
| Radiation dose                        | A lightly shielded tug gets about 1.8 mSv/day (Curiosity cruise) [P], about 0.6 mSv per 8-hour shift, so 60 shifts come to about 36 mSv [C]. NASA's career limit is 600 mSv [P]          | **A campaign budget, not a stage clock.** It gives tug shielding a job                                                           |
| Supply depot or sister ship           | Fiction                                                                                                                                                                                  | Good for **one special stage** with a fixed flyby date                                                                           |

### Recommendation and presentation

**The gate [D].** Each stop has a burn window. It opens on arrival (leaving early is cheapest, since a longer flight to a fixed arrival costs less) and closes at the thrust-limited edge, or at about +50% requirement if that is simpler. The Meridian arrives with tanks at its abort reserve. That is the expedition's premise: water lifted from Earth or the Moon is dear, and the belt is where it is cheap.

**Departure board.** It shows:

- `Window closes in 31 d` (real minutes underneath);
- `Water to leave today: 21.4 kt (+0.11/day)` and `In tanks: 17.2 kt`;
- the clean-cut quotas;
- a **Leave** vote that lights up once the tanks cover today's requirement.

At the close, the Meridian leaves either way (see Failure). The existing Recall phase becomes the T-minus to the burn.

**The decision.** Staying always adds metal and PGM. Water surplus keeps growing while the harvest rate beats the requirement's rise. Dispersal makes the harvest rate fall, so for a competent crew the best departure lands around 70–85% of the window. That is the push-your-luck moment.

**Time compression.** The calendar runs about 2–3 days per real minute, and flight stays real-time. Call it the expedition clock. A haul of about 1.5 minutes is about 3–4 days of expedition time.

| Stage        | Next leg           | Water to leave, day 0 → close | Window | Real time | Days per minute |
| ------------ | ------------------ | ----------------------------- | ------ | --------- | --------------- |
| 1 Inner belt | 2.3→2.7 AU, 180 d  | 19 → 27 kt                    | 45 d   | 25 min    | 1.8             |
| 2 Mid belt   | 2.7→3.1 AU, 180 d  | 20 → 31 kt                    | 60 d   | 30 min    | 2.0             |
| 3 Outer belt | 3.1→4.0 AU, 300 d  | 26 → 40 kt                    | 90 d   | 35 min    | 2.6             |
| 4 Hildas     | 4.0→Jupiter, 365 d | 29 → 44 kt                    | 110 d  | 40 min    | 2.75            |

Values from the fit and table above [C]. With a base refinery at about 0.7 kt/day (5 MW at about 0.56 MJ/kg to melt and warm ice from 150 K [C]) and an arrival reserve of about 3 kt, a refinery that is always fed meets the stage 2 minimum around day 30 of 60, and stages 3–4 around day 40–45 [C]. The second half of each window is surplus time.

**Briefing lines** (examples):

- _"Window to the Themis swarm is open. It shuts in sixty days, and every day we sit here the burn gets dearer. The field's thinning too. Fill the tanks, then fill the shop."_
- _"Ten months to the Hildas. Long leg, long window, and she'll drink twenty-six kilotonnes before we talk about upgrades."_

## The departure minimum

| Line                                | What sets it                                                                                                                                                                             | Scale outward                                                                                                  |
| ----------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| **Reaction water** (rises each day) | Rocket equation for the next leg: 250 kt × (e^(Δv/vₑ) − 1) [C]                                                                                                                           | 19–20 kt → 26–29 kt → **43–71 kt** to Saturn (3- or 2-year leg). A Saturn ring stop adds about 13 km/s (below) |
| Jacket and life-support ice (clean) | Make-up losses (tens of tonnes a year at 98% recovery) plus any jacket drawn down [P/C]                                                                                                  | Roughly constant. Grows after a jacket loan                                                                    |
| **Fe-Ni**                           | Radiator panels, Whipple bumpers and hull patches. Hundreds of tonnes per stop (mothership note)                                                                                         | Rises with debris exposure and tug losses                                                                      |
| **PGM ore**                         | Electrolyser catalysts: PEM stacks use about 0.3–2.5 g Ir per kW [P], so a 5 MW refinery holds about 1.5–12 kg [C]. Thermocouples and contacts. 240 t of ore at 50 ppm gives about 12 kg | Roughly constant, then larger when the refinery grows                                                          |
| Carbon (stage 3 on)                 | CO for carbonyl refining of Fe-Ni into parts (resources note)                                                                                                                            | Becomes a minimum once the fabrication tier depends on it                                                      |
| Nitrogen (stage 4 on)               | Atmosphere make-up and the garden. The resources note calls it the bottleneck                                                                                                            | The new scarce line at the Hildas and Trojans                                                                  |

**Keep the HUD honest at two scales [D].** A 60 t hold can't move 20 kt. So split the work:

- The **water line is in real kilotonnes**, filled by the Meridian's harvesters at refinery-limited throughput. They work only rocks the tugs have **prospected and rigged** (assayed, anchored, a harvest line attached), and each rigged rock contributes its real mass.
- The **clean-cut lines stay in tug tonnes**, as today: 1,200 / 900 / 240.

The tugs then drive both lines, the HUD shows only true numbers, and **refinery throughput** becomes the key Meridian upgrade.

**Stage 1 is the exception.** At an S-type, ice-poor inner-belt stop, the expedition carried the first hop's water from cislunar space. The minimum there is metal and PGM, and water becomes binding from stage 2. That is a natural tutorial ramp.

## Upgrades

Surplus spends three ways. **Water is time:** each extra 10.6 kt flies 2.7→3.1 in 120 days instead of 180, arriving 60 days earlier at a denser swarm with a longer window [C]. It can also thicken the jacket. **Metal and PGM are parts. New materials unlock tiers.** Imports are what the belt can't make: rare earths, lithium, helium, semiconductors and fission fuel (resources note). These come from finite expedition spares, so some upgrades also spend a **spares** counter.

**Tugs**

| Upgrade                | Effect                                                                                                                                                                                                 | Consumes                                                              | Import?                                    |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------- | ------------------------------------------ |
| Cutter power           | Faster cuts on metal and tumbling rock                                                                                                                                                                 | Fe-Ni structure, PGM contacts                                         | Power semiconductors (spares)              |
| Wavelength heads       | ~1 µm head for metal (steel absorbs ~1 µm far better than 10.6 µm [P]). ~3 µm head for ice and volatiles (water's absorption peaks at 2.94 µm, ~12,000–13,000 cm⁻¹ [P]; ice's band is near 3.1 µm [R]) | Fe-Ni mounts, PGM-coated optics                                       | **Gain media** (Yb and Er are rare earths) |
| Optics package         | Dust shutters and self-cleaning windows (eases Clean Optics). Rhodium or protected mirrors                                                                                                             | PGM, glass from silicates                                             | —                                          |
| Radiators / heat sinks | Longer cutter duty cycle. A boil-off ice sink                                                                                                                                                          | Fe-Ni panels, water                                                   | —                                          |
| Cargo and catch        | Bigger catch cone, net, sealed volatile hold                                                                                                                                                           | Fe-Ni; later carbon or basalt fibre                                   | —                                          |
| Thrust                 | H₂/O₂ engine uprate                                                                                                                                                                                    | Ni/Co superalloy (local), PGM igniters, water                         | —                                          |
| Sensors                | LIBS assay range, lidar, floodlights for the dark stages                                                                                                                                               | PGM contacts                                                          | Detectors and electronics                  |
| Armour and shielding   | Whipple bumpers, a water jacket on the cab (dose)                                                                                                                                                      | Fe-Ni foil, water                                                     | —                                          |
| Automation (solo)      | Station-keeping hold, auto duty-cycling, fault triage                                                                                                                                                  | Fe-Ni actuators; Alnico-type magnets need Ni/Co (local) and Al (hard) | Computing                                  |

**The Meridian**

| Upgrade             | Effect                                                                                                         | Consumes                                                           | Import?               |
| ------------------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ | --------------------- |
| Refinery throughput | +kt/day on the water line. Each +5 MW at melt-and-filter is about +0.7 kt/day [C]                              | Fe-Ni, PGM catalysts (g/kW above)                                  | —                     |
| Volatiles still     | Separates NH₃, CO₂ and organics. Unlocks nitrogen and carbon as resources                                      | Fe-Ni, PGM                                                         | —                     |
| Fabrication tiers   | T1 machining; T2 carbonyl parts (needs carbon); T3 glass and basalt fibre. Each unlocks tug parts              | Fe-Ni, carbon, silicates                                           | —                     |
| Drive efficiency    | vₑ 100 → 120 km/s cuts water by about 17%; 150 km/s by about 34% [C]. Framed as nozzle liners and field tuning | PGM (iridium liners are real high-temperature practice [R]), Ni/Co | Superconductor spares |
| Drive thrust        | Shorter burns, so the window closes later                                                                      | Hot radiator fins (Fe-Ni), coolant water                           | Partly                |
| Tankage             | Bigger reserve; can carry surplus forward                                                                      | Fe-Ni                                                              | —                     |
| Shielding           | Thicker jacket or a storm shelter: colony dose                                                                 | Water, regolith                                                    | —                     |
| Spares and tug bay  | Faster turnaround, a repair cradle, a replacement tug                                                          | Fe-Ni, PGM                                                         | —                     |

## Why later stages need upgrades

| Stage gets harder because…                     | Numbers                                                                                                                                                                                                                                                                                                                                                                            | Upgrade that answers it                                                                   |
| ---------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| Darker                                         | Sunlight falls from 14% of Earth's (2.7 AU) to 6% (4.0), 3.7% (5.2) and 1.1% (9.5) [C]                                                                                                                                                                                                                                                                                             | Floodlights, lidar, LIBS assay                                                            |
| Colder                                         | Dark-body equilibrium temperature falls from about 167 K to 138, 121 and 89 K [C]. Kamacite is bcc Fe-Ni [P], and bcc metals turn brittle when cold [P], so cold iron likely shatters rather than cuts [C, inference]. Radiators actually work better                                                                                                                              | Heaters and insulation; cutter power; a fracture-mode cutter head                         |
| Metal-rich or tumbling rocks                   | Toutatis-style tumbling (belts note); spin-matching                                                                                                                                                                                                                                                                                                                                | Cutter power, ~1 µm head, thrust and RCS, automation                                      |
| Volatile-rich, porous rubble (Hildas, Trojans) | Low-density D- and P-types; NH₃ and CO₂ outgas when heated                                                                                                                                                                                                                                                                                                                         | ~3 µm head, net or scoop, sealed hold, volatiles still                                    |
| Longer legs                                    | Water climbs from 19 to 29 to 43–71 kt [C]                                                                                                                                                                                                                                                                                                                                         | Refinery throughput, drive efficiency, tankage                                            |
| Radiation                                      | SEPs weaken outward, but GCR doesn't. Tug dose accumulates over the campaign                                                                                                                                                                                                                                                                                                       | Cab jacket, storm shelter                                                                 |
| Earth farther away                             | One-way light time up to 88 min [C]                                                                                                                                                                                                                                                                                                                                                | Automation (the Meridian as mission control)                                              |
| Saturn's well                                  | Dropping into a ring orbit costs 7.3–7.6 km/s (v∞ 3–5 km/s), against 2.9–3.8 km/s for Titan's orbit. Climbing from the rings to Titan costs about 9 km/s [C]. The rings sit inside the planet's well (17 km/s orbital speed [C]). Cassini found an inner proton belt between the planet and the D ring, with denser belts outside the rings; ring material saps the inner belt [P] | Drive efficiency and tankage, a shielding pass for the belt crossings, ring-particle nets |

**Route warning.** The Jupiter Trojans sit 60° from Jupiter, which is 5.2 AU away. Getting from the Trojans to Jupiter costs 20–28 km/s over 2–3 years [C]. Trojans suit a Saturn route; a Jovian-moon destination wants the Hildas, or Jupiter's captured outer moons, as the last swarm.

## Design precedents

**Lethal Company.** A profit quota rises each three-day cycle, faster each time (the community wiki describes it as quadratic, with randomness) [P, snippet]. Missing it ends the run, and selling above it pays an overtime bonus [R]. **Borrow:** a quota from an employer reads as fiction, and surplus is rewarded. **Avoid:** a run-ending miss suits short, comic runs, not a campaign of 30-minute stages.

**FTL.** Each jump costs fuel and advances the rebel fleet across the sector map [P]. Scrap buys repairs, fuel and upgrades from one purse [P]. **Borrow:** a **visible pursuer** on the map (our rising requirement line), and **one currency for repairs and upgrades**, so damage taxes progress. **Avoid:** randomness that makes some unlocks feel unfair, which the designers acknowledged in their postmortem [P].

**Dome Keeper.** Mining runs are timed against the next wave. Its director aimed for upgrades that are each "meaningfully different" and strong [P], and players choose how much to carry home in time [P]. **Borrow:** the return trip as part of the clock (tugs must be home for the burn), and few, distinct, powerful upgrades. **Avoid:** stat creep that kills the late-game tension the developers themselves struggled with [P].

**Deep Rock Galactic.** Overclocks come as clean, balanced or unstable, trading a big boost for a penalty [P]. Failed missions still pay part, and a mission counts if one dwarf extracts (realism note). **Borrow:** upgrades with honest trade-offs (an "unstable" cutter head: more power, more heat), and partial credit. **Avoid:** progression that is mostly cosmetic grind.

**Risk of Rain 2.** coeff = (1 + 0.3(players − 1) + minutes × 0.0506 × difficulty × players^0.2) × 1.15^stages. Enemy level and **chest prices (base × coeff^1.25)** follow it [P]. **Borrow:** "everything gets dearer the longer you take" is exactly the porkchop. Show it, as RoR2's difficulty bar does [R]. **Avoid:** silent per-player scaling. Tie ours to physics instead.

**Barotrauma campaign.** Missions earn currency spent at outposts on submarine upgrades, crew and new subs. Deeper biomes are harder [P/R]. **Borrow:** a ship-upgrade economy that sits between stages. **Avoid:** wiki-dependence and opaque failures (realism note). What happens on a full crew wipe was not confirmed in this pass.

**Into the Breach.** A shared power grid is the run's health. Losing sends one pilot back to a new timeline, and threats are fully telegraphed [R]. Its GDC postmortem covers difficulty tuning [P]. **Borrow:** the **briefing telegraphs the next stage's problem** ("next: dark, ammonia-rich rubble"), so upgrade choices are informed. Make loss a narrative branch.

**Roguelite meta-progression in general.** The known pitfalls are upgrades that trivialise skill, grinding instead of learning, and gating [P, commentary]. Hades' God Mode starts at 20% damage resistance and adds 2% per death up to 80%, opt-in [P]. **Borrow:** opt-in assists that grow with failure. Cross-run unlocks should be options (tug variants, crew specialisations), not raw power.

## Failure

| Option                 | Physics                                                                                         | Feel                                                                       |
| ---------------------- | ----------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| End the run            | —                                                                                               | Cheap in a 3-hour campaign                                                 |
| **The long way round** | Same water, slower leg: leaving 60/90/120 days late arrives about 70/114/164 days late [C]      | **Best.** The next swarm is thinner, the window shorter, food tighter      |
| **Jacket loan**        | Draw shield water as reaction mass (mothership note)                                            | Colony dose rises. The loan must be repaid as extra minimum next stop      |
| Tow the big one        | Strap an unprocessed ice rock to the hull (a 30 m-radius rock is about 100 kt; mothership note) | Heavier ship, lower acceleration, narrower next window. A rescue set piece |
| Rationing              | About 1.6 t of food a day [C]                                                                   | Morale and story beats; keep it secondary                                  |
| Jettison colony cargo  | About 2% less water per 5 kt dropped [C]                                                        | Small lever; it hurts the ending                                           |

**Recommendation [D].** A miss never ends the run by itself. The crew picks the long way round or a jacket loan, and the summary screen states the debt carried forward. Two consecutive misses, or arriving with a debt you can't service, ends the expedition: the Meridian diverts to a rescue rendezvous.

**Keeping failure fair in co-op:**

- Losses are shared and caused by things everyone saw (the board, the field thinning).
- No penalty lands on one player for one mistake (realism note).
- Partial credit counts: surplus banked before the miss is kept.
- Offer an opt-in "experienced crew" assist that grows after each miss, in the spirit of God Mode.
- Restarting a stage is fast.

## Campaign shape

- **Five stages, plus an optional sixth:** inner belt (tutorial weight), mid belt (the current Level 1), outer belt, Hildas, Jupiter system; Saturn's rings for a Saturn destination. Each stage is 25–40 minutes, so a campaign runs about 3 hours, saved between stages. The voyage takes about 4.5 years to Jupiter [C], longer than the mothership note's 2–4 years. Either accept that or cut a stop.
- **Upgrade curve:**
  - Stage 1: a good crew banks 40–60% over the minimum.
  - Stage 2: 30–40%.
  - Stage 3: needs one or two targeted upgrades.
  - Stage 4: needs three to five.
  - Stage 5/6: near-impossible without the drive, refinery and cold/dark packages.
- **About 14–18 upgrades in all, with players affording about two-thirds**, so builds differ. Each upgrade should answer a problem the previous briefing named.
- **Feel:** early stages teach the board and the loop. The middle stages set water against parts. The late stages are planned in the stage before.

## Stage 5: Trojans to Titan (added later on 2026-11-19)

The destination is now Titan, so the last belt stop is the Jupiter Trojans at 5.2 AU, followed by the leg to Saturn at 9.55 AU and capture at Titan. The method is the same as above:

- coplanar circular orbits and a single-revolution Lambert solver;
- a 250 kt ship (dry plus shield jacket) with water as reaction mass at vₑ = 100 km/s [C].

**Capture assumption.** Arrival is an impulsive burn at Saturn periapsis at Titan's orbital radius (1.22 million km), into a circular orbit there, followed by 0.67 km/s into a 1,500 km orbit around Titan (v∞ 0.5 km/s relative to Titan) [C].

**Reference.** The Trojans–Saturn synodic period is 19.8 years. Hohmann: 1.80 km/s to depart, v∞ 1.54 km/s, 10.0 years [C].

| Flight time | Depart (km/s) | v∞ at Saturn | Capture to Titan's orbit | Total incl. Titan orbit | Water (kt) |
| ----------- | ------------- | ------------ | ------------------------ | ----------------------- | ---------- |
| 2.0 yr      | 9.25          | 10.80        | 7.79                     | 17.7                    | 48.5       |
| 2.5 yr      | 7.00          | 8.80         | 6.24                     | 13.9                    | 37.3       |
| **3.0 yr**  | **5.51**      | **7.44**     | **5.27**                 | **11.5**                | **30.3**   |
| 4.0 yr      | 3.76          | 5.57         | 4.08                     | 8.5                     | 22.2       |
| 6.0 yr      | 2.34          | 3.30         | 2.97                     | 6.0                     | 15.4       |

The 3-year leg fits the accepted 7–8-year voyage. Earlier estimates of 50–80 kt for this stage were too high for impulsive burns but, as shown below, roughly right for a real low-thrust drive.

**Departing late on the 3-year leg** [C]:

| Days late | Fixed arrival: water | Change | Fit R(x) | Fixed flight time: change |
| --------- | -------------------- | ------ | -------- | ------------------------- |
| 30        | 31.3 kt              | +3.2%  | +2.7%    | +0.1%                     |
| 60        | 32.4 kt              | +6.7%  | +5.8%    | +0.5%                     |
| 120       | 34.7 kt              | +14.6% | +12.9%   | +1.8%                     |
| 180       | 37.6 kt              | +23.8% | +21.5%   | +4.0%                     |
| 240       | 40.9 kt              | +34.8% | +31.4%   | +7.0%                     |

The fit R(x) ≈ R₀(1 + 0.93x + 2.3x²) holds here too: it is within about 3 points, slightly low. The long flight keeps the slope gentle. **Stage 5's pressure is the size of the minimum, not its rise.**

On a long, phase-tolerant leg the arrival date is pinned only by the food plan. Fixed flight time is the cheap case, with phase drift of 0.05° a day.

**Low thrust changes the arrival a lot** [C].

- **Departure** stays close to impulsive. 5.5 km/s at 0.0003 g takes about 22 days; I allow 5% for steering losses.
- **Capture** does not. The impulsive capture assumes the burn happens near Saturn periapsis, a pass that lasts about 1.3 days. At 0.0003 g it takes about 21 days.
- **Without help**, the Meridian has to brake from v∞ heliocentrically (7.44 km/s) and then spiral in from Saturn's sphere of influence. That sphere is 54.6 million km in radius, with a circular speed there of 0.83 km/s. The Edelbaum spiral to Titan's orbit costs about 4.74 km/s, so arrival costs about **12.2 km/s instead of 5.3**.
- **Titan flybys** recover part of that. At 1,000 km altitude, a flyby turns the trajectory enough to change speed by up to about 1.5 km/s at v∞ 2 km/s, or about 0.9 km/s at 5 km/s. Cassini's tour used Titan this way. A few flybys spread over months could plausibly bring capture to about 8–9 km/s [J].

| Arrival model                               | Total (3-year leg) | Water at the Trojans |
| ------------------------------------------- | ------------------ | -------------------- |
| Impulsive, ideal                            | 11.7 km/s          | 31 kt                |
| **Low thrust plus Titan flybys (estimate)** | **15.0 km/s**      | **40 kt**            |
| Low thrust, no flybys                       | 18.6 km/s          | 51 kt                |

**Spending the shield on arrival.** Titan's atmosphere, about 110 t/m², will replace the jacket. So the arrival burn could run on **jacket water** instead of tank water. On the 15 km/s profile that burns about 22 kt of the 180 kt jacket, and the minimum at the Trojans drops to about 15 kt (departure only). That is physically legitimate. It would dominate, though, unless the jacket water counts toward the colony's starting kit, which the core-loop ending already does.

**Not modelled.**

- Real ephemerides: Jupiter's eccentricity is 0.048 and Saturn's is 0.054, plus 2.5° of inclination, so actual dates shift the numbers by around 10%.
- A real low-thrust optimiser.
- A designed Titan flyby tour.
- Aerocapture: plausible for landers in Titan's thick atmosphere, fiction for a 350 kt ship.

## Open questions

- **Destination:** decided: Titan. See "Stage 5" above.
- **The thrust-limited close** needs a real low-thrust solver to replace my rough estimate before the numbers are final.
- **Dispersal speed:** 1 mm/s is a bend from P/2013 R3's 0.33 m/s. Justify it as a partly bound swarm.
- **Rigging rocks for the harvesters** is a new tug activity. It needs a design pass alongside the "how mining works" question in the README.
- **Not verified:** Lethal Company's exact quota formula, Barotrauma's wipe rule, Into the Breach details, low-temperature fracture data for meteoritic iron, and iridium nozzle practice.

## Sources

**Orbital mechanics and missions**

- Curtis, H. _Orbital Mechanics for Engineering Students_: universal-variable Lambert algorithm (method used).
- Porkchop plot. https://en.wikipedia.org/wiki/Porkchop_plot
- Cassini window and fallbacks. https://www.americaspace.com/2017/10/15/billion-mile-trek-to-saturn-20-years-since-the-launch-of-cassini/ ; https://solarsystem.nasa.gov/news/12158/cassini-program-assesses-new-launch-timeframe
- Lucy launch period. https://www.nasa.gov/sites/default/files/atoms/files/lucy_press_kit_2.pdf ; https://blog.ulalaunch.com/blog/rocketstars-launching-lucy-on-4-billion-mile-mission
- Psyche delay. https://www.jpl.nasa.gov/news/nasa-announces-launch-delay-for-its-psyche-asteroid-mission/ ; https://www.planetary.org/articles/psyche-launch-what-to-expect
- OSIRIS-REx departure. https://lpl.arizona.edu/news/spotlight/uarizona-led-osiris-rex-mission-plans-may-asteroid-departure ; https://www.universetoday.com/articles/osiris-rex-is-heading-for-home-in-may
- Dawn at Vesta. https://www.planetary.org/articles/20120726-dawn-journal-the-long-slow ; https://www.jpl.nasa.gov/blog/2012/9/dawns-split-from-asteroid-vesta-mission-insider-explains
- Voyager mission design (1977 Jupiter–Saturn opportunity). https://pds-ppi.igpp.ucla.edu/data/voyager-mission/document-voyager/mission-paper.pdf
- Jewitt et al., P/2013 R3 break-up. https://arxiv.org/abs/1703.09668
- Saturn's inner radiation belt. https://www.jhuapl.edu/news/news-releases/181015-cassinis-grand-finale-yields-findings-inside-saturns-rings ; https://science.nasa.gov/missions/cassini/groundbreaking-science-emerges-from-ultra-close-orbits-of-saturn

**Space weather and operations**

- SEP radial dependence. https://cosmos.esa.int/web/solar-orbiter/-/science-nugget-radial-dependence-of-solar-energetic-particle-peak-fluxes-and-fluences ; https://arxiv.org/abs/1911.02787
- CME transit times. https://arxiv.org/abs/1701.01682 ; https://arxiv.org/abs/2210.02782
- Solar conjunction moratorium. https://phys.org/news/2017-07-moratorium-mars-blame-sun.html

**Materials and processing**

- PEM iridium loading. https://www.voltachem.com/news/a-factor-of-200-reduction-of-iridium-catalyst-for-pem-electrolysers ; https://h2-tech.com/articles/2023/july-2023/special-focus-electrolyzer-technologies/next-generation-ultra-low-iridium-anode-catalyst-development/
- Metal absorptivity by wavelength. https://www.ipgphotonics.com/en/lasercube/laser-cutting-reflective-metals
- Water absorption at 2.94 µm. https://proceedings.spiedigitallibrary.org/journals/journal-of-biomedical-optics/volume-18/issue-10/108002/Measurements-of-erbium-laser-ablation-efficiency-in-hard-dental-tissues/10.1117/1.JBO.18.10.108002.full
- Kamacite. https://en.wikipedia.org/wiki/Kamacite

**Game design**

- Dome Keeper (Road to IGF). https://www.gamedeveloper.com/road-to-igf-2023/how-dome-keeper-focuses-on-systems-that-feed-into-one-another
- Risk of Rain 2 difficulty. https://riskofrain2.wiki.gg/wiki/Difficulty
- FTL postmortem. https://gdcvault.com/play/1018034/ ; https://www.gamedeveloper.com/design/designing-without-a-pitch---an-em-ftl-em-postmortem ; https://strategywiki.org/wiki/FTL:_Faster_Than_Light
- Lethal Company profit quota (community wiki; not fetched). https://lethal-company.fandom.com/wiki/Profit_Quota
- Deep Rock Galactic overclocks. https://deeprockgalactic.fandom.com/wiki/Overclocks ; https://www.gamepressure.com/deep-rock-galactic/overclocks-how-to-use-and-unlock/zfd4cd
- Barotrauma. https://barotraumagame.com/wiki/Campaign
- Into the Breach design postmortem (GDC 2019). https://www.gdcvault.com/play/1025772/ ; https://80.lv/articles/gdc-2019-an-inside-look-at-into-the-breach
- Hades God Mode. https://inverse.com/gaming/hades-god-mode-interview
- Meta-progression commentary. https://indiecator.org/2022/03/30/on-roguelikes-and-progression-systems/
- Sibling notes in this folder: `mothership.md`, `asteroid-belts.md`, `asteroid-resources.md`, `realism-vs-fun.md`.
