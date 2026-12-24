# Rocks and blocks

First draft, 2026-11-19, reworked the same day to the user's decisions. Code: `server/src/game/rocks.rs`, wired into the world on 2026-11-21 (see [In the game](#in-the-game-2026-11-21)). It implements the rock-motion decision in [core-loop.md](../core-loop.md) §4 ("Two physics fixes the game needs"), the catch in §3–4, finite ice faces in §2 and swarm thinning during waits in §1. Numbers come from [asteroid-belts.md](../../research/asteroid-belts.md), [laser-mining-physics.md](../../research/laser-mining-physics.md) and [mining-gameplay.md](../../research/mining-gameplay.md) ("Despin and Catch").

## What it models

- **Parent rocks** spin about a fixed axis and never drift in real time (decided). Each has a **dynamic mass** (density × volume, near-real) apart from its **workable tonnage** (the clean blocks the cutter can free). Their radius never shrinks: a hold's worth of blocks is a few metres off a rock tens of metres across, so cuts scar, not shrink.
- **The spin barrier.** Monoliths under 200 m spin in 1 min to 2 h. Rubble piles (the 150–800 m landmarks) never beat √(3π/Gρ), about 2.4–3 h at their densities.
- **Lathe or spin-match.** Holding station off a spinning rock takes ω²(R + L). While the beam fires, the tug holds station only on its fine-pointing thrust (`FINE_POINTING_ACCEL`, 0.15 m/s²). If the rock needs more, the tug can't turn with it and cuts it like a lathe, one pass per rotation.
- **Ice faces are finite.** An ice rock offers one face per patch about 35 m across, by surface area. A cracked face yields no clean blocks, but the rock's other sides still do, so cracking one takes its share of the clean ice left.
- **Worked-out rocks stay.** With no clean tonnage and no face left, a rock is worked out: scarred and dim on the scan, still spinning and still an obstacle. Nothing removes a parent.
- **Freed blocks (this module owns their physics).** The cutter reports the cut, and the release is worked out here. A block is a rigid box of 1–60 t that keeps its parent's spin and the velocity of the spot it came from (ω × r), as any piece of a turning rigid body does. On top of that:
  - it pops off the face along the outward normal, at 0.05 m/s plus 0.3 m/s × the face's instability (stored stress);
  - it carries the beam's push, push ÷ mass along the beam, except any part into the parent: the rock holds a block pressed into its socket, and parents ignore pushes;
  - it tumbles at 0.02 rad/s plus 0.3 rad/s × the cut's sloppiness, 1.5× if the stock head shattered it out of ice, about an axis across the normal drawn from the block's id.

  It then drifts in a straight line and tumbles torque-free. Angular momentum is stored, so a tumble stays honest, including the intermediate-axis flip.

- **Push.** The cutter's impulse (kN·s, already on its cut-rate bend), applied as given at the hit point. Off-centre it also spins the block (L += r × J). A push on a parent moves nothing.
- **Despin aim.** `Block::despin_aim` picks where a pulse should land so that r × J runs against the spin across the beam, with the lever cut short so one pulse never overshoots. A pulse can only remove the spin across the beam, so a block spinning about the beam line needs the tug to move round. The world hands this aim to the cutter in its `BlockView`.
- **Catch, into the hold.** A slow, calm block within reach of a tug's catch cone is caught. Momentum is shared (perfectly inelastic) and the net takes up the spin. The world stows it in the hold at once (decided), so the cone feeds the hold. A caught block left in the cone rides with the tug, so a brief tow still works.
- **Lost blocks.** A free block that drifts more than 1 km past the swarm's longest semi-axis is gone.
- **Thinning during waits.** Days pass only while the docked crew waits, and then the swarm really drifts apart. `relay` scales every parent's offset from the swarm's centre, and the swarm's size, by the spread's growth. Nothing drifts in real time. Free blocks left in the field at a wait are fetched by the Meridian's drones.

## Key numbers

