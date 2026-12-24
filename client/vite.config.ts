import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite-plus";

// The Rust server (../server). In dev, Vite proxies the WebSocket to it so the
// client always connects same-origin at /ws, exactly as it does in production.
const GAME_SERVER = "http://127.0.0.1:3000";

export default defineConfig({
  // Svelte compiles the UI components; Tailwind generates the utility CSS
  // they use (theme tokens live in src/style.css).
  plugins: [svelte(), tailwindcss()],
  // A test reads the tug model.
  assetsInclude: ["**/*.glb"],
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      "/ws": { target: GAME_SERVER, ws: true },
    },
  },
  // Tests cover pure logic only; they run in Node, with no DOM or WebGL.
  test: {
    include: ["src/**/*.test.ts"],
  },
  build: {
    // three.js alone is ~550 kB minified; don't warn about it.
    chunkSizeWarningLimit: 1000,
  },
});
