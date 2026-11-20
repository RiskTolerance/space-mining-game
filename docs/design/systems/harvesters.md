# Harvesters and refinery

First draft, 2026-11-19, reworked the same day for the wait model. Code: `server/src/game/harvesters.rs`, built only with `--features draft-harvesters` and not yet wired into the world. It implements the water line from [core-loop.md](../core-loop.md) §2 (decided: tugs crack ice faces, the Meridian's harvesters process them), on the time gate of §1 (real time, plus the crew's waits), with the refinery and drone upgrades of §6. Numbers come from [time-gate-and-progression.md](../../research/time-gate-and-progression.md), [mothership.md](../../research/mothership.md) and [asteroid-resources.md](../../research/asteroid-resources.md).

## What it models

A departure needs tens of kilotonnes of water, and a tug's hold carries 60 t. So the tugs prepare the ice and the Meridian processes it:

- **Harvest sites.** A tug's cutter cracks an ice face in Crazing mode. The face becomes a site at its position in the field, worth 3.5 kt of broken ice at the minimum 75% loose, up to a third more at 100%, less 5% for each volatile pocket that burst. Drones draw it down. A worked-out site stays on the list as a record.
- **Drones.** Eight drones scoop broken ice into 15 t bags and ferry them to the refinery intake by the bay. A trip is: fly out, load, fly back, wait for room in the bunker if need be, unload. They always work the nearest face, because the shortest trip makes the most water.
- **The refinery.** It melts and filters what the bunker holds into the tanks, at 0.7 kt/day stock. A 150 t bunker sits between the drones and the melters.
- **The tanks.** Water in kt, starting at the arrival reserve. Clean ice the tugs haul goes straight in, and tug propellant and the departure burn draw on them. They are the line's one water record.

The refinery is the real limit while faces are close. Far faces leave the drones short. **Faces are finite,** so the cracked backlog runs dry at some point, and then the line stops while the target keeps rising. That is where the surplus peaks, and the wait screen shows the day.

**Two kinds of time.**

- **Play runs in real time.** `step` takes real seconds at the tick rate. The drones visibly fly at 0.25 m/s, so a 650 m leg takes 43 minutes, and the refinery makes about 8 kg/s. A 40-minute sortie adds at most about 20 t: honest, but negligible next to a 20 kt target.
- **Days pass only in waits.** `advance(days, spread_at)` runs the whole wait in one go, in hour-long pieces, so it plays out like many small steps. `project` runs the same thing on a clone for the wait screen.

**The swarm spreads only during waits.** Every distance in the swarm grows with its spread, so a trip is priced when the drone sets out: distance as laid × spread now ÷ spread when laid ÷ drone speed. After the wait, the world re-lays the rocks and the sites move with them (`relay`), so the ratio is back to 1. A face's yield doesn't change: a spreading swarm moves rocks apart without making them smaller.

**Stage 1 has no water line.** `HarvestConfig::for_stage(1)` turns it off: no sites and no drones, and the tanks start with the 27 kt carried from cislunar space. Tugs still refuel from it, and hauled ice still counts.

## Key numbers

| Value           | Number              | Grounds                                                                                                                                                         |
| --------------- | ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Refinery        | 0.7 kt/day          | 5 MW of melters at about 0.56 MJ/kg to warm ice from 150 K and melt it: about 8 kg/s. Each further 5 MW adds about 0.7                                          |
| Arrival reserve | 3 kt                | The abort reserve, from the time-gate note                                                                                                                      |
| Stage 1 water   | 27 kt               | Its requirement at the close, carried from cislunar space                                                                                                       |
| One face        | 3.5 kt (tuning)     | At 75% loose. A crazed layer about 6.5 m deep over a patch about 35 m wide is about 8,000 m³ of porous ice at 0.6 t/m³, 4.8 kt; the drones take the loose share |
| Crack quality   | ×loose ÷ 0.75       | 4.67 kt at 100% loose. Each burst pocket costs 5% (tuning). Below 75% the face doesn't count                                                                    |
| Drones          | 8 × 15 t (tuning)   | A bag is 30 m³ of loose ice at 0.5 t/m³ (resources note), a quarter of a tug's hold                                                                             |
| Drone speed     | 0.25 m/s (tuning)   | Proximity-operations pace (OSIRIS-REx touched Bennu at 0.1 m/s). A bump harms neither drone nor bag                                                             |
| Load, unload    | 30, 15 min (tuning) | Scooping ice the cutter has already broken, then handing the bag over                                                                                           |
| Bunker          | 150 t               | About 5 h of stock throughput                                                                                                                                   |

