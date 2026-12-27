<script lang="ts">
  import { formatAboard, formatNeeded, LINE_INFO } from "../../game/board";
  import { amountOf, pricedLines, SPARE_INFO, upgradeName, upgradeStatus } from "../../game/shop";
  import type { CampaignState, Catalogue, UpgradeId } from "../state.svelte";

  interface Props {
    campaign: CampaignState;
    catalogue: Catalogue;
    /** The upgrade the shop describes below the list. */
    chosen: UpgradeId | null;
    onchoose: (id: UpgradeId) => void;
  }

  /** What each upgrade costs, column by column under what the Meridian has. */
  let { campaign, catalogue, chosen, onchoose }: Props = $props();

  const lines = $derived(pricedLines(campaign));
  const parts = $derived(campaign.spareOffers.map((offer) => SPARE_INFO[offer.spare]));
  const open = $derived(campaign.briefing !== null);
</script>

<table class="w-full text-right text-[13px]">
  <caption class="sr-only">Upgrades and their prices</caption>
  <thead class="text-xs text-dim">
    <tr class="[&>th]:pb-1 [&>th]:pl-3 [&>th]:font-normal">
      <th class="pl-0! text-left label" scope="col">Upgrades</th>
      {#each lines as line (line)}
        <th scope="col" style:--res={LINE_INFO[line].color}>
          <span class="text-(--res)">{LINE_INFO[line].name}</span>, t
        </th>
      {/each}
      {#each parts as part (part.count)}
        <th scope="col">{part.count === "electronics" ? "Electronics" : "Crystals"}</th>
      {/each}
      <th class="text-left" scope="col">In the shop</th>
    </tr>
  </thead>
  <tbody>
    <tr class="bg-surface [&>*]:py-1 [&>*]:pl-3">
      <th class="text-left font-normal" scope="row">The Meridian has</th>
      {#each lines as line (line)}
        <td class="font-mono text-[15px] tabular-nums">
          {open ? formatAboard(amountOf(campaign.stock, line)) : "–"}
        </td>
      {/each}
      {#each parts as part (part.count)}
        <td class="font-mono text-[15px] tabular-nums">{campaign.spares[part.count]}</td>
      {/each}
      <td class="text-left text-xs text-dim">{open ? "to spend" : "on the board"}</td>
    </tr>
    {#each campaign.upgrades as upgrade (upgrade.id)}
      {@const status = upgradeStatus(upgrade, catalogue)}
      {@const owned = status.state === "owned"}
      {@const picked = upgrade.id === chosen}
      <tr
        class={[
          "cursor-pointer border-t border-line hover:bg-accent/10 [&>*]:py-0.5 [&>td]:pl-3",
          picked && "bg-accent/15",
          owned && "text-dim",
        ]}
        onclick={() => onchoose(upgrade.id)}
      >
        <th class="text-left font-normal" scope="row">
          <button
            type="button"
            class={[
              "w-full cursor-pointer border-l-2 pl-2.5 text-left",
              picked ? "border-accent" : "border-transparent",
            ]}
            aria-pressed={picked}
            onclick={() => onchoose(upgrade.id)}
          >
            {upgradeName(upgrade.id, catalogue)}
          </button>
        </th>
        {#each lines as line (line)}
          {@const price = amountOf(upgrade.price, line)}
          {@const short = upgrade.blocked.some((b) => b.kind === "short" && b.line === line)}
          <td class={["font-mono tabular-nums", short && "text-caution"]}>
            {owned || price === 0 ? "" : formatNeeded(price)}
          </td>
        {/each}
        {#each parts as part (part.count)}
          {@const n = upgrade.spares[part.count]}
          <td class={["font-mono tabular-nums", n > campaign.spares[part.count] && "text-caution"]}>
            {owned || n === 0 ? "" : n}
          </td>
        {/each}
        <td
          class={[
            "text-left text-xs whitespace-nowrap",
            {
              "text-nominal": status.state === "ready",
              "text-dim": status.state !== "ready",
            },
          ]}
        >
          {owned ? "✓ " : ""}{status.text}
        </td>
      </tr>
    {/each}
  </tbody>
</table>
