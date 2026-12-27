# Burn window

The burn window is the game's mission flow: it decides when the Meridian leaves a stop. First draft 2026-11-19, reworked the same day to the [decisions](#decisions-2026-11-19) below, in the game since 2026-12-24. The rules are in `server/src/game/burn_window.rs`, the world's side in `server/src/game/world/window.rs` and `world/mission.rs`, and the mid belt's own numbers in `server/src/game/mid_belt.rs` ([In the game](#in-the-game)). The burn window implements [core-loop.md](../core-loop.md) §1 (the time gate), with §7 for what leaving below a target means. Numbers come from [time-gate-and-progression.md](../../research/time-gate-and-progression.md).

## What it models

One stop, from arrival to the departure burn. The Meridian flies fast legs to fixed arrival dates, so every day at a stop costs more water, and its low-thrust drive needs weeks to make the burn, so the window really closes. There is no compressed clock: everything the crew lives through runs in real time, and days pass only when the docked crew waits. The module owns four things:

- **The window day.** Day 0 is the stop's fixed arrival date. The day moves at the real rate (a second is an 86,400th of a day) and by whole waits.
- **Waits.** While every crewed tug is docked, the crew proposes a wait of some days and votes on it. An agreed wait jumps the day at once and tells the world to run the harvesters, the swarm and the repairs forward.
- **Leaving.** A whole-crew vote at the docked board once every floor is met, or the window closing. Either burns at once.
- **The board and the outcome.** Each line's floor, target and holding, the votes, the day, the days left and the swarm's spread; and at the burn, where each line stood. It only reports: the campaign decides what leaving below a target costs.

The campaign's `StagePlan` holds the numbers: each line's floor and target on any day, the swarm's drift and whether the stop allows waiting. The formulas live there because the campaign's mission projection needs them too, and the burn window depends on the campaign, not the other way round.

**Units:** the campaign's `Lines`. Water is in kilotonnes. Nickel-iron and PGM ore are in standard tonnes: hauled mass × grade ÷ the material's typical grade, so a rich block counts for more and the old numbers still read right at a typical grade. The world does that conversion. Carbon and nitrogen count hauled feedstock tonnes. Clean ice the tugs haul counts toward water (t → kt).

## Key numbers

| Stage        | Next leg                                  | R₀      | Flight  | Window | Water target at close | Water floor, full jacket              | Fe-Ni floor / target | PGM ore     | Carbon    | Nitrogen  | Swarm age |
| ------------ | ----------------------------------------- | ------- | ------- | ------ | --------------------- | ------------------------------------- | -------------------- | ----------- | --------- | --------- | --------- |
| 1 Inner belt | 2.3→2.7 AU, 7.45 km/s                     | 19.3 kt | 180 d   | 45 d   | 26.6 kt (27 aboard)   | 9.3 kt                                | 420 / 700 t          | 96 / 160 t  | —         | —         | 26 d      |
| 2 Mid belt   | 2.7→3.1 AU, 7.54 km/s                     | 19.6 kt | 180 d   | 60 d   | 30.7 kt               | 9.6 kt                                | 540 / 900 t          | 144 / 240 t | —         | —         | 35 d      |
| 3 Outer belt | 3.1→4.0 AU, 10.05 km/s                    | 26.4 kt | 300 d   | 90 d   | 39.2 kt               | 16.4 kt                               | 600 / 1,000 t        | 144 / 240 t | 180 / 300 | —         | 53 d      |
| 4 Hildas     | 4.0→5.2 AU, 11.13 km/s                    | 29.4 kt | 365 d   | 110 d  | 43.8 kt               | 19.4 kt, then 32.7–33.8 after day 104 | 660 / 1,100 t        | 180 / 300 t | 180 / 300 | 120 / 200 | 65 d      |
| 5 Trojans    | to Saturn in 3 yr, Titan capture, 15 km/s | 40.5 kt | 1,096 d | 120 d  | 45.7 kt               | 30.5 kt                               | 720 / 1,200 t        | 180 / 300 t | 240 / 400 | 180 / 300 | 71 d      |

