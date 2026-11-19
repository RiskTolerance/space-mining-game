# Space Sim

Rust (axum + tokio) authoritative server, three.js + TypeScript client (Vite), WebSockets. See README.md for architecture.

## Rules

- `server/src/protocol.rs` is the single source of truth for wire messages. Never hand-edit `client/src/net/protocol/*`: change the Rust, then run `npm run gen:protocol`.
- Game state lives only inside the game loop task (`server/src/game/`). Connections talk to it through `Command`s, never shared state or locks.
- Only `protocol::encode`/`decode` and `client/src/net/codec.ts` know the wire format.
- Coordinates: metres, right-handed, +Y up, -Z forward. `f64` on the server.

## Commands

- `npm run dev`: server on :3000, Vite on :5173 (open the latter)
- `npm run check`: cargo test, clippy, tsc. Run it before calling work done.
