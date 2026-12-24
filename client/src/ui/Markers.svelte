<script lang="ts">
  import { RESOURCE_INFO, tugColor } from "../game/resources";
  import type { MarkerView } from "./state.svelte";

  let { markers }: { markers: MarkerView } = $props();

  const BRACKET_COLOR = {
    far: "var(--color-dim)",
    ready: "var(--color-ok)",
    scanned: "var(--color-ok)",
    cutting: "var(--color-laser)",
  } as const;
  const BLOCK_COLOR = {
    free: "var(--color-ink)",
    despin: "var(--color-laser)",
    ready: "var(--color-ok)",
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

{#if markers.block}
  {@const b = markers.block}
  <!-- A freed block: tighter corners than a rock's, with its drift and distance. -->
  <div
    class="absolute top-0 left-0 will-change-transform"
    style:transform="translate({b.x - b.size / 2}px, {b.y - b.size / 2}px)"
    style:width="{b.size}px"
    style:height="{b.size}px"
    style:--c={BLOCK_COLOR[b.state]}
    style:--res={b.color}
  >
    <i class="absolute top-0 left-0 size-2 border-t-[1.5px] border-l-[1.5px] border-(--c)"></i>
    <i class="absolute top-0 right-0 size-2 border-t-[1.5px] border-r-[1.5px] border-(--c)"></i>
    <i class="absolute bottom-0 left-0 size-2 border-b-[1.5px] border-l-[1.5px] border-(--c)"></i>
    <i class="absolute right-0 bottom-0 size-2 border-r-[1.5px] border-b-[1.5px] border-(--c)"></i>
    <div
      class="absolute bottom-[calc(100%+4px)] left-1/2 -translate-x-1/2 text-center whitespace-nowrap"
    >
      <div class="text-[11px] tracking-[0.08em] text-(--res)">{b.label}</div>
      <div class="font-mono text-[10px] text-(--c)">{b.hint}</div>
    </div>
  </div>
{/if}

{#if markers.capture}
  {@const c = markers.capture}
  <!-- The deck's catch point: bring the block here. -->
  <div
    class="absolute top-0 left-0 will-change-transform"
    style:transform="translate({c.x}px, {c.y}px)"
    style:--c={c.ready ? "var(--color-ok)" : "var(--color-ink)"}
  >
    <div class="absolute -top-2 -left-2 size-4 border-[1.5px] border-dashed border-(--c)"></div>
    <div class="absolute -top-px -left-[3px] h-0.5 w-1.5 bg-(--c)"></div>
    <div
      class="absolute top-3 left-0 -translate-x-1/2 text-[10px] tracking-[0.1em] whitespace-nowrap text-(--c) uppercase"
    >
      Deck
    </div>
  </div>
{/if}

{#if markers.spot}
  {@const s = markers.spot}
  <!-- The aiming dot: the laser is invisible, so this is where it lands. -->
  <div
    class={[
      "absolute -top-1.5 -left-1.5 size-3 rounded-full border-[1.5px] will-change-transform",
      s.live ? "border-laser shadow-[0_0_8px_var(--color-laser)]" : "border-dim",
    ]}
    style:transform="translate({s.x}px, {s.y}px)"
  ></div>
{/if}

{#if markers.despinAim}
  {@const a = markers.despinAim}
  <!-- Where despin pulses should land: put the sight here. -->
  <div
    class="absolute top-0 left-0 will-change-transform"
    style:transform="translate({a.x}px, {a.y}px)"
  >
    <div
      class="absolute -top-[9px] -left-[9px] size-[18px] rounded-full border-[1.5px] border-laser"
    ></div>
    <i class="absolute -top-3.5 -left-px h-2 w-0.5 bg-laser"></i>
    <i class="absolute top-1.5 -left-px h-2 w-0.5 bg-laser"></i>
    <i class="absolute -top-px -left-3.5 h-0.5 w-2 bg-laser"></i>
    <i class="absolute -top-px left-1.5 h-0.5 w-2 bg-laser"></i>
  </div>
{/if}

{#if markers.waypoint}
  {@const w = markers.waypoint}
  <div
    class="absolute top-0 left-0 will-change-transform"
    style:transform="translate({w.x}px, {w.y}px)"
    style:--c={w.urgent
      ? "var(--color-dock)"
      : "color-mix(in srgb, var(--color-dock) 55%, transparent)"}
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

{#each markers.faces as face (face.number)}
  <!-- A cracked ice face: how much ice is left, and more of it in the middle of the view. -->
  <div
    class={["absolute top-0 left-0 will-change-transform", face.hidden && "opacity-45"]}
    style:transform="translate({face.x}px, {face.y}px)"
    style:--res={RESOURCE_INFO.ice.color}
  >
    <div
      class="absolute -top-[5px] -left-[5px] grid size-2.5 grid-cols-2 gap-px"
      aria-hidden="true"
    >
      <i class="bg-(--res)"></i><i class="border border-(--res)"></i>
      <i class="border border-(--res)"></i><i class="bg-(--res)"></i>
    </div>
    <div class="absolute top-2.5 left-0 -translate-x-1/2 text-center font-mono whitespace-nowrap">
      <div class="text-[11px] text-(--res)">{face.label}</div>
      {#if face.detail}<div class="text-[10px] text-dim">{face.detail}</div>{/if}
    </div>
  </div>
{/each}

{#each markers.tags as tag (tag.tug)}
  <div
    class="absolute top-0 left-0 -ml-[30px] w-[60px] text-center font-mono text-[10px] text-(--tug) will-change-transform"
    style:transform="translate({tag.x}px, {tag.y}px)"
    style:--tug={tugColor(tag.tug)}
  >
    {tag.label}
  </div>
{/each}