| Quantity           | Value                                                                     | Source                                            |
| ------------------ | ------------------------------------------------------------------------- | ------------------------------------------------- |
| Densities          | ice 0.92, nickel-iron 7.9, PGM ore 4.5, rubble 1.19–1.9 t/m³              | resources §5, laser note, belts note              |
| Dynamic ÷ workable | ice ~250×, PGM ~590×, nickel-iron ~1,650×                                 | research: today's tonnage is 300–2,000× too light |
| Catch              | under 0.5 m/s relative; corners under 0.25 m/s; within 3 m reach          | decided; see below                                |
| Block shape        | box 1 : 0.75 : 0.55; a 20 t Fe-Ni block is 1.8 × 1.4 × 1.0 m              | fragments run 1.2–2.5:1                           |
| Push scale         | none here: the cutter's `CUT_RATE_BEND` (600×) applies once               | decided 2026-11-19: one bend, owned by the cutter |
| Fine-pointing      | 90 s spin at 60 m from the centre takes 0.29 m/s²; the limit is 0.15 m/s² | laser note, flight note; decided 2026-11-19       |
| Faces              | one per 1,700 m² of surface: 1 on a 28 m ice rock, 3 at 40 m, 8 at 64 m   | decided 2026-11-19; area tuned                    |
| Spread             | 1.0 at window open, about 2.7 at its close                                | core loop §1, shared with the burn window         |

**Why 0.25 m/s at the corners.** Contact above about 1 m/s is a crash (research README). With 0.5 m/s of approach and 0.25 m/s of corner speed, the worst corner hits the net at 0.75 m/s. That lets a 20 t Fe-Ni block turn once every 30 s, and a 60 t ice block once every 90 s. Blocks off a slow rock after a clean cut come off calm; blocks off a 1 min spinner, sloppy cuts, shattered ice and off-centre pushes need despinning.

