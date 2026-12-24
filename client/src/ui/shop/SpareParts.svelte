<script lang="ts">
  import { priceText, SPARE_INFO, spareCount, stripConfirm, stripCosts } from "../../game/shop";
  import AskButton from "../AskButton.svelte";
  import type { CampaignState, SpareOffer } from "../state.svelte";

  interface Props {
    campaign: CampaignState;
    onstrip: (spare: SpareOffer["spare"]) => void;
  }

  /** The parts the belt can't supply, and what one more costs the Meridian. */
  let { campaign, onstrip }: Props = $props();

  const inShop = $derived(campaign.briefing !== null);
</script>

<section aria-label="Spare parts">
  <h3 class="label text-dim">Spare parts</h3>
  <p class="mt-1 text-xs leading-snug text-dim">
    Belt rock holds no such parts. The workshop can strip one out of the Meridian, at a price.
  </p>
  {#each campaign.spareOffers as offer (offer.spare)}
    {@const { one, count } = SPARE_INFO[offer.spare]}
    {@const stored = campaign.spares[count]}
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
        {#each stripCosts(offer, inShop) as cost (cost)}
          <p class="mt-1 text-xs leading-snug text-caution">◆ {cost}</p>
        {/each}
      {:else}
        <p class="text-xs leading-snug text-dim">
          The Meridian gives up another only once the stores hold none.
        </p>
      {/if}
    </div>
  {/each}
</section>
