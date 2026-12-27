# Cutter

First draft, 2026-11-19, reworked the same day to the user's decisions. Code: `server/src/game/cutter.rs`, wired into the world on 2026-11-21 (see [In the game](#in-the-game-2026-11-21)). It implements [core-loop.md](../core-loop.md) §3 (the cutter seat) and §4 (mining), with the hazards of §5 and the cutter upgrades of §6. Numbers come from [laser-mining-physics.md](../../research/laser-mining-physics.md), tagged as that note tags them, and the modes come from [mining-gameplay.md](../../research/mining-gameplay.md).

## What it models

The cutter seat runs a beam director on the tug's nose. The beam doesn't vaporise rock into the hold. It cuts blocks loose for the pilot to catch, and cracks ice faces for the harvesters. This "cut and capture" replaces `mine()`'s fixed tonnes per second. Every variable is physical, so each material plays differently and the scan can say in advance whether the kit can do the job.

- **Spot.** The tightest spot is d = 4M²λL/(πD) + 2σL: diffraction plus pointing jitter. Off focus it grows like a Gaussian beam. A spot holds focus over z_R = πd²/(4M²λ), so a tight spot narrows the distance band the pilot must hold. Adaptive focus (an upgrade) follows part of any drift and widens that band.
- **Charge window.** The face warms by ΔT = 2q√t/(√π·e), with absorbed intensity q, dwell t = spot ÷ sweep speed, and effusivity e. Below the window the rock soaks the heat away (Soak). Inside it, ice cracks, stone spalls and metal blows clear (Window). Above it, rock glazes, metal spatters and ice boils.
- **Metal's cliff.** A metal kerf in vacuum also needs 10⁶ W/cm² of incident intensity, or the melt refreezes (Dross). Past the distance where the tightest spot is that bright, metal can't be cut: the intensity cliff.
- **Push.** The face pushes back at N/MW × power, harder when overdriven.
- **Three modes, each a state machine:** Kerf Line, Despin and Catch, and Crazing.
- **Outcomes as events:** the cut and its pushes for rocks, cracked faces for the harvesters, and heat, fouling, ejecta and current spikes for maintenance.
- **Failure never destroys the rock or the haul.** Soak, dross and glaze cost time. Overdriving costs hazards and a tumbling block. The worst case is a block that drifts out of reach.

**Rocks owns block physics (seam 3, done).** The cutter reports the cut that freed a block: where, the beam's direction, the push the block carries off, how sloppy the cut was, the face's stored stress, and whether the stock head shattered ice. Rocks works out the release velocity and tumble from that. While despinning, the cutter reads the block and the aim rocks recommends from the `BlockView` the world hands it.

**The cut-rate bend (decided 2026-11-19).** `CUT_RATE_BEND` (600×) applies here and nowhere else. The cutter works that many times faster than physics allows, for everything the beam does at the rock: the work a cut needs, its push, and the waste heat and optics fouling it makes. It isn't a time scale: nothing else in the game runs fast. Every event leaves already bent:

- `Push` impulses and the freed block's `push`, which rocks applies as given;
- `WasteHeat` and `Fouling`, which maintenance accumulates.

So a block costs its true share of heat (about 9.6 GJ for a stock nickel-iron block) and grime however fast it comes off. Maintenance sizes its sink and radiators in the same terms.

## Key numbers

Stock head: 150 kW, 1.07 µm, a 30 cm optic, M² 5, 40 µrad of jitter, continuous and fixed focus. The table's auto settings are the auto-cutter's mid-window choice at mid-band.

