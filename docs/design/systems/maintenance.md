# Tug maintenance

The rules were drafted on 2026-11-19 and joined the running game on 2026-12-24. `server/src/game/maintenance.rs` holds the rules, `server/src/game/world/upkeep.rs` joins them to the world, and `client/src/ui/systems/` holds the panels. [In the game](#in-the-game-2026-12-24) says how the system plays now. Sources: [core-loop.md](../core-loop.md) §3, §5, §6 and §10, and [ship-maintenance.md](../../research/ship-maintenance.md).

## What the maintenance system models

Each tug carries a `ShipSystems`: five systems as continuous physical state, plus hidden faults.

| System  | State                                                                          | Fed by                                                       |
| ------- | ------------------------------------------------------------------------------ | ------------------------------------------------------------ |
| Optics  | Frost, film and grit coverage on the output window; window temperature; slides | The cutter's reported fouling, and what's being cut          |
| Thermal | Heat in the sink, coolant, pumps A/B, three radiator panels, a vent            | The cutter's reported waste heat, the 20 kW baseline         |
| Power   | Main bus breaker, five circuit breakers, bus A/B, spare harnesses              | Current spikes from a hot loop or dirty optics; debris chafe |
| Hull    | Air in three zones (cockpit, cabin, cargo tunnel), two hatches, make-up air    | Fragment strikes                                             |
| Jets    | Jet temperature, six jets selectable                                           | Fine station-keeping duty                                    |

A compact reactor feeds the bus, so power is never a budget; heat is. The bus is still where power faults live.

Why it works this way, from the research:

- **Trends before alarms.** Most trouble is plain physics the engineer can read: optics foul, the sink fills, coolant drains, make-up flow rises. Annunciator lights come on only after the trend is readable.
- **Faults are hidden causes found by isolation.** The director plants a chafed wire, a pitted panel or a hole. The crew finds it by shedding loads, closing valves or shutting hatches, then probing.
- **Every fault has two answers.** A workaround (open the breaker, close the valve, Kapton, deselect the jet) contains it at a cost. A fix (spare harness, epoxy, the B side) costs less. The bay does the rest.
- **Symptoms, then effects, never death.** Electrical and jet faults run a symptom-only lead (4–60 s) first. Leaks have no lead because their slow physics is the trend. The worst case is a dead laser, helmets on, or a tow.

**Two directors.** Play starts at stage 2, so the random director is the one in use; the script waits for stage 1. Stage 1 plays a fixed script, one teaching fault per minigame: dirty optics 8 s into the first cut, a tripped breaker after 30 s more beam, then a 2 mm leak in the cargo tunnel a minute later. Each waits until the one before is dealt with, and nothing else comes in stage 1. From stage 2 the random director weighs the crew's hazards, as before.

**Solo hints.** When a solo crew leaves a fault open for 60 s, the computer names where to look: the circuit, bus A, the radiator panel, pump A, the jet, the window, or the zone of a hole (the probe still finds the panel). The player still does the fix. A pair at work never gets hints. A player whose crewmate is idle counts as a solo crew.

**The bay.** Alongside, the Meridian's umbilical carries air, power and cooling, so the systems' physics pauses and nothing new goes wrong. The bay chills the sink throughout and works one job at a time. Anything the stores can't pay for, and anything heavy, is held.

| Kind            | Jobs                                                                                                                              | Cost                              | Done in                    |
| --------------- | --------------------------------------------------------------------------------------------------------------------------------- | --------------------------------- | -------------------------- |
| Restocking      | Top up the loop (coolant, feedwater); restock the hull (Kapton, epoxy, make-up air, cabin pressure); restock purge gas and slides | Free                              | A turnaround, 10 s each    |
| Minor fixes     | Clean the window; re-wrap a chafed harness; the lineup (every switch back to normal, except what a remaining fault needs off)     | Free                              | A turnaround, 6 s each     |
| Burnt-out parts | A cracked window; a burnt circuit                                                                                                 | A laser crystal; electronics      | A turnaround, 15 s each    |
|                 | A spare harness spent by a reroute; a pitted radiator panel; a worn pump A; a cooked jet; plate over a hole not sealed with epoxy | 2, 8, 5, 3 and 1 t of nickel-iron | A turnaround, 15 s each    |
| Heavy           | Bus A's upstream fault                                                                                                            | Electronics                       | An overhaul, during a wait |

An overhaul does every job the parts allow at once, and resets wear. A tug that flies many sorties without a wait faults more.

## Key numbers

| Quantity        | Value                                                                                                                                                                    | Source                               |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------ |
| Waste heat      | 1.22 W per W of beam (45% wall-plug); 0.92 W with the 400 kW cutter's cooler diodes (52%)                                                                                | laser-mining-physics §6              |
| Heat sink       | 8.5 GJ on the cut-rate bend: 1.7 stock nickel-iron blocks before derating; ice and ore never fill it at stock; a 1 MW head can't finish one Fe-Ni block without upgrades | tuning (accepted fiction)            |
| Radiators       | 50 MW on the cut-rate bend, under half a stock beam's heat; cool the sink in about 2½ min                                                                                | tuning (accepted fiction)            |
| Vent            | 40 MW on the cut-rate bend; each kg of feedwater carries its real 2.84 MJ, so a sortie's 300 kg dumps about 0.85 GJ in 20 s                                              | tuning, from mining-ships-and-flight |
| Fouling         | Reported by the cutter: ∝ beam ÷ standoff², film sticking 4× harder than frost                                                                                           | laser-mining-physics §3              |
| Window          | Cracks at 420 K. Full film at 150 kW settles at 440 K; at 1 MW, 15% does                                                                                                 | "dirty optics overheat first"        |
| Cabin           | 12 m³ in zones of 5, 4 and 3 m³; choked flow, τ = V ÷ (139·A)                                                                                                            | ship-maintenance                     |
| A 1 cm hole     | 70 kPa (helmets) in 407 s with no make-up air                                                                                                                            | ship-maintenance (tested)            |
| Holes           | 1–3 mm, or 3–8 mm for a deep fault; stage 1's slow leak is 2 mm                                                                                                          | tuning, from the hole table          |
| Solo pacing     | One fault per 12.9 min out of the bay, one open at a time                                                                                                                | measured, 60 simulated hours         |
| Engineer pacing | One per 4.8 min out of the bay, up to one major and one minor open                                                                                                       | measured, 60 simulated hours         |
| Turnaround      | A typical sortie (purges, a slide, the vent, a taped hole) turns around in 51 s; a clean one in about 16 s                                                               | measured in the turnaround test      |
| Solo hint       | After a fault has been open 60 s                                                                                                                                         | tuning                               |

## API

The rules (`maintenance.rs`) know nothing of the world:

```rust
ShipSystems::new(seed, Fit, Director) -> ShipSystems   // one per tug, new with an expedition
.set_fit(Fit)                                          // upgrades, between stages
.step(&Inputs, dt)                                     // each tick out in the field with someone aboard
.rest(dt)                                              // each tick out in the field with nobody aboard
.service(dt, &mut RepairStock) -> ServiceReport        // each tick alongside: the turnaround
.overhaul(&mut RepairStock) -> ServiceReport           // once per wait, and on each leg
.apply(SystemAction) -> Result<Reply, SystemRefusal>   // what a player did at a panel
.effects() -> Effects                                  // what the rest of the world obeys
.lights() .alerts() .switches() .limits() .page(TugSystem) .bay(RepairStock)  // what a crew may see
.hint() -> Option<SystemHint>                          // a crew of one only: where to look
.take_notices() -> Vec<SystemEvent>                    // light changes and breaker trips
.inject(FaultKind) .faults() .scripted()               // drills and tests; never sent
```

- **`Inputs`** carry the crew at work (`Empty`, `Idle`, `Solo`, `Pair`), the beam's power, the cutter's waste heat, fouling and current spikes, fragment strikes per second, the jets' duty, and how long the least practised crew member has flown.
- **`Effects`** are `cutter_power` (0–1 of rated, the tightest of bus, harness, coolant flow and sink derate), `transmission`, `loop_heat`, `thrust` (a multiplier), `stuck_jet` (a push in the tug's frame) and `sensor_range`.
- **`Director`** is `Random`, `Scripted(steps)`, or a drill read from text by `Director::drill`.

The world's side (`world/upkeep.rs`) has the hooks for other systems:

- **`World::overhaul()`** does every job the parts allow on both tugs at once and resets wear. `World::skip_time` calls the overhaul once per wait, after the tugs are stowed, and `World::ready_systems` calls it on the leg to each new stop.
- **`World::overhaul_bill()`** says what an overhaul would take now. The wait preview subtracts the nickel-iron, so the board promises what the wait delivers.
- **`World::fit_out(Fit)`** gives both tugs the shop's upgrades. Nothing calls `fit_out` yet; build the `Fit` from the campaign's `Loadout` as [the wiring contract](README.md#contracts-for-wiring) says.
- **`World::repair_notes()`** makes the departure board's rows: nickel-iron used and spares left, tugs that need an overhaul, repairs a wait would leave undone for want of parts, and tugs fresh from an overhaul. A damaged tug never stops the Meridian from leaving.

## Parts and stores

The rules never touch the campaign's ledger. The world fills a `RepairStock` with the nickel-iron aboard the Meridian and the ledger's laser crystals and electronics, and settles what a `ServiceReport` says was spent.

- **Parts are taken when a job finishes.** A job abandoned by leaving costs nothing.
- **Held work stays in the tug** until a later turnaround or overhaul can pay for it. That is how the campaign's "nickel-iron below target leaves damage unrepaired" shows on the tugs.
- **Superconductors** aren't used; they stay for the drive.

## Protocol

- **`ClientMsg::Interact { action: SystemAction }`** works one switch, valve or tool of the player's own tug. An action carries the position a switch goes to, never "toggle", so two people who press the same breaker at once don't undo each other. The server takes at most ten actions from one player in a tick and drops the rest.
- **`ClientMsg::OpenSystem { system }`** opens or shuts one panel. A system's gauges (`SystemPage`) are sent only to a player with that panel open.
- **`ClientMsg::PatchIn { ship }`** reads the other tug's systems, or drops the patch. A patched-in player can work nothing.
- **`ServerMsg::Systems(SystemsState)`** goes about ten times a second to each player on their own, with the lights, alerts, switches, limits, the open panel's page, who has which panel open, the hint and the bay's job board.
- **`ServerMsg::Probe`** and **`ServerMsg::SystemRefused`** answer only the player who asked. **`ServerMsg::SystemEvent`** tells a tug's crew, and anyone patched in, about a light, a trip or what a crewmate did.

**What stays secret.** The broadcast snapshot says nothing about any tug's systems, and no message ever carries a fault. The server names a fault's site in two places only: the hint to a crew of one, and the bay's job board once the tug is alongside. The tests in `upkeep.rs` read every private message and check who got it.

## In the game (2026-12-24)

**How each fault plays:**

- **Dirty optics** (Clean Optics): the beam dims and the window heats up; the crew sees what covers the window and warms off frost, changes the slide under metal film with the laser off, or purges grit.
- **A current spike** (Breaker Board): the laser's current surges for six seconds; holding fire averts the trip, and otherwise someone closes the laser's breaker again.
- **A short** (Breaker Board): the main breaker trips and the tug goes dark; the crew opens every breaker, closes them one at a time until one trips the main, and reroutes that circuit onto its spare harness.
- **Bus A failing** (Breaker Board): every circuit trips the main, so the crew switches to bus B, where the laser runs at 70% until an overhaul.
- **A radiator leak** (Heat Budget): the coolant falls for about a minute and a half before its light; the crew shuts the panels one at a time until the fall stops, and flies on with two panels.
- **A worn pump** (Heat Budget): the flow drops while the coolant holds steady, so the crew switches to pump B.
- **A hull leak** (Pressure Hunt): make-up air starts flowing; the crew shuts the hatches to see which zone loses pressure, probes its six panels for the loudest hiss, and patches that panel.
- **A jet** (until Stuck Jet is designed): one jet runs hotter than the rest for 45 s, then fails off, or sticks on and pushes the tug until someone switches the hottest jet off.

**Who can do what.** Either seat works every panel, and no repair needs two people. What a player sees depends on the tug they are aboard, the panel they have open and what they probed themselves, never on the seat.

- **An idle crewmate** (two minutes without keys or mouse) is no help and no hindrance. The systems count only the players at work: with one at work, faults come at the solo pace and the computer gives hints; with none, no new fault comes. The one job that depends on the other seat is changing the window's slide while the crewmate's auto-cutter fires. Anyone can open the laser's breaker to stop the beam, and the refusal says so. **Tab** also swaps seats with an idle crewmate, which gives the player at work the beam, or the flying.
- **A crewmate who leaves** mid-repair leaves every switch where they put it, and the player left gets a hint once the fault is a minute old.
- **Changing seats** keeps the open panel; changing tugs shuts it.
- **Docking mid-repair** hands the work to the bay: the umbilical holds everything steady, and the job board names each job. The bay refuses to reroute a healthy circuit, because the new harness would cost the Meridian nickel-iron. Tape stays on a hole that the bay or an overhaul can't plate yet.
- **A tug with nobody aboard** rests: patches cure and heat drains, and nothing leaks or wears.

**Fairness.** No random fault comes until the tug has been out for four minutes and everyone at work aboard has flown for four. A solo crew has one fault open at a time, and a pair at most one major and one minor. The director plants only faults the crew can answer with what is left aboard, and never two that lock each other out. No fault destroys a tug.

**On screen.** **M** opens the systems panel, and closes it again. The five lights are the strip of lamps over each seat's camera screen, and the windscreen spells out the two worst warnings by the crosshair, as far as the sensors know. In the panel, **0** is the overview and **1–5** are the systems, **O** reads the other tug, **C** gives or takes the auto-cutter's beam, and each switch shows its own key. The side of the panel lists the steps for the worst alert, and keeps them up while the search is under way. The overview carries the bay's job board while alongside.

**In the ears.** The alarms, breakers, valves, hatches, pumps, window work and hull probe each have a sound; see [Sound](../sound.md).

**In the cab.** The panels outboard of each seat show and work the systems by hand. The pilot has `Screen · Pilot · Jets`, `Pressure` and `Bus`, the hatch levers (`Control · Pressure · Valve 1` between cockpit and cabin, `Valve 2` between cabin and tunnel) and bus A's breakers (`Control · Bus · Breaker A1`–`A5`). The cutter has `Screen · Cutter · Optics`, `Coolant` and `Bus`, the two coolant pumps (`Control · Coolant · Pump 1` and `2`) and bus B's breakers (`B1`–`B5`). A click on a panel brings the panel up close with the system's gauges, and **R** there opens everything on that system. The switches stand as the tug's own do, whoever worked them. `client/src/game/system-controls.ts` registers the controls and `client/src/cab/pages/repair.ts` draws the screens ([cockpit-ui.md](../cockpit-ui.md)). `systemWarnings(tug)` in `client/src/ui/systems/words.ts` lists what needs a hand, worst first, each with a system, a severity and a few words.

**Trying a fault.** `FAULT_DRILL=film,short:sensors,leak:1:5 bun run dev` plants those faults in each tug, one after another. `Director::drill` in `maintenance.rs` lists the names.

**Measured** with robot crews that repair from the players' messages alone, at a person's pace, over 60 seeds of an hour each (`SEEDS=60 cargo test --release -p server faults_per_half_hour -- --ignored --nocapture`):

| Over an hour's shift             | Solo             | Pair           | Without faults |
| -------------------------------- | ---------------- | -------------- | -------------- |
| Faults in each half hour         | 2.0 and 2.4      | 4.9 and 6.7    | 0              |
| Minutes out of the bay per fault | 12.9 (target 20) | 4.8 (target 7) | –              |
| Time at the panels               | 45 s (1.24%)     | 124 s (3.45%)  | 2 s            |
| Time with a fault open           | 162 s            | 454 s          | 0 s            |
| Time with the laser out          | 15 s             | 43 s           | 0 s            |
| Blocks brought home              | 19.4             | 18.6           | 19.4           |

The mix over those 60 hours:

| Fault           | Solo | Pair |
| --------------- | ---- | ---- |
| Current spikes  | 89   | 209  |
| Worn pumps      | 43   | 93   |
| Shorts          | 35   | 64   |
| Jets failed off | 27   | 46   |
| Jets stuck on   | 3    | 59   |
| Hull leaks      | 23   | 59   |
| Splashes        | 22   | 74   |
| Radiator leaks  | 17   | 56   |
| Bus faults      | 3    | 35   |

The test `every_kind_of_fault_comes_over_a_dozen_shifts` works twelve of the pair's shifts in the ordinary test run and fails when a kind never comes.

**Noticed in play:**

- **Faults come faster than the targets.** The robot crews meet a fault every 12.9 minutes out of the bay solo (target 20) and every 4.8 as a pair (target 7), because long cuts run the loop and the jets hot. The solo pilots of `world/pacing.rs`, who fly every leg and catch every block, met one every 16.4 minutes in a one-off count over 40 hours. In the simulation, a `mean_gap` of 1,600 s solo and 520 s for a pair would meet the targets (19.8 and 7.0 minutes). `SOLO` and `PAIR` keep 1,000 and 330 s, because how often repairs should come is a question for the owner.
- **Faults cost little time.** Repairs take 1.24% of a solo robot's shift and 3.45% of a pair's, against the [research note's](../../research/ship-maintenance.md) target of 10–20% of play. People will be slower than the robots; whether maintenance should fill an engineer's time is a question for the owner.
- **Grit and frost build slowly.** Ordinary cutting coats the window with metal film; grit and frost arrive mostly as splashes.
- **A crew can run out of spares.** With no laser crystals or electronics left in the ledger, a cracked window or a burnt laser circuit stays broken, and that tug can't cut.

**Still to come:** Stuck Jet as its own minigame, and stage 1's prompts.

## Tuning values

All marked `(tuning)` in the code. The ones that matter most:

- Pacing: mean gap, grace, deep share and caps per crew; the four-minute opening grace; `WEAR_LIFE` (1 h); `HINT_AFTER` (60 s).
- Script: `STAGE_1_SCRIPT`'s triggers (8 s of beam, 30 s of beam, 60 s out), the splash (half the window, cleared below 15%), the slow leak (2 mm).
- Turnaround: restock 10 s, minor fix 6 s, part swap 15 s; part costs (harness 2 t, panel 8 t, pump 5 t, jet 3 t, plate 1 t, window a crystal, circuit and bus electronics); topped up below 99% of full.
- Optics: fouling comes from the cutter (about 11% of the window per stock nickel-iron block from 40 m), window conductance (10 W/K), purge charges (12), slides (8).
- Thermal: coolant (40 kg), panel leak (0.06 kg/s, starving in about 4 min), pump wear (about 5 min), feedwater (300 kg), bay chill (120 MW on the bend: a full stock sink in about a minute).
- Power: B side 70%, spare harness 60%, four trips burn a circuit, a spike averts if the beam halves.
- Hull: make-up air (6 kg, 0.01 kg/s), 4 Kapton and 2 epoxy patches, 30 s cure.
- Jets: heating 4 K/s at full duty, a stuck jet pushes at 0.5 m/s².

## Decisions (2026-11-19)

1. **Heat is metal's problem** (decided; done). The sink and radiators stay sized on the cut-rate bend (8.5 GJ, 50 MW). With physical cut times, the radiators keep up with ice (17 s) and PGM ore (22 s) at stock, so the hold fills first. A stock tug manages 1.7 nickel-iron blocks (87 s each) per sink, under a hold, then cools in about 2½ minutes. A 1 MW head can't finish one nickel-iron block without the heat upgrades. The auto-cutter spends 1.67 times the heat of a skilled hand on each tonne ([core-loop.md §6](../core-loop.md#6-progression)). The test `heat_is_metals_problem_and_a_megawatt_head_needs_heat_upgrades` measures it. The stock fit is public, so the campaign can price its heat upgrade as `Fit::STOCK.scaled(…)` (done here; the campaign's side is its own).
2. **Repairs at the bay** take a short turnaround alongside (about 30–60 s) for restocking and minor fixes. A burnt-out part spends nickel-iron or a finite spare from the campaign. Anything heavier is done during a wait. **Done:** `service` and `overhaul`, settled against the Meridian's nickel-iron and the campaign's spares.
3. **Telemetry:** each tug sees its own pages. Seeing the other tug's takes a deliberate patch-in. Most talk happens over voice chat outside the game, or an in-game text chat, which is still to be designed. **Done:** `PatchIn`.
4. **Solo help:** when a fault stays open about 60 s, the computer suggests where to look. The player still does the fix. **Done:** `hint()`.
5. **Sensors that lie** come later, as a hazard tier (radiation-hit electronics at the Trojans), found by cross-checking two readings. **Deferred.** Gauges tell the truth for now.
6. **Who acts:** anyone aboard. **Done** (it already was).
7. **Power source:** a compact reactor feeds the bus. Power isn't a budget, and the bus stays the home of power faults. **Done** (wording; nothing in the model depended on it).
8. **Stage 1 scripts its faults:** dirty optics, then a tripped breaker, then a slow leak. Random faults start at stage 2. **Done:** `Director::Scripted(STAGE_1_SCRIPT)`, and `inject` is public.