- **Water's target** is R(x) = R₀(1 + 0.93x + 2.3x²), with x = days late ÷ the leg's flight time, plus any shield loan to refill. R₀ is the rocket equation for the leg: 250 kt × (e^(Δv/vₑ) − 1) at vₑ = 100 km/s. It rises about 0.1 kt per day waited at stages 1–2, 0.08 at 3–4 and 0.03 at stage 5. Leaving before day 0 (after a hurried arrival) costs R₀.
- **Water's floor** is what the long way round needs, less what one shield loan can lend: **max(0, R₀ − lendable)**. The long way round flies the leg on the day-0 water and arrives late, and a loan can top the tanks up to R₀. A single loan is capped at 10 kt (decided 2026-11-19), so on time the floor is 9.6 kt at the mid belt, 16.4 at the outer belt, 19.4 at the Hildas and 30.5 at the Trojans. The jacket lends out of what it holds above its floor, 30 kt when full. After the day the long way round would reach the next stop with less than a day of its window left (day 104 at the Hildas; never at the other stops), only a loan is left, and the floor becomes **max(0, R(x) − lendable)**.
- **Metal, ore, carbon and nitrogen** targets are the old minimums. Their floors are 0.6 of the base target (tuning). Gaps owed from earlier stops raise the target, never the floor.
- **The swarm** spreads linearly with days, from 1.0 at window day 0 to **2.7 at the close** of the stock window, so each stop drifts at its own speed. Density is spread⁻³: about 1/20 at the close. Extrapolated back, the spread reaches nothing at the swarm's break-up, which gives the briefing's age (window ÷ 1.7). A late arrival opens on its late day with the swarm already that much wider.

## Rules

- **Real time.** Flight, cutting and everything else in a sortie run at real speed. The window day creeps forward at the real rate, so a 40-minute sortie moves it by 0.03 days.
- **Waiting.** Only at the docked board, and not at stage 1 (`StagePlan::waits`). Proposing a wait counts as the proposer's vote. A different number clears the votes; the same number adds a vote. A vote can be withdrawn. The wait runs once every connected player has voted, or without an idle player after a count (see **Idle players**); a solo player decides alone. A launch (a crewed tug undocking) ends the round, clearing the proposal and every vote. A player who disconnects loses their votes, and no vote passes for 10 s after a dropout during a vote (`RETURN_GRACE`), so a lost connection never settles one.
- **A wait is capped at the close.** One that reaches it sets the day to the close exactly; the next step burns with `WindowClosed`, after the world has brought the harvest in.
- **One side at a time.** Voting to wait takes back a vote to leave, and the other way round. A proposal goes with its last vote.
- **Leaving.** LEAVE lights when every floor is met by what the Meridian holds and no system blocks the departure. A vote counts only at the docked board while LEAVE is lit. It survives LEAVE going dark (water can dip as tugs refuel), and the burn waits until it's lit again. Once every connected player has voted, the Meridian burns at once: no T-minus, no minimum. Without an idle player's vote she burns after a count.
- **Idle players** don't hold up a vote (decided 2026-12-24). A player is idle after two minutes without touching the keys or the mouse, until they touch either again. A vote that only idle players haven't answered counts down 10 s in plain sight of everyone aboard, and then passes (2026-12-27). Anything the idle player does stops the count, because that player isn't idle any more, and the next count starts from the top. A vote that every player has answered, idle or not, passes at once. Nothing passes while the whole crew is idle. The votes in the shop follow the same rule (`tally.rs`). Being idle doesn't dock anyone: an idle player whose tug is out still keeps the board shut.
- **An agreed wait** clears the leave votes too, since it changes the board.
- **The window closing** burns regardless, holdouts or not, whether through a wait or in real time.
- **At the burn**, the outcome counts what the Meridian holds plus anything still in tug holds, and classifies each line as met target, between floor and target, or below floor.

## In the game