| Material     | e (J m⁻² K⁻¹ s⁻½) | Absorptance 1 / 2 / 3 µm | Window (ΔT)   | Band, stock         | Push (N/MW)   | Auto spot, sweep | Overdrive | Typical grade |
| ------------ | ----------------- | ------------------------ | ------------- | ------------------- | ------------- | ---------------- | --------- | ------------- |
| Ice          | 2,050             | 0.40 / 0.93 / 0.97       | 5–123 K       | 35–90 m             | 12 / 70 / 110 | 1 m, 2.9 m/s     | Steam     | 0.9           |
| Nickel-iron  | 9,400             | 0.35 / 0.25 / 0.10       | 3,000–6,000 K | 20–43 m (the cliff) | 15, 30 pulsed | 3.2 mm, 108 m/s  | Spatter   | 0.9           |
| PGM ore      | 2,200             | 0.90                     | 400–1,200 K   | 25–70 m             | 6             | 20 cm, 2 m/s     | Glaze     | 0.59          |
| Carbonaceous | 880               | 0.95                     | 300–1,000 K   | 50–100 m            | 50            | 30 cm, 6.7 m/s   | Glaze     | (no line)     |

- **Resistance** (e ÷ absorptance): Fe-Ni 26,900 stock, ice 5,100 at 1 µm and 2,200 at 2 µm, PGM ore 2,400. These match the core loop's table.
- **Metal.** The cliff is at 43 m stock and 110 m at 1 MW. Holding focus on metal allows ±1.4 m stock, ±5.6 m with adaptive focus, and ±9 m at 1 MW. On stone and ice, focus hardly matters: z_R is kilometres.
- **Veins.** PGM ore's veins cut like nickel-iron. A veined block is richer, slower, and its band is pulled in to the cliff. An average cut line is 30% veins, which puts PGM ore's typical grade at 0.59.
- **Pacing (tested).** A skilled cutter, stock, frees 25 t of ice in 17 s, 20 t of veined PGM ore in 22 s and 25 t of Fe-Ni in 87 s. Dark ore absorbs 0.9 of the beam and metal 0.35, which matters as much as the cut energy. The auto-cutter takes 29 s on the same ice block (60%).
- **Crazing (tested).** A skilled 2 s checkerboard on a 20 m face has 75% loose at 49 s, 85% at 56 s and the whole face at 64 s. The auto-crazer reaches 85% in about 92 s (62%).
- **Despin (tested through rocks).** A 25 t Fe-Ni block tumbling at 0.2 rad/s takes about three pulses (2.5 s) and leaves at about 0.08 m/s. A sloppily cut 20 t PGM block (0.32 rad/s) takes about 14 (13 s) and leaves at 0.17 m/s.
- **Heat:** 1.22 W per W of beam (45% wall-plug; the 400 kW cutter's cooler diodes reach 52%, so 0.92 W), plus whatever dirty optics absorb: 183 kW stock. **Fouling** ∝ power ÷ standoff², 4× at 35 m against 70 m. Metal film fouls 4× faster than frost.

## The modes

- **Kerf Line.** The scan offers three blocks, each a line of 4–7 segments with cracks, veins and pockets marked. A block's work is cut energy × tonnes, spread along the line, and a stretch along a crack costs a quarter. Progress = absorbed MW × efficiency (1 in the window, 0.4 overdriven, 0 in soak or dross) × the bend. The first glaze on a segment adds a bypass of half its work. Overdriving past a pocket bursts it: steam at the tug, a kick to the rock. The last segment frees the block, and `BlockFreed` reports the cut: tonnes, grade, hit point, beam direction, 2 s of push (kN·s), sloppiness (the share of firing time out of the window), the face's instability, and whether the stock 1 µm head shattered ice. Shattering keeps 85% of the block; rocks gives it the extra tumble.
- **Despin and Catch.** While the trigger is held, the beam fires 0.5 s pulses every second at an aim offset on the block. An aim past the block's corners fires no pulse, and `CutterState.blocked` says `offTarget`. A trigger still held from the cut fires nothing until the cutter's own aim arrives. The `BlockView` carries rocks' recommended aim (`despin_aim`), which the auto-cutter fires at and the cutter's screen draws as the reticle. The job ends with `Despun` below 0.05 rad/s, or `OutOfReach` past 100 m. With no aim (the spin lies along the line of sight), the auto-cutter holds fire and the readout says to move round.
- **Crazing (ice only).** An 8 × 8 grid of 2.5 m cells. The cell under the beam heats by the same ΔT formula, and the others cool at 0.3/s. An edge cracks after its temperature difference has beaten about 5 K (less with microcracks) for about a second. A cell held by at most one intact edge is loose. The face counts as cracked at 75% loose, but the cutter can keep crazing to loosen more: it's reported when the cutter calls it done (`finish`, refused under 75%), or by itself once every cell is loose. Rastering fast only warms the face, while a 2 s checkerboard works. A pocket bursts at 25 K.
- **Automation.** With the cutter seat empty (`auto`), the auto-cutter runs Kerf Line mid-window at 60% speed and fires despin pulses at rocks' aim. The auto-crazer works the same checkerboard with no look-ahead, a 2 s pulse per cell then 1.3 s to re-aim, and calls the face done at 85% loose.

## API

- `Cutter::new(Head)`, with public `head` and `auto` (automation covers an empty seat).
- `Head { power, laser, aperture, beam_quality, jitter, pulsed, focus_tracking }`. Upgrades change it: power, the 2 or 3 µm laser, `pulsed: true` and `focus_tracking: ADAPTIVE_FOCUS`. Methods: `STOCK`, `band`, `window`, `spot_at`, `focal_depth`, `rayleigh`, `clearing_reach`, `min_spot`.
- `set_controls(Controls { firing, power, sweep, spot, focus, aim, cell })`: ignores non-finite values and clamps the rest.
- `scan(&Face) -> Scan { resistance, crack_density, instability, grade, band, kit: Ready | BeyondKit, blocks }`, and `plan(material, tonnes, grade, segments) -> BlockPlan` with `estimate` and `band`.
- `start_kerf(rock, &Face, plan)`, `start_despin(block)`, `start_crazing(rock, &Face)`. They return `Result<(), Refusal>` where a refusal is possible.
- `finish() -> Result<Event, Refusal>`: the cutter calls a crazing job done. It returns `FaceCracked`, or refuses with `NotCracked` (under 75% loose) or `NothingToFinish`.
- `step(dt, &Conditions { head, target, transmission, loop_heat, power_cap }, Option<&BlockView>) -> Vec<Event>`.
- `pulse_impulse(material, &Conditions)`: one full-power despin pulse, kN·s, for rocks to size its aim.
- `readout() -> &Readout`, `job()`, and `take_job()` / `resume(job)` to park a half-cut block or half-crazed face on its rock. Partial progress always counts.
- `BlockView { id, material, position, spin, radius, tonnes, despin_aim }`, filled by the world from rocks.
- `Material::typical_grade()` and `Material::standard_tonnes(tonnes, grade)`: what a block counts for on the board.
- Helpers: `auto_controls`, `push_response` (the readout's rough ghost of a pulse) and `Face::typical(material, seed)`.
- Events: `Push`, `SegmentCut`, `Glazed`, `BlockFreed { rock, material, tonnes, grade, at, direction, push, sloppiness, instability, shattered }`, `Despun`, `OutOfReach`, `FaceCracked { rock, at, area, loose, burst }`, `WasteHeat`, `Fouling`, `Ejecta`, `CurrentSpike`.

**Contracts with the other drafts.** Each draft keeps its own copy of the events it exchanges (systems README, seam 5):

- `BlockFreed` maps onto `rocks::BlockFreed` field by field, with rock → parent, tonnes → mass and at → point. A test in rocks.rs runs the real cutter against the real rocks from cut to catch.
- `FaceCracked` carries `loose` (the share loose when reported, 0.75–1) and `burst` (steam bursts during the job: pockets that burst, and cells overheated until they boiled). The harvesters turn them into a site's yield.
- `BlockView.despin_aim` is `rocks::Block::despin_aim` along the beam, for a pulse of `pulse_impulse`.

## In `World::step`

- **Fields.** `Ship` gains `cutter: Cutter`, and `mine_target` becomes the cutter's job. `mine()`, `mining_rate`, `Ship::mining` and `MINING_RANGE` go; `BEAM_RANGE` and each material's band replace the range. The hold fills only from catches (rocks' `Caught`).
- **Order:** `fly_ships` (nose on the spot; the pilot holds the standoff) → **cut** → `rocks.step` → maintenance → harvesters → `unload`, `refuel`, `advance_mission`.
- **The cut step.** For each tug with a job, it builds `Conditions` from the nose position, the spot (on the face, or the block's centre while despinning) and last tick's maintenance effects (`transmission`, loop heat, `cutter_power`). While despinning it builds the `BlockView` from rocks' block, with `despin_aim = block.despin_aim(block.position − head, cutter.pulse_impulse(material, &conditions))`. It calls `step` and routes the events:
  - `BlockFreed` → `rocks.free_block` under a new id;
  - `Push` → `rocks.push` (a parent ignores it) or `rocks.despin` for a block;
  - `FaceCracked` → `rocks.crack_face(rock)`, then the harvesters;
  - heat, fouling, ejecta and spikes → maintenance.
- **Automation.** `auto` follows whether the cutter seat is empty.
- **Fine-pointing.** While the beam fires, the world caps the tug's station-keeping at the fine-pointing limit, `rocks::FINE_POINTING_ACCEL` (0.15 m/s²), because harder jet firing shakes the beam off the spot (decided 2026-11-19). Flying is unaffected. A rock that needs more than that to turn with is a lathe rock (`rocks::ParentRock::cut_style`): the tug holds still and takes one pass per rotation. That cap is the world's existing station-keeping, limited while firing; no new world code.
- **Leaving a rock** takes the job and parks a `Kerf` or `Crazing` on the rock (rocks' per-rock cut state). `clear_controls(Seat::Cutter)` clears the controls, not the job.
- **Commands** from the player who works the cutter seat (the same rule as `set_input`): `Command::Cutter { player_id, controls }` and `Command::CutterJob { player_id, job }`. A job request is `Scan { rock }`, `Kerf { rock, block }` (an index into the last scan), `Despin { block }`, `Craze { rock }` (refused if the rock has no face left), `Finish` (calls a crazed face done) or `Stop`.
- **Standard tonnes.** For each caught or recovered block, the board counts `Material::standard_tonnes(mass, grade)`.

## Protocol (as drafted; what landed is under In the game)

- `ClientMsg::Cutter { firing, power, sweep, spot, focus, aim, cell }`, sent at the input rate. It replaces `Input.mine`.
- `ClientMsg::CutterJob { job }`, as above, including `finish`.
- `ShipState.cutter: CutterState`, the `Readout` fields: mode, regime, charge, window, lineEnergy, lineBand, spot, focalBand, standoff, band, progress (the loose share while crazing), segment, quality, glare, spin, axialSpin, spinAfterPulse and aim.
- `ServerMsg::Scan { rock, resistance, crackDensity, instability, grade, band, kit, blocks }`, sent to that tug's crew. Each block has tonnes, grade, time, band and segments (length, crack, grain, pocket). Once face maps are generated from the seed on both sides, only the verdict needs to cross the wire.
- While crazing, the 64 cell temperatures and the cracked edges go to that tug's crew.
- Snapshot `cutterEvents` for sound and effects: SegmentCut, Glazed, BlockFreed, Ejecta, CurrentSpike, FaceCracked (with its loose share).
- `Rules.miningRange` becomes `beamRange`.

## Client UI

- **Laser camera** on the cutter's screen, with the Kerf Line cut view in focus mode. It shows the line, with segments marked crack, solid, vein or pocket, the spot and its progress along the line, and glaze scars.
- **Cut gauge.** Line energy on a log scale, with the band drawn at the current power and spot. The regime is shown as a word plus a second cue. A focus dial with the spot size beside it.
- **Pilot's HUD.** The standoff tape shows the optimal band, and the focal band as a narrower bracket inside it (wider with adaptive focus).
- **Despin view.** The block's spin vector, rocks' aim as the reticle, a rough ghost of the spin one pulse at the cutter's own aim leaves, and a "move round" cue when there is no aim.
- **Crazing view.** An 8 × 8 heat map with cracks and the scan's pockets, the loose share against 75% (and the auto-crazer's 85%), and a FINISH control that lights at 75%.
- **Scan card.** Three blocks with tonnes, grade, time, band and the kit verdict. The laser camera dims as glare rises.

## In the game (2026-11-21)

- **Every crewed tug's cutter steps every tick,** docked tugs' excepted. Alone in a tug, the auto-cutter is on by default and **C** toggles it. The seat you sit in decides your keys: from the cutter seat you cut by hand while the flight computer holds the tug. The controls reset, with the beam off, whenever the auto-cutter flips or the seat changes hands.
- **Jobs** come as `ClientMsg::CutterJob`:
  - **scan** a rock within `BEAM_RANGE` and the laser's arc, its face anchored at the surface point nearest the cutting head and seeded by the rock and its `blocks_taken`. Each block is clamped to what the rock has left;
  - **kerf** one of the scan's blocks, named with its rock so a stale pick is refused. A new cut starts from the auto-cutter's mid-window settings, and the block it frees goes straight to Despin;
  - **despin** a free block, **stop**, and **auto** on or off.
- **Settings** come as `ClientMsg::Cutter { firing, power, sweep, spot, focus, aim }`, sent when they change. A hand on the despin aims with the line of sight, so a player who looks away from the block can't hit it.
- **The beam pauses** while the face has turned more than 5° past the tug's horizon, the spot is past the beam's reach or outside the arc, the rock is spent, the other tug has cracked the face under a kerf, or the pilot boosts. The cutter still steps, with no power, so its gauges stay live and a despin can end; `CutterState.blocked` says why. Spin-match and lathe follow from this with no special code.
- **On the wire:** `ShipState.cutting` (`CutterState`: the readout, the settings in force, which scanned block is being cut and the station acceleration), `ServerMsg::Scan` when a scan changes (segments as a length and crack, vein and pocket flags, without their work), and cosmetic `MiningEvent`s in the snapshot of their tick.
- **The cab's screens and windscreen** show the cut ([cockpit-ui.md](../cockpit-ui.md#what-the-cab-shows)): the scanned blocks, the cut line with its regime, charge and line energy, crazing, the despin, and the pilot's distance to hold. The cutter's Left screen has the beam's four settings, and the camera on the cutting head shows on the Camera screen. The beam is invisible; its spot and plume change with the regime and the material.
- **Crazing** (since 2026-12-24) starts on the face the tug last scanned, with `CutterJob::Craze { rock }`, and ends with `CutterJob::Finish` from 75% loose. A hand on the beam aims at a cell (`ClientMsg::Cutter.cell`); the auto-crazer works the checkerboard. The cracked face goes to the [harvesters](harvesters.md#in-the-game).
- **A weak beam** makes the auto-crazer stay on each cell for longer, by the square of the power lost to a dirty window, a hot coolant loop or a short bus: 92 s for a face at full power, 149 s at 70%.
- **The tug's systems** take the cutter's heat, fouling, ejecta and current spikes, from every job, crazing included ([maintenance.md](maintenance.md)). The auto-cutter and the auto-crazer hold fire once the heat sink is 90% full, where the laser derates, and fire again once the sink is down to 75% and its light goes out. Meanwhile the beam's blocked reason is `Cooling`, and the windscreen and the Main screens say that the auto-cutter waits. A hand on the beam can fire on, but on nickel-iron the beam a full sink allows clears no metal and keeps the sink hot.
- **Noticed in play:** a clean cut on ice frees a block at 0.03 rad/s (rocks' `CLEAN_SPIN` × `SHATTER_SPIN`), under `DESPUN_SPIN`, so the despin ends at once and Despin only shows after a sloppy cut. The auto-cutter fires only while rocks offers an aim, so a block whose spin lies along the beam needs the pilot to move round it, more than once if the tumble carries the spin back along the new line of sight.

- **Times** (since 2026-12-27) come from `cutter/forecast.rs`, which plays the cut ahead: the auto-cutter's pace when it has the beam, the heat sink from where it stands now, the rests while the sink cools, and a window that dirties on the way. A scanned block's `time` and `CutterState.timeLeft` hold that forecast, and both are empty when the beam would never get through. The shown number moves in steps of 5 s (1 s in the last half minute), and only once the forecast is a whole step away, so the number doesn't flicker. In tests that play the cut, the times hold to within 15% for stock and 400 kW, a cold and a hot sink, by hand and with the auto-cutter.

## Tuning values

`CUT_RATE_BEND` 600 · cut energy per tonne: ice 40, Fe-Ni 125, PGM ore 70 ([A]), carbonaceous 60 MJ/t (tuning) · crack work 0.25 · overdrive efficiency 0.4 and push 4× · glaze bypass 0.5 · pulsed window 1.5× · jitter 40 µrad · `ADAPTIVE_FOCUS` 0.75 (focal band 4×) · sweep 0.1–200 m/s, spot up to 1 m · release: 2 s of push, shatter keeps 0.85 · despin pulses 0.5 s every 1 s, done at 0.05 rad/s · crazing growth 0.6/s, cooling 0.3/s, pockets at 25 K, counts at 75% loose · auto-crazer: 2 s pulse and 1.3 s re-aim per cell, done at 85% · fouling 0.029 of a clean optic per GJ of beam at 20 m and stickiness 1 (about 11% per stock nickel-iron block from 40 m) · ejecta 0.1, 0.5 and 0.3 per s at the band's near edge · current spikes 0.05/s at full strain · scan: 15–35 t blocks of 4–7 segments of 2–6 m, 30% of PGM segments on veins.

The release speed, stored stress and tumble moved to rocks with seam 3; see [rocks.md](rocks.md).

## Decisions (2026-11-19)

1. **The cut-rate bend.** The cutter alone applies the 600× bend; rocks takes its impulses, and maintenance takes its heat and fouling. It isn't a time scale (nothing in the game runs fast), so `MINING_TIME_SCALE` is renamed `CUT_RATE_BEND`. Done.
2. **Ownership:** rocks owns a freed block's release velocity and the despin aim. Done: `BlockFreed` reports the cut (push, sloppiness, instability, shatter), the cutter's own release speed, spin and `despin_aim` are gone, and despin reads the aim from `BlockView`.
3. **Compression and power:** the bend stays fixed. A 1 MW head frees a block in seconds, and heat is the price: it fills the sink in under two blocks, so it needs the heat upgrades. Done (nothing to change here).
4. **Cut energy follows the physics:** ice 40, PGM ore 70, nickel-iron 125 MJ/t (carbonaceous stays 60). With absorptance (dark ore 0.9, ice 0.4, metal 0.35 at 1 µm), a stock cut takes about 17 s for 25 t of ice, 22 s for 20 t of veined PGM ore and 87 s for 25 t of nickel-iron. Done.
5. **Metal's focal band** stays ±1.4 m stock. The pilot holds roughly and the cutter refocuses. **Adaptive focus** is a new upgrade: done as `Head::focus_tracking` (0.75 widens the band 4×).
6. **Steering:** the server keeps the spot on the line. The cutter's skill is holding the charge window. Done (as drafted).
7. **Crazing is ice-only.** An empty cutter seat gets an **auto-crazer** at about 60% of a skilled cutter's pace, like the auto-cutter. Done (62%, tested).

**Also decided:**

- **Crack quality counts.** A face counts at 75% loose; the cutter can craze on and calls it done, or it reports itself at 100%; the auto-crazer stops at 85%. `FaceCracked` carries `loose` and `burst`. Done here; the yield (about a third more at 100%, less for bursts) is the harvesters'.
- **Pulsed mode** is an upgrade. Done: `Head::pulsed` already models it.
- **Fine-pointing:** while firing, station-keeping is limited to about 0.15 m/s² (`rocks::FINE_POINTING_ACCEL`). Documented above for the world to apply; nothing to code here.

**Noted while reworking.** With the stock checkerboard, crazing on from 75% to the whole face costs only about 15 s more (49 s against 64 s). If a third more water should cost more than that, slow the last cells (tuning, with the harvesters' yield curve).
