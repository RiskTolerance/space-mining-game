<script lang="ts">
  import { formatTonnes, RESOURCE_INFO } from "../game/resources";
  import { CRAZE_CHECK, formatWhole } from "./cutting";
  import SegmentStrip from "./SegmentStrip.svelte";
  import type { CrazeCheck, ScanState } from "./state.svelte";

  interface Props {
    scan: ScanState;
    /** Whether the face can be crazed; null if the rock isn't ice. */
    craze: CrazeCheck | null;
    /** Ice faces the rock still has to crack, while it's in the player's sights. */
    facesLeft: number | null;
  }

  let { scan, craze, facesLeft }: Props = $props();
</script>

<!-- What the scan read off the face, and the three blocks it offers. -->
<div class="grid grid-cols-2 gap-x-4 gap-y-0.5 border-b border-line pb-2">
  <span class="flex justify-between">
    <span class="label text-dim">Resistance</span>
    <span class="font-mono text-xs tabular-nums">{formatWhole(scan.resistance)}</span>
  </span>
  <span class="flex justify-between">
    <span class="label text-dim">Grade</span>
    <span class="font-mono text-xs tabular-nums">{scan.grade.toFixed(2)}</span>
  </span>
  <span class="flex justify-between">
    <span class="label text-dim">Cracks</span>
    <span class="font-mono text-xs tabular-nums">{Math.round(scan.crackDensity * 100)}%</span>
  </span>
  <span class="flex justify-between">
    <span class="label text-dim">Unstable</span>
    <span class={["font-mono text-xs tabular-nums", scan.instability > 0.5 && "text-warn"]}>
      {scan.instability.toFixed(2)}
    </span>
  </span>
  <span class="col-span-2 flex justify-between">
    <span class="label text-dim">Hold the tug at</span>
    <span class="font-mono text-xs tabular-nums">
      {scan.band[0].toFixed(0)}–{scan.band[1].toFixed(0)} m
    </span>
  </span>
</div>

{#if !scan.ready}
  <div class="mt-2 text-xs text-warn">
    ◆ Caution · this head can't bring the face into its window
  </div>
{/if}

{#if scan.blocks.length === 0}
  <div class="mt-2 text-xs text-dim">Nothing left here worth a block</div>
{/if}
{#each scan.blocks as block, i (i)}
  <div class="mt-2.5">
    <div class="mb-1.5 flex items-baseline gap-2">
      <kbd class="border border-faint px-1 font-mono text-[10px] text-dim">{i + 1}</kbd>
      <span class="font-mono text-xs tabular-nums">{formatTonnes(block.tonnes)} t</span>
      <span class="font-mono text-[11px] text-dim tabular-nums">×{block.grade.toFixed(2)}</span>
      <span class="ml-auto font-mono text-[11px] text-dim tabular-nums">
        {block.band[0].toFixed(0)}–{block.band[1].toFixed(0)} m · {Math.round(block.estimate)} s
      </span>
    </div>
    <SegmentStrip segments={block.segments} />
  </div>
{/each}

{#if craze}
  <!-- Ice for the drones: the whole face cracked open where it lies. -->
  <div
    class="mt-2.5 flex items-baseline gap-2 border-t border-line pt-2 text-xs"
    style:--res={RESOURCE_INFO.ice.color}
  >
    {#if craze === "ready"}
      <kbd class="border border-(--res) px-1 font-mono text-[10px] text-(--res)">4</kbd>
    {/if}
    <span class={craze === "ready" ? "text-(--res)" : "text-dim"}>{CRAZE_CHECK[craze]}</span>
    {#if craze === "ready" && facesLeft !== null}
      <span class="ml-auto font-mono text-[11px] whitespace-nowrap text-dim tabular-nums">
        {facesLeft} left here
      </span>
    {/if}
  </div>
{/if}

<div class="mt-3 flex justify-between label text-faint">
  <span>1–3 to cut</span>
  <span style:--vein={RESOURCE_INFO.iron.color}>
    <span class="text-dim">┄</span> crack
    <span class="text-(--vein)">▬</span> vein
    <span class="text-warn">◆</span> pocket
  </span>
</div>
