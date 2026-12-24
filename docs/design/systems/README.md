# System drafts

First drafts, 2026-11-19, of the systems still to come in the build order (§9 of [the core loop](../core-loop.md)).

**Where they live.** Each draft is one module in `server/src/game/`. Rocks and the cutter (2026-11-21), and the burn window, maintenance and the campaign's stops, shop, research and saves (all 2026-12-24), are wired into the world and always built. The campaign's projection, failure choice and ending are built but nothing in the game reaches them yet. The harvesters are behind a Cargo feature: build and test them with `cargo test -p server --features draft-harvesters`. They don't change the world, the protocol or the client yet. Each note below says how its system plugs in.

| System                                                                        | Module           | Note                             | Replaces in `world/`                                    |
| ----------------------------------------------------------------------------- | ---------------- | -------------------------------- | ------------------------------------------------------- |
| Burn window: waits, floors and targets, board, crew votes                     | `burn_window.rs` | [burn-window.md](burn-window.md) | `MissionPhase` Mining → Recall (wired)                  |
| Rocks and blocks: spin, dynamic mass, freed blocks, catching, field generator | `rocks.rs`       | [rocks.md](rocks.md)             | `Asteroid` (wired; `field.rs` stays for now)            |
| Cutter: beam, charge window, scan, Kerf Line, Despin and Catch, Crazing       | `cutter.rs`      | [cutter.md](cutter.md)           | `mine()` (wired; Crazing waits for the water line)      |
| Harvesters and refinery: the water line                                       | `harvesters.rs`  | [harvesters.md](harvesters.md)   | nothing yet (new)                                       |
| Maintenance: tug systems, fault director, four minigames                      | `maintenance.rs` | [maintenance.md](maintenance.md) | nothing (new; wired in `world/upkeep.rs`)               |
| Campaign: stages, ledger, upgrades, failure, saves                            | `campaign.rs`    | [campaign.md](campaign.md)       | `start_level`'s quotas (wired; no projection or ending) |

## Seams

The drafts were written in parallel, so a few things were owned twice or not at all. All are settled now.

1. **One cut-rate bend, heat too** (done). `cutter::CUT_RATE_BEND` (600×) is the only bend, applied only in the cutter, to the cut work, the push, and the waste heat and fouling. Rocks applies the cutter's impulses as given; maintenance accumulates its heat and fouling. Heat is metal's problem: a stock tug manages 1.7 nickel-iron blocks per sink, and ice and ore never fill it at stock.
2. **One owner for each piece of physics** (done).
   - **Rocks** owns block release, motion, spin and the despin aim. The cutter reports the cut (`BlockFreed`: push, sloppiness, instability, shatter) and reads the aim through `BlockView`.
   - **The cutter** works out how much heat and fouling the beam makes; **maintenance** owns what that does.
   - **Harvesters** owns the water in the Meridian's tanks: the drones' harvest, tug refuelling (`draw`) and hauled clean ice (`deposit`).
   - **The campaign's `StagePlan`** owns R(x), floors, targets and the spread. The burn window runs from it.
3. **One stock type** (done). The campaign's `Line`/`Lines`; the burn window's `Stock` is gone. On the wire every line is in tonnes, water included.
4. **The same event types on both sides.** The cutter and rocks keep mirrored copies, and the world maps one onto the other. A test module in rocks.rs checks them field for field and runs a sloppy cut through release, despin, catch and stowing. The cutter's `FaceCracked { rock, at, area, loose, burst }` maps onto the harvesters' input, with `at` as `position`. When wiring, move each event to the module that receives it.

## Contracts for wiring

What the world has to do to join the drafts up:

- **Spread** is the swarm's size relative to window open: 1.0 on window day 0 (the stop's fixed arrival date), growing linearly to 2.7 at the stock window's close. Density is spread⁻³. A late arrival opens with the swarm already wider; a hurried one, never tighter than 0.5.
- **A wait** (`burn_window::Event::Waited { from_day, days }`), with every crewed tug docked, runs `World::skip_time` in `world/window.rs`. Step 3 and the harvesters' part of 5 are still to come:
  1. reel in any uncrewed tugs;
  2. `World::overhaul`: every repair the stores allow, on each tug;
  3. `harvest.advance(days, spread_at)`, in place of the interim `mid_belt::loose_ice`;
  4. `rocks.relay(from, to, fixed)` with the Meridian's position as `fixed`, delivering any `Recovered` blocks to the Meridian;
  5. call `harvest.set_intake` and `harvest.relay`;
  6. resend the field.

  **The Meridian drifts with the debris around it** (decided while reconciling), so every distance grows evenly. The game measures from the Meridian: she and her docked tugs keep their coordinates, and the swarm scales about her instead of its own centre, which comes to the same distances. That is the physically natural state, at rest among its neighbours, and it is what the harvesters' trip pricing assumes. Holding station would let the nearest rocks drift into it about a quarter of the way through a window.

