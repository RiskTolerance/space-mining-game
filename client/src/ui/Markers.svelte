<script lang="ts">
  import { slotColor } from "../game/resources";
  import type { MarkerView } from "./state.svelte";

  let { markers }: { markers: MarkerView } = $props();

  const BRACKET_COLOR = {
    far: "var(--color-dim)",
    ready: "var(--color-ok)",
    cutting: "#ffb070",
  } as const;
</script>

{#if markers.bracket}
  {@const b = markers.bracket}
  <div
    class="absolute top-0 left-0 will-change-transform"
    style:transform="translate({b.x - b.size / 2}px, {b.y - b.size / 2}px)"
    style:width="{b.size}px"
    style:height="{b.size}px"
    style:--c={BRACKET_COLOR[b.state]}
    style:--res={b.color}
  >
    <i class="absolute top-0 left-0 size-3 border-t-2 border-l-2 border-(--c)"></i>
    <i class="absolute top-0 right-0 size-3 border-t-2 border-r-2 border-(--c)"></i>
    <i class="absolute bottom-0 left-0 size-3 border-b-2 border-l-2 border-(--c)"></i>
    <i class="absolute right-0 bottom-0 size-3 border-r-2 border-b-2 border-(--c)"></i>
    <div
      class="absolute top-[calc(100%+6px)] left-1/2 -translate-x-1/2 text-center whitespace-nowrap"
    >
      <div class="text-xs tracking-[0.08em] text-(--res)">{b.label}</div>
      <div class="font-mono text-[11px] text-(--c)">{b.hint}</div>
    </div>
  </div>
{/if}

{#if markers.waypoint}
  {@const w = markers.waypoint}
  <div
    class="absolute top-0 left-0 will-change-transform"
    style:transform="translate({w.x}px, {w.y}px)"
    style:--c={w.urgent ? "var(--color-dock)" : "rgb(92 255 200 / 0.55)"}
  >
    <div
      class={[
        "absolute -top-[7px] -left-[7px] size-3 rotate-45 border-[1.5px] border-(--c)",
        w.urgent && "bg-dock/25 shadow-[0_0_12px_var(--c)]",
      ]}
    ></div>
    <div
      class="absolute top-3 left-0 -translate-x-1/2 text-[11px] tracking-[0.1em] whitespace-nowrap text-(--c) uppercase"
    >
      {w.label}
    </div>
  </div>
{/if}

{#each markers.tags as tag (tag.slot)}
  <div
    class="absolute top-0 left-0 -ml-[30px] w-[60px] text-center font-mono text-[10px] will-change-transform"
    style:transform="translate({tag.x}px, {tag.y}px)"
    style:color={slotColor(tag.slot)}
  >
    {tag.label}
  </div>
{/each}
