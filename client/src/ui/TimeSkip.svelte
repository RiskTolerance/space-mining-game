<script lang="ts">
  import { cubicInOut } from "svelte/easing";
  import { prefersReducedMotion, Tween } from "svelte/motion";
  import { onMount } from "svelte";

  import {
    changedByWait,
    dayCount,
    formatDays,
    LINE_INFO,
    waitChange,
    waitUses,
  } from "../game/board";
  import { researchList } from "../game/shop";
  import type { Catalogue, WaitRecord } from "./state.svelte";

  /**
   * Covers the view while the days of an agreed wait go by, so nobody sees
   * the belt jump. Mount one per wait.
   */
  let { wait, catalogue }: { wait: WaitRecord; catalogue: Catalogue | null } = $props();

  let done = $state(false);
  const passed = new Tween(0, { duration: 1900, easing: cubicInOut });
  const share = $derived(wait.days > 0 ? passed.current / wait.days : 1);
  /** The lines the wait changed. */
  const changed = $derived(wait.lines.filter(changedByWait));
  const uses = $derived(waitUses(wait.lines));
  onMount(() => {
    void passed.set(wait.days, prefersReducedMotion.current ? { duration: 0 } : undefined);
  });
</script>

{#if !done}
  <div
    class="absolute inset-0 flex animate-skip flex-col items-center justify-center bg-ground text-shadow-none"
    role="status"
    onanimationend={() => (done = true)}
  >
    <div class="label text-dim">The Meridian waits</div>
    <div class="mt-2 text-2xl font-semibold tracking-[0.06em]">{dayCount(wait.days)} pass</div>
    <div class="mt-5 w-[min(420px,calc(100vw-64px))]" aria-hidden="true">
      <div class="h-1 bg-white/10">
        <div class="h-full bg-accent" style:width="{share * 100}%"></div>
      </div>
      <div class="mt-1.5 text-center font-mono text-xs text-dim tabular-nums">
        Window day {formatDays(wait.fromDay + passed.current)}
      </div>
    </div>
    <ul class="mt-6 grid grid-cols-[auto_auto_auto] gap-x-6 gap-y-1 text-xs">
      {#each changed as line (line.line)}
        {@const { aboard, target } = waitChange(line)}
        <li class="contents" style:--res={LINE_INFO[line.line].color}>
          <span class="text-(--res)">{LINE_INFO[line.line].name}</span>
          <span class="text-right font-mono tabular-nums">{aboard}</span>
          <span class="text-right font-mono text-dim tabular-nums">{target}</span>
        </li>
      {/each}
    </ul>
    {#each uses as use (use)}
      <p class="mt-2.5 text-xs text-ink">{use}</p>
    {/each}
    <p class="mt-4 text-xs text-dim">
      The belt spread from <span class="font-mono tabular-nums">{wait.spread[0].toFixed(1)}×</span>
      to <span class="font-mono tabular-nums">{wait.spread[1].toFixed(1)}×</span> its width on day 0
    </p>
    {#if wait.researched.length > 0}
      <p class="mt-1.5 text-xs text-nominal">
        The lab finished {researchList(wait.researched, catalogue)}
      </p>
    {/if}
  </div>
{/if}