**A stop, as a crew meets it.** The crew starts docked. A tug launches with L, hauls ore and ice, and docks again in the bay. Once every crewed tug is docked, B opens the departure board on any seat. The board shows each line's floor, target and holding, and beside them where a wait of the chosen days would leave each line. Every connected player has to vote the same way, to wait or to leave. A vote passes without an idle player after a count of 10 s, which a strip near the top of the view and the line on Main both show. An agreed wait shows the days passing for about three seconds, then the board again on its new day. An agreed departure lights the drive at once: 14 s of burn, a 25 s summary, and [the shop](campaign.md#the-shop-between-stops), where the crew votes to start the next stop.

**What a departure settles.** The campaign decides what each shortfall costs. Water short of its target is borrowed from the radiation shield if one loan covers it, and the Meridian takes the long way round if not; the crew doesn't choose between the two yet. Metal and ore short of a target are added to the next stop's target. Anything over a target is kept, for the shop or the next stop. Below a floor, the expedition ends and a new one starts. The next stop is always the mid belt again, until the outer belt is built.

### Interim numbers for the mid belt

Water is the stage table's own: a floor of 9.6 kt, and a target of 19.6 kt that rises to 30.7 kt at the close. The [harvester drones](harvesters.md#in-the-game) fill it from the faces the crew cracks. Metal and ore are still hauled by hand, a tonne at a time, so `mid_belt.rs` replaces the table's amounts with ones a crew can meet:

| Line         | Target on day 0 | Floor   | Aboard on arrival | Stage table's target |
| ------------ | --------------- | ------- | ----------------- | -------------------- |
| Water        | 19,600 t        | 9,600 t | 3,000 t           | 19,600 t             |
| Nickel-iron  | 75 t            | 45 t    | 0                 | 900 t                |
| Platinum ore | 70 t            | 42 t    | 0                 | 240 t                |

One more number is interim: the long way round is offered only while it leaves 20 days of the next window. The shield loan (10 kt), the window's length, the swarm's spread and the way water's target rises are the campaign's own.

**The measured stop.** The test-only pilot in `world/pacing.rs` flies the real world alone with the auto-cutter, which rests a hot heat sink, and repairs the tug from the messages a player gets. Over seeds 1–8, with faults on:

| Crew                    | Goal    | Minutes until the crew can vote | Average | Faces cracked | Best wait  | Water over the goal | Repairs |
| ----------------------- | ------- | ------------------------------- | ------- | ------------- | ---------- | ------------------- | ------- |
| One pilot               | Targets | 48–52                           | 50      | 6             | 35–39 days | 1.3–2.3 kt          | 4.3     |
| One pilot               | Floors  | 21–33                           | 26      | 2             | 36 days    | 1.4–1.5 kt          | 1.8     |
| Two pilots, one per tug | Targets | 23–33                           | 28      | 6–7           | 35–44 days | 1.3–5.0 kt          | 3.3     |
| Two pilots, one per tug | Floors  | 11–17                           | 15      | 2–3           | 36 days    | 1.3–5.5 kt          | 2.0     |

Metal and ore come in blocks of 15–35 t, so a crew that stops at the target is usually a little over. A lone pilot ends 1–21 t of nickel-iron over (9 t on average) and 0–15 t of ore (3 t). A pair ends 1–35 t of nickel-iron over (17 t) and 1–20 t of ore (8 t). The nickel-iron is counted after the wait's overhaul is paid for.

**What slows a pilot down.** In 20 minutes one pilot cracks 8–9 faces, or brings in 2.4–4.6 t of nickel-iron a minute, or 7–11 t of ore a minute. Heat is what limits nickel-iron: the sink fills after about two blocks. Faults add 1 minute to a lone pilot's stop and 2 minutes to a pair's.

**What waiting is worth.** Without a wait no crew is within 16 kt of the target, so every crew waits. How long depends on the faces cracked:

| Faces cracked | Target met | Best wait       | Over the target then | At the close   |
| ------------- | ---------- | --------------- | -------------------- | -------------- |
| 5             | never      | day 29          | −0.7 kt              | −7.6 kt        |
| 6             | day 30–32  | day 35–37       | +1.7 to +2.2 kt      | −3.6 kt        |
| 7             | day 30–32  | day 40–46       | +3.9 to +5.1 kt      | +0.4 kt        |
| 8             | day 30–32  | day 46–55       | +5.7 to +7.9 kt      | +4.4 kt        |
| 9             | day 30–32  | day 52–60       | +6.6 to +10.4 kt     | +6.6 to +8.4   |
| 10 or more    | day 30–32  | day 59 or later | +6.6 to +13.1 kt     | about the same |

