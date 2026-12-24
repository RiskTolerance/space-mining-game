<script lang="ts">
  interface Props {
    label: string;
    /** The value as text, with its unit. */
    reading: string;
    /** How full the bar is, 0–1. */
    share: number;
    /** The bar's colour, as a CSS colour; ink if left out. */
    color?: string;
  }

  let { label, reading, share, color = "var(--color-ink)" }: Props = $props();
</script>

<div>
  <div class="flex items-baseline justify-between gap-2">
    <span class="text-xs text-dim">{label}</span>
    <span class="font-mono text-xs text-ink tabular-nums">{reading}</span>
  </div>
  <div class="mt-1 h-1.5 bg-white/10" style:--bar={color}>
    <div
      class="h-full bg-(--bar) transition-[width] duration-200 ease-linear"
      style:width="{Math.min(Math.max(share, 0), 1) * 100}%"
    ></div>
  </div>
</div>
