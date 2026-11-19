import { defineConfig } from "vite-plus";

// The Rust server (../server). In dev, Vite proxies the WebSocket to it so the
// client always connects same-origin at /ws, exactly as it does in production.
const GAME_SERVER = "http://127.0.0.1:3000";

export default defineConfig({
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      "/ws": { target: GAME_SERVER, ws: true },
    },
  },
  build: {
    // three.js alone is ~550 kB minified; don't warn about it.
    chunkSizeWarningLimit: 1000,
  },
});