A crew that cracks six to eight faces has a best day well short of the close. A crew that cracks ten or more does best to wait for the close, which takes a lone pilot about 25 minutes of crazing.

Re-run every figure with `cargo test --release -p server pacing -- --ignored --nocapture --test-threads=1` (about ten seconds). `a_crew_can_fill_the_board` fails if the averages leave the owner's range.

### Hooks for later systems

A system joins a stop through four functions in `server/src/game/world/window.rs`, each marked HOOK:

- `World::skip_time(&mut self, from_day: f64, days: f64)` runs when time is skipped, in this order: tugs and blocks come in, the tugs are overhauled, the harvest runs forward, the belt spreads, and the tugs fill up.
- `World::wait_brings(&self, harvest: &ProjectedDay) -> Lines` is what the preview says a wait will bring, given the harvest at the end of it. A system that gathers or spends during a wait changes `wait_brings` and `skip_time` together, so the preview stays true.
- `World::board_notes(&self) -> Vec<BoardNote>` adds rows to the board, each with a label, a value, a detail and whether the crew should look at the row before voting. The client draws any row without changes.
- `World::departure_blocks(&self) -> Vec<String>` lists reasons the Meridian can't leave, in words for the crew. The board shows each reason, and nobody can vote to leave until the list is empty. The window's close overrides the list.

### Order within a tick

`World::step` flies, mines, unloads and refuels first. `work_window` then steps the burn window with what the Meridian holds and acts on its event. The window stands still while nobody is connected, and after an empty minute the whole world does, until someone joins.

`Waited` runs `skip_time`: every tug is docked and unloaded, uncrewed ones included, blocks adrift are brought in, both tugs are overhauled, the harvest runs forward, the belt moves out from the Meridian, and the tugs fill up. The Meridian drifts with the debris around her, so in the game's coordinates she stays where she is and every rock's distance from her grows by the ratio of the spreads. The field is then sent again. A wait takes one tick: in a debug build the longest gap between snapshots round a wait was 43 ms, against the usual 33.

### API

- `BurnWindow::new(plan: StagePlan)` opens the window on the plan's arrival day.
- `step(&Inputs { dt, held, in_holds, crew, docked, blocked }) -> Option<Event>`, with `Event::Waited { from_day, days }` and `Event::Burn(Outcome)`.
- Votes: `propose_wait(player, days) -> Option<f64>` (the days it would run, or refused), `vote_wait(player, yes, days) -> bool`, `vote_leave(player, yes) -> bool`.
- State: `plan()`, `day()`, `days_left()`, `spread()`, `spread_on(day)`, `longest_wait()`, `docked()`, `can_wait()`, `leave_lit()`, `board()`.
- Previews: `preview_wait(days)`, and `outcome(reason, delivered)` for leaving now. The world settles that outcome on a copy of the campaign, with the code a real departure runs.
- `Outcome { reason, day, lines, delivered }`, whose `departure()` is what `Campaign::depart` takes.

### Protocol

- The client sends `ProposeWait { days }`, `VoteWait { yes, days }` and `VoteLeave { yes }`. `days` is the wait the voter saw on the board. A vote for a wait that has since been changed doesn't count, and the server answers its voter with `WaitVoteRefused { days, now }`. The client also sends `Active` at most every five seconds while the player touches the keys or the mouse (`client/src/input/activity.ts`), and `PlayerState.idle` says who has stopped.
- Every snapshot carries `MissionState`: the `phase` (`onStation`, `departing`, `complete`, `shop`), the `board`, the `lastWait` and, once the Meridian is leaving, the `departure`. `count` names the vote that is about to pass without an idle player, the seconds left and who is idle. Every amount is in tonnes, water included.
- Each line of `lastWait` has what the Meridian `gained`, which is negative when the line fell, and what the crew's tugs `used` of it: water that filled their tanks, and nickel-iron that went into their overhaul.
- The board's `waitHolds` and `leaveHolds` say why a vote is shut: a tug that's out, a line below its floor, a stop that doesn't allow waiting, or a system's own words. An empty list means the vote is open.
- `Outlook { waits, leave }` goes out about once a second while every crewed tug is docked: each wait the crew could choose, by whole days and then to the close, and how the stop would end if the Meridian left now.

