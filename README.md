# Space Sim

Multiplayer space sim. Authoritative Rust server, three.js client, WebSockets in between.

The game itself hasn't been designed yet. What's here is the plumbing: a fixed-tick server simulation, a typed protocol shared by both sides, and a client that renders interpolated server state. There's a placeholder flight model so you can see it all working.

## Getting started

Requires Rust (stable, edition 2024), [Bun](https://bun.sh) 1.4+, and Node 24 (Vite+ runs its tools on Node).

```bash
bun install
bun run dev
```

Then open http://localhost:5173. Open a second tab to see another ship. **WASD** moves relative to the camera, **Q/E** moves down/up, drag to orbit, scroll to zoom.

`bun run dev` runs the Rust server on `:3000` and the Vite+ dev server on `:5173`. The dev server proxies `/ws` to the Rust server, so the client always connects same-origin. The client reconnects automatically while the server is compiling or restarting.

## Commands

|                        |                                                                                    |
| ---------------------- | ---------------------------------------------------------------------------------- |
| `bun run dev`          | Server + client with hot reload (client only; restart the server for Rust changes) |
| `bun run check`        | Rust tests and clippy, then `vp check` (format, lint, type check)                  |
| `bunx vp check --fix`  | Auto-fix formatting and fixable lint issues                                        |
| `bun run gen:protocol` | Regenerate the TypeScript protocol types from Rust                                 |
| `bun run build`        | Release server binary + client bundle in `client/dist`                             |
| `bun run start`        | Run the release server; it serves `client/dist` at http://localhost:3000           |

## Toolchain

- **Bun** is the package manager and script runner (`bun.lock`, root `package.json` workspace).
- **[Vite+](https://viteplus.dev)** is the frontend toolchain behind the `vp` CLI: the Vite dev server and build, Oxfmt formatting, Oxlint linting and type checking. Workspace-wide settings live in the root `vite.config.ts`; the client's dev/build config is `client/vite.config.ts`. `vite` resolves to Vite+'s bundled core through the catalog and override in the root `package.json`.
- A **pre-commit hook** (`.vite-hooks/pre-commit`, installed by `bun install`) runs `vp check --fix` on staged files.
- The `vp` CLI is installed locally. Run it with `bunx vp …`; the global Vite+ installer isn't needed.

## Layout

```
server/src/
  main.rs          config, router (/ws, /health, static files), shutdown
  net.rs           one reader + writer task per WebSocket
  protocol.rs      every wire message; the source of truth for both sides
  game/mod.rs      fixed-tick game loop; owns all state
  game/world.rs    entities and the per-tick step (placeholder physics)
client/src/
  main.ts          wires everything together
  net/             connection (reconnect, RTT), codec, protocol/ (generated)
  game/snapshots.ts  snapshot buffer, server clock estimate, interpolation
  render/          three.js view (floating origin), starfield
  input/           keyboard → movement axes
  ui/hud.ts        debug overlay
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
- **Snapshots are full state, every tick.** Each one is serialized once and fanned out to all clients. A slow client misses snapshots rather than holding up the tick. Interest management and delta compression come later, once there's enough world for them to matter.
- **The client renders the past.** It estimates the server clock from snapshot arrival times and draws about 100 ms behind it, interpolating between the two surrounding snapshots. There's no client-side prediction yet, so your own ship has one round trip of input lag.
- **Floating origin.** The view draws everything relative to your ship, so world coordinates can get very large without losing float precision on the GPU. The server uses `f64` throughout.

## Protocol

`server/src/protocol.rs` defines every message. [ts-rs](https://github.com/Aleph-Alpha/ts-rs) generates matching TypeScript into `client/src/net/protocol/` whenever `cargo test` runs. After changing the protocol, run `bun run gen:protocol` and commit the generated files. A protocol change that breaks the client then fails `bun run check`. The generated files are excluded from formatting and linting.

Messages are JSON tagged unions (`{"type": "snapshot", ...}`) so they're easy to read in devtools. All encoding goes through `protocol::encode`/`decode` and `client/src/net/codec.ts`, so moving to a binary format only touches those two files.

## Configuration

Server environment variables:

| Variable     | Default                        |                              |
| ------------ | ------------------------------ | ---------------------------- |
| `BIND_ADDR`  | `127.0.0.1:3000`               | Listen address               |
| `STATIC_DIR` | `client/dist`                  | Built client to serve at `/` |
| `RUST_LOG`   | `server=debug,tower_http=info` | Log filter                   |

Client: `VITE_SERVER_URL` overrides the WebSocket URL (default: same origin, `/ws`).

## Placeholders to replace

These exist only so the pipeline has something to move. They're marked `PLACEHOLDER` in the code.

- Flight model in `game/world.rs`: thrust, drag, ships turning to face their velocity
- Key bindings in `input/keyboard.ts`
- Cone ships, debug grid and axes in `render/view.ts`
