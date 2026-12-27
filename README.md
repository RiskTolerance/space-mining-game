# Space Sim

Co-op multiplayer space sim. Authoritative Rust server, three.js client, WebSockets in between.

## The game

Near-future hard sci-fi: no aliens, no energy weapons, ships built like flying skyscrapers. Up to four players crew two mining tugs, a pilot and a cutter in each, out of an Earth expedition ship, the **EEV Meridian**, which is parked at the edge of an asteroid belt and can't move on until it's resupplied.

**The mid belt.** Play starts at the voyage's second stop. The Meridian needs three things:

| Resource    | Where                                 | Why                               |
| ----------- | ------------------------------------- | --------------------------------- |
| Water ice   | Bright rocks, closest to the ship     | Reaction mass, and tug propellant |
| Nickel-iron | Rusty rocks, through the middle       | Structural metal for repairs      |
| Platinum    | Dark rocks with bright veins, deepest | Drive and electronics parts; rare |

Each stop starts with the tugs docked nose down in the Meridian's ventral bay. The pilot launches with **L**: the berth lets go and pushes the tug gently out of the bay's mouth. To dock again, fly back to the bay. There is no dock button: a tug's own berth catches the tug once its nose or tail is in the bay's mouth and it's slower than 5 m/s, whichever way it's pointing, then turns it nose out and draws it in. A berth leaves a tug alone while its pilot is thrusting out of the bay. A docked tug stays until its pilot launches. If the other tug is being drawn in across the way out, the berth refuses the launch, and the pilot's Main screen says so.

Mining is cut and capture. The pilot brings the tug within 100 m of a rock and holds it there while the cutter scans the face (**V**) and picks one of three blocks (**1–3**). The beam runs along the block's cut line, and the cutter's job is to keep the face's charge in the material's window with the beam's power, sweep, spot and focus. Too cold and the face soaks the heat away; too hot and stone glazes, metal spatters and ice boils. Nickel-iron also needs a tight, bright spot, so past about 43 m the stock head can't cut it at all. The laser is invisible: what shows is its spot and what comes off the face. When the last segment goes, the block breaks free, drifting and tumbling. The cutter despins it with pulses aimed off its centre, and the pilot catches it on the open cargo deck, slowly and with its corners barely turning. A sloppy cut frees a tumbler, and a block whose spin lies along the beam can't be despun from where you are, so the pilot has to move round it. Rocks spin, so a cut pauses while its face is turned away. They never shrink either: each block leaves a scar. Alone in a tug you fly while the auto-cutter cuts and despins (at about 60% of a skilled hand's pace); take the cutter seat (**Tab**) to cut by hand while the flight computer holds the tug. The departure board counts standard tonnes: a block's mass scaled by its grade against the material's typical grade, so a rich block counts for more than it weighs. Fill the tug's 60 t hold, and fly back to the Meridian's ventral bay: in the bay or just under it, cargo unloads and the tanks refill automatically. Nothing in space slows you down, so the tug's flight computer does: it holds the velocity you steer for and brakes to a stop when you let go. It also caps your speed at what full thrust can stop in under two seconds. Every burn, braking included, spends propellant. The tug's whole mass (hull, propellant and cargo) sets how hard it accelerates, so a full hold makes it sluggish and slower. Press **X** to switch the computer off for raw thrust where momentum carries. To line the tug up without thrusting, hold the right mouse button (or **Z**) and the nose swings to where you look; **Q** and **E** roll the tug at any time. The tug keeps the roll you give it until its next launch; a tug you never roll comes level by itself as it turns. Run the tanks dry and cold-gas thrusters will only crawl you home.

Water comes from ice faces, not from the hold. A departure needs kilotonnes of it, so the cutter crazes a whole face of an ice rock instead of cutting a block: scan it, press **4**, and heat every other cell of the grid until the ice between them cracks. From 75% loose, **4** again calls the face done, and crazing on is worth up to a third more ice. The Meridian's eight drones then fly out at 0.25 m/s to scoop up the loose ice, 15 t at a time. They need days for it, so their water arrives while the crew waits ([harvesters.md](docs/design/systems/harvesters.md#in-the-game)).

