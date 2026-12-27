<script lang="ts">
  import {
    debtLosses,
    priceText,
    SPARE_INFO,
    spareCount,
    stripConfirm,
    stripDebt,
  } from "../../game/shop";
  import AskButton from "../AskButton.svelte";
  import type { CampaignState, SpareOffer } from "../state.svelte";

  interface Props {
    campaign: CampaignState;
    onstrip: (spare: SpareOffer["spare"]) => void;
  }

  /** The parts the belt can't supply, and what one more costs the Meridian. */
  let { campaign, onstrip }: Props = $props();

  const inShop = $derived(campaign.briefing !== null);
  const losses = $derived(debtLosses(campaign.spareOffers));
</script>

<section aria-label="Spare parts">
  <h3 class="label text-dim">Spare parts</h3>
  <p class="mt-1 text-xs leading-snug text-dim">
    The workshop can strip a part out of the Meridian.
  </p>
  {#each campaign.spareOffers as offer (offer.spare)}
    {@const { one, count } = SPARE_INFO[offer.spare]}
    {@const stored = campaign.spares[count]}
    {@const debt = stripDebt(offer, inShop)}
    <div class="mt-2 border-t border-line pt-1.5">
      <p class={stored === 0 ? "text-caution" : "text-ink"}>
        {stored === 0 ? "◆ " : ""}The stores hold {spareCount(offer.spare, stored)}.
      </p>
      {#if offer.left > 0}
        <div class="mt-1">
          <AskButton
            label="Strip out one {one}"
            confirm={stripConfirm(offer)}
            onpress={() => onstrip(offer.spare)}
          />
        </div>
        <p class="mt-1 text-xs leading-snug text-dim">
          One costs {priceText(offer.price)}.
        </p>
        {#if debt !== null}
          <p class="text-xs leading-snug text-caution">◆ {debt}</p>
        {/if}
      {:else}
        <p class="text-xs leading-snug text-dim">
          The Meridian gives up another only once the stores hold none.
        </p>
      {/if}
    </div>
  {/each}
  {#each losses as loss (loss)}
    <p class="mt-1 text-xs leading-snug text-caution">◆ {loss}</p>
  {/each}
</section>
