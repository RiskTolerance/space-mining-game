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
    // Format .svelte files too (Oxfmt bundles prettier-plugin-svelte; it
    // needs the `svelte` package, which the client installs).
    svelte: true,
    // Keep Tailwind classes in Tailwind's canonical order, using our theme.
    sortTailwindcss: { stylesheet: "./client/src/style.css" },
  },
  lint: {
    ignorePatterns: GENERATED,
    jsPlugins: [{ name: "vite-plus", specifier: "vite-plus/oxlint-plugin" }],
    rules: { "vite-plus/prefer-vite-plus-imports": "error" },
    options: { typeAware: true, typeCheck: true },
  },
});
