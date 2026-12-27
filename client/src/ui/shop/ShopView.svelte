<script lang="ts">
  import { heldRepairs } from "../../game/shop";
  import { keyLabel, KEYS } from "../../input/key-map";
  import Key from "../Key.svelte";
  import type {
    CampaignState,
    Catalogue,
    MissionState,
    ResearchId,
    Ui,
    UpgradeId,
  } from "../state.svelte";
  import CrewVote from "./CrewVote.svelte";
  import NewExpedition from "./NewExpedition.svelte";
  import NextStop from "./NextStop.svelte";
  import ProjectDetail from "./ProjectDetail.svelte";
  import ResearchQueue from "./ResearchQueue.svelte";
  import SpareParts from "./SpareParts.svelte";
  import UpgradeDetail from "./UpgradeDetail.svelte";
  import UpgradeTable from "./UpgradeTable.svelte";

  interface Props {
    ui: Ui;
    campaign: CampaignState;
    catalogue: Catalogue;
    mission: MissionState;
    /** The shop has the keyboard: its keys choose, buy, vote and close it. */
    front: boolean;
    onclose: () => void;
  }

  /**
   * The shop between two stops: the upgrades, the research queue, the spares,
   * the next stop and the vote to start it. During a stop the same view shows
   * what the shop sells, and the research queue stays open.
   */
  let { ui, campaign, catalogue, mission, front, onclose }: Props = $props();

  type Item = { kind: "upgrade"; id: UpgradeId } | { kind: "project"; id: ResearchId };
  /** What the panel below the table shows: an item, or the vote for a new expedition. */
  type Shown = Item | { kind: "expedition" };

  const items = $derived<Item[]>([
    ...campaign.upgrades.map((u) => ({ kind: "upgrade" as const, id: u.id })),
    ...campaign.research.map((r) => ({ kind: "project" as const, id: r.id })),
  ]);
  /**
   * What the player last chose or acted on. Null opens on a vote for a new
   * expedition that someone has called, or else on the first upgrade the crew can buy.
   */
  let picked = $state.raw<Shown | null>(null);
  const chosen = $derived.by((): Shown | null => {
    if (picked) return picked;
    if (mission.votes.newExpedition.length > 0) return { kind: "expedition" };
    const upgrades = campaign.upgrades;
    const first =
      upgrades.find((u) => u.boughtBy === null && u.blocked.length === 0) ??
      upgrades.find((u) => u.boughtBy === null) ??
      upgrades[0];
    return first ? { kind: "upgrade", id: first.id } : null;
  });
  const upgrade = $derived(
    chosen?.kind === "upgrade" ? campaign.upgrades.find((u) => u.id === chosen.id) : undefined,
  );
  const project = $derived(
    chosen?.kind === "project" ? campaign.research.find((r) => r.id === chosen.id) : undefined,
  );

  const held = $derived(heldRepairs(mission));

  let detail = $state<{ press: () => void }>();
  let vote = $state<{ press: () => void }>();

  function step(by: number) {
    const at = items.findIndex((i) => i.id === (upgrade ?? project)?.id);
    picked = items[Math.min(Math.max(at + by, 0), items.length - 1)] ?? null;
  }

  function showExpedition() {
    picked = { kind: "expedition" };
  }

  function onkeydown(e: KeyboardEvent) {
    if (!front || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.code === "ArrowUp") step(-1);
    else if (e.code === "ArrowDown") step(1);
    else if (e.repeat) return;
    else if (e.code === "KeyE") detail?.press();
    else if (e.code === "KeyG") vote?.press();
    else if (e.code === KEYS.shop) onclose();
    else return;
    e.preventDefault();
  }
</script>

<svelte:window {onkeydown} />

<div class="flex flex-col gap-3 text-[13px] text-ink">
  <header class="flex items-baseline justify-between gap-4">
    <h2 class="text-[15px] font-semibold tracking-[0.18em] uppercase">Shop and research</h2>
    <p class={["flex-1 text-xs", ui.hud.news ? "text-accent" : "text-dim"]} role="status">
      {#if ui.hud.news}
        {ui.hud.news.text}
      {:else if campaign.briefing}
        The Meridian is between stops. The tugs stay docked and no days pass.
      {:else}
        The shop is closed during a stop, and opens once the Meridian has left. The research queue
        is open.
      {/if}
    </p>
    <button type="button" class="cursor-pointer label text-dim hover:text-ink" onclick={onclose}>
      <Key label={keyLabel("shop")} /> close
    </button>
  </header>

  <div
    class={[
      "grid gap-5 max-lg:grid-cols-1",
      campaign.briefing
        ? "grid-cols-[minmax(0,1.75fr)_minmax(0,1.05fr)_minmax(0,1fr)]"
        : "grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]",
    ]}
  >
    <div class="flex flex-col gap-3">
      <UpgradeTable
        {campaign}
        {catalogue}
        chosen={upgrade?.id ?? null}
        onchoose={(id) => (picked = { kind: "upgrade", id })}
      />
      {#if upgrade}
        <!-- Another upgrade is another purchase, so a first press never carries over. -->
        {#key upgrade.id}
          <UpgradeDetail
            bind:this={detail}
            {upgrade}
            {catalogue}
            onbuy={() => {
              picked = { kind: "upgrade", id: upgrade.id };
              ui.act({ kind: "buyUpgrade", upgrade: upgrade.id });
            }}
          />
        {/key}
      {:else if project}
        <ProjectDetail
          bind:this={detail}
          {project}
          {campaign}
          {catalogue}
          onqueue={() => ui.act({ kind: "queueResearch", research: project.id })}
          onremove={() => ui.act({ kind: "unqueueResearch", research: project.id })}
        />
      {:else if chosen?.kind === "expedition"}
        <NewExpedition {ui} votes={mission.votes} />
      {/if}
    </div>

    <div class="flex flex-col gap-4">
      <ResearchQueue
        {campaign}
        {catalogue}
        chosen={project?.id ?? null}
        onchoose={(id) => (picked = { kind: "project", id })}
        onmove={(research, to) => ui.act({ kind: "moveResearch", research, to })}
      />
      <SpareParts {campaign} onstrip={(spare) => ui.act({ kind: "buySpare", spare })} />
      {#if !campaign.briefing}
        <CrewVote {ui} {campaign} votes={mission.votes} onrenew={showExpedition} />
      {/if}
    </div>

    {#if campaign.briefing}
      <div class="flex flex-col gap-3">
        <NextStop briefing={campaign.briefing} stop={campaign.stop} />
        {#if held.length > 0}
          <ul class="flex flex-col gap-1 border border-caution px-3 py-2 text-xs text-caution">
            {#each held as repair (repair)}
              <li class="leading-snug">◆ {repair}</li>
            {/each}
          </ul>
        {/if}
        <CrewVote
          bind:this={vote}
          {ui}
          {campaign}
          votes={mission.votes}
          held={held.length > 0}
          onrenew={showExpedition}
        />
      </div>
    {/if}
  </div>
</div>
