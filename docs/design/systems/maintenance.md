# Tug maintenance

First draft, 2026-11-19, reworked the same day to the user's decisions (last section). Code: `server/src/game/maintenance.rs`, built only with `--features draft-maintenance`. Not wired into the world yet. Sources: [core-loop.md](../core-loop.md) §3, §5, §6 and §10, and [ship-maintenance.md](../../research/ship-maintenance.md).

## What it models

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

**Two directors.** Stage 1 plays a fixed script, one teaching fault per minigame: dirty optics 8 s into the first cut, a tripped breaker after 30 s more beam, then a 2 mm leak in the cargo tunnel a minute later. Each waits until the one before is dealt with, and nothing else comes in stage 1. From stage 2 the random director weighs the crew's hazards, as before.

**Solo hints.** When a solo crew leaves a fault open for 60 s, the computer names where to look: the circuit, bus A, the radiator panel, pump A, the jet, the window, or the zone of a hole (the probe still finds the panel). The player still does the fix. A pair never gets hints.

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
| Waste heat      | 1.22 W per W of beam (45% wall-plug)                                                                                                                                     | laser-mining-physics §6              |
| Heat sink       | 8.5 GJ on the cut-rate bend: 1.7 stock nickel-iron blocks before derating; ice and ore never fill it at stock; a 1 MW head can't finish one Fe-Ni block without upgrades | tuning (accepted fiction)            |
| Radiators       | 50 MW on the cut-rate bend, under half a stock beam's heat; cool the sink in about 2½ min                                                                                | tuning (accepted fiction)            |
| Vent            | 40 MW on the cut-rate bend; each kg of feedwater carries its real 2.84 MJ, so a sortie's 300 kg dumps about 0.85 GJ in 20 s                                              | tuning, from mining-ships-and-flight |
| Fouling         | Reported by the cutter: ∝ beam ÷ standoff², film sticking 4× harder than frost                                                                                           | laser-mining-physics §3              |
| Window          | Cracks at 420 K. Full film at 150 kW settles at 440 K; at 1 MW, 15% does                                                                                                 | "dirty optics overheat first"        |
| Cabin           | 12 m³ in zones of 5, 4 and 3 m³; choked flow, τ = V ÷ (139·A)                                                                                                            | ship-maintenance                     |
| A 1 cm hole     | 70 kPa (helmets) in 407 s with no make-up air                                                                                                                            | ship-maintenance (tested)            |
| Holes           | 1–3 mm, or 3–8 mm for a deep fault; stage 1's slow leak is 2 mm                                                                                                          | tuning, from the hole table          |
| Solo pacing     | About one fault per 20 min of work, one open at a time                                                                                                                   | measured in the pacing test          |
| Engineer pacing | About one per 7 min, up to one major and one minor open                                                                                                                  | measured in the pacing test          |
| Turnaround      | A typical sortie (purges, a slide, the vent, a taped hole) turns around in 51 s; a clean one in about 16 s                                                               | measured in the turnaround test      |
| Solo hint       | After a fault has been open 60 s                                                                                                                                         | tuning                               |

## API

```rust
ShipSystems::new(seed, Fit, Director) -> ShipSystems  // one per tug, kept for the campaign
.set_fit(Fit)                                         // upgrades, between stages
.set_director(Director)                               // each stage: Scripted(STAGE_1_SCRIPT), then Random
.step(&Inputs, dt)                                    // each tick out in the field
.service(dt, &mut Stores) -> ServiceReport            // each tick alongside: the turnaround
.overhaul(&mut Stores) -> ServiceReport               // once per wait, and on each leg
.turned_around() -> bool                              // alongside, and nothing more the bay can do now
.apply(Outcome) -> Result<Reply, Refusal>             // a minigame outcome from anyone aboard
.effects() -> Effects                                 // what the rest of the world obeys
.readout() -> Readout                                 // the sensors, plus the bay's job board alongside
.hint() -> Option<Hint>                               // solo crew only: where to look
.scripted() -> Option<Scripted>                       // the stage 1 lesson under way
.inject(FaultKind)                                    // tests, and the script
.take_notices() -> Vec<Notice>                        // light changes and breaker trips
```

