<script lang="ts">
  import { formatDays } from "../../game/board";
  import { listText } from "../../game/list-text";
  import { researchName, upgradeName } from "../../game/shop";
  import AskButton from "../AskButton.svelte";
  import type { CampaignState, Catalogue } from "../state.svelte";
  import Effects from "./Effects.svelte";

  interface Props {
    project: CampaignState["research"][number];
    campaign: CampaignState;
    catalogue: Catalogue;
    onqueue: () => void;
    onremove: () => void;
  }

  /** One research project: what it teaches, how long it takes, and how to queue it. */
  let { project, campaign, catalogue, onqueue, onremove }: Props = $props();

  const info = $derived(catalogue.research.find((r) => r.id === project.id));
  const queued = $derived(campaign.queue.includes(project.id));
  const unlocks = $derived(listText((info?.unlocks ?? []).map((id) => upgradeName(id, catalogue))));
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
    {#if unlocks}
      <p class="text-xs">
        <span class="text-dim">The shop can then sell</span>
        {unlocks}.
      </p>
    {/if}
    <Effects effects={project.effects} tradeOff={info.tradeOff} />
    {#if project.known}
      <p class="text-nominal">✓ The crew knows {info.name}.</p>
    {:else}
      <p class="text-xs text-dim">
        The lab has put in
        <span class="font-mono text-ink tabular-nums">{formatDays(project.doneDays)}</span> of
        <span class="font-mono text-ink tabular-nums">{formatDays(info.days)}</span> days. Research costs
        days, never stock.
      </p>
      {#if queued}
        <AskButton
          bind:this={button}
          key="E"
          label="Take {info.name} off the queue"
          onpress={onremove}
        />
      {:else if project.needs !== null}
        <p class="text-xs text-caution">
          ◆ The crew has to know or queue “{researchName(project.needs, catalogue)}” first.
        </p>
      {:else}
        <AskButton
          bind:this={button}
          key="E"
          label="Put {info.name} on the research queue"
          onpress={onqueue}
        />
      {/if}
    {/if}
  </section>
{/if}
