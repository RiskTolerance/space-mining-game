<script lang="ts">
  import { mustMoveRound } from "./cutting";
  import type { CutterState } from "./state.svelte";

  interface Props {
    cutting: CutterState;
    /** This player aims the pulses (the cutter, by hand). */
    hands: boolean;
  }

  let { cutting, hands }: Props = $props();

  /** What one pulse at the current aim leaves, against the spin now. */
  const helps = $derived(cutting.spinAfterPulse < cutting.spin - 1e-3);
</script>

<!-- The freed block's tumble, and what the next pulse would do to it. -->
<div class="flex items-baseline justify-between">
  <span class="label text-dim">Spin</span>
  <span class="font-mono text-xs tabular-nums">{cutting.spin.toFixed(3)} rad/s</span>
</div>
<div class="mt-1 h-1.5 bg-white/6 outline outline-white/5">
  <div class="h-full bg-laser" style:width="{cutting.progress * 100}%"></div>
</div>

<div class="mt-2 grid grid-cols-[1fr_auto] gap-y-0.5 font-mono text-[11px] tabular-nums">
  <span class="label text-dim">Next pulse</span>
  <span class={helps ? "text-ok" : "text-warn"}>
    {helps ? "" : "◆ "}{cutting.spinAfterPulse.toFixed(3)} rad/s
  </span>
  <span class="label text-dim">Along the beam</span>
  <span class="text-dim">{cutting.axialSpin.toFixed(3)} rad/s</span>
</div>

<div class="mt-2.5 text-xs">
  {#if mustMoveRound(cutting)}
    <span class="text-warn">◆ Move round · its spin lies along the beam</span>
  {:else if cutting.auto}
    <span class="text-dim">The auto-cutter fires at the aim mark</span>
  {:else if hands}
    <span class="text-dim">Put your sight on the aim mark · hold Space to pulse</span>
  {:else}
    <span class="text-dim">Your cutter pulses at the aim mark</span>
  {/if}
</div>
