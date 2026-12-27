<script lang="ts">
  import { crewLabel } from "../game/crew";
  import Key from "./Key.svelte";
  import Panel from "./Panel.svelte";
  import type { HudState } from "./state.svelte";

  /** The way back to the shop, for a player who closed the shop between two stops. */
  let { hud, onopen }: { hud: HudState; onopen: () => void } = $props();

  const voted = $derived(
    (hud.mission?.votes.start ?? [])
      .map((id) => crewLabel(id, hud.players, hud.playerId))
      .join(", "),
  );
</script>

<Panel title="EEV Meridian" class="w-[250px] max-sm:w-[calc(100vw-64px)]">
  <p class="-mt-1 text-xs text-dim">The Meridian is between stops. The tugs stay docked.</p>
  {#if voted}
    <p class="mt-2 text-xs text-accent">Voted to start the next stop: {voted}</p>
  {/if}
  <button
    type="button"
    class="pointer-events-auto mt-3 cursor-pointer label text-dim hover:text-ink"
    onclick={onopen}
  >
    <Key label="U" /> shop, research and the vote to start
  </button>
</Panel>