- **`Inputs`:** crew (`Empty`, `Solo`, `Pair`), beam power, the cutter's waste heat (W) and fouling (share per s), both already on its cut-rate bend, material, debris flux (strikes/s), jet duty (0–1). There's no `alongside` any more: the world calls `service` instead of `step`.
- **`Effects`:** `cutter_power` (0–1 of rated, the tightest of bus, harness, coolant flow and sink derate), `transmission`, `thrust` (multiplier), `stuck_jet` (a push in the tug's frame), `sensor_range`, `heat_headroom` (J), `helmet`.
- **`Fit`:** sink capacity, radiator rejection, fouling scale (shutters), cover slides, self-cleaning rate. `Fit::STOCK`, `STOCK_SINK` and `STOCK_RADIATORS` are public, and the heat upgrade is a multiple of the stock fit: `Fit::STOCK.scaled(sink, radiators)`.
- **`Director`:** `Scripted(&[ScriptStep])` or `Random`. A `ScriptStep` pairs a `Scripted` fault (`DirtyOptics(Contaminant)`, `TrippedBreaker`, `SlowLeak`) with a `Trigger` (`Beam(s)` of beam, or `Out(s)` out of the bay), counted from the stage's start or from the last scripted fault being dealt with.
- **`Hint`:** `Window`, `Circuit(c)`, `BusA`, `RadiatorPanel(n)`, `PumpA`, `Zone(z)`, `Jet(n)`, each with its `system()`.
- **`Stores`:** nickel-iron (t), laser crystals, electronics. A job's `cost()` is a `Stores` too, and `heavy()` says it waits for an overhaul.
- **`ServiceReport`:** `done` (jobs finished, in order), `spent` (what they took), `held` (what can't be done now).
- **`Readout.bay`:** while alongside, the job under way with its seconds left, the queue, and the held jobs.
- **Pacing:** `Pair` gets a 360 s mean gap, 45 s grace and 50% deep faults. `Solo` gets 900 s, 90 s and 15%. Neither gets random faults in the first 150 s of a stage, while alongside, or with nobody aboard. Worn tugs fault up to 1.5× more; an overhaul resets wear.

## Parts and stores: what the world must honour

This module never touches the campaign ledger.

- **Before each `service` or `overhaul`,** the world fills a `Stores` with what the bay may spend: nickel-iron from the board's line (banked plus delivered this stage) and the ledger's laser crystals and electronics.
- **Parts are taken when a job finishes,** from the `Stores` passed in. `spent` reports the same amounts, and the world debits them from the board and the ledger. A job abandoned by leaving costs nothing.
- **To keep a spare back,** say a crystal saved for the 2 µm head, pass none of it. The job is held and the bay works round it. A confirm button or crew vote for spending spares would sit here.
- **Held work stays in the tug** until a later turnaround or overhaul can pay for it. That is how the campaign's "nickel-iron below target leaves damage unrepaired" shows on the tugs.
- Superconductors aren't used; they stay for the drive.

## Plugging into `World::step`

1. `Ship` gains `systems: ShipSystems`, made once for the campaign from its seed plus the tug number, the campaign's `Fit`, and the stage's director. At each stage start, `set_fit` and `set_director`: `Scripted(STAGE_1_SCRIPT)` for stage 1, `Random` after.
2. `fly_ships` multiplies `max_force` by `effects().thrust` and adds `orientation * stuck_jet` to the acceleration, so the flight computer fights it and spends propellant. It also records `jet_duty`: the share of the tick spent on corrections below `FLIP_TO_BURN_SHARE`.
3. The cutter caps its beam at `cutter_power` × rated power, and delivers `transmission` of it to the rock. It reports beam power, its `WasteHeat` and `Fouling` events per second, material and its spatter.
4. Each tick, for each tug: while `Mothership::dock_phase` isn't `Out` (docked, berthing, or in the delivery zone, where the hold unloads and the tanks refuel anyway), `service(dt, &mut stores)` and settle the report. Otherwise `step(inputs, dt)`, with `debris_flux` summed from both tugs' spatter (falling as 1/distance²). Crew is `Pair` with both seats taken.
5. **When the crew waits,** before the days pass, `overhaul(&mut stores)` for each tug (uncrewed tugs are reeled in first), and again during each leg between stages.
6. Effects lag the inputs by one tick (33 ms), which is fine.
7. A new `Command::Interact { player_id, outcome }` reaches `World::interact`, which checks the player is aboard that tug (either seat) and calls `apply`. Anyone aboard can work any panel.

Nothing outside this file was changed. `mod.rs` already declares the module behind the feature.

## Protocol (to add in `protocol.rs`)

- **`ClientMsg::Interact { action }`**, mirroring `Outcome`: `Purge`, `IndexSlide`, `SetPanel`, `SetPump`, `SetVent`, `SetMain`, `SetBreaker`, `SetBus`, `Reroute`, `SetHatch`, `Probe`, `Patch`, `SetJet`. Indices are validated, so bad ones are refused, never trusted.
- **`ShipState.systems`**, the `Readout`: five light states, each system's page (about 60 numbers), and the bay's job board while alongside. It goes only to that tug's crew, plus any player who has patched in. Each tug sees its own pages; seeing the other tug's takes a deliberate patch-in, `ClientMsg::PatchIn { ship: Option<EntityId> }` from a cockpit screen, and the world remembers who is patched into what. A patch-in is read-only.
- **Fault sites never cross the wire,** with two exceptions. The bay's job board names what it's fixing, which is harmless once the tug is alongside. **`ShipState.hint`**, the `Hint`, is a deliberate pointer: it goes only in the copy for that tug's own solo crew, never to a patched-in player.
- **`ShipState.lesson`**, from `scripted()`, to that tug's crew for stage 1's prompts.
- **`ServerMsg::Probe { ship, zone, panel, signal }`**, answering a probe to the player who sent it.
- **`ServerMsg::Refused { reason }`**, so the panel can say "laser on" or "out of slides".
- **Breaker trips**, as a per-tug event list for the crew and anyone patched in, for the trip sound.
- **Repairs spent** show on the departure board as a line against nickel-iron and the spares.

## What the client needs

- **Annunciator:** five lights (OPTICS, THERMAL, POWER, HULL, JETS), with master caution and warning tones on changes. Use the visual identity's `caution` (◆ and the word) and `warning` (filled block) tokens.
- **System pages:** trend graphs built from snapshot history. The trend is the game.
- **Clean Optics:** a window-camera view tinted by `deposit`, PURGE (charges left), and INDEX (slides left, greyed with the laser on, 3 s progress). Frost needs no button: run the beam at low power.
- **Heat Budget:** a loop schematic with sink temperature, coolant, flow and rejection, three panel valves, pump A/B and the vent with its feedwater.
- **Breaker Board:** the main breaker and five more, a bus A/B switch, current meters (they flicker before a short), bus voltage (it sags before a bus fault), and a Reroute action that needs its breaker open first.
- **Pressure Hunt:** three zone gauges, two hatches, make-up flow and tank, a six-panel strip per zone to probe, and Kapton and epoxy counts.
- **Jets (stop-gap until Stuck Jet):** six jet temperatures and select switches.
- **Bay board,** while alongside: the job under way with a progress bar, the queue, and held jobs with what they need (a crystal, electronics, tonnes of nickel-iron, or "next wait"). A light when the tug has turned around.
- **Hint:** one line on the system's page ("Look at: radiator panel 3"), with a soft chime when it appears.
- **Patch-in:** a cockpit screen control that shows the other tug's pages, read-only.
- **Stage 1 prompts,** keyed to the lesson under way.

## Tuning values

All marked `(tuning)` in the code. The ones that matter most:

- Pacing: mean gap, grace, deep share and caps per crew; the 150 s opening grace; `WEAR_LIFE` (1 h); `HINT_AFTER` (60 s).
- Script: `STAGE_1_SCRIPT`'s triggers (8 s of beam, 30 s of beam, 60 s out), the splash (half the window, cleared below 15%), the slow leak (2 mm).
- Turnaround: restock 10 s, minor fix 6 s, part swap 15 s; part costs (harness 2 t, panel 8 t, pump 5 t, jet 3 t, plate 1 t, window a crystal, circuit and bus electronics); topped up below 99% of full.
- Optics: fouling comes from the cutter (about 11% of the window per stock nickel-iron block from 40 m), window conductance (10 W/K), purge charges (12), slides (8).
- Thermal: coolant (40 kg), panel leak (0.06 kg/s, starving in about 4 min), pump wear (about 5 min), feedwater (300 kg), bay chill (120 MW on the bend: a full stock sink in about a minute).
- Power: B side 70%, spare harness 60%, four trips burn a circuit, a spike averts if the beam halves.
- Hull: make-up air (6 kg, 0.01 kg/s), 4 Kapton and 2 epoxy patches, 30 s cure.
- Jets: heating 4 K/s at full duty, a stuck jet pushes at 0.5 m/s².

## Decisions (2026-11-19)

1. **Heat is metal's problem** (decided; done). The sink and radiators stay sized on the cut-rate bend (8.5 GJ, 50 MW). With physical cut times, the radiators keep up with ice (17 s) and PGM ore (22 s) at stock, so the hold fills first. A stock tug manages 1.7 nickel-iron blocks (87 s each) per sink, under a hold, then cools in about 2½ minutes. A 1 MW head can't finish one nickel-iron block without the heat upgrades. The test `heat_is_metals_problem_and_a_megawatt_head_needs_heat_upgrades` measures it. The stock fit is public, so the campaign can price its heat upgrade as `Fit::STOCK.scaled(…)` (done here; the campaign's side is its own).
2. **Repairs at the bay** take a short turnaround alongside (about 30–60 s) for restocking and minor fixes. A burnt-out part spends nickel-iron or a finite spare from the campaign. Anything heavier is done during a wait. **Done:** `service` and `overhaul`, with costs explicit in `Stores` and `ServiceReport`. Settling against the ledger waits for wiring.
3. **Telemetry:** each tug sees its own pages. Seeing the other tug's takes a deliberate patch-in. Most talk happens over voice chat outside the game, or an in-game text chat, which is still to be designed. **Deferred to wiring:** a protocol and UI matter, described above.
4. **Solo help:** when a fault stays open about 60 s, the computer suggests where to look. The player still does the fix. **Done:** `hint()`.
5. **Sensors that lie** come later, as a hazard tier (radiation-hit electronics at the Trojans), found by cross-checking two readings. **Deferred.** Gauges tell the truth for now.
6. **Who acts:** anyone aboard. **Done** (it already was).
7. **Power source:** a compact reactor feeds the bus. Power isn't a budget, and the bus stays the home of power faults. **Done** (wording; nothing in the model depended on it).
8. **Stage 1 scripts its faults:** dirty optics, then a tripped breaker, then a slow leak. Random faults start at stage 2. **Done:** `Director::Scripted(STAGE_1_SCRIPT)`, and `inject` is public.
