<script lang="ts">
  import { blockText, priceText } from "../../game/shop";
  import AskButton from "../AskButton.svelte";
  import type { Catalogue, UpgradeState } from "../state.svelte";
  import Effects from "./Effects.svelte";

  interface Props {
    upgrade: UpgradeState;
    catalogue: Catalogue;
    onbuy: () => void;
  }

  /** One upgrade: what it does, what it costs, and why the crew can't buy it. */
  let { upgrade, catalogue, onbuy }: Props = $props();

  const info = $derived(catalogue.upgrades.find((u) => u.id === upgrade.id));
  const price = $derived(priceText(upgrade.price, upgrade.spares));
  const buyable = $derived(upgrade.boughtBy === null && upgrade.blocked.length === 0);
  let button = $state<AskButton>();

  export function press() {
    button?.press();
  }
</script>

{#if info}
  <section class="flex flex-col gap-2 border border-line p-3" aria-label={info.name}>
    <div>
      <h3 class="text-[15px] font-semibold tracking-[0.04em]">{info.name}</h3>
      <p class="mt-0.5 leading-snug">{info.summary}</p>
    </div>
    <Effects effects={upgrade.effects} tradeOff={info.tradeOff} />
    {#if upgrade.boughtBy !== null}
      <p class="text-nominal">✓ P{upgrade.boughtBy + 1} bought this upgrade. Both tugs carry it.</p>
    {:else}
      <p class="text-xs text-dim">
        The price for both tugs is <span class="text-ink">{price}</span>.
      </p>
      {#if buyable}
        <AskButton
          bind:this={button}
          key="E"
          label="Buy {info.name} for both tugs"
          confirm="Press again to spend {price}"
          onpress={onbuy}
        />
      {:else}
        <ul class="text-xs leading-relaxed text-caution">
          {#each upgrade.blocked as block (blockText(block, catalogue))}
            <li>◆ {blockText(block, catalogue)}</li>
          {/each}
        </ul>
      {/if}
    {/if}
  </section>
{/if}