### Client

- **The board** is `BoardView.svelte`, which fills whatever holds it. `BoardPanel.svelte` puts it over the view; a cab screen can hold it later through `SCREEN_PANELS`. The board opens with B, takes the keyboard, and closes with B, Esc or a launch.
- **The board's keys:** ← and → turn the days (with Shift, five at a time), T turns them to the wait on the table, V votes to wait, G votes to leave, and L launches. A vote that would settle things at once asks for a second press within four seconds.
- **In the cab** the Main screens give the days left and what the Meridian still needs while the tug is in its berth. In flight, the Right screens' page for the hold gives what's needed of each resource.
- **Skipped time** is covered by `TimeSkip.svelte`, set off by a `lastWait` with a new tick. The screen gives each line's change with one sign, and says where the tonnes went that the tugs used, so a drop in the water has its reason beside it. A player who joins later doesn't see the transition.
- The words and the rounding are in `client/src/game/board.ts`: what's aboard rounds down and what's needed rounds up.

## Tuning values

- The metal, ore, carbon and nitrogen targets in the campaign's stage table (stage 2 keeps today's 900 / 240 t), and `FLOOR_SHARE` 0.6.
- `CLOSE_SPREAD` 2.7 (decided).
- The interim mid belt's amounts in `mid_belt.rs`.
- `RETURN_GRACE` 10 s: how long a vote waits for a player who dropped out.
- `IDLE_AFTER` 120 s (`world/crew.rs`): how long a player can leave the game alone before votes can pass without them.
- `IDLE_COUNT` 10 s (`tally.rs`): how long a vote counts down before it passes without an idle player.
- `MAX_LOAN_KT` (10 kt, campaign) sets the water floor: R₀ less one loan. Without the cap, a full jacket's 30 kt of headroom would leave the water floor at zero for stages 2–4.
- `MIN_WINDOW_LEFT_DAYS` 1 (campaign): how much of the next window the long way round must leave for its floor to apply.

## Decisions (2026-11-19)

The user settled this note's open questions. The rework follows them:

- **No expedition clock.** Done: `days_per_minute`, `real_minutes` and `days_per_second` are gone; the day advances at the real rate and by whole waits.
- **The wait screen.** Done, on the departure board. The board lists the drones' harvest face by face. A wait can't run past the close, and reaching it forces the burn: done.
- **Waiting and leaving** are unanimous votes of the connected players at the docked board, without idle ones since 2026-12-24, after a count since 2026-12-27; a solo player decides alone. Done. The T-minus, the 10 s minimum and refuelling during the countdown are gone. The world reels in uncrewed tugs before a wait or the burn.
- **A floor and a target on every line.** Done: LEAVE lights on the floors, water's target is R(x), its floor is the long way round's R₀ less the jacket's lendable headroom (supplied by the campaign's plan), and metal and ore floors are 0.6 of their targets.
- **Thinning happens only during waits** (and imperceptibly in real time), with a drift per stage that makes the swarm 2.7× wider at its close. Done: `spread(day)`, replacing `SWARM_DRIFT_SPEED`. The rocks move apart on `Waited` (`Rocks::relay`).
- **Stage 1** has no waiting, and its carried 27 kt shows the water row as met. Done.
- **Units:** standard tonnes on the clean-cut lines, hauled feedstock on carbon and nitrogen, clean ice toward water. The world converts.
- **The drive-thrust upgrade** simply lengthens the window in days. Done, in the campaign's plan.
- **Fixed arrival dates:** waiting shortens the next leg, which is what R(x) prices. Done; the voyage clock is the campaign's.
- **One stock type (seam 4).** Done: the burn window's `Stock` is gone, and it uses the campaign's `Line`, `Lines` and `StagePlan`.
