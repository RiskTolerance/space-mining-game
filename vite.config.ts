import { defineConfig } from "vite-plus";

// Workspace-wide Vite+ settings: formatting, linting and type checking for
// `vp check`, plus the pre-commit hook. Client build/dev config lives in
// client/vite.config.ts.

// Written by ts-rs from server/src/protocol.rs; never edited by hand.
const GENERATED = ["client/src/net/protocol/**"];

export default defineConfig({
  staged: {
    "*": "vp check --fix",
  },
  fmt: {
    ignorePatterns: GENERATED,
  },
  lint: {
    ignorePatterns: GENERATED,
    jsPlugins: [{ name: "vite-plus", specifier: "vite-plus/oxlint-plugin" }],
    rules: { "vite-plus/prefer-vite-plus-imports": "error" },
    options: { typeAware: true, typeCheck: true },
  },
});