The tugs wear as they work. Cutting coats the laser's window, heats the coolant and throws fragments, and faults follow: a dirty window, a tripped or shorted breaker, a radiator leak, a hole in the cabin, a jet that sticks on. Five lights at the top of the view say what the tug's sensors know, which is never the cause, and **M** opens the panels where the crew finds the cause by isolation and fixes it or works round it. Either seat works every panel, so a player alone can do all of it, one thing at a time. The Meridian's bay finishes the job while a tug is docked, and every wait overhauls both tugs ([maintenance.md](docs/design/systems/maintenance.md#in-the-game-2026-12-24)).

The Meridian leaves when her crew decides to. Each line on the departure board has a floor, the least she can leave with, and a target, enough to arrive on time and owe nothing. With every crewed tug docked, press **B** for the board and vote. Waiting skips days at once: the Meridian's drones bring in the ice of the cracked faces until those run dry, but water's target rises, the belt spreads (up to 2.7 times as wide) and the 60-day burn window runs down. The board shows what any wait would bring before anyone votes. Leaving below a target costs the next stop: borrowed shield water, a late arrival or a bigger target there. Both votes need every connected player. A vote can pass without a player who has been idle for two minutes, but only after a 10 s count that everyone aboard sees, and any key or mouse movement from the idle player stops the count. When the window closes the Meridian burns regardless, and below a floor that ends the expedition. The metal and ore targets are interim ones that one to four players can haul by hand ([burn-window.md](docs/design/systems/burn-window.md#in-the-game)).

Between stops the crew shops. What the crew brought home over the targets buys upgrades for both tugs, such as a stronger cutter, bigger tanks or a lidar that reads a rock from 600 m, and the lab works through a research queue as the days pass. Anyone can buy; the next stop starts once everyone votes for it. **U** opens the same screen during a stop, for the research queue, spare parts and the vote for a new expedition. The server saves the expedition after every change and picks it up again after a restart, and an empty server waits for its crew ([campaign.md](docs/design/systems/campaign.md#in-the-game)).

The top line of the cab's Main screen tells each player what the rest of the crew does: who joins, leaves or changes seats, what a crewmate buys or repairs, and what a tug delivers. Players who reload the page, lose the connection or live through a server restart get their own seat back while it is still free ([campaign.md](docs/design/systems/campaign.md#coming-back-to-a-seat)).

## Getting started

Requires Rust (stable, edition 2024), [Bun](https://bun.sh) 1.4+, and Node 24 (Vite+ runs its tools on Node).

```bash
bun install
bun run dev
```

Then open http://localhost:5173. Open more tabs for more crew (up to four; a fifth is told the crew is full and retries every few seconds). Players fill Tug 1 (pilot, then cutter) before Tug 2. An empty tug waits in its berth in the Meridian's ventral bay, and whoever boards it starts there.

| Input       |                                                                                 |
| ----------- | ------------------------------------------------------------------------------- |
| Mouse       | Look around from your seat (click the view to capture the mouse; Esc frees it)  |
| **W A S D** | Fly toward where you look (the tug turns its nose to match)                     |
| **R / F**   | Thrust up / down                                                                |
| **Q / E**   | Roll the tug left / right; a quick tap rolls it 1.5°                            |
| Right mouse | Hold to turn the tug where it is, nose to where you look (**Z** does the same)  |
| **Shift**   | Burn harder (3× thrust and speed limit, 3× propellant a second)                 |
| **X**       | Flight assist on/off (off: raw thrust, no braking, no limit)                    |
| **L**       | Launch from the berth, while docked (pilot)                                     |
| **B**       | Departure board, while docked: wait or leave (its own keys are on the board)    |
| **U**       | The shop between stops; research, spare parts and a new expedition at any time  |
| **V**       | Scan the rock you're looking at (cutter)                                        |
| **1 2 3**   | Pick a scanned block and start the cut (cutter)                                 |
| **4**       | Craze the scanned ice face for the drones; again to call it done (cutter)       |
| **Space**   | Fire the beam; on a freed block, despin pulses where you look (cutter)          |
| **C**       | Auto-cutter on/off (on by default when you're alone in a tug)                   |
| **G**       | Despin the free block nearest the deck (cutter)                                 |
| **Bksp**    | Stop the cut (cutter)                                                           |
| **W / S**   | In the cutter seat: beam power                                                  |
| **A / D**   | In the cutter seat: sweep speed                                                 |
| **Q / E**   | In the cutter seat: spot size (Q tighter)                                       |
| Wheel       | In the cutter seat: focus distance                                              |
| **M**       | The tug's systems: warnings, gauges and repairs (each panel shows its own keys) |
| **H**       | The next camera on your Camera screen                                           |
| **N**       | The cabin's lights up or down                                                   |
| **K**       | Show or hide the list of keys                                                   |
| **Tab**     | Switch seats in your tug (swaps with whoever sits there)                        |
| **T**       | Change tug: take a free seat in the other one, at the Meridian                  |
| `` ` ``     | Debug overlay                                                                   |

`bun run dev` runs the Rust server on `:3000` and the Vite+ dev server on `:5173`. The dev server proxies `/ws` to the Rust server, so the client always connects same-origin. The client reconnects automatically while the server is compiling or restarting.

## Commands

|                           |                                                                                                                                                          |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `bun run dev`             | Server + client with hot reload (client only; restart the server for Rust changes)                                                                       |
| `bun run check`           | Rust format check, tests and clippy, `vp check` (format, lint, type check), svelte-check, the client's tests, and that the rock surface table is current |
| `bunx vp check --fix`     | Auto-fix formatting and fixable lint issues                                                                                                              |
| `bun run gen:protocol`    | Regenerate the TypeScript protocol types from Rust                                                                                                       |
| `bun run gen:rock-shapes` | Regenerate the server's table of asteroid surfaces from the client's rock shapes                                                                         |
| `bun run build`           | Release server binary + client bundle in `client/dist`                                                                                                   |
| `bun run start`           | Run the release server; it serves `client/dist` at http://localhost:3000                                                                                 |

## Toolchain

- **Bun** is the package manager and script runner (`bun.lock`, root `package.json` workspace).
- **[Vite+](https://viteplus.dev)** is the frontend toolchain behind the `vp` CLI: the Vite dev server and build, Oxfmt formatting, Oxlint linting and type checking. Workspace-wide settings live in the root `vite.config.ts`; the client's dev/build config is `client/vite.config.ts`. `vite` resolves to Vite+'s bundled core through the catalog and override in the root `package.json`.
- **[Svelte 5](https://svelte.dev)** (runes, no SvelteKit) renders the UI and **[Tailwind CSS v4](https://tailwindcss.com)** styles it. Both are Vite plugins in `client/vite.config.ts`. Design tokens (colours, fonts, animations) live in the `@theme` block of `client/src/style.css` and become utilities like `text-ink` or `bg-panel`.
- `vp check` covers `.svelte` files too: Oxfmt formats them and sorts Tailwind classes (`fmt.svelte` and `fmt.sortTailwindcss` in the root `vite.config.ts`), and Oxlint lints their scripts. TypeScript inside `.svelte` files is checked by **svelte-check**, which `bun run check` runs after `vp check`.
- A **pre-commit hook** (`.vite-hooks/pre-commit`, installed by `bun install`) runs `vp check --fix` on staged files. When `server/src/protocol.rs` is staged, it also regenerates the protocol types and fails if they weren't staged with it (`scripts/check-protocol.sh`).
- Rust is formatted by `cargo fmt` at 120 columns (`rustfmt.toml`); `bun run check` fails on unformatted Rust.
- The `vp` CLI is installed locally. Run it with `bunx vp …`; the global Vite+ installer isn't needed.

## Layout

```
server/src/
  main.rs          config, router (/ws, /health, static files), shutdown
  net.rs           one reader + writer task per WebSocket
  protocol.rs      every wire message; the source of truth for both sides
  game/mod.rs      fixed-tick game loop; owns all state; crew cap, field resync
  game/world/      the simulation. mod.rs: state, step order and messages; then a module per system:
                   ship.rs, crew.rs (players and seats), flight.rs (thrust, collisions), turning.rs
                   (where the nose points, and the roll), jets.rs (what the manoeuvring jets do, for the
                   client to show), impacts.rs (blows to a hull, reported as events), contact.rs (a tug's
                   hull against the Meridian's), deck.rs (the blocks aboard a tug), docking.rs (berths,
                   launching, unloading, refuelling), berthing.rs (the way a berth draws a tug in),
                   mining.rs (each tug's cutter, blocks and catches), mission.rs (a stop's phases, from
                   arrival to the next one), window.rs (the departure board, skipped time, and the hooks
                   for systems that join them), upkeep.rs (the tugs' systems, their repairs, and who is
                   told about them), shop.rs (the shop between stops, research, and the votes there),
                   outfit.rs (what the upgrades make of a tug), returning.rs (players who come back to
                   their seats), news.rs (who is told what the crew did)
  game/burn_window.rs  a stop's window: days, waits, floors, targets and votes
  game/campaign.rs     the voyage: stage plans, what a departure costs, upgrades, research and spares
  game/mid_belt.rs     the interim amounts the mid belt plays on, what the shop offers, and the prices
  game/ballot.rs       a vote of the whole crew, by the departure board's rules
  game/tally.rs        when any vote passes, and the count before one passes without an idle player
  game/saves.rs        the saved expedition: reading, writing, and setting a bad file aside
  game/rocks.rs    spinning rocks, scars, freed blocks: their flight, despin aim and catch
  game/cutter.rs   the beam: scan, Kerf Line, Despin, the charge window and the auto-cutter
  game/maintenance.rs  a tug's systems, hidden faults and the fault director, repairs, and the bay's jobs
  game/field.rs    seeded asteroid belt generation
client/src/
  main.ts          wires everything together; the order of a frame's work
  net/             connection (reconnect, RTT), the token that gives a seat back, codec, protocol/
                   (generated)
  game/            the session (connection and what's learned over it), controls and actions → messages,
                   the cab's controls, snapshot interpolation, asteroid field store, targeting, crew
                   seats, which manoeuvring jets fire, how hard a blow feels, where blocks lie on a
                   tug's deck, the cutter's settings, the news of the crew, building the HUD's state,
                   resource names/colours
  audio/           the tug's sounds, all made in code (docs/design/sound.md)
  render/view.ts   renderer, first-person camera, floating origin, frame timing
  render/          the cockpit, its clickable parts and focus camera, ships, mothership, procedural
                   asteroids and their scars, freed blocks and the ones on a tug's deck, drive plumes,
                   jet puffs, the cutter's spot and plume, particles, the cab's shake, backdrop, the planet
                   in the sky
  input/           keyboard, captured mouse, and who has them (flying, a panel or a text field)
  ui/              Svelte HUD: App.svelte and its panels, the tug's systems (systems/), the shop (shop/), the marker layer,
                   state.svelte.ts (the game ↔ UI bridge), actions.ts (what the UI can ask of the
                   game), markers.ts (screen projection)
  dev/             development-only stand-ins (?demo), left out of builds
assets/            Blender sources for the glTF models in client/public/models
```

## How it fits together

```
browser                                   server
───────                                   ──────
Keyboard ─► Input{thrust} ──── ws ────► net.rs reader ─► Command ─┐
                                                                 ▼
View ◄─ SnapshotBuffer ◄── Snapshot ◄── ws ── net.rs writer ◄── game loop (30 Hz)
        (interpolates ~100 ms behind)                            owns World
```

- **The game loop owns everything.** It runs in one task at 30 Hz. Connections send it `Command`s over a channel and never touch state directly, so there are no locks and every change lands on a tick boundary.
- **Snapshots are full state, every tick,** except for asteroids. Each snapshot is serialized once and fanned out to all clients. A slow client misses snapshots rather than holding up the tick.
- **The asteroid field is sent once, then as changes.** Rocks don't drift, so a client gets the whole field (`Field`) when it joins when a stop starts and after each wait, and each snapshot lists only the rocks that changed that tick (a block cut free, a new scar). Each rock turns at a fixed rate from an angle given at a tick, so every client turns it in step without updates. A client that misses a snapshot is flagged and sent the whole field again, so it can't drift out of step.
- **Freed blocks are entities,** in every snapshot with their spin. **Scans** go out only when they change (`Scan`, and in `Field` for a resync), since a scan is a few kilobytes. **Mining events** (a segment cut, a block freed, a catch, a hull struck) ride in the snapshot of their tick and play on the client's delayed clock; they're for effects only, so a client that misses one loses nothing.
- **A tug's systems are private.** Snapshots say nothing about them. Each player gets their own `Systems` message about ten times a second, with only what that player may know, and never where a fault is ([maintenance.md](docs/design/systems/maintenance.md#protocol)).
- **The client renders the past.** It estimates the server clock from snapshot arrival times and draws about 100 ms behind it, interpolating between the two surrounding snapshots. The client predicts your own tug's turning and rolling (`client/src/game/attitude.ts`, by the rule in `world/turning.rs`; `world/turning_script.json` holds the numbers both sides' tests check) but not its movement, so your tug answers thrust after a round trip plus that 100 ms delay; locally, the delay is most of it. While a berth holds your tug, or somebody else flies it, there is nothing to predict, so its attitude is the server's, interpolated like its position.
- **The UI reads state and sends actions.** The game loop stays imperative. Each frame `main.ts` writes plain snapshots into one reactive `Ui` object (`ui/state.svelte.ts`): HUD data about ten times a second, marker positions every frame. Svelte components render from that and nothing else, so they never import three.js or the network code, and the game never touches the UI's DOM. The other way, a component calls `ui.act(action)`; keys and the cab's switches send the same actions, and the game loop carries them out once a frame (`game/actions.ts`). [docs/design/cockpit-ui.md](docs/design/cockpit-ui.md) shows how to add an action, a cab control, a screen or a panel over one.
- **Floating origin.** The view draws everything relative to your ship, so world coordinates can get very large without losing float precision on the GPU. The server uses `f64` throughout.

## Protocol

`server/src/protocol.rs` defines every message. [ts-rs](https://github.com/Aleph-Alpha/ts-rs) generates matching TypeScript into `client/src/net/protocol/` whenever `cargo test` runs. After changing the protocol, run `bun run gen:protocol` and commit the generated files. A protocol change that breaks the client then fails `bun run check`. Bump `PROTOCOL_VERSION` in `protocol.rs` whenever a message changes shape: the server sends it in `welcome`, and a client generated from a different version shows a version-mismatch banner instead of misreading the wire. The generated files are excluded from formatting and linting.

Messages are JSON tagged unions (`{"type": "snapshot", ...}`) so they're easy to read in devtools. All encoding goes through `protocol::encode`/`decode` and `client/src/net/codec.ts`, so moving to a binary format only touches those two files.

## Configuration

Server environment variables:

| Variable          | Default                        |                                                                                                                                          |
| ----------------- | ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `BIND_ADDR`       | `127.0.0.1:3000`               | Listen address                                                                                                                           |
| `STATIC_DIR`      | `client/dist`                  | Built client to serve at `/`                                                                                                             |
| `RUST_LOG`        | `server=debug,tower_http=info` | Log filter                                                                                                                               |
| `FIELD_SEED`      | the clock                      | Seed for the first asteroid belt (each new stop adds one)                                                                                |
| `QUOTA_SCALE`     | `1`                            | Multiplies every amount on the departure board. Try `0.05` for a quick solo run                                                          |
| `CAMPAIGN_SAVE`   | `saves/campaign.json`          | The file the expedition is saved in. A saved expedition keeps the `QUOTA_SCALE` it began with. One server at a time can use the file     |
| `FAULT_DRILL`     | none                           | Faults to plant in each tug one after another, in place of the random ones: `film,short:sensors,leak:1:5` (`Director::drill` lists them) |
| `ALLOWED_ORIGINS` | none                           | Comma-separated page origins allowed to open the WebSocket besides the server's own host and loopback (for a client hosted elsewhere)    |

Client: `VITE_SERVER_URL` overrides the WebSocket URL (default: same origin, `/ws`).

## Models

Modelled in Blender and exported as glTF binary to `client/public/models/`: metres, nose toward -Z, +Y up (Blender: nose +Y, up +Z; the exporter converts). Each model's build script is its source; the `.blend` beside it is what the script last saved.

- **Tug: the Sidecar** (`assets/tug/build.py` → `tug.glb`, about 55k triangles), picked from the concept rounds in `docs/design/craft-concepts.md`; see `docs/design/sidecar-tug.md`. A crew module along the port side with the cab at its nose, an open cargo deck to starboard on the thrust axis, and twin drives under a radiator housing. Rebuild it in the live Blender (MCP) with `import runpy; runpy.run_path("<repo>/assets/tug/build.py", run_name="tug")["main"]()`, or headless with `Blender -b --factory-startup --python assets/tug/build.py`. Its materials are flat colours until the model is final.
- **Meridian: the Foundry layout** (`assets/meridian/build.py` → `meridian.glb`, about 121k triangles in 23 meshes), picked from the Meridian layout studies; see `docs/design/meridian.md`. 437 m long and 176 m across its radiators: the habitat and lander shoulders forward, the tank rig and radiators amidships, the drive aft, and the flight deck hung under the thrust axis, where the tugs berth nose down in a bay that opens downward. The build takes its geometry from the study's scene (`assets/concepts/meridian-layouts/meridian-layouts.blend`), so it needs that file; it runs headless only: `Blender -b --factory-startup --python assets/meridian/build.py`. Its materials are the study's flat colours.
- **Tug crew:** `crew.glb`, one seated crew member for the tug's seats, built by `assets/crew/build.py` (`docs/design/sidecar-tug.md`, "The crew figure"). The client seats one for every player aboard (`client/src/render/crew.ts`).
- **Harvester drone:** `clamshell.glb`, built by `assets/clamshell/build.py` ([docs/design/clamshell.md](docs/design/clamshell.md)). The client draws every drone from one copy of the model (`client/src/render/drones.ts`).

The client relies on these names:

| Model          | Named empties                                                                                                                           | Named meshes and materials                                                                                                                                                |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tug.glb`      | `DrivePort`, `DriveStarboard` (nozzle exits, a plume each), `Laser` (cutting head), `EyePilot`, `EyeCutter` (seated eyes), `CabinLight` | `Numeral01`, `Numeral02` (one shows per tug); `Harness · Pilot`, `Harness · Cutter` (hidden while the seat is taken); transparent materials are glass; emission is capped |
| `meridian.glb` | `Drive` (the nozzle exit: the departure plume)                                                                                          | none; running lights go at the hull's extremities                                                                                                                         |

The tug also carries `Drive`, `Dock`, `Capture` (the server's `CATCH_POINT`), `StowAft` and `StowForward` for later. The local player's own tug is drawn whole in the cockpit pass (`render/cockpit.ts`), so its interior is part of the model.

The server doesn't load models, but two shapes are generated for it rather than matched by hand. The Meridian's build also writes `server/src/game/meridian.json` (the tug berths, the delivery zone, and launch points that the server doesn't use) and `meridian_hull.bin` (a signed distance field of the hull on a 2 m grid, which tugs and blocks collide against); rebuild the three together. Asteroids are the other: it collides against a table of the client's 18 procedural rock shapes, generated from `client/src/render/rock-geometry.ts` by `bun run gen:rock-shapes` into `server/src/game/rock_shapes.bin`, and picks and sends each rock's shape. A tug collides with rocks as a box round the Sidecar's hull (`HULL_BOX_CENTRE`, `HULL_BOX_HALF`) and with freed blocks as four boxes that leave the cargo deck open (`HULL_PARTS`). Blocks are caught at the `Capture` anchor over the deck (`CATCH_POINT`), and the laser's range and arc are measured from its cutting head (`CUTTING_HEAD`); both go to the client in `Rules`. Keep them all in step with the model.
