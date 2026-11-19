/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Overrides the WebSocket URL (default: same origin, `/ws`). */
  readonly VITE_SERVER_URL?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
