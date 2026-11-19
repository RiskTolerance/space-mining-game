import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

// Read by both vite-plugin-svelte and svelte-check, so they agree on how
// <script lang="ts"> and <style> blocks are handled.
export default {
  preprocess: vitePreprocess(),
  compilerOptions: {
    runes: true,
  },
};
