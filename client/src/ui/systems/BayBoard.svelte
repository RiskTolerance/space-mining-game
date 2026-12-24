<script lang="ts">
  import type { BayState } from "../state.svelte";
  import Meter from "./Meter.svelte";
  import { bayJobText, stockText } from "./words";

  let { bay }: { bay: BayState } = $props();

  const done = $derived(!bay.job && bay.queue.length === 0);
</script>

<section class="border border-line-strong/60 p-3">
  <header class="flex items-baseline justify-between gap-3">
    <h3 class="label text-dim">The Meridian's job board</h3>
    {#if done}
      <span class="label text-nominal">✓ Tug turned around</span>
    {/if}
  </header>
  {#if bay.job}
    <div class="mt-2">
      <Meter
        label={bayJobText(bay.job.job)}
        reading="{Math.ceil(bay.job.left)} s"
        share={1 - bay.job.left / bay.job.of}
        color="var(--color-accent)"
      />
    </div>
  {/if}
  {#if bay.queue.length > 0}
    <ol class="mt-2 list-inside list-decimal text-xs text-dim">
      {#each bay.queue as job (bayJobText(job))}
        <li>{bayJobText(job)}</li>
      {/each}
    </ol>
  {/if}
  {#if bay.held.length > 0}
    <h4 class="mt-3 label text-dim">On hold</h4>
    <ul class="mt-1 text-xs">
      {#each bay.held as held (bayJobText(held.job))}
        <li class="flex justify-between gap-3">
          <span class="text-ink">{bayJobText(held.job)}</span>
          <span class="text-dim">
            {held.heavy && bay.stock.electronics >= held.needs.electronics
              ? "waits for the next overhaul"
              : `needs ${stockText(held.needs)}`}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
  <p class="mt-3 text-xs text-dim">In stock for repairs: {stockText(bay.stock)}</p>
</section>
