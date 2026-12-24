# Space Sim

Rust (axum + tokio) authoritative server, three.js + TypeScript client with a Svelte 5 + Tailwind CSS v4 UI, WebSockets. Bun is the package manager and script runner; Vite+ (`vp`) is the frontend toolchain. See README.md for architecture.

## Rules

- `server/src/protocol.rs` is the single source of truth for wire messages. Never hand-edit `client/src/net/protocol/*`: change the Rust, then run `bun run gen:protocol`. Bump `PROTOCOL_VERSION` when a message changes shape; the client refuses to play against a different version. The pre-commit hook fails if `protocol.rs` is staged without its regenerated TypeScript.
- Game state lives only inside the game loop task (`server/src/game/`). Connections talk to it through `Command`s, never shared state or locks.
- Only `protocol::encode`/`decode` and `client/src/net/codec.ts` know the wire format.
- The Meridian's berths, delivery zone, launch points and hull distance field (`server/src/game/meridian.json`, `meridian_hull.bin`) are written by `assets/meridian/build.py` with its model; never edit them by hand, and rebuild them together.
- The server collides against asteroids as the client draws them, through `server/src/game/rock_shapes.bin`, generated from `client/src/render/rock-geometry.ts`. After changing an asteroid shape, run `bun run gen:rock-shapes`; `bun run check` and the pre-commit hook fail on a stale table.
- Coordinates: metres, right-handed, +Y up, -Z forward. `f64` on the server.
- Develop and measure performance at the default graphics settings (Esc in game): 1080p, Subtle bloom, High lighting. The other settings are player options, not the target.
- Before changing the belt's rocks, dust, sky or light, or building another level's scene, read `docs/design/belt-rendering.md`: the constants that set each level's look, which ones are coupled, and the mistakes already made.
- Use Bun, not npm/npx: `bun install`, `bun run <script>`, `bunx vp <command>`. `vp` is local (no global install), so call it through `bunx` or package scripts.
- Lint/format/type-check settings belong in the root `vite.config.ts`, not in `client/vite.config.ts`.
- UI is Svelte 5 in runes mode only (no legacy `export let`, `$:`, `on:`, slots or stores). Components in `client/src/ui/` read game state from the `Ui` object in `ui/state.svelte.ts`; they never import three.js, `net/` or the game loop. Protocol types they need are re-exported from `ui/state.svelte.ts`. The game writes new snapshots into `Ui` rather than mutating them.
- Style with Tailwind utilities. Add design tokens to the `@theme` block in `client/src/style.css` rather than hard-coding colours; pass data-driven colours as CSS variables (`style:--res={color}` with `text-(--res)`). Avoid component `<style>` blocks unless a utility can't do it.

## Commands

- `bun run dev`: server on :3000, Vite+ dev server on :5173 (open the latter)
- `bun run check`: `cargo fmt --check`, cargo test, clippy, `vp check`, svelte-check. Run it before calling work done. `cargo fmt` fixes Rust formatting (120 columns, `rustfmt.toml`).
- `bunx vp check --fix`: fix formatting/lint
- `bun run gen:rock-shapes`: regenerate the server's asteroid surface table

AGENTS.md below is Vite+'s generic guide. In this repo: `vp` is local, so run it as `bunx vp` or through package scripts; install with `bun install`, not `vp install`; and there are no JS tests yet, so `vp test` finds nothing.

@AGENTS.md
