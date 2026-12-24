<script lang="ts">
  import { RESOURCE_INFO } from "../../game/resources";
  import type { Deposit, OpticsPage, SystemAction } from "../state.svelte";
  import { panelKey } from "./keys";
  import Meter from "./Meter.svelte";
  import PanelButton from "./PanelButton.svelte";
  import Trend from "./Trend.svelte";
  import { DEPOSIT_INFO, DEPOSITS } from "./words";

  interface Props {
    page: OpticsPage;
    /** The panel only shows: the other tug's crew works it. */
    locked: boolean;
    act: (action: SystemAction) => void;
  }

  let { page, locked, act }: Props = $props();

  const WORK = {
    purging: "Purging",
    warming: "Warming the window",
    indexing: "Changing the slide",
  };
  const ACTIONS: Record<string, SystemAction> = {
    KeyW: { kind: "warmWindow" },
    KeyI: { kind: "indexSlide" },
    KeyP: { kind: "purge" },
  };

  const remedies = $derived<Record<Deposit, { key: string; label: string }>>({
    frost: { key: "W", label: "Warm window · 8 s" },
    film: { key: "I", label: `Change slide · ${page.slides} left` },
    grit: { key: "P", label: `Purge · ${page.purgeCharges} left` },
  });
  /** A deposit wears the colour of the ore it comes from. */
  const color = (deposit: Deposit) => RESOURCE_INFO[DEPOSIT_INFO[deposit].from].color;

  /** Spots over the window, always in the same places, which deposits cover from the first on. */
  const SPOTS = Array.from({ length: 150 }, (_, i) => {
    const angle = i * 2.399963;
    // Shuffled outward, so a little cover is spread over the whole window.
    const radius = Math.sqrt((((i * 67) % 150) + 0.5) / 150) * 43;
    return { id: i, x: 50 + Math.cos(angle) * radius, y: 50 + Math.sin(angle) * radius };
  });
  const cover = $derived.by(() => {
    let from = 0;
    return DEPOSITS.flatMap((deposit, d) => {
      const count = Math.round(page.deposits[d]! * SPOTS.length);
      const spots = SPOTS.slice(from, from + count);
      from += count;
      return spots.map((spot) => ({ ...spot, deposit }));
    });
  });

  const percent = (v: number) => `${Math.round(v * 100)}%`;
  const kelvin = (v: number) => `${Math.round(v)} K`;

  function onkeydown(e: KeyboardEvent) {
    const action = ACTIONS[panelKey(e) ?? ""];
    if (action && !locked) act(action);
  }
</script>

<svelte:window {onkeydown} />

<div class="grid h-full grid-rows-[auto_1fr] gap-5">
  <div class="grid grid-cols-[180px_1fr] gap-5">
    <figure>
      <svg viewBox="0 0 100 100" class="block w-full" role="img" aria-label="The laser window">
        <circle cx="50" cy="50" r="47" class="fill-surface stroke-line-strong" stroke-width="1.5" />
        {#each cover as spot (spot.id)}
          {#if spot.deposit === "film"}
            <circle cx={spot.x} cy={spot.y} r="4" fill={color("film")} opacity="0.75" />
          {:else if spot.deposit === "frost"}
            <path
              d="M{spot.x - 3} {spot.y}h6M{spot.x} {spot.y - 3}v6"
              stroke={color("frost")}
              stroke-width="1.2"
            />
          {:else}
            <rect x={spot.x - 1.6} y={spot.y - 1.6} width="3.2" height="3.2" fill={color("grit")} />
          {/if}
        {/each}
      </svg>
      <figcaption class="mt-1 text-center text-xs text-dim">Window camera</figcaption>
    </figure>

    <div class="flex flex-col gap-3">
      <h3 class="label text-dim">What covers the window</h3>
      {#each DEPOSITS as deposit, d (deposit)}
        {@const { name, from } = DEPOSIT_INFO[deposit]}
        <div class="grid grid-cols-[1fr_190px] items-end gap-4">
          <Meter
            label="{name} · cutting {RESOURCE_INFO[from].name.toLowerCase()}"
            reading={percent(page.deposits[d]!)}
            share={page.deposits[d]!}
            color={color(deposit)}
          />
          <PanelButton
            key={remedies[deposit].key}
            disabled={locked}
            onclick={() => act(ACTIONS[`Key${remedies[deposit].key}`]!)}
          >
            {remedies[deposit].label}
          </PanelButton>
        </div>
      {/each}
      <div class="h-9">
        {#if page.work}
          <Meter
            label={WORK[page.work.kind]}
            reading="{page.work.left.toFixed(1)} s"
            share={1 - page.work.left / page.work.of}
            color="var(--color-accent)"
          />
        {/if}
      </div>
    </div>
  </div>

  <div class="grid grid-cols-2 content-start gap-5">
    <Trend
      label="Beam through the window"
      values={page.transmissionTrend}
      now={page.transmission}
      range={[0.5, 1]}
      marks={[{ at: 0.85, label: "caution 85%" }]}
      format={percent}
      class="h-32"
    />
    <Trend
      label="Window temperature"
      values={page.windowTempTrend}
      now={page.windowTemp}
      range={[280, page.windowLimits[2] + 10]}
      marks={[
        { at: page.windowLimits[0], label: `caution ${page.windowLimits[0]} K` },
        { at: page.windowLimits[1], label: `warning ${page.windowLimits[1]} K` },
        { at: page.windowLimits[2], label: `cracks ${page.windowLimits[2]} K` },
      ]}
      format={kelvin}
      class="h-32"
    />
  </div>
</div>