What the fleet can bring in at the spread the sites were laid at, in kt/day:

| Face distance | 500 m | 650 m | 1 km | 1.5 km | 2 km |
| ------------- | ----- | ----- | ---- | ------ | ---- |
| Fleet rate    | 1.55  | 1.31  | 0.97 | 0.71   | 0.55 |

The drones break even with the stock refinery at about 1.5 km. Each swarm is about 2.7× wider at its close, so a face 650 m out on day 0 is 1.76 km out by then.

### Worked example: stage 2

Stage 2's water target is 19.6 kt on day 0, rising to 30.7 kt at the 60-day close (burn window draft: R₀ = 19.6 kt, 180-day leg). The swarm grows linearly from 1 to 2.7 over the window. The crew cracks every face on day 0, then waits day by day, and the world re-lays the sites after each wait:

| Faces cracked on day 0 | Ice     | Target met      | Faces run dry   | Peak surplus     | At the close |
| ---------------------- | ------- | --------------- | --------------- | ---------------- | ------------ |
| 6 at 650 m             | 21 kt   | day 30, +0.1 kt | day 29.8        | day 30, +0.1 kt  | −6.7 kt      |
| **9 at 650 m**         | 31.5 kt | day 30          | day 44.8        | day 45, +7.5 kt  | +3.8 kt      |
| 7 at 650 m, 100% loose | 32.7 kt | day 30          | day 46.4        | day 47, +8.2 kt  | +5.0 kt      |
| 9 at 1 km              | 31.5 kt | day 32          | day 51.1        | day 51, +6.0 kt  | +3.8 kt      |
| 12 at 650 m            | 42 kt   | day 30          | after the close | day 60, +13.8 kt | +13.8 kt     |

- **Nine faces 650 m out peak on day 45** with 34.5 kt in the tanks against a 27.0 kt target. The refinery runs flat out until the last face is worked out; the drones would only have fallen behind on day 47. The surplus then falls by 0.2–0.27 kt a day to +3.8 kt at the close. The test `nine_faces_650_m_out_peak_stage_2_near_day_45` runs this row, through `project` and through daily waits.
- **More faces move the peak later.** The stock refinery can make 42 kt in 60 days, so twelve faces carry it to the close, and more only buys margin against distance.
- **A clean crack beats a dirty one.** Seven faces at 100% loose hold more ice than nine at 75%.
- **Distance moves the peak later and lower.** From 1 km the drones fall behind on day 18, when the spread passes 1.5, so the same ice comes in more slowly while the target climbs.
- **Without finite faces there's no peak.** A crew that always has a face waiting 1 km out (12 faces over the stage) is still gaining at the close, at +14.3 kt. The test `with_a_face_always_waiting_the_surplus_grows_to_the_close` runs it.

**Upgrades.** Melters and drones are separate upgrades, and the board's tag says which one limits. From 650 m the stock drones bring 1.31 kt/day, so a second 5 MW alone makes 1.28 kt/day (DRONES). Four more drones alone change nothing (REFINERY). Both together make 1.38 kt/day.

**Accuracy and cost.** A 6-day wait lands within 1% of one-minute real-time steps (3.95 kt against 3.98 kt), and within 1% of 600 short waits in a spreading swarm. A 60-day projection takes about 1.7 ms in a debug build.

## API

- `HarvestConfig { water_line, refinery_rate, drones, drone_capacity, starting_water }`, and `HarvestConfig::for_stage(stage)` for the stock Meridian. The campaign raises `refinery_rate` (melters), `drones` (drone flight) or `drone_capacity` independently, and sets `starting_water`.
- `Harvest::new(config, intake)`. `intake` is the refinery's position in the world, next to the bay. The swarm starts at spread 1. `Harvest` is `Clone`, and cheap to clone.
- `crack_face(FaceCracked { rock, position, loose, burst }) -> Option<SiteId>`. Refused at stage 1, for a position that isn't finite, or below 75% loose. `face_water(loose, burst)` gives a face's ice.
- `deposit(kt)` for hauled clean ice, and `draw(kt) -> kt` for tug propellant and the burn. A draw never takes more than the tanks hold.
- `step(seconds)` during play.
- `advance(days, spread_at)` for a wait. `spread_at(t)` is the swarm's spread `t` days from now, for `t` from 0 to `days` (see the spread convention below).
- `project(&self, days, spread_at) -> HarvestProjection`, which leaves `self` unchanged:
  - `by_day: [ProjectedDay { day, water, limit }]`, the tanks at each whole day from now (day 0 first), and at the end of a part day;
  - `faces: [FaceYield { site, rock, delivered, left }]` for each face with ice still to come in: kt handed to the refinery during the wait, and kt still on the face at the end;
  - `dry`: days from now when the last face is worked out, to the hour. `Some(0.0)` with none open, `None` if they outlast the wait. The tanks fill for one more trip after it;
  - `water()`, the tanks at the end.
