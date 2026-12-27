# Harvesters and refinery

The Meridian's water line: the ice faces the tugs crack, the drones that fetch the ice, the refinery and the tanks. First draft 2026-11-19, reworked the same day for the wait model, in the game since 2026-12-24 ([In the game](#in-the-game)). The rules are in `server/src/game/harvesters.rs` and the world's side is in `server/src/game/world/harvest.rs`. The module implements the water line from [core-loop.md](../core-loop.md) §2 (decided: tugs crack ice faces, the Meridian's harvesters process them), on the time gate of §1 (real time, plus the crew's waits), with the refinery and drone upgrades of §6. Numbers come from [time-gate-and-progression.md](../../research/time-gate-and-progression.md), [mothership.md](../../research/mothership.md) and [asteroid-resources.md](../../research/asteroid-resources.md).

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

**Stage 1 has no water line.** `HarvestConfig::for_plan` turns the line off there: no sites and no drones, and the tanks start with the 27 kt carried from cislunar space. Tugs still refuel from it, and hauled ice still counts.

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

## In the game

**A stop, from the first face to the burn.** The Meridian arrives with 3 kt of water, a floor of 9.6 kt and a target of 19.6 kt that rises every day.

1. A tug holds station 35–90 m off an ice rock, on a side the rock is slow to turn away. The cutter scans the face (**V**) and picks crazing with **4**. In a tug with one player, the auto-cutter crazes the face the pilot scanned.
2. The beam works a grid of 8 × 8 cells. Heating every other cell cracks the ice between hot and cold, so a checkerboard loosens the whole face. From 75% loose the cutter can call the face done with **4** again. Crazing on is worth up to a third more ice, and overheating a gas pocket costs 5%.
3. The cracked face goes to the drones. The eight of them leave their cells under the Meridian's keel, fly out at 0.25 m/s, scoop 15 t each, fly home, and hand the bag over on one of the two saddles by the ice gantry. A face 650 m out is 43 minutes away at that pace, so the first bag lands about two hours after the first face cracks: longer than a whole stop. Before the first wait a crew sees the drones leave, fly and perhaps scoop. A wait ends with the drones wherever their trips have got to, so after one the crew sees them load, fly home and unload too.
4. The crew docks and waits. The departure board gives, for every length of wait, the water aboard at the end of it, each face's share and the day the last face runs dry.

**Who owns a face.** A face counts as taken while a tug crazes it: another tug can't craze within 25 m of it, nor craze a rock's last free face. A face that's already cracked can't be cracked again and gives no clean blocks. `World::craze_check_at` decides, and the Main screens say which of these applies (`CrazeCheck`). A kerf that a tug has under way on a face pauses for good once the other tug cracks that face, and the cutter reads why (`Blocked::FaceCracked`).

**In real time and in waits.** `World::work_harvest` steps the drones every tick, while anyone is connected. A wait runs `Harvest::advance` inside `World::skip_time`. The board reads `Harvest::project`, which runs the same code on a copy, so what the board promises is what the wait brings, to the bit. `every_wait_on_the_board_brings_what_it_promised` checks that for every wait on the board, over several belts. A wait to the close is followed by the burn, so the board adds what the drones and the bunker still hold on that day (`ProjectedDay::in_hand`).

**The tanks** are the one record of the Meridian's water. Tugs refuel from them, hauled clean ice goes into them (`deposit`), and the burn window reads them. At the burn, `recall` counts what is in the bags and the bunker, leaves the faces behind, and puts every drone in its cell.

**Dirt and heat.** Crazing sends the same waste heat, fouling and ejecta to the tug's systems as cutting does. Ice in a cell that hasn't reached the vapour window gives off nothing, so a crazed face frosts the laser's window about two thirds as fast as cutting ice for the same time.

**A weak beam** still finishes: the auto-crazer stays on each cell for longer, by the square of the lost power. A face takes 92 s at full power, 149 s at 70% and 308 s at 45%.

### What the crew sees