**The generated field** (seeds 0–4): 18 PGM rocks with 410–480 t workable (1.7–2× today's 240 t quota), 52 Fe-Ni with 3.0–4.3 kt, 48 ice with 5.3–7.7 kt. About one rock in six is a lathe rock at 40 m standoff and 0.15 m/s². The nearest ice is 570–950 m out; PGM sits around the core landmark, 1.0–1.6 km out.

**Faces in the generated field** (seeds 0–4, 240 ice rocks): 14 rocks have 1 face, 112 have 2, 50 have 3, 26 have 4, 17 have 5, 7 have 6 and 14 have 7. Every field runs 1–7 (the biggest possible rock, 64 m, would have 8), with 128–159 faces in all, about three a rock. A stage needs about nine, so the limit bites through distance and thinning rather than count.

**Releases in practice.** A clean stock cut on nickel-iron carries 2.7 kN·s of push: 0.11 m/s on a 25 t block if the beam runs across the face, nothing if it runs straight in. A face of instability 0.4 pops the block off at 0.17 m/s. Through the cutter, despinning a 25 t Fe-Ni block from 0.2 rad/s takes about three stock pulses, and a sloppily cut 20 t PGM block (0.32 rad/s) about 14.

## API

- `generate_field(seed) -> Field { swarm, rocks }`, a replacement for `field::generate`. `generate_gravel(seed, &swarm)` gives 2,500 decorative pieces that the server never simulates.
- `Rocks::new(swarm)`, `add_parent(id, rock)`, `swarm()`. World allocates every id.
- Cutter in: `free_block(id, &BlockFreed { parent, mass, grade, point, direction, push, sloppiness, instability, shattered })`, `push(&Push { target, point, direction, impulse })`, `despin(&DespinPulse { block, point, direction, impulse })`. Each returns whether it applied. Impulses come from the cutter in kN·s, already on its cut-rate bend; this module never scales them. `crack_face(rock) -> Result<faces_left, FaceRefusal>` when the cutter reports a cracked face (`NoSuchRock`, `NotIce`, `NoFacesLeft`).
- Waits: `relay(from_spread, to_spread) -> Vec<RockEvent>`. It ignores spreads that aren't finite and positive, or that shrink.
- Readouts:
  - `ParentRock::{velocity_at, station_speed, station_accel, cut_style, period, orientation, faces_total, faces_left, worked_out}`, and the fields `remaining`, `workable` and `faces_cracked`;
  - `Block::{angular_velocity, tip_speed, catch_check, despin_aim(push, impulse), radius, inertia}`. `catch_check` says why a catch would fail (`NoRoom`, `OutOfReach`, `TooFast`, `Tumbling`) for the HUD.
- `step(dt, &[TugView]) -> Vec<RockEvent>`: parents turn, free blocks fly and bounce off parents, caught blocks follow their tugs, catches happen, lost blocks go.
- Events out: `Caught { block, tug, resource, mass, grade, tug_velocity_change }`, `Lost { block, resource, mass }`, and from `relay` only, `Recovered { block, resource, mass, grade }`.
- Tugs: `collide_tug(&TugView) -> Δv` (a sphere bump that conserves momentum), `take(block) -> Block` (stow a catch), `towed_mass(tug)` and `release(block)` (only for a block still in the cone).

**Contracts with the other drafts.**

- **Cutter.** Each draft keeps its own copy of the events (systems README, seam 5). The cutter's `Event::BlockFreed` maps onto `BlockFreed` field by field, with rock → parent, tonnes → mass and at → point. The world builds the cutter's `BlockView` from a `Block`, with `despin_aim(block.position − head, cutter.pulse_impulse(..))`. A test module (`seam_with_cutter`) runs the real cutter against this one: a sloppy cut, the release, despin at this aim, the catch and the stow, and a crazed face counted with `crack_face`.
- **Burn window.** Spread is the swarm's size relative to window open (1.0 at day 0, about 2.7 at the close), as the burn window computes it by day. The world calls `relay(spread before the wait, spread after)`.
- **Harvesters.** A harvest site follows its rock's position after `relay`; the drones' trips get longer because the rocks really moved.

## In `World::step`

`World.asteroids: BTreeMap<EntityId, Asteroid>` becomes `rocks: Rocks`, and `field::generate` becomes `rocks::generate_field`. `Asteroid::radius()` (shrinking) gives way to the fixed `ParentRock::radius`, and `remaining` becomes workable tonnage. Proposed order:

1. `fly_ships`: as today, then `push_out` against each parent's radius, then `rocks.collide_tug(&view)` and add the returned Δv. While a tug's cutter fires, its station-keeping is capped at `FINE_POINTING_ACCEL`.
2. Cutter: its events go to `free_block`, `push`, `despin` and `crack_face`. Before `Craze` starts, check `faces_left() > 0`.
3. `rocks.step(dt, &views)`: add each `Caught` Δv to its tug, then `take` the block into the hold at once, counting `cutter::Material::standard_tonnes(mass, grade)` (mass × grade ÷ the material's typical grade). `Lost` is a HUD line.
4. At a wait: `rocks.relay(from, to)`, deliver each `Recovered` to the Meridian (also in standard tonnes), and resend the field (`take_field_reset`), since every rock moved.

`TugView.mass` and `hold_space` count anything still in the cone; `catch_point` is the world's to place (say the nose). Until the cutter exists, `mine()` can keep filling holds from `remaining`, so nothing breaks in between.

**Collisions:** tugs against parents (world, as now), tugs against blocks (`collide_tug`), and blocks against parents (here, against the moving surface of a spinning rock, worked-out rocks included). Not handled: block against block (rare with a handful of blocks), and blocks against the Meridian's hull (world could push them out like tugs).

**Open: the Meridian and a spreading swarm.** `relay` scales about the swarm's centre, 1,450 m out, so rocks on the Meridian's side move towards it. The nearest rocks (about 1 km from the centre) reach the Meridian at a spread of about 1.45, a quarter of the way through a window. The world has to keep the Meridian clear, for instance by having it stand off as the swarm grows (shift the whole field, or move the Meridian). That choice belongs with the world and the burn window.

## Protocol (as drafted; what landed is under In the game)

- **`EntityKind::Block`** in the snapshot's entities, with position, velocity and orientation.
- **`BlockState`** in every snapshot: `id`, `resource`, `mass`, `grade`, `halfExtents`, `angularVelocity` (to extrapolate the tumble between snapshots) and `towedBy` (rare, now that catches are stowed).
- **`AsteroidState`** gains `class` (monolith or rubble pile), `spinAxis`, `spinRate`, `baseOrientation`, `spinAngle`, `mass` (dynamic, for the scan), `facesCracked` and `workedOut`. `resource` becomes optional (landmarks have none). `radius` is fixed. The client can work out `facesTotal` from radius and resource, or it can be sent.
- **`Field`** gains `tick`, so the client can extrapolate each rock's spin angle as angle₀ + ω·(t − t₀), and the swarm's semi-axes. It's resent after each wait.
- **`Rules`** gains `catchSpeed`, `catchTipSpeed`, `catchReach` and `finePointingAccel`.
- `Caught`, `Lost` and `Recovered` can be inferred from `BlockState` appearing or disappearing; a one-shot message would help the HUD say why.

## What the client needs

- Spin every rock from axis, rate and angle, with no per-tick traffic. Rubble-pile landmarks need their own look (boulders, ridged tops, craters), scars on cut faces instead of shrinking, and crazed patches on cracked faces. Worked-out rocks stay, scarred and dim on the scan.
- Draw blocks as boxes (or a chunk mesh scaled to `halfExtents`), tumbled by extrapolating angular velocity.
- Lay out gravel from the field it receives (`client/src/render/gravel.ts`), drifting at mm/s, and again after each wait.
- HUD: relative speed against 0.5 m/s, corner speed against 0.25 m/s, the `catch_check` reason, rocks' despin aim as the cutter's reticle, faces left on an ice rock's scan, and for the cutter the cut style, station speed and acceleration at the current standoff against the fine-pointing limit, and the time per lathe pass.

## Tuning values

`CATCH_TIP_SPEED` 0.25 m/s · `CATCH_REACH` 3 m · `RELEASE_KICK` 0.05 m/s · `STORED_STRESS_SPEED` 0.3 m/s · `CLEAN_SPIN` 0.02 and `SLOPPY_SPIN` 0.3 rad/s · `SHATTER_SPIN` 1.5 · `BLOCK_BOUNCE` 0.3 · `BLOCK_PROPORTIONS` 1 : 0.75 : 0.55 · `DESPIN_LEVER_SHARE` 0.8 · `DESPIN_MIN_SINE` 0.2 · `FINE_POINTING_ACCEL` 0.15 m/s² · `FACE_AREA` 1,700 m² · workable shares (ice 0.4%, Fe-Ni 0.06%, PGM 0.17% of dynamic mass) · per-resource spread (PGM 0.22, Fe-Ni 0.3, ice 0.45 of the semi-axes) · swarm 2 × 0.6 × 4 km centred 1,450 m out · `LOST_MARGIN` 1 km · `SIZE_SLOPE` 1.8.

## In the game (2026-11-21)

- **The field keeps today's layout** (`field.rs`). `parent_from` turns each of its rocks into a parent with the same position, radius and tonnage: a monolith with a density × volume mass, and a spin drawn from its own salted stream so the layout doesn't move. `generate_field`, the relay and swarm thinning wait for the burn window.
- **Spin on the wire.** `AsteroidState` carries the spin axis, rate and base orientation, and the angle at the tick of the message. Every client turns the rocks itself, in step, and a snapshot lists only rocks that changed.
- **Scars.** Each freed block leaves a `CutMark` in the rock's own frame (the last 8 are kept and sent in `AsteroidState.cuts`). The client draws a fresh, smoother face ringed by the glazed kerf, which glows on stone and metal while it cools (`client/src/render/scars.ts`).
- **Rocks as drawn.** Each parent carries the client's asteroid shape it's drawn as (`shape`, picked by `shapes::shape_of` and sent in `AsteroidState`), and `surface_along` and `normal_along` read its surface from the generated table (`shapes.rs`). Scans anchor on that surface, blocks come free just off it and bounce off its faces, and tugs are kept off it at a few dozen probes round the hull. The collision `radius` stays the scale the rock is drawn at, so its furthest point is about 1.05 of it.
- **Collisions.** Freed blocks bounce off a tug's four hull boxes (`HULL_PARTS` in world/mining.rs), which leave the cargo deck open, and off the Meridian's spine and the landmarks (`push_blocks_out`). Blocks don't collide with each other yet.
- **The catch** is at the `Capture` anchor over the deck (`CATCH_POINT`): within 3 m, slower than 0.5 m/s, its corners slower than 0.25 m/s, and with room in the hold. Cargo fills by mass; the board's haul counts standard tonnes (`Material::standard_tonnes`), credited as cargo unloads.
- **Fine-pointing** is the world's: while a tug's beam is on its spot, its thrust is capped at `FINE_POINTING_ACCEL`. Boosting lifts the cap and pauses the beam.
- **Fixed after play:** blocks used to come free on the server's collision sphere, metres out from the rock as drawn on a shard's thin side (4.4 m against a 12.7 m sphere on one platinum rock). The rocks-as-drawn surface above replaced the spheres ([belt-rendering.md](../belt-rendering.md#rocks)). Still a sphere: the dynamic `mass`, and the station acceleration the cutter reads out.

## Decisions (2026-11-19)

The user settled this note's open questions:

1. **Parents ignore pushes:** listed in the core loop's §10 as accepted fiction. Done (as drafted).
2. **Worked-out rocks stay,** scarred, dim on the scan, still spinning and still obstacles. Done: nothing removes a parent, and `worked_out()` reads it.
3. **Grade counts:** the hold counts mass × grade toward the board. Targets are restated so a typical grade gives the old numbers. Done: `Caught` and `Recovered` carry grade, and the world counts `cutter::Material::standard_tonnes`.
4. **Station-keeping:** while the beam fires, the tug can hold station only on its fine-pointing thrust (0.15 m/s²), because harder jet firing shakes the beam off the spot. Flying is unaffected, and about one rock in six is a lathe rock. Done: `RCS_ACCEL` is renamed `FINE_POINTING_ACCEL`; the world applies the cap.
5. **The hold:** a caught block is stowed at once, so the cone feeds the hold. Done: the world calls `take` on each catch; a brief tow still works.
6. **Lost range:** past the swarm's edge plus 1 km, as drafted. Done; it grows with the swarm at each wait.
7. **Tumbling parents:** later, as a hazard tier (Hildas or Trojans). Deferred.
8. **Swarm thinning:** rocks really do move apart, but only during the crew's waits. Days don't pass while anyone is watching, so the world re-lays parent positions at the new spread after each wait (radially from the swarm's centre), and nothing drifts in real time. Done: `relay`, with free blocks recovered by the drones. Keeping the Meridian clear is open (above).
9. **Gravel:** the client lays it out itself (`client/src/render/gravel.ts`, from the field it receives). A `gravelSeed` can replace that later. Done (nothing here).
10. **Faces per ice rock follow surface area:** about one per 35 m patch, one or two on small rocks and up to six to eight on big ones. A cracked face yields no clean blocks; the other sides still do. Done: `faces_total`, `faces_left`, `crack_face`.

**Ownership (seam 3):** rocks owns a freed block's release velocity and the despin aim. The cutter reports the cut (point, direction, push, sloppiness, stored stress, shatter) and reads `BlockView`. Done, and tested end to end (`seam_with_cutter`).
