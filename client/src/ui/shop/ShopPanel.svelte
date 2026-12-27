<script lang="ts">
  import type { CampaignState, Catalogue, MissionState, Ui } from "../state.svelte";
  import ShopView from "./ShopView.svelte";

  interface Props {
    ui: Ui;
    campaign: CampaignState;
    catalogue: Catalogue;
    mission: MissionState;
  }

  /** The shop over the view, between stops and while our tug is docked. */
  let { ui, campaign, catalogue, mission }: Props = $props();
</script>

<!-- The section takes the page's focus, so Tab goes to the shop's buttons first. -->
<section
  class={[
    "pointer-events-auto absolute top-1/2 left-1/2 -translate-1/2 bg-line-strong p-px outline-none cut-corners text-shadow-none",
    campaign.briefing ? "w-[min(1300px,calc(100vw-32px))]" : "w-[min(1000px,calc(100vw-32px))]",
  ]}
  aria-label="Shop and research"
  tabindex="-1"
  {@attach (panel) => panel.focus()}
>
  <div class="max-h-[calc(100vh-32px)] overflow-y-auto bg-ground px-6 py-4 cut-corners">
    <ShopView
      {ui}
      {campaign}
      {catalogue}
      {mission}
      front={ui.panels.at(-1) === "shop"}
      onclose={() => ui.act({ kind: "closePanel", panel: "shop" })}
    />
  </div>
</section>