- **Drones** (`render/drones.ts`, `game/drone-path.ts`): the [Clamshell](../clamshell.md) at two levels of detail, with the bucket, the bag, the work lamps and the nozzles moving by phase. The client works out where each drone is from its phase, its face, its saddle and how long it has left, so no positions cross the wire. The drones are only drawn: a tug flies through one.
- **Loose ice** (`render/loose-ice.ts`): rubble lies on the cells that came loose, each lump on the rock's surface as drawn, and shrinks as the drones take it.
- **The drones' and the ice's cost.** At the default graphics settings, eight drones and a cracked face add at most about 0.25 ms of graphics time and 0.16 ms of script a frame (measured on 2026-12-24 at 1080p with the whole fleet in view, on a machine doing other work). The budget is 0.3 ms and 0.2 ms. Two things keep the script's share down: paint, lenses, seams and rails cast no shadows of their own, and the meshes that move together share one set of instance places.
- **The crazing grid** (`render/craze-grid.ts`) lies on the rock while a tug crazes the face, with the cell under the beam and the pockets marked.
- **Marks** stand on each cracked face with the face's number and what's left on it, and near the middle of the view also how loose the face is and which drones work there.
- **The cab's screens** have a page for crazing: the 8 × 8 cells with their heat and pockets, how loose the face is, the water it gives and its bursts. The cutter's Right screen lists the faces with the most ice and says what the drones are doing, and both Main screens give the loose ice in the berth. [cockpit-ui.md](../cockpit-ui.md#what-the-cab-shows) says when each shows. The departure board lists every face.
- **Sounds** ([sound.md](../sound.md)): ice snaps under the tug's own beam, a whole face lets go, and a docked crew feels a drone land on the intake.

**`HudState.harvest`** (`HarvestView`, from `game/harvest.ts`) is the one record that every panel, marker and cab screen reads: each face's number, rock, loose share and cells, ice left, distance, drones and dry day; and each drone's phase, face, load and progress.

### Protocol

- `ServerMsg::Harvest(HarvestState)` goes out when a face or a drone's phase changes: `tick`, `limit`, `refineryRate`, `sites` and `drones`. Times left in a phase are as of `tick`. The message is 1.3 kB with one face and eight drones.
- `CutterJob::Craze { rock }` starts crazing the scanned face and `CutterJob::Finish` calls the face done. `ClientMsg::Cutter.cell` is the cell a hand on the beam aims at.
- `CutterState.craze` (`CrazeState`) is the face as the cutter sees it, and `CutterState.crazeCheck` says whether the scanned face can be crazed.
- `Outlook.harvest` says in how many days each face runs dry, and `WaitPreview.faces` what each face gives for that wait.
- `MiningEvent::FaceCracked` sets off the burst of ice and the sound. `Rules` carries `minLoose`, `droneCells` and `droneSaddles`.

### Hooks for upgrades

`HarvestConfig::for_plan(&StagePlan, scale)` reads two fields of the campaign's `Loadout`:

- `refinery_rate`, kt of water a day (0.7 stock);
- `extra_drones`, added to the stock eight. The Meridian has 12 cells, so four more drones fit. The Clamshell model has the numbers H01 to H08 only.

The plan's `carried.water` is what the tanks start with. `Loadout::cutter_power_kw` and the other cutter heads change crazing only through the cutter. More refinery without more drones pays only for faces nearer than about 1.5 km, and more drones without more refinery pays only for faces further out.

### API

- `Harvest::new(config, intake)`, `crack_face(FaceCracked) -> Option<SiteId>`, `deposit(kt)`, `draw(kt)`, `step(seconds)`, `advance(days, spread_at)`, `project(days, spread_at) -> HarvestProjection` and `recall()`.
- `relay(spread, place)` after the world has moved the rocks: `place(&site)` gives each face's new position.
- `water()`, `in_hand()`, `sites()`, `drones()`, `board() -> WaterBoard`, `revision()` (goes up when a face or a drone's phase changes) and `distance(&site)`.

**Spread convention.** The swarm's spread is its size relative to window open: 1.0 on day 0, 2.7 at the window's close. `spread_at` takes days from now and returns the absolute spread, and `relay` takes the absolute spread too. The rocks are re-laid about the Meridian, so every face's distance grows with the spread, which is what the trip pricing assumes.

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

**Also deferred:** a trip is priced as a straight line from the intake to the face's place when cracked. The drawn drone flies round the Meridian's hull and follows the face as the rock turns, and may pass through a rock in between.
