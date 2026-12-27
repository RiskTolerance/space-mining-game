# Campaign

First draft, 2026-11-19, reworked the same day to the [decisions](#decisions-2026-11-19) below. Code: `server/src/game/campaign.rs`. The stage plan, the settling of a departure, the shop, research and saves are in the game since 2026-12-24 ([In the game](#in-the-game)); the projection, the failure choice and the ending aren't yet. Play starts at stage 2 (`Campaign::starting_at`) and stays there (`Campaign::visit`), on the [interim numbers](burn-window.md#interim-numbers-for-the-mid-belt). The campaign implements [core-loop.md](../core-loop.md) §6 (progression), §7 (failure), §8 (campaign shape) and "Destination: Titan". Numbers come from [time-gate-and-progression.md](../../research/time-gate-and-progression.md), [mothership.md](../../research/mothership.md) and [asteroid-resources.md](../../research/asteroid-resources.md). The [burn window](burn-window.md) runs each stop from the plan this module builds.

## In the game

The campaign runs the voyage from one stop to the next since 2026-12-24. `server/src/game/world/shop.rs` takes the crew's requests, `world/outfit.rs` fits the tugs, `mid_belt.rs` holds what the shop offers and the prices, and `saves.rs` keeps the file. Where this section differs from the rules below, the game plays by this section.

### The shop between stops

- **From the burn to the shop.** The Meridian burns, the summary stands for 25 s, and the shop opens over the view. A panel the player has open, such as the settings, stays in front of the shop until that panel closes. The tugs stay docked, no days pass and nothing breaks. The bay repairs both tugs first, so all the stock on the shop's screen is free to spend. Repairs the stores can't cover stay on hold: the shop lists them, says when a laser won't fire, and asks for a second press on the vote to start.
- **Starting the next stop** takes a vote of everyone connected, by the departure board's rules: a vote passes without an idle player only after a 10 s count, nothing passes while the whole crew is idle, and votes wait 10 s after a dropout. A solo player starts alone.
- **Buying** needs no vote. Any player can buy once the shop is open, a second press confirms the purchase, the shop's table names the buyer, and a line tells the rest of the crew.
- **An upgrade** goes onto both tugs at once in the shop. No upgrade changes a tug during a stop.
- **The next stop** is always the mid belt again, until the outer belt is built.
- **During a stop** the shop sells no upgrades. **U** still opens the screen for the research queue, the spares and the vote for a new expedition.

### What the shop offers

Eleven upgrades and five projects do something a crew can notice today. The others are left out:

| Left out                              | Why the upgrade or project is left out                                                               |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| 3 µm head, and Glass and fibre for it | The 2 µm head already keeps all of a cut ice block, so the 3 µm head would add nothing               |
| Drive thrust                          | A longer window gains nothing yet: the best wait at the mid belt is 35 to 44 of its 60 days          |
| Thicker jacket                        | The jacket makes room for a fourth shield loan, and the radiation the jacket stops isn't in the game |
| Sealed volatile hold, Volatiles still | Carbon and nitrogen rocks come from stage 3                                                          |
| Cab shielding                         | No system in the game deals out radiation yet                                                        |

The lidar's floodlights are named on the upgrade but stay off in the mid belt's sunlight.

### Prices at the interim mid belt

The [shop table](#shop) prices upgrades for the stage table's targets, 900 t of nickel-iron and 240 t of platinum ore. The crew plays on interim targets of 75 t and 70 t, so `mid_belt::price` charges the same share of those. Water is the stage table's own amount, so the shop charges water as the table has it:

> metal = table price × (75 ÷ 900) × 1.5 × `QUOTA_SCALE`
>
> ore = table price × (70 ÷ 240) × 1.0 × `QUOTA_SCALE`
>
> water = table price × `QUOTA_SCALE`

| For both tugs           | Water, kt | Nickel-iron, t | Platinum ore, t | Spares        | Research           |
| ----------------------- | --------- | -------------- | --------------- | ------------- | ------------------ |
| Cutter 400 kW           | —         | 20             | 10              | 1 electronics | Machining          |
| Cutter 1 MW             | —         | 30             | 20              | 2 electronics | Carbonyl chemistry |
| 2 µm head               | —         | 6.3            | 13              | 1 crystal     | Machining          |
| Optics package          | —         | 5              | 10              | —             | —                  |
| Heat sink and radiators | —         | 23             | 4.4             | —             | Machining          |
| Catch cone and net      | —         | 11             | —               | —             | —                  |
| Lidar and floodlights   | —         | 5              | 5.8             | 1 electronics | —                  |
| Tug tankage and engine  | —         | 13             | 5.8             | —             | Machining          |
| Drone flight            | 2         | 18             | —               | 1 electronics | Machining          |
| Refinery +5 MW          | 3         | 29             | —               | —             | Machining          |
| Refinery +10 MW         | 6         | 35             | —               | —             | Carbonyl chemistry |

**Changing a price.** Every upgrade's and spare's price is one row in `PRICES` and `SPARE_PRICES` in `campaign.rs`. `METAL_PRICE_SCALE` and `ORE_PRICE_SCALE` in `mid_belt.rs` move all the prices at once. Ore has the lower scale because a crew that leaves on its targets has little ore over.

**What crews can pay.** `a_crew_affords_about_an_upgrade_a_stop` in `world/pacing.rs` lets scripted crews mine 32 belts for three stops each. A crew leaves on its targets or brings a third more metal and ore and two more ice faces, then buys the cheapest upgrades first:

| Crew                      | Upgrades a stop, on average | At stops 1, 2 and 3 | Banked at stop 1: water, metal, ore |
| ------------------------- | --------------------------- | ------------------- | ----------------------------------- |
| 1 player, on the targets  | 1.0                         | 1.4, 0.9, 0.6       | 2.0 kt, 17 t, 13 t                  |
| 2 players, on the targets | 1.4                         | 1.7, 1.3, 1.2       | 2.9 kt, 21 t, 16 t                  |
| 1 player, a third more    | 2.5                         | 4.1, 1.9, 1.4       | 7.0 kt, 40 t, 34 t                  |
| 2 players, a third more   | 2.9                         | 4.4, 2.5, 1.6       | 7.3 kt, 50 t, 39 t                  |

The test fails when a new target or price takes a crew on its targets out of 0.9 to 1.6 upgrades a stop, or a crew that brings a third more out of 1.6 to 3. The test plays hours of mining, so it runs only on request:

```
cargo test --release -p server a_crew_affords -- --ignored --nocapture
```

### Spares and the last resort

Fitting a crystal or an electronics spare is the only cure for some faults, and rock holds neither. The Meridian's workshop strips more out of her own equipment:

- **In the shop** the workshop gives up 2 crystals and 4 electronics over the whole voyage (`SALVAGE`), at 14 t of nickel-iron and 16 t of ore for a crystal, and 9.4 t and 10 t for electronics: about the price of a large upgrade.
- **The last resort:** whenever the stores hold none of a spare, the workshop gives up one more, in the shop or at a stop from a docked tug. A cutter that needs a part can always have one, so no tug's cutting ends for good.
- **What the crew can't pay is owed.** At a stop the price goes on that stop's targets, never on the floors, so a spare never strands the Meridian. In the shop whatever the stock can't cover becomes a gap at the next stop. A nickel-iron gap leaves one of each tug's three radiator panels unrepaired from that moment, and an ore gap slows the refinery to 75%. The button names both losses before the second press, and the next stop's briefing lists them until a stop pays the debt.

### Research in the game

Anyone can queue, reorder or remove a project, in the shop or at a stop. The queue shows which projects the leg ahead finishes. The departure board's wait preview and leave column name the projects each choice would finish, the summary names what the leg finished, and an empty queue shows a caution while any project is left to learn.

At a repeated mid belt the lab gets 180 days between two shops, and one more for each day waited. All five projects take 1,440 days, about eight stops without waits.

### Saves

- **The file** is `saves/campaign.json`, or the path in `CAMPAIGN_SAVE`. Git ignores the default folder.
- **Writing.** The game loop hands a copy over after each change to the campaign, and a thread of its own writes a temporary file and renames it over the last save. A server that stops half way leaves the last whole save. A save that can't be written is kept and tried again every 5 s, and once more as the server stops.
- **One server to an expedition.** The server locks `campaign.json.lock`, beside the save, until its last write is done. A second server on the same save waits 5 s for the first to stop, then refuses to start and names the file and `CAMPAIGN_SAVE`. The lock file stays in the folder and means nothing by itself.
- **A restart in the shop** returns to the shop.
- **A restart at a stop** starts that stop again, on the same belt and the plan the stop began with. The days waited, their research and the spares used at the stop are given back. The cargo delivered at the stop is lost. Every ice face is whole again, every drone lies in its cell, and the tanks hold the water the Meridian arrived with, so the crew cracks its faces again. Each player who was aboard is told once that the server restarted and that both tugs are docked again.
- **A restart during the burn or the summary** goes straight to the shop.
- **Loose ice faces and drones on their way** are never in the save. At the burn the drones finish their trips and the refinery melts what they bring, so every bag and the whole bunker count for the leg, and the surplus goes into the stock. The ice still on the faces is left behind. A restart in the shop therefore has no face or bag to lose.
- **A file that can't be read**, or one from another save version (now 4), is renamed to `campaign.unreadable-<time>.json` with a line in the log, and a new expedition starts. If the file can't be renamed either, the server runs without saving rather than write over the file.
- **`QUOTA_SCALE`** is saved with the expedition. A new value takes effect at the next new expedition, whether the crew voted for it or the last one ended below a floor.
- **The crew's seats** are in the save too: where each of the last 16 players sat, beside the token of that player's page. A save without them still loads.
- **Not saved:** the tugs' unrepaired faults and where the tugs were. After a restart the belt's seed draws new faults, so each stop brings its own.

An empty server never resets the campaign. The world runs on for a minute, so a tug left out can brake and a departure can reach the shop, and then stands still until someone joins.

**A new expedition** replaces the saved one after a unanimous vote, in the shop or at a stop with every crewed tug docked. The screen warns that every upgrade, all research and the whole stock go. An expedition that ends below a floor also starts over.

### Coming back to a seat

A player who reloads the page, loses the connection or lives through a restart of the server gets their own seat and crew number back while both are free (`world/returning.rs`).

- **A token** stands for the player. Every page draws one at random and sends it in its first message (`Hello`). The browser tab keeps the token of the page that last had a seat (`client/src/net/seat-pass.ts`), so a reloaded page sends the old token beside its own. The server never sends a token to another player and never writes one to the log.
- **A copied tab** has the first tab's token. While somebody plays with that token, the server takes the copy's player for a new one. A reload within about 15 s of a network that died without a word looks the same to the server, so that player also gets whichever seat is free.
- **A seat that somebody has taken since** stays theirs. The returning player gets another free seat, and a line says who has the old seat and where they sit now. No seat is ever kept empty for somebody who might come back.
- **Leaving the page** closes the connection at once, so the seat is free and no vote waits for the 15 s of `IDLE_TIMEOUT`. A page that the browser brings back from its back/forward cache connects again.

### The mission projection isn't shown

`project()` assumes that the voyage goes on to stages 3, 4 and 5 on the stage table's amounts. At a repeated mid belt on interim amounts every verdict would be untrue, so the shop shows the next stop's lines and leaves the verdict out. The choice between a loan and the long way round, hurrying, the final leg, aborting and the epilogue aren't in the game either.

### The shop's messages

- `Catalogue`, once, as a client joins: each upgrade and project offered, with its name, summary, trade-off, prerequisites and days.
- `Campaign`, on joining and after each change: the stop's number, `stock` (empty at a stop, when the stock is on the board), `spares`, each upgrade's `price`, `effects`, `boughtBy` and `blocked` reasons, the `spareOffers` (each with its price, what would be owed, and the radiator panels and the share of the refinery's rate which that debt costs), the research and its `queue`, the tugs' `fit`, and in the shop the `briefing` for the next stop.
- `effects` are rows of one number before and after ("Beam power, 150 → 400 kW"), worked out from the values the tug flies on (`outfit::effects`), so no card can promise something else.
- `MissionState.votes` carries the votes to start and for a new expedition, and `phase` gains `shop`.
- The client sends `BuyUpgrade`, `BuySpare`, `QueueResearch`, `MoveResearch`, `UnqueueResearch`, `VoteStart` and `VoteNewExpedition`.

### The shop's screen

`client/src/ui/shop/ShopPanel.svelte` puts `ShopView.svelte` over the view, and the wording and arithmetic are in `client/src/game/shop.ts`. The upgrades are one table, with what the Meridian has in its first row and the prices under it; amounts the crew can't cover are yellow. The panel below says what the chosen upgrade or project makes better and worse, its price, and each reason it can't be bought. Beside the table stand the research queue, the spares, the next stop and the vote. **↑ ↓** choose, **E** buys or queues, **G** votes to start, and **U** closes and opens the screen. **U** on the departure board opens the screen too, and closing the screen returns to the board. The vote for a new expedition opens in the same place as an upgrade's description. Everything fits 1280 × 720 without scrolling, even when both tugs wait for repairs and the crew owes metal and ore.

## What it models

Everything around the stops. The burn window runs a stop (the waits, the votes, the board). The campaign owns:

- **The stage table and the stage plan:** five belt stops, the optional rings, the leg after each, and for each stop the plan it starts from: every line's floor and target on any day, the swarm's drift, the jacket's loan headroom and whether the crew can wait.
- **The voyage clock:** fixed arrival dates, about 6.6 years. Days at a stop come off the next leg; only the long way round adds days.
- **The ledger:** banked stock on every line, open gaps, the finite spares, spare tug hulls, the shield loan, the voyage day and a record per stop.
- **Research:** 6 projects that cost in-world days, worked one at a time from a queue the crew sets.
- **The upgrade shop:** 17 upgrades that cost banked stock and spares. Research and upgrade effects are data, read by other systems through one `Loadout`.
- **Leaving below a target:** the long way round, a shield loan, or a gap that degrades a system. A floor missed ends the expedition.
- **The mission projection:** the stops ahead, with a verdict, so the crew can see a run it can't recover and abort.
- **Saves** as JSON strings, and **the epilogue**, where the final ledger becomes the colony's starting kit.

**Units:** water in kt; nickel-iron and PGM ore in standard tonnes (hauled mass × grade ÷ the material's typical grade, so the targets keep their old numbers at a typical grade; the world converts); carbon and nitrogen in hauled feedstock tonnes; clean ice the tugs haul counts toward water (t → kt); days.

## Key numbers

| Stage                      | AU   | Light | Targets Fe-Ni / PGM / C / N (t) | R₀ (kt)                                          | Window | Next leg | Arrives (voyage day) | Waits |
| -------------------------- | ---- | ----- | ------------------------------- | ------------------------------------------------ | ------ | -------- | -------------------- | ----- |
| 1 Inner belt               | 2.3  | 19%   | 700 / 160 / — / —               | 19.3, with 27 kt already aboard                  | 45 d   | 180 d    | 300                  | no    |
| 2 Mid belt                 | 2.7  | 14%   | 900 / 240 / — / —               | 19.6                                             | 60 d   | 180 d    | 480                  | yes   |
| 3 Outer belt               | 3.1  | 10%   | 1,000 / 240 / 300 / —           | 26.4                                             | 90 d   | 300 d    | 660                  | yes   |
| 4 Hildas                   | 4.0  | 6%    | 1,100 / 300 / 300 / 200         | 29.4                                             | 110 d  | 365 d    | 960                  | yes   |
| 5 Trojans                  | 5.2  | 3.7%  | 1,200 / 300 / 400 / 300         | 40.5; 15 spending the shield; 52.3 via the rings | 120 d  | 1,096 d  | 1,325                | yes   |
| 6 Saturn's rings, optional | 9.55 | 1.1%  | water only                      | 23.5 (9 km/s climb to Titan)                     | 60 d   | 120 d    | 2,421                | yes   |

Titan is reached on day 2,421 (6.63 years), or 2,541 via the rings, plus any long way round. Floors are 0.6 of each target; water's floor is max(0, R₀ − what one loan can lend), as the burn window note explains: 9.6, 16.4, 19.4 and 30.5 kt on time at stages 2–5. Each stage also carries its content, the problem the briefing names, and the research and upgrades that answer it (`Answer`).

### Research

Know-how, not hardware: each costs days only, no stock or spares.

| Project            | Effect (`Loadout`)                      | Trade-off                                  | Days | Needs              |
| ------------------ | --------------------------------------- | ------------------------------------------ | ---- | ------------------ |
| Machining          | fabrication tier 1                      | nothing by itself                          | 90   | —                  |
| Carbonyl chemistry | tier 2                                  | nothing by itself                          | 300  | Machining          |
| Glass and fibre    | tier 3                                  | nothing by itself                          | 360  | Carbonyl chemistry |
| Pulsed mode        | `pulsed`: window 1.5× wider             | metal blocks pushed 2×, harder to catch    | 150  | —                  |
| Adaptive focus     | `adaptive_focus` (the existing mirror)  | spatter and dust throw it off for a moment | 150  | —                  |
| Drive tuning       | water per leg ×0.83 (vₑ 100 → 120 km/s) | windows ×0.9 (less thrust)                 | 750  | —                  |

The six take 1,800 days. On the calendar the crew has **1,025 days** before the stage 5 shop: the time between the inner belt's arrival date (day 300) and the Trojans' (day 1,325), since days at a stop come off the next leg. Each day waited at a stop is worth two research days (`STOP_RESEARCH_RATE`), so waiting adds up to 260 more: 1,285 for a crew that waits to every close at stages 2–4. Research never all fits before the last shop. By shop: 0 days at stage 1, 180 at stage 2, 360 at stage 3, 660 at stage 4, 1,025 at stage 5 and 2,121 at the rings. The long way round adds its days late; hurrying takes back its days early.

A crew queueing in the briefings' order (machining, carbonyl chemistry, adaptive focus, pulsed mode, glass and fibre, drive tuning) and never waiting knows **0, 1, 1, 3 and 4** projects at the stage 1–5 shops. Waiting 80% of each window, as a crew chasing the water peak does, makes it **0, 1, 2, 4 and 5**. Even waiting to every close leaves drive tuning out. Carbonyl chemistry misses the stage 3 shop by 30 days and pulsed mode the stage 4 shop by 30; glass and fibre is 25 days short at the Trojans', and drive tuning finishes on the way to Saturn. Drive tuning straight after machining is in for the Trojans' water line (40.5 → 33.6 kt), with room for one 150-day project, but carbonyl chemistry then slips past stage 5, and with it the sealed hold, cab shielding, the second refinery and the 1 MW cutter.

### Shop

| Upgrade                 | Effect (`Loadout`)                                     | Trade-off                                  | Cost                                 | Needs             | Research           |
| ----------------------- | ------------------------------------------------------ | ------------------------------------------ | ------------------------------------ | ----------------- | ------------------ |
| Cutter 400 kW           | cutter 150 → 400 kW, waste heat per tonne ×0.75        | 2× the heat per second; +1.5 t             | 160 Fe-Ni, 35 PGM, 1 electronics     | —                 | Machining          |
| Cutter 1 MW             | → 1,000 kW, waste heat per tonne back to stock         | can't finish a metal block on a stock sink | 240 Fe-Ni, 70 PGM, 2 electronics     | 400 kW, heat sink | Carbonyl chemistry |
| 2 µm head               | `head_2um`                                             | metal absorbs it poorly                    | 50 Fe-Ni, 45 PGM, 1 crystal          | —                 | Machining          |
| 3 µm head               | `head_3um`                                             | useless on metal                           | 60 Fe-Ni, 60 PGM, 2 crystals         | 2 µm head         | Glass and fibre    |
| Optics package          | fouling ×0.4                                           | beam duty ×0.9                             | 40 Fe-Ni, 35 PGM                     | —                 | —                  |
| Heat sink and radiators | sink ×3, radiators ×3 (of maintenance's stock `Fit`)   | +6 t; wings take debris hits               | 180 Fe-Ni, 15 PGM                    | —                 | Machining          |
| Catch cone and net      | catch 0.5 → 1 m/s                                      | +2 t                                       | 90 Fe-Ni                             | —                 | —                  |
| Sealed volatile hold    | `sealed_hold`                                          | hold ×0.9                                  | 70 Fe-Ni, 30 C                       | Volatiles still   | Carbonyl chemistry |
| Floodlights and lidar   | 40 kW lamps; scan 200 → 600 m                          | lamps draw from the cutter                 | 40 Fe-Ni, 20 PGM, 1 electronics      | —                 | —                  |
| Cab shielding           | radiation ×0.5 (dose and electronics faults)           | +4 t                                       | 60 Fe-Ni, 40 C                       | Volatiles still   | Carbonyl chemistry |
| Tug tankage and engine  | propellant 18 → 26 t, exhaust 4.4 → 4.6 km/s           | +1.5 t hull; a fuelled tug a fifth heavier | 100 Fe-Ni, 20 PGM                    | —                 | Machining          |
| Volatiles still         | `volatiles_still`: carbon becomes spendable            | refinery −0.1 kt/day                       | 150 Fe-Ni, 35 PGM                    | —                 | Machining          |
| Refinery +5 MW          | +0.7 kt/day (melters only)                             | PGM targets +25%                           | 230 Fe-Ni, 3 kt water                | —                 | Machining          |
| Refinery +10 MW         | +0.7 kt/day                                            | PGM targets +25% more                      | 280 Fe-Ni, 6 kt water                | +5 MW             | Carbonyl chemistry |
| Drone flight            | +4 drones                                              | only pays while the melters have room      | 140 Fe-Ni, 2 kt water, 1 electronics | —                 | Machining          |
| Drive thrust            | windows ×1.25                                          | water per leg ×1.03                        | 240 Fe-Ni, 3 kt water, 1 supercond.  | —                 | Machining          |
| Thicker jacket          | jacket +10 kt (room for another loan before the floor) | water per leg ×1.04                        | 10 kt water                          | —                 | —                  |

The two that spend carbon need the volatiles still, as they did by way of the old carbonyl works. The three water-line upgrades cost water in place of ore since 2026-12-26, so that a crew's spare water buys something. The whole shop costs 2,130 t Fe-Ni, 335 t PGM ore, 70 t carbon and 24 kt water, plus 3 / 5 / 1 of the 3 / 6 / 1 spares; maintenance draws crystals and electronics from the same stock, and nothing else uses a superconductor. A test crew on the research curve (50% over the targets at stage 1, 35% at 2, then 30%, leaving at 80% of each window), queueing research in the briefings' order and buying in briefing order, affords **11 of 17 (65%)** before stage 5. Nickel-iron is the binding line: the crew ends with 45 t left against 161 t of PGM ore, 150 t of carbon and 5 kt of water, 15 t short of the twelfth, cab shielding.

**The heat upgrade on maintenance's fit.** The stock fit is 8.5 GJ of sink and 50 MW of radiators on the cut-rate bend. Tripled, the radiators (150 MW) outrun a stock beam's 108 MW of waste heat, so a stock cutter keeps up with nickel-iron; a 1 MW head nets about 7.4 GJ per block, so a tripled sink holds about three.

**Other numbers:** jacket 180 kt, floor 150 kt, so 30 kt of headroom, but a single loan takes at most 10 kt (`MAX_LOAN_KT`); 2 spare tugs at 60 t Fe-Ni each; the long way round arrives `slip × (1 + slip ÷ 2·leg)` days late on the day-0 water (70 for 60 days of slip on a 180-day leg); 240 t of PGM ore refines to about 12 kg.

## Rules

- **Flow:** `Shop` (briefing, research queue, upgrades, projection) → `begin_stage` → `Stage` → `depart` → `Shop`, through `Choosing` when the water came up short of the leg, until `Arrived` or `Ended`.
- **Fixed arrival dates.** Each stop's window opens on a fixed voyage day. Leaving on window day d means flying the leg in (leg − d) days, which is what R(x) prices. Only the long way round makes an arrival late; hurrying makes it early.
- **Banking.** At the burn, every line's surplus over its target goes into the ledger. Whatever isn't spent counts toward the next stop's lines from arrival, on every line. A line not on a stop's board banks everything. Stage 1 also starts with the 27 kt carried from cislunar space.
- **Below a floor** on any line at the burn: the expedition ends (`FloorMissed`); the Meridian diverts to a rescue rendezvous.
- **Metal and ore between floor and target** leave a **gap**: target less held, owed at the next stop on top of its target (never its floor). Making it up there clears it; part of it narrows it. While a gap is open, the system its line feeds runs degraded, through `Loadout`:
  - nickel-iron: one of maintenance's three radiator panels down (`radiator_panels_down`);
  - PGM ore: the refinery at 75% (`refinery_rate`);
  - carbon: upgrade prices in metal, ore and carbon ×1.25 (`fabrication_cost_scale`);
  - nitrogen: air and garden on rations (`rations`), which the epilogue counts.

  A gap on a line a stop doesn't ask for (metal at the rings) stays open. At Titan, open gaps show as shortages in the colony kit.

- **Water** pays for the leg first: anything over R(x) refills an outstanding shield loan, then banks. Short of R(x) but above the floor, the crew picks:
  - **The long way round**, at full physics. It arrives `slip × (1 + slip ÷ 2·leg)` days late, scaled by how far short the tanks were between R₀ and R(x). Below R₀, the jacket tops the tanks up to R₀ (a loan) and the lateness is whole. Every day late comes off the next window, which opens on the late day with the swarm as spread as it really is by then, and the next leg is already that many days short. Offered only if it arrives with at least a day of the next window left; later than that the window would already have closed, so this guard refuses nonsense rather than softening anything. To Titan it only adds days.
  - **A shield loan:** the shortfall drawn from the jacket, refilled at the next stop as extra water target. One loan takes at most 10 kt, since draining more at once would leave a thin band over the habitat for the whole leg, and the jacket can't go below its floor. At the last stop the loan is spent for good.

  The water floor guarantees at least one of the two is on offer.

- **Water is time.** In the shop, banked water can fly the current leg faster: arriving E days early costs R(x) at (departure day + E) less R(x) at the departure day. It can't arrive before the swarm is half its window-day-0 size (halfway back to its break-up), and not after the long way round. It takes research days back (below).
- **Research is one project at a time,** from a queue anyone can add to, reorder or trim at any point before the voyage ends (the shop, a stage, the failure choice). The record shows who queued each. A project can be queued only once its prerequisites are known or queued ahead of it; a move that puts one ahead of what it needs is refused, and unqueueing a project takes anything queued that needs it. Days put into a project are kept if it leaves the queue.
- **Research time is voyage time.** Every in-world day goes to the head of the queue:
  - waits at a stop: the world calls `research_days(days)` on the burn window's `Waited`;
  - legs: the campaign credits the leg as flown when the Meridian leaves, from the burn to the next arrival (window open plus any lateness), to the queue as it stands then. What it finishes is known in the next shop, which sits during the leg.

  Waits and leg together fill the time between arrival dates, but a day waited at a stop is worth `STOP_RESEARCH_RATE` (2) research days (decided 2026-11-19: waiting contributes to research). At a stop the lab works on fresh samples and live trials with the whole crew to hand. So each day waited buys one extra day of research, which makes some waits worth it for research alone. The wait screen shows it with `preview_research(days)`. The long way round adds its days late. Days that find the queue empty are lost. The campaign starts at the stage 1 briefing with nothing known and nothing credited for the leg from Earth. Real-time play at a stop adds a fraction of a day that isn't counted.

- **Hurrying takes research days back.** It's bought after the leg was credited, so the days are owed, paid first from the next days researched; days that found the queue empty go first, at no cost. A project that finished over the leg stays finished.
- **Research takes effect from the next plan.** A project's effects (fabrication tier, pulsed, adaptive focus, drive tuning) apply from the next stage plan built after it finishes, since the crew installs and trains on the leg. One finished during a stop's waits is known at once, for the queue and the next shop, but that stop's loadout doesn't change. The simplification: effects change only with a new plan, never mid-stop. Drive tuning, which shortens windows, also waits for a later plan if it would close this one before a late arrival: the long way round was offered on the longer window. No shop upgrade shortens a window.
- **The final leg** is chosen before stage 5: direct, direct with the capture burned from the jacket (22 kt), or via the rings.
- **A lost tug** takes a spare hull and adds 60 t to the current stop's Fe-Ni target.
- **Abort** ends the expedition from the shop, a stage or the failure choice.
- **Co-op.** Anyone can buy or queue research, and the record shows who bought or queued what. Starting a stage, the failure choice and aborting are unanimous votes of the connected players, counted by the world; a solo player decides alone.

## Mission projection

`project()` forecasts every stop still ahead: arrival day, window day of arrival, window close and days left, the swarm's spread on arrival, targets and floors on arrival, water's target at the close, what's carried, the tonnes still to haul, the research finished before its shop, and a verdict. The first stop is forecast from the ledger (banked stock, lateness, gaps, the loan); later ones as reached on time with nothing banked and everything repaid, with today's upgrades and the research done by then.

**Research** runs the queue as it stands. The days before each later stop's shop are the time between arrival dates (waits and leg together), less any owed days, so the forecast doesn't depend on when the crew leaves. In a stage, the days already waited count.

The estimate is deliberately simple. **Water is the only line with a clock**, so it judges water on a best case: the refinery running at the loadout's rate every day from arrival (none at stage 1), and the crew leaving on the day the surplus peaks.

- **Unrecoverable:** even that can't reach the water floor, or the window closes before the Meridian arrives.
- **Tight:** the best surplus is under a quarter of the water target (`COMFORT_MARGIN`): the refinery is rarely fed every day, since faces run dry and trips lengthen as the swarm spreads.
- **Comfortable:** otherwise.

Metal and ore are limited by the field's tonnage and the crew's time, which the campaign can't see, so they are listed as tonnes to haul. The run's verdict is its worst stop's. `preview_choice(choice)` gives the projection after each failure choice, for the dialog.

## API

- Data: `STAGES` (via `StageId::info()`), `RESEARCH` (via `ResearchId::info()`), `UPGRADES` (via `UpgradeId::info()`), `Answer`, `Line`, `Lines`, `Standing`, `Spare`, `Spares`, `Effect`, `Loadout::stock()`, `CLOSE_SPREAD`, `FLOOR_SHARE`. `StageId::window_opens()` is a stop's fixed arrival date; `Stage::spread_per_day()` and `swarm_age_days()`.
- `StagePlan`: `stage`, `window_opens`, `arrival_offset_days`, `window_days`, `next_leg_days`, `water_open`, `base_targets`, `owed`, `shield_lendable`, `long_way_until`, `spread_per_day`, `waits`, `carried`, `loadout`. Methods: `on_time(stage)`, `lines()`, `on_board(line)`, `arrival_day()`, `water_needed(day)`, `target(line, day)`, `target_per_day(line, day)`, `floor(line, day)`, `standing(line, day, held)`, `spread(day)`, `density(day)`, `swarm_age_days()`.
- `Campaign::new()`, `phase()`, `stage()`, `ledger()`, `loadout()`, `owns(id)`, `buyer(id)`, `jacket()`, `final_leg()`, `plan()`. `loadout()` is the plan's during a stage and the next stop's in the shop.
- Research: `lab() -> &Lab { known, queue: [ResearchOrder { research, queued_by }], progress, owed_days }`, `known(id)`, `research_queue()`, `queued_by(id)`, `research_head() -> Option<ResearchProgress { research, done_days, days_left }>`. `research_days(days)` (at `STOP_RESEARCH_RATE`), `preview_research(days)` (what a wait would finish, changing nothing), `can_queue(id)`, `queue_research(id, player)`, `move_research(id, to)` and `unqueue_research(id)`; `research_days` returns the projects finished and `unqueue_research` those removed.
- `begin_stage()`, `depart(Departure { day, held }) -> DepartureReport`, `choose(FailureChoice)`, `preview_choice(choice)`, `abort()`.
- `DepartureReport { standings, met_targets, surplus, gaps, repaid, water_short, long_way_round: Option<LongWayRound { late_days, loan }>, shield_loan, ended }`.
- For prices other than the table's: `cost_at(list)`, `refusals(id, list)` (every reason at once), `buy_at(id, list, buyer)`. For the cards: `compare_upgrade(id)` and `compare_research(id)`, the loadout without and with it. Spares: `salvage_left(spare)`, `salvage_debt(price)`, `salvage(spare, price)`. `restart_stage()` puts a stop back to its start.
- `cost(id)`, `can_buy(id)` (`NeedsResearch(id)` when research is missing), `buy(id, buyer)`, `hurry(days)`, `max_hurry_days()`, `set_final_leg(FinalLeg)`, `replace_tug()`, `use_spare(Spare)`.
- `project() -> Option<MissionProjection { stops: [StopForecast], titan_day, verdict }>`, with `Verdict::{Comfortable, Tight, Unrecoverable}`; each `StopForecast` lists its `research`.
- `StageRecord` keeps `waited_days` and the `researched` projects for each stop and the leg after.
- `epilogue() -> Option<Epilogue>`: voyage, stops, `stops_below_target`, `rationed_legs`, `kit` (stock less open gaps), `shortages`, PGM in kg, jacket, spares, upgrades, research. `to_json()` and `from_json()`, which refuses other save versions (now 4).

## Plugging into the server

- **Ownership.** The game loop task owns one `Campaign`, next to the `World`. No other task touches it. Connections reach it through new `Command`s.
- **A stage starts** when the crew's vote to start is unanimous: `begin_stage()`, then `World::start_level(plan)` replaces today's `BASE_QUOTA` reset. The plan feeds the burn window (`BurnWindow::new(plan)`), the harvesters (`loadout.refinery_rate`, `loadout.extra_drones`, starting water from `carried.water`) and the field generator (stage id; the burn window's spread on arrival).
- **A wait:** on the burn window's `Waited { days }`, `campaign.research_days(days)`; announce what it finished.
- **A stage ends** at the burn window's `Burn(outcome)`: `campaign.depart(outcome.departure())`. After the departure animation, the summary takes over the screen; a `Choosing` report waits for the crew's unanimous choice.
- **Other systems read `Loadout`:**
  - the cutter: power, heads, `pulsed`, `adaptive_focus`, duty, lamp draw;
  - maintenance's `Fit`: `sink_capacity = Fit::STOCK.sink_capacity × sink_scale`, `radiator_rejection = Fit::STOCK.radiator_rejection × radiator_scale × (3 − radiator_panels_down) ÷ 3`, `fouling_scale`; `use_spare` for repairs; `radiation_scale` for the radiation tier;
  - the world: tug mass, `propellant_scale` and `exhaust_scale` on its 18 t and 4.4 km/s, hold, catch speed, sealed hold.
- **The world needs** a "tug lost" event that calls `replace_tug()`.
- **Saves and the empty server** are done: see [Saves](#saves).
- **Water aboard on arrival** is the plan's `carried.water`, and the harvesters start their tanks from it. The mid belt adds its 3 kt abort reserve there (`mid_belt.rs`).

## Protocol for the whole campaign

The game sends the part listed under [The shop's messages](#the-shops-messages). The first plan for the whole campaign, for the parts still to come:

- **A catalogue in `Welcome`:** the stage, research and upgrade text, names, days, costs and prerequisites, and what each briefing points at. It never changes, so the client doesn't duplicate it.
- **`ServerMsg::Campaign`, sent on change,** not per tick:
  - `phase`, `stage` and `finalLeg`;
  - the ledger: `stock`, `gaps`, `spares`, `spareTugs`, `shieldLoan`, `jacket`, `voyageDay`;
  - `owned` with each buyer, and why each other upgrade is blocked (`owned | requires | needsResearch | short | noSpare`), with today's cost;
  - research: `known` and the `queue`, each with who queued it, days put into each project, `owedDays`, the head's days left, and why each other project can't be queued (`known | queued | needsResearch`);
  - the briefing plan and the mission projection, with the research each stop's shop gets;
  - the last summary (`standings`, `surplus`, `gaps`, `repaid`, `longWayRound?`, `shieldLoan?`, `ended?`) and, while choosing, the projection after each choice;
  - the epilogue once arrived;
  - who has voted to start, abort, or for which choice.
- **New client messages:** `Buy { upgrade }`, `QueueResearch { research }`, `MoveResearch { research, to }`, `UnqueueResearch { research }`, `Hurry { days }`, `SetFinalLeg { leg }`, `VoteChoice { choice }`, `VoteStart { yes }`, `VoteAbort { yes }`.
- Bump `PROTOCOL_VERSION`.

## Client UI for the whole campaign

The game has the part described under [The shop's screen](#the-shops-screen). The first plan for all of it:

- **A between-stages screen.** The summary first (each line met, between floor and target, or below floor; the gaps carried and what they degrade; the research finished at the stop and on the leg), then the briefing: the next stop's problem, its floors and targets, window, light and swarm age, with the answering research and upgrades highlighted.
- **A research queue panel** on the same screen: every project with its days, progress, prerequisites and who queued it; the queue in order, each with the shop it finishes before (from the projection); add, drag to reorder, remove. A warning while the queue is empty, since those days are lost.
- **The shop:** cards with cost, trade-off, buyer and a blocked reason, naming the research a card waits for and the shop it arrives by. A water slider for hurrying, showing the research days it takes back. The route choice before stage 5. A vote strip by crew slot for starting the stage.
- **The mission projection:** one row per stop ahead with its arrival, window, spread, water best case and verdict, and the run's verdict on top. An ABORT button with its own vote strip.
- **The wait screen** (the burn window's): the head project's progress, filling as a wait jumps the days, and what the proposed wait would finish.
- **The failure dialog:** both options with their price (days late and window left, or kt borrowed and the jacket after) and the projection each leads to, or the one on offer.
- **The epilogue:** voyage years, the kit and its shortages, legs on rations, PGM in kg, the jacket, research and upgrades, as the settlement they can build.
- All of it reads from `Ui`. Clicks go through the planned UI action channel.

## Tuning values

`FLOOR_SHARE` 0.6, `MIN_WINDOW_LEFT_DAYS` 1, `MIN_ARRIVAL_SPREAD` 0.5, `JACKET_FLOOR_KT` 150, `MAX_LOAN_KT` 10 (sets the water floor: R₀ less one loan), `STOP_RESEARCH_RATE` 2 (research days per day waited at a stop), the gap effects (one panel, refinery ×0.75, prices ×1.25), `COMFORT_MARGIN` 0.25, `STARTING_SPARES` 3 / 6 / 1, `SALVAGE` 2 / 4 / 0, `SPARE_TUGS` 2, the interim `PRICE_SCALE` 1.5, `CRYSTAL_PRICE` and `ELECTRONICS_PRICE` (`mid_belt.rs`), `TUG_REPLACEMENT_IRON` 60 t, the stock scan range (200 m), research durations (90 / 300 / 360 / 150 / 150 / 750 days), every upgrade price and trade-off size, the clean-cut, carbon and nitrogen targets (stage 2's 900 / 240 t are today's), and the rings' window and leg.

## Decisions (2026-11-19)

The user settled this note's open questions. The rework follows them:

- **Voyage clock: fixed arrival dates,** about 6.6 years. Done: days waited at a stop shorten the next leg; only the long way round adds days (2,421 days to Titan, 2,541 via the rings).
- **No real-time stage length.** Done: `real_minutes` is gone from the stage table.
- **Banked stock counts** toward the next stop's lines, on every line. Done (kept).
- **A floor and a target replace debt.** Done: a floor missed at the close ends the expedition; below a target, water takes the long way round or a shield loan, and metal and ore leave a gap that degrades a system (radiator panel, refinery, fabrication prices, rations) until a later stop makes it up. "Two misses in a row" and debt are gone. At Titan, open gaps show as shortages in the kit.
- **The long way round at full physics.** Done: every day late comes off the next window, and the swarm starts aged by the days late at that stage's drift. `LATE_WINDOW_SHARE`, `SWARM_HALF_DAYS` and `MIN_WINDOW_DAYS` are gone; the only guard refuses an arrival after the next window's close.
- **Forgiveness comes from upgrades.** Done: `project()` forecasts the stops ahead from the ledger, lateness, open gaps, the loan and owned upgrades, with a verdict; `abort()` ends the run. The unanimous vote is the world's.
- **The volatiles still gates nothing.** Done: hauled feedstock meets the carbon and nitrogen lines without it; it makes carbon spendable, and the upgrades that spend carbon still need it.
- **Co-op calls.** Done: `buy` records the buyer, and `queue_research` who queued. The failure choice, starting a stage and aborting are unanimous votes counted by the world.
- **Upgrades.** Done: the refinery upgrades add melters only and **Drone flight** (+4 drones) is separate; **pulsed mode**, **adaptive focus**, **cab shielding** and **tug tankage and engine** are added, with effects as data. 23 upgrades at the time, since split into research and the shop (below). Solo automation is stock, so it needs no upgrade.
- **Heat sink and radiators** map onto maintenance's `Fit` as multiples of the stock fit: sink ×3, radiators ×3. Done.
- **One stock type (seam 4).** Done: the burn window uses `Line`, `Lines` and `StagePlan` from here, and its `Stock` is gone. The stage table lives only here.
- **A single loan is capped at 10 kt** (decided 2026-11-19), so water's floor bites at every stop: 9.6, 16.4, 19.4 and 30.5 kt on time at stages 2–5. Without it, the jacket's 30 kt of headroom left the water floor at zero for stages 2–4. Done.
- **Two tiers: research and the shop** (decided 2026-11-19). Done: research costs time and the shop costs resources. Machining, carbonyl chemistry, glass and fibre, pulsed mode, adaptive focus and drive tuning are research (90 to 750 days, 1,800 in all), worked one at a time from a crew-set queue on every in-world day, waits and legs alike; their effects apply from the next plan. The other 17 are the shop, needing research where they needed the old machine shop, carbonyl works or glass and fibre. The trimmed prices are restored (volatiles still 150, heat sink 150, catch cone 90, drone flight 140, tug tankage 100), then cutter 400 kW, heat sink and refinery +5 MW raised (160, 180, 230 t Fe-Ni), so the research-curve crew affords 11 of 17. Spares are 3 / 6 / 1, keeping one electronics spare beyond the shop. A sensible queue knows 4 of 6 projects by the stage 5 shop. Save version 3.