- `relay(centre, spread)` after the world re-lays the rocks: every site, and every drone's trip, scales its offset from `centre` to the new absolute `spread`. Relaying to the same spread again does nothing.
- `move_rock(rock, by)` for a rock moved some other way, and `set_intake(position)` if the Meridian moves.
- `recall()` at the burn: everything in hand goes to the tanks, the faces are left behind, and the line stops.
- `water()`, `in_hand()` (ice in bags and the bunker), `sites() -> &[Site]` (every face this stage, with `water`, `remaining` and `delivered`), `drones() -> &[Drone]`, `drone_position(&drone)`, `spread()`, `laid_spread()` and `config()`.
- `board() -> WaterBoard`:
  - `water`; `rate`, the refinery's output over about the last day; `refinery_rate`;
  - `limit`: `Off`, `Refinery`, `Drones` or `Faces` (none left);
  - `faces` (open ones), `backlog` (kt on the faces, in bags and in the bunker) and `backlog_days`, which works each face at its own trip's pace;
  - `drones`, a count per `DronePhase`: `Idle`, `Outbound`, `Loading`, `Inbound`, `Holding` (back with a full bag, waiting for the bunker) and `Unloading`.

## Plugging into `World::step`

- **World field.** `harvest: Harvest`, built in `start_level` from the campaign's `HarvestConfig` and `mothership.dock_centre()`. It replaces `Mission::propellant_issued`.
- **Face events.** The cutter's Crazing reports a cracked face with `loose` (the share loose when it called the face done) and `burst` (pockets burst while crazing). The world forwards each one to `crack_face`. The rocks module decides how many faces a rock can give, from its surface.
- **In play.** `fly_ships`, the cutter (face events to `crack_face`), `unload` (clean ice to `deposit(tonnes / 1000)`), `refuel`, then `harvest.step(dt)`. Skip it while the server is empty.
- **A wait.** When the crew votes to wait `days`, the world calls `harvest.advance(days, |t| swarm_spread(day + t))`, advances the burn window, re-lays the rocks, then calls `harvest.relay(centre, swarm_spread(day + days))`.
- **The wait screen.** `harvest.project(days, |t| swarm_spread(day + t))`. The world sets each day's water against the burn window's target to draw the surplus curve, and marks `dry` as the peak.
- **Propellant.** `refuel` calls `harvest.draw(pumped / 1000.0)` and pumps only what it got. The tanks are the one record, so the burn window's `held` water is just `harvest.water()`.
- **The burn.** Call `recall()`, then read `water()` for the outcome.

**Contracts with the other modules:**

- **Spread convention.** The swarm's spread is its size relative to window open: 1.0 on day 0, about 2.7 at the window's close. `spread_at` takes days from now and returns the absolute spread. `relay` takes the absolute spread too.
- **Every distance grows with the spread, the Meridian's included.** That is what the trip pricing assumes. Either re-lay the rocks about the Meridian, or re-lay them about the swarm's centre, move the Meridian with them, and call `set_intake`. The rocks draft's swarm is centred 1,450 m out, so scaling about that centre with the Meridian held still would bring some rocks closer and make the projection wrong.
- **Face events** carry `rock`, `position`, `loose` (0.75 to 1.0) and `burst`. Sites track their rock's centre, not its spin; the error is under a rock's radius.

## Protocol

Nothing changes until the world wires it in. Then, in `protocol.rs`:

- **`WaterState`** in the snapshot, or inside the burn window's board: `water`, `rate`, `refineryRate`, `limit` (`off | refinery | drones | faces`), `faces`, `backlog`, `backlogDays`, and a drone count per phase. About 100 bytes a tick.
- **`HarvestSite { id, rock, position, water, remaining }`**, the whole list in each snapshot. A stage cracks a dozen or so.
- **`HarvestDrone { phase, site, progress }`**, 8–12 of them, so the client can fly the drones between the intake and the faces.
- **`WaitProjection { days, byDay: [{ day, water, limit }], faces: [{ site, delivered, left }], dry }`**, sent when a player sets a wait length on the board, not every tick. The burn window adds its target series.
- **`Rules.siteWater`** (3.5 kt) and **`Rules.minLoose`** (0.75).
- The face-cracked event stays inside the server. Bump `PROTOCOL_VERSION`.

