<script lang="ts">
  import { logShare } from "./cutting";

  interface Props {
    label: string;
    /** The value, and how it reads. */
    value: number;
    text: string;
    /** Where the value should sit, and how its ends read. */
    band: readonly [number, number];
    bandText: string;
    /** How far past the band each end of the scale runs, as a factor. */
    span?: number;
  }

  let { label, value, text, band, bandText, span = 10 }: Props = $props();

  const valid = $derived(band[0] > 0 && band[1] > band[0]);
  const lo = $derived(band[0] / span);
  const hi = $derived(band[1] * span);
  const inside = $derived(valid && value >= band[0] && value <= band[1]);
</script>

<!-- A log scale, since what the beam needs spans decades between materials. -->
<div>
  <div class="mb-1 flex items-baseline justify-between">
    <span class="label text-dim">{label}</span>
    <span class={["font-mono text-xs tabular-nums", inside ? "text-ok" : "text-warn"]}>
      {text}
    </span>
  </div>
  <div class="relative h-2 bg-white/6 outline outline-white/5">
    {#if valid}
      <div
        class="absolute inset-y-0 border-x border-ok bg-ok/20"
        style:left="{logShare(band[0], lo, hi) * 100}%"
        style:right="{(1 - logShare(band[1], lo, hi)) * 100}%"
      ></div>
    {/if}
    <div
      class={[
        "absolute -inset-y-0.5 w-0.5 -translate-x-1/2",
        inside ? "bg-ink" : "bg-warn shadow-[0_0_6px_var(--color-warn)]",
      ]}
      style:left="{logShare(value, lo, hi) * 100}%"
    ></div>
  </div>
  <div class="mt-0.5 text-right font-mono text-[10px] text-faint tabular-nums">{bandText}</div>
</div>
