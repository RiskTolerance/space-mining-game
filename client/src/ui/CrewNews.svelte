<script lang="ts">
  import type { HudState } from "./state.svelte";

  /**
   * What the rest of the crew just did, on a panel that covers the cab's Main
   * screen. The line keeps its place while empty, so the panel doesn't jump.
   */
  let { news }: { news: HudState["news"] } = $props();
</script>

<p class="-my-1.5 min-h-4 text-xs text-accent" role="status">{news?.text ?? ""}</p>
