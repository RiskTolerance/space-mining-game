# Space Sim

Rust (axum + tokio) authoritative server, three.js + TypeScript client, WebSockets. Bun is the package manager and script runner; Vite+ (`vp`) is the frontend toolchain. See README.md for architecture.

## Rules

- `server/src/protocol.rs` is the single source of truth for wire messages. Never hand-edit `client/src/net/protocol/*`: change the Rust, then run `bun run gen:protocol`.
- Game state lives only inside the game loop task (`server/src/game/`). Connections talk to it through `Command`s, never shared state or locks.
- Only `protocol::encode`/`decode` and `client/src/net/codec.ts` know the wire format.
- Coordinates: metres, right-handed, +Y up, -Z forward. `f64` on the server.
- Use Bun, not npm/npx: `bun install`, `bun run <script>`, `bunx vp <command>`. `vp` is local (no global install), so call it through `bunx` or package scripts.
- Lint/format/type-check settings belong in the root `vite.config.ts`, not in `client/vite.config.ts`.

## Commands

- `bun run dev`: server on :3000, Vite+ dev server on :5173 (open the latter)
- `bun run check`: cargo test, clippy, `vp check`. Run it before calling work done.
- `bunx vp check --fix`: fix formatting/lint

@AGENTS.md