- **The wait preview** comes from `World::wait_brings`, which must promise what `skip_time` does. The harvesters add `harvest.project(days, spread_at)` there (water by day, per face, when the faces run dry). A system's rows on the board go in `World::board_notes`, and its reasons to hold the Meridian in `World::departure_blocks` ([the hooks](burn-window.md#hooks-for-later-systems)).
- **The hold** counts standard tonnes: mass × grade ÷ `Material::typical_grade()`. Hauled clean ice goes to `harvest.deposit` as kt.
- **Starting water** is `HarvestConfig.starting_water = plan.carried.water`. The harvesters' `ARRIVAL_RESERVE` and `STAGE_1_WATER` are test defaults; using them as well would double-count.
- **Loadout to maintenance's `Fit`:** sink = stock × `sink_scale`; radiators = stock × `radiator_scale` × (3 − `radiator_panels_down`) ÷ 3. The harvesters read `refinery_rate` (already reduced while a PGM gap is open) and `extra_drones`.
- **Bay service:** each tick alongside, `World::run_systems` fills a `RepairStock` from the board's nickel-iron and the ledger's spares, calls `service`, and debits `report.spent`.
- **Fine-pointing:** while the cutter fires, cap the tug's station-keeping at `rocks::FINE_POINTING_ACCEL` (0.15 m/s²).
- **Votes** to wait, to leave, to choose a failure option, to start a stage and to abort are all unanimous among the connected players, skipping anyone who hasn't touched the game for two minutes (`PlayerState.idle`). The burn window counts its own two; the world counts the rest.

## Decided 2026-11-19

The user went through every open question. Each note's last section lists its answers; [the core loop](../core-loop.md) carries the design. The big change is the time gate:

- **No compressed clock.** Play runs in real time. Days pass only when the docked crew votes to wait, with a projection of the drones' harvest. Rocks drift apart only during waits. Leave moves to the same docked board, and the T-minus goes.
- **The surplus peaks when the cracked faces run dry,** so faces per ice rock are finite (by surface area). Each swarm drifts at its own speed, so it's about 2.7× wider at its close.
- **A floor and a target on every line** replace the single minimum and debt. A floor missed at the close ends the expedition. Below a target, water takes the long way round (at full physics) or a shield loan, and metal or ore leaves a Meridian system degraded. A mission projection lets the crew abort early. Upgrades are the forgiveness.
- **One shield loan takes at most 10 kt,** so water's floor (R₀ less one loan) bites at every stop: 9.6 kt at the mid belt up to 30.5 kt at the Trojans.
- **Voyage:** fixed arrival dates, about 6.6 years.
- **Cutting:** the 600× is renamed the cut-rate bend (done in code). Cut energies follow the physics (done in code): ice 17 s, PGM ore 22 s and nickel-iron 87 s for a stock block. Heat is metal's problem, and the sink stays as sized.

**Code status:** all six drafts are reworked to these decisions; each note's Decisions section marks what's done. Rocks and the cutter (2026-11-21), the burn window and maintenance (2026-12-24) are wired into the world, the protocol and the client; see their notes' "In the game" sections. The campaign's shop, research and saves (2026-12-24) are wired too ([campaign.md](campaign.md#in-the-game)). Until the harvesters are connected, the mid belt plays on [interim numbers](burn-window.md#interim-numbers-for-the-mid-belt). The harvesters and the campaign's projection, failure choice and ending aren't wired yet.

**Results worth knowing:**

- **The stage 2 peak lands as modelled:** nine faces 650 m out at 75% loose peak at day 45 at +7.5 kt, with the faces running dry at day 44.75.
- **Faces per ice rock** run 1–7 over seeds 0–4, 128–159 per field.
- **The auto-crazer** works at 62% of a skilled cutter's pace.
- **Crazing a face fully loose** costs only about 15 s more than stopping at 75%.
- **Progression has two tiers** (decided 2026-11-19): 6 research projects that cost days, and a shop of 17 upgrades that cost resources. Research advances on every in-world day, and a day waited at a stop counts double, so waiting can buy research. The calendar gives about 1,025 days before the Trojans' shop, and waiting to every close adds at most 260, against 1,800 for all six, so research never all fits. Queued in briefing order, 4 are known by the Trojans' shop without waits, and 5 when waiting most of each window. A crew on the research curve affords 11 of the 17 (65%). Starting spares are 3 / 6 / 1.

**Open for the user:**

- **Hurrying is short now.** A swarm that ends 2.7× wider is only about 35 days old at stage 2's window open, and capping at half that spread allows about 18 days early, against the old 60.

**New, not yet designed:** in-game text chat (the user expects most talk over external voice chat), and the mission-projection screen. Its data exists in the campaign.

## Wiring order

Follows the build order. Each step is one change to the `world/` modules and the protocol, so it also needs the matching client work (bump `PROTOCOL_VERSION`).

1. **Burn window with the campaign's stage plan** (done 2026-12-24). It replaces the mission phases, with the board, the wait screen, floors and targets, and votes to wait and to leave. It replaces the quota panel.
2. **Rocks** (done 2026-11-21). Spin and blocks as entities, and positions re-laid after each wait.
3. **Cutter** (done 2026-11-21, but Crazing waits for the harvesters). Replaces `mine()`; the hold fills only from caught blocks, counted as mass × grade.
4. **Harvesters.** Needs the cutter's Crazing (with the loose share) and the burn window's waits.
5. **Maintenance** (done 2026-12-24). The cutter's hazard events feed the tugs' systems, and the four minigames are Svelte panels that the cab's screens can open.
6. **Campaign shop and saves** (done 2026-12-24), between stops. The projection, the failure choice and the ending wait for the stages after the mid belt.
