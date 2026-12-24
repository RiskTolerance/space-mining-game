<script lang="ts">
  import type { EffectRow } from "../state.svelte";

  interface Props {
    effects: readonly EffectRow[];
    /** The honest cost beyond the price, as a sentence. */
    tradeOff: string;
  }

  /** What an upgrade or a project makes better and worse, number by number. */
  let { effects, tradeOff }: Props = $props();

  const gains = $derived(effects.filter((e) => !e.cost));
  const costs = $derived(effects.filter((e) => e.cost));
</script>

{#snippet rows(list: readonly EffectRow[], better: boolean)}
  <dl class="mt-0.5">
    {#each list as row (row.label)}
      <div class="flex justify-between gap-3 border-b border-line py-0.5">
        <dt class="text-xs">{row.label}</dt>
        <dd class="font-mono text-xs whitespace-nowrap tabular-nums">
          <span class="text-dim">{row.from} →</span>
          <span class={better ? "text-nominal" : "text-ink"}>{row.to}</span>
        </dd>
      </div>
    {/each}
  </dl>
{/snippet}

<div class="grid grid-cols-2 gap-x-5 gap-y-1">
  <section>
    <h4 class="label text-dim">What gets better</h4>
    {#if gains.length > 0}
      {@render rows(gains, true)}
    {:else}
      <p class="mt-1 text-xs text-dim">No number changes by itself.</p>
    {/if}
  </section>
  <section>
    <h4 class="label text-dim">What gets worse</h4>
    {#if costs.length > 0}
      {@render rows(costs, false)}
    {:else}
      <p class="mt-1 text-xs text-dim">No number gets worse.</p>
    {/if}
  </section>
  <p class="col-span-2 text-xs leading-snug text-dim">{tradeOff}</p>
</div>
