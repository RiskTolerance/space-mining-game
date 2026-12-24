<script lang="ts">
  import { dayCount, formatDays } from "../../game/board";
  import { labIsIdle, queuedProjects, researchName } from "../../game/shop";
  import type { CampaignState, Catalogue, ResearchId } from "../state.svelte";

  interface Props {
    campaign: CampaignState;
    catalogue: Catalogue;
    /** The project the shop describes. */
    chosen: ResearchId | null;
    onchoose: (id: ResearchId) => void;
    onmove: (id: ResearchId, to: number) => void;
  }

  /** The research queue in order, and the projects still to queue. */
  let { campaign, catalogue, chosen, onchoose, onmove }: Props = $props();

  const queue = $derived(queuedProjects(campaign, catalogue));
  const rest = $derived(
    campaign.research.filter((r) => !r.known && !campaign.queue.includes(r.id)),
  );
  const known = $derived(campaign.research.filter((r) => r.known));
  /** Days of research before the next shop, if the crew waits none at the stop. */
  const coming = $derived(campaign.briefing?.researchDays ?? null);
</script>

{#snippet pick(id: ResearchId)}
  <button
    type="button"
    class={[
      "min-w-0 flex-1 cursor-pointer truncate border-l-2 pl-2 text-left hover:text-accent",
      chosen === id ? "border-accent text-accent" : "border-transparent",
    ]}
    aria-pressed={chosen === id}
    onclick={() => onchoose(id)}
  >
    {researchName(id, catalogue)}
  </button>
{/snippet}

<section aria-label="Research">
  <h3 class="label text-dim">Research queue</h3>
  {#if labIsIdle(campaign)}
    <p class="mt-1.5 text-xs leading-relaxed text-caution">
      ◆ Caution · The research queue is empty. The days ahead pass without research until the crew
      queues a project.
    </p>
  {/if}
  <ol class="mt-1">
    {#each queue as project, i (project.id)}
      <li class="border-b border-line py-1">
        <div class="flex items-center gap-1.5">
          <span class="font-mono text-xs text-dim">{i + 1}</span>
          {@render pick(project.id)}
          <button
            type="button"
            class="cursor-pointer border border-line-strong px-1.5 text-xs hover:border-accent disabled:cursor-default disabled:opacity-30"
            aria-label="Research {project.name} earlier"
            disabled={i === 0}
            onclick={() => onmove(project.id, i - 1)}>↑</button
          >
          <button
            type="button"
            class="cursor-pointer border border-line-strong px-1.5 text-xs hover:border-accent disabled:cursor-default disabled:opacity-30"
            aria-label="Research {project.name} later"
            disabled={i === queue.length - 1}
            onclick={() => onmove(project.id, i + 1)}>↓</button
          >
        </div>
        <div class="mt-1 flex items-center gap-2 pl-4 text-xs">
          <span class="h-1 w-16 shrink-0 bg-white/8" aria-hidden="true">
            <span
              class="block h-full bg-accent"
              style:width="{Math.min(project.doneDays / project.days, 1) * 100}%"
            ></span>
          </span>
          <span class="text-dim">
            {#if coming !== null && project.until <= coming + 1e-6}
              <span class="text-nominal">Known by the next shop</span>
            {:else}
              Known after <span class="font-mono text-ink tabular-nums"
                >{formatDays(project.until)}</span
              > more days
            {/if}
          </span>
        </div>
      </li>
    {/each}
  </ol>
  {#if coming !== null}
    <p class="mt-1.5 text-xs leading-snug text-dim">
      The lab gets <span class="font-mono text-ink tabular-nums">{dayCount(coming)}</span> of research
      before the next shop, and one more for each day the crew waits at the stop.
    </p>
  {/if}
  {#if rest.length > 0}
    <h4 class="mt-2.5 label text-dim">Not queued</h4>
    <ul class="mt-0.5">
      {#each rest as project (project.id)}
        {@const days = catalogue.research.find((r) => r.id === project.id)?.days ?? 0}
        <li class="flex items-baseline gap-1.5 border-b border-line py-0.5">
          {@render pick(project.id)}
          <span class="font-mono text-xs text-dim tabular-nums">
            {dayCount(days - project.doneDays)}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
  {#if known.length > 0}
    <h4 class="mt-2.5 label text-dim">Known</h4>
    <ul class="mt-0.5">
      {#each known as project (project.id)}
        <li class="flex items-baseline gap-1.5 py-0.5">
          {@render pick(project.id)}
          <span class="text-xs text-nominal">✓</span>
        </li>
      {/each}
    </ul>
  {/if}
</section>