## Client

- **The board.** The water row gains the rate per day with the limit as a tag (REFINERY, DRONES, or NO FACES in amber), the backlog as "3 faces · 9.1 kt · 13 d", and a drone strip such as "3 out · 2 loading · 3 back". NO FACES is the call to action, so it is the loudest state.
- **The wait screen.** The projected water against the target, with the surplus between them, the limit as colour bands along the curve, and the peak marked where the faces run dry. Under it, each face's kt. Presets: "until the faces are worked out" uses `dry`.
- **Sites.** A marker on each cracked face in `Markers.svelte`, with the share of ice left, so the cutter can see which rocks are already worked.
- **Drones.** Fly them one by one: they move at a real 0.25 m/s, so a small craft with a work light on the line from the intake to its face reads right beside the tugs. During a wait's time-lapse, show clusters of work lights at the active faces instead.

## Tuning values

- `SITE_WATER` (3.5 kt) sets how many faces a stage needs, about 9–12 at stage 2, and so how much tug time the water line takes. `MIN_LOOSE` (0.75) and `BURST_LOSS` (5%) set how much a careful crack pays.
- `DRONE_COUNT` × `DRONE_CAPACITY` is the fleet's lift. `DRONE_SPEED` sets how much distance and spread matter: slower makes position matter more.
- `LOAD_TIME` and `UNLOAD_TIME` are the fixed part of a trip. Shorter makes the line more sensitive to distance.
- `BUNKER_CAPACITY` is the grace period once faces run out: about 5 h. Small on purpose.
- `RATE_WINDOW` (1 day) smooths the board's rate. `REFINERY_RATE` is grounded and shouldn't need tuning.
- `MAX_SUBSTEP` (1 h) trades a wait's accuracy against its cost. `MAX_WAIT` (365 days) only guards against bad input.

## Decisions (2026-11-19)

The user settled this note's open questions, and the time gate changed under it. The code follows them except where marked.

- **Time.** There's no expedition clock. During play the harvest runs at the real rate (negligible: about 8 kg/s), and the drones visibly fly at 0.25 m/s. Days pass only in the crew's waits, which step the harvest forward in one block. The board also projects a wait before the crew commits, so `Harvest` must be cheap to clone and run forward: the wait screen shows water per face and when the backlog runs dry. **Done:** `step(seconds)`, `advance(days, spread_at)` and `project`.

1. **The peak comes from finite faces.** The surplus peaks when the cracked backlog is worked out, because the target keeps rising after that. In a stage 2 model, nine faces 650 m out peak at day 45 (75% of the window) at +7.3 kt. Faster thinning alone never meets the line, and keeping faces always waiting 1 km out grows the surplus to the close. **Done:** the code peaks on day 45 at +7.5 kt, and both cases are tests.
2. **Rocks really move apart,** but only during waits. Each site follows its rock, and positions are re-laid at the new spread after each wait, so distance-scaling inside `step` goes. Each stage's drift is set so the swarm is about 2.7× wider at its close. **Done here:** `step` doesn't scale distance, a wait prices trips by the spread ratio, and `relay` moves the sites. The re-lay itself belongs to the world and the rocks module.
3. **Drones are their own upgrade** (Drone flight, +4). The refinery upgrades add melters only. The board's REFINERY / DRONES tag says which one limits. **Done:** tested with each upgrade alone and both.
4. **Crack quality counts.** A face's ice follows the loose share when the cutter calls it done (75% minimum, about a third more at 100%). `SITE_WATER` becomes the yield at 75%. **Done,** with 5% lost per burst pocket. The cutter must add `loose` and `burst` to its event.
5. **Faces per rock follow its surface,** one per patch about 35 m across: one or two on a small rock, up to six or eight on a big one. A cracked face yields no clean blocks, but the rock's other sides still do. **The rocks module's job:** this one accepts whatever faces it is given.

- **Stage 1** has no drones and no waiting. Its water row shows as already met. **Done** here; not waiting is the burn window's.
- **Hauled clean ice** counts toward the water line. **Done:** `deposit`. **Deferred:** it skips the refinery for now. A full hold is 60 t, about two hours of the stock melters, so queueing it would matter only once tugs haul a lot of ice.

**Also deferred:** drones fly straight lines, through rocks if one is in the way, and sites ignore their rock's spin.
