<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    subtitle?: string;
    /** Right-aligned readout in the header, e.g. a clock or a count. */
    meta?: string;
    /** Which side it sits on; the accent rule goes on that edge. */
    side?: "left" | "right";
    /** Top or bottom corner. */
    place?: "top" | "bottom";
    class?: string;
    children: Snippet;
  }

  let {
    title,
    subtitle,
    meta,
    side = "left",
    place = "top",
    class: className,
    children,
  }: Props = $props();
</script>

<section
  class={[
    "absolute border border-line bg-panel px-3.5 pt-3 pb-3.5 backdrop-blur-md",
    place === "top" ? "top-4" : "bottom-4",
    side === "left" ? "left-4 border-l-2 border-l-signal" : "right-4 border-r-2 border-r-signal",
    className,
  ]}
>
  <header class="mb-2 flex items-baseline justify-between gap-4">
    <div>
      <div class="text-[15px] font-semibold tracking-[0.18em] uppercase">{title}</div>
      {#if subtitle}
        <div class="label text-dim">{subtitle}</div>
      {/if}
    </div>
    {#if meta}
      <div class="font-mono text-xs tabular-nums">{meta}</div>
    {/if}
  </header>
  {@render children()}
</section>
