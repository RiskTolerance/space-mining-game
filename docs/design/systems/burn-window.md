# Burn window

First draft, 2026-11-19, reworked the same day to the [decisions](#decisions-2026-11-19) below. Code: `server/src/game/burn_window.rs`, built only with `--features draft-burn-window` (which turns on `draft-campaign`) and not yet wired into the world. It implements [core-loop.md](../core-loop.md) §1 (the time gate), with §7 for what leaving below a target means. Numbers come from [time-gate-and-progression.md](../../research/time-gate-and-progression.md).

## What it models

One stop, from arrival to the departure burn. The Meridian flies fast legs to fixed arrival dates, so every day at a stop costs more water, and its low-thrust drive needs weeks to make the burn, so the window really closes. There is no compressed clock: everything the crew lives through runs in real time, and days pass only when the docked crew waits. The module owns four things:

- **The window day.** Day 0 is the stop's fixed arrival date. The day moves at the real rate (a second is an 86,400th of a day) and by whole waits.
- **Waits.** While every crewed tug is docked, the crew proposes a wait of some days and votes on it. An agreed wait jumps the day at once and tells the world to run the harvesters, the swarm and the repairs forward.
- **Leaving.** A whole-crew vote at the docked board once every floor is met, or the window closing. Either burns at once.
- **The board and the outcome.** Each line's floor, target and holding, the votes, the day, the days left and the swarm's spread; and at the burn, where each line stood. It only reports: the campaign decides what leaving below a target costs.

The campaign's `StagePlan` holds the numbers: each line's floor and target on any day, the swarm's drift and whether the stop allows waiting. The formulas live there because the campaign's mission projection needs them too, and the burn window depends on the campaign, not the other way round.

**Units:** the campaign's `Lines`. Water is in kilotonnes. Nickel-iron and PGM ore are in standard tonnes: hauled mass × grade ÷ the material's typical grade, so a rich block counts for more and the old numbers still read right at a typical grade. The world does that conversion. Carbon and nitrogen count hauled feedstock tonnes. Clean ice the tugs haul counts toward water (t → kt).

## Key numbers

| Stage        | Next leg                                  | R₀      | Flight  | Window | Water target at close | Water floor, full jacket           | Fe-Ni floor / target | PGM ore     | Carbon    | Nitrogen  | Swarm age |
| ------------ | ----------------------------------------- | ------- | ------- | ------ | --------------------- | ---------------------------------- | -------------------- | ----------- | --------- | --------- | --------- |
| 1 Inner belt | 2.3→2.7 AU, 7.45 km/s                     | 19.3 kt | 180 d   | 45 d   | 26.6 kt (27 aboard)   | 0                                  | 420 / 700 t          | 96 / 160 t  | —         | —         | 26 d      |
| 2 Mid belt   | 2.7→3.1 AU, 7.54 km/s                     | 19.6 kt | 180 d   | 60 d   | 30.7 kt               | 0                                  | 540 / 900 t          | 144 / 240 t | —         | —         | 35 d      |
| 3 Outer belt | 3.1→4.0 AU, 10.05 km/s                    | 26.4 kt | 300 d   | 90 d   | 39.2 kt               | 0                                  | 600 / 1,000 t        | 144 / 240 t | 180 / 300 | —         | 53 d      |
| 4 Hildas     | 4.0→5.2 AU, 11.13 km/s                    | 29.4 kt | 365 d   | 110 d  | 43.8 kt               | 0, then 12.7–13.8 kt after day 104 | 660 / 1,100 t        | 180 / 300 t | 180 / 300 | 120 / 200 | 65 d      |
| 5 Trojans    | to Saturn in 3 yr, Titan capture, 15 km/s | 40.5 kt | 1,096 d | 120 d  | 45.7 kt               | 10.5 kt                            | 720 / 1,200 t        | 180 / 300 t | 240 / 400 | 180 / 300 | 71 d      |

- **Water's target** is R(x) = R₀(1 + 0.93x + 2.3x²), with x = days late ÷ the leg's flight time, plus any shield loan to refill. R₀ is the rocket equation for the leg: 250 kt × (e^(Δv/vₑ) − 1) at vₑ = 100 km/s. It rises about 0.1 kt per day waited at stages 1–2, 0.08 at 3–4 and 0.03 at stage 5. Leaving before day 0 (after a hurried arrival) costs R₀.
- **Water's floor** is what the long way round needs, less what one shield loan can lend: **max(0, R₀ − lendable)**. The long way round flies the leg on the day-0 water and arrives late, and a loan can top the tanks up to R₀. A single loan is capped at 10 kt (decided 2026-11-19), so on time the floor is 9.6 kt at the mid belt, 16.4 at the outer belt, 19.4 at the Hildas and 30.5 at the Trojans. The jacket lends what it holds above its floor, 30 kt when full. After the day the long way round would reach the next stop with less than a day of its window left (day 104 at the Hildas; never at the other stops), only a loan is left, and the floor becomes **max(0, R(x) − lendable)**.
- **Metal, ore, carbon and nitrogen** targets are the old minimums. Their floors are 0.6 of the base target (tuning). Gaps owed from earlier stops raise the target, never the floor.
- **The swarm** spreads linearly with days, from 1.0 at window day 0 to **2.7 at the close** of the stock window, so each stop drifts at its own speed. Density is spread⁻³: about 1/20 at the close. Extrapolated back, the spread reaches nothing at the swarm's break-up, which gives the briefing's age (window ÷ 1.7). A late arrival opens on its late day with the swarm already that much wider.

## Rules

- **Real time.** Flight, cutting and everything else in a sortie run at real speed. The window day creeps forward at the real rate, so a 40-minute sortie moves it by 0.03 days.
- **Waiting.** Only at the docked board, and not at stage 1 (`StagePlan::waits`). Proposing a wait counts as the proposer's vote. A different number clears the votes; the same number adds a vote. A vote can be withdrawn. The wait runs once every connected player has voted; a solo player decides alone. A launch (a crewed tug undocking) ends the round, clearing the proposal and every vote. A player who disconnects loses their votes.
- **A wait is capped at the close.** One that reaches it sets the day to the close exactly; the next step burns with `WindowClosed`, after the world has brought the harvest in.
- **Leaving.** LEAVE lights when every floor is met by what the Meridian holds. A vote counts only at the docked board while LEAVE is lit. It survives LEAVE going dark (water can dip as tugs refuel), and the burn waits until it's lit again. Once every connected player has voted, the Meridian burns at once: no T-minus, no minimum.
- **An agreed wait** clears the leave votes too, since it changes the board.
- **The window closing** burns regardless, holdouts or not, whether through a wait or in real time.
- **At the burn**, the outcome counts what the Meridian holds plus anything still in tug holds, and classifies each line as met target, between floor and target, or below floor.

## API

- `BurnWindow::new(plan: StagePlan)` opens the window on the plan's arrival day, holding the plan's `carried`.
- `step(&Inputs { dt, held, in_holds, crew, docked }) -> Option<Event>`. Events: `Waited { from_day, days }` and `Burn(Outcome)`.
- Votes: `propose_wait(player, days) -> Option<f64>` (the capped days, or refused), `vote_wait(player, yes) -> bool`, `vote_leave(player, yes) -> bool`.
- State: `plan()`, `day()`, `phase()` (`Open`, or `Departed { reason, day }` with `LeaveReason::{Voted, WindowClosed}`), `days_left()`, `leave_lit()`, `can_wait()`.
- Swarm: `spread()`, `spread_on(day)`, `density()`.
- Projection for the wait screen: `target_on(line, day)`, `floor_on(line, day)`, `longest_wait()`, `preview_wait(days) -> WaitPreview { days, day, days_left, spread, density, lines: [{ line, floor, target }], forces_burn }`.
- `board() -> Board { stage, day, days_left, spread, lines: [BoardLine { line, floor, target, held, target_per_day, floor_met, target_met }], leave_lit, can_wait, longest_wait, wait, wait_votes, leave_votes, phase }`.
- `Outcome { stage, reason, day, lines: [LineResult { line, floor, target, delivered, standing }], delivered }`, with `below_floor()`, `met_targets()` and `departure()`, which is what `Campaign::depart` takes. `LineResult` has `surplus()`, `short_of_target()` and `short_of_floor()`.
- `Lines::from(Tonnes)` maps today's ice, iron and platinum onto water (t → kt), nickel-iron and PGM ore; the world must already have them in standard tonnes.

## Plugging into `World::step`

It replaces `MissionPhase` Mining → Recall → Departing: `Open` is Mining, and `Departed` hands over to the world's existing Departing → Complete animation. Recall and `advance_mission`'s automatic recall on `quotas_met` go: the Meridian burns with everyone aboard.

- **World field.** `window: BurnWindow` replaces `Mission::{phase, required}` and the recall half of `timer`. `start_level` builds it from `campaign.begin_stage()`'s plan.
- **Order.** `fly_ships`, `mine`, `unload`, `refuel`, then the harvesters fill the tanks in real time. Then call `window.step`, act on its event, and finally `carry_docked_ships`. Skip the step while the server is empty, as `elapsed` does today.
- **Inputs.**
  - `held` is the harvesters' tanks plus the bay's clean cuts in standard tonnes (clean ice as water), less propellant issued as water (core-loop §3: the tugs refuel from the water line). The plan's `carried` is counted from arrival.
  - `in_holds` is the sum of the tugs' cargo, `crew` the connected players, and `docked` whether every crewed tug's `Ship::dock` is `Dock::Docked`.
- **Events.**
  - `Waited { from_day, days }`: reel in any uncrewed tug in the field; run the harvesters forward `days` (with the swarm's spread from `spread_on(from_day)` to `spread_on(from_day + days)`); re-lay the rocks, scaling each offset from the swarm's centre by the ratio of the two spreads; and do the repairs that wait for one (maintenance). Then play the time-lapse.
  - `Burn(outcome)`: dock everything and deliver the holds, start `Departing`, and pass `outcome.departure()` to `campaign.depart`.
- **New `Command`s.** `ProposeWait { player_id, days }`, `VoteWait { player_id, yes }` and `VoteLeave { player_id, yes }`, forwarded by new `World` methods. `remove_player` needs nothing new, because the step drops absent voters.
- **Spread.** Everything that reads the swarm uses `spread()`, with 1.0 at window day 0. The harvesters' trip lengths and the rock field's positions scale with it; density is spread⁻³.
- **The wait screen** is the world's composition: the harvesters' projection of the water they would bring in over `n` days, against `preview_wait(n)`'s target and floor. Its presets ("until LEAVE lights", "until the faces are worked out", the surplus peak) come from scanning that projection by day.

## Protocol

- `ClientMsg::ProposeWait { days }`, `ClientMsg::VoteWait { yes }` and `ClientMsg::VoteLeave { yes }`.
- **The board in the snapshot.** It replaces `MissionState`'s `phase`, `timer` and `required`, and keeps `elapsed`, `delivered` and `propellantIssued`. It carries `Board` as above: `stage`, `day`, `daysLeft`, `spread`; `lines: [{ line, floor, target, held, targetPerDay, floorMet, targetMet }]`; `leaveLit`, `canWait`, `longestWait`, `wait`, `waitVotes`, `leaveVotes`; and `phase` (`open | departed`) with the `reason` once departed.
- **The wait preview** for the number a player is dialling is client-side for the burn window's part (targets follow R(x), which is cheap to send as R₀, flight time, the loan and the lendable headroom), but the harvest projection needs the server. Simplest: `ServerMsg::WaitPreview { days, water, target, floor, spread, facesDryOn }` on request, for a few preset lengths.
- `Line` serialises as `water | nickelIron | pgmOre | carbon | nitrogen`. Water is in kt and everything else in t.
- **The outcome**, `{ stage, reason, day, lines: [{ line, floor, target, delivered, standing }] }`, goes in the snapshot while departed, for the summary screen.
- Bump `PROTOCOL_VERSION`.

## Client UI

- **A departure board panel** replaces the mission panel. Its header reads "Window to the Themis swarm closes in 31 d". Each row shows floor, target and held, with the target's rise per day waited. Water shows one decimal in kt, the rest whole tonnes. A row below its floor is red, between floor and target amber, met green.
- **The wait screen**, on the board while docked: a day dial with presets, and for the chosen wait the water in, the target on that day, the surplus after, how much wider the swarm will be, and the days left. It warns when a wait reaches the close (the Meridian burns straight after) and when the water would still be below its floor then. WAIT proposes and votes; crew chips by slot show who has agreed.
- **LEAVE**: lit when `leaveLit`, pressed once I've voted, and a click toggles my vote, with the same crew chips.
- **The summary** shows each line as met, between floor and target, or below floor, and whether the crew voted or the window closed.
- Stage and destination names live on the client, keyed by stage. All of it reads from `Ui`; clicks go through the planned UI action channel.

## Tuning values

- The metal, ore, carbon and nitrogen targets in the campaign's stage table (stage 2 keeps today's 900 / 240 t), and `FLOOR_SHARE` 0.6.
- `CLOSE_SPREAD` 2.7 (decided).
- `MAX_LOAN_KT` (10 kt, campaign) sets the water floor: R₀ less one loan. Without the cap, a full jacket's 30 kt of headroom would leave the water floor at zero for stages 2–4.
- `MIN_WINDOW_LEFT_DAYS` 1 (campaign): how much of the next window the long way round must leave for its floor to apply.

## Decisions (2026-11-19)

The user settled this note's open questions. The rework follows them:

- **No expedition clock.** Done: `days_per_minute`, `real_minutes` and `days_per_second` are gone; the day advances at the real rate and by whole waits.
- **The wait screen.** Done for this module's part: `preview_wait`, `target_on`, `floor_on`, `longest_wait` and `spread_on`. The drones' harvest face by face comes from the harvesters; the world composes the two (see Plugging in). A wait can't run past the close, and reaching it forces the burn: done.
- **Waiting and leaving** are unanimous votes of the connected players at the docked board; a solo player decides alone. Done. The T-minus, the 10 s minimum and refuelling during the countdown are gone. Reeling in uncrewed tugs before a wait or the burn is the world's job, on the events.
- **A floor and a target on every line.** Done: LEAVE lights on the floors, water's target is R(x), its floor is the long way round's R₀ less the jacket's lendable headroom (supplied by the campaign's plan), and metal and ore floors are 0.6 of their targets. **To confirm when tuning:** at a full jacket that floor is zero at stages 2–4.
- **Thinning happens only during waits** (and imperceptibly in real time), with a drift per stage that makes the swarm 2.7× wider at its close. Done: `spread(day)`, replacing `SWARM_DRIFT_SPEED`. Rocks really moving apart is the rock system's job, on `Waited`.
- **Stage 1** has no waiting, and its carried 27 kt shows the water row as met. Done.
- **Units:** standard tonnes on the clean-cut lines, hauled feedstock on carbon and nitrogen, clean ice toward water. Documented; the conversion is the world's.
- **The drive-thrust upgrade** simply lengthens the window in days. Done, in the campaign's plan.
- **Fixed arrival dates:** waiting shortens the next leg, which is what R(x) prices. Done; the voyage clock is the campaign's.
- **One stock type (seam 4).** Done: the burn window's `Stock` is gone, and it uses the campaign's `Line`, `Lines` and `StagePlan`.
