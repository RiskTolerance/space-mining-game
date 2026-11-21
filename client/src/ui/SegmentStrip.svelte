<script lang="ts">
  import { RESOURCE_INFO } from "../game/resources";
  import type { SegmentState } from "./state.svelte";

  interface Props {
    /** The cut line, in order; each drawn as long as it is. */
    segments: readonly SegmentState[];
    /** On a cut under way: the segment under the beam. Those before it are cut. */
    current?: number | null;
    /** Segments the beam has glazed. */
    glazed?: readonly number[];
  }

  let { segments, current = null, glazed = [] }: Props = $props();
</script>

<!-- One cell per segment: solid stone, a crack (quick), a vein (cuts like metal), ◆ a pocket. -->
<div class="flex h-2.5 gap-0.5" style:--vein={RESOURCE_INFO.iron.color}>
  {#each segments as segment, i (i)}
    {@const cut = current !== null && i < current}
    {@const under = current === i}
    <div
      class={[
        "relative min-w-1",
        cut
          ? "bg-laser"
          : segment.grain
            ? "bg-(--vein)/70"
            : segment.crack
              ? "bg-[repeating-linear-gradient(90deg,var(--color-dim)_0_3px,transparent_3px_5px)]"
              : "bg-dim/55",
        under && "animate-blink outline-[1.5px] outline-laser",
        glazed.includes(i) && "border-b-2 border-warn",
      ]}
      style:flex-grow={segment.length}
      title={[
        `${segment.length.toFixed(1)} m`,
        segment.crack && "crack",
        segment.grain && "vein",
        segment.pocket && "pocket",
      ]
        .filter(Boolean)
        .join(" · ")}
    >
      {#if segment.pocket}
        <span class="absolute -top-3.5 left-1/2 -translate-x-1/2 text-[9px] text-warn">◆</span>
      {/if}
    </div>
  {/each}
</div>
