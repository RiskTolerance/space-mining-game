<script lang="ts">
  import { droneName, fleetSummary, formatIce } from "../game/harvest";
  import { RESOURCE_INFO } from "../game/resources";
  import type { HarvestView } from "./state.svelte";

  let { harvest }: { harvest: HarvestView } = $props();

  /** Faces listed at once; the rest are counted. */
  const SHOWN = 4;

  const open = $derived(harvest.faces.filter((f) => f.left >= 0.5));
  const total = $derived(open.reduce((sum, f) => sum + f.left, 0));
</script>

<!-- The ice drones in flight: which faces are cracked, how loose each is, and who works where. -->
<div class="mt-3 border-t border-line pt-2 text-xs" style:--res={RESOURCE_INFO.ice.color}>
  <div class="flex justify-between">
    <span class="text-(--res)">Loose ice</span>
    <span class="font-mono tabular-nums">
      {open.length > 0 ? `${formatIce(total)} on ${open.length}` : "none"}
      {#if open.length > 0}{open.length === 1 ? "face" : "faces"}{/if}
    </span>
  </div>
  <div class="text-[11px] text-dim">
    {open.length === 0 && harvest.drones.every((d) => d.phase === "idle")
      ? "The drones are idle · craze an ice face"
      : `Drones ${fleetSummary(harvest)}`}
  </div>
  {#each open.slice(0, SHOWN) as face (face.number)}
    <div class="mt-1 flex gap-2 font-mono text-[11px] tabular-nums">
      <span class="text-(--res)">F{face.number}</span>
      <span class="w-9 shrink-0 text-right">{Math.round(face.loose * 100)}%</span>
      <span class="w-12 shrink-0 text-right">{formatIce(face.left)}</span>
      <span class="min-w-0 grow truncate text-right text-dim">
        {face.drones.length === harvest.drones.length
          ? "all drones"
          : face.drones.map(droneName).join(" ")}
      </span>
    </div>
  {/each}
  {#if open.length > SHOWN}
    <div class="mt-0.5 text-[11px] text-faint">and {open.length - SHOWN} more</div>
  {/if}
</div>
