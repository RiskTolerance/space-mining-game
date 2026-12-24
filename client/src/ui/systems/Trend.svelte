<script lang="ts">
  interface Props {
    label: string;
    /** Oldest first, newest at the right edge. */
    values: readonly number[];
    /** The newest reading, which can be fresher than the trend's last sample. */
    now: number;
    /** The plot's bottom and top; the plot stretches to hold values past them. */
    range: readonly [number, number];
    /** Dashed lines, such as where a caution starts. */
    marks?: readonly { at: number; label: string }[];
    format: (value: number) => string;
    /** A second readout, such as how fast the value is moving. */
    note?: string;
    /** Seconds between samples, and how many samples fill the plot. */
    every?: number;
    samples?: number;
    class?: string;
  }

  let {
    label,
    values,
    now,
    range,
    marks = [],
    format,
    note,
    every = 2,
    samples = 60,
    class: className = "h-16",
  }: Props = $props();

  const WIDTH = 240;
  const HEIGHT = 60;

  const low = $derived(Math.min(range[0], ...values));
  const high = $derived(Math.max(range[1], ...values));
  const x = (i: number) => WIDTH - ((values.length - 1 - i) / (samples - 1)) * WIDTH;
  const y = (value: number) => HEIGHT - ((value - low) / (high - low || 1)) * HEIGHT;
  const line = $derived(
    values.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(""),
  );
  const shown = $derived(marks.filter((m) => m.at >= low && m.at <= high));

  /** How many samples back the mouse points. */
  let back = $state<number | null>(null);
  const picked = $derived(back === null ? -1 : values.length - 1 - back);
  const reading = $derived(values[picked]);

  function pick(e: PointerEvent & { currentTarget: HTMLElement }) {
    const box = e.currentTarget.getBoundingClientRect();
    back = Math.round(((box.right - e.clientX) / box.width) * (samples - 1));
  }
</script>

<figure class="min-w-0">
  <figcaption class="flex items-baseline justify-between gap-2">
    <span class="truncate text-xs text-dim">{label}</span>
    <span class="font-mono text-[13px] whitespace-nowrap text-ink tabular-nums">
      {#if reading !== undefined && back !== null}
        <span class="text-[11px] text-dim">−{Math.round(back * every * 10) / 10} s</span>
        {format(reading)}
      {:else}
        {format(now)}
      {/if}
    </span>
  </figcaption>
  <div
    class={["relative mt-1 border-b border-line-strong/60 bg-surface", className]}
    role="img"
    aria-label="{label}: {format(now)}"
    onpointermove={pick}
    onpointerleave={() => (back = null)}
  >
    <svg
      viewBox="0 0 {WIDTH} {HEIGHT}"
      preserveAspectRatio="none"
      class="absolute inset-0 size-full overflow-visible"
    >
      {#each shown as mark (mark.label)}
        <line
          x1="0"
          x2={WIDTH}
          y1={y(mark.at)}
          y2={y(mark.at)}
          class="stroke-dim/70"
          stroke-dasharray="3 3"
          vector-effect="non-scaling-stroke"
        />
      {/each}
      {#if reading !== undefined}
        <line
          x1={x(picked)}
          x2={x(picked)}
          y1="0"
          y2={HEIGHT}
          class="stroke-dim"
          vector-effect="non-scaling-stroke"
        />
      {/if}
      <path
        d={line}
        class="fill-none stroke-ink"
        stroke-width="2"
        stroke-linejoin="round"
        vector-effect="non-scaling-stroke"
      />
    </svg>
    {#each shown as mark (mark.label)}
      <span
        class="absolute left-1 -translate-y-1/2 bg-surface px-0.5 text-[10px] leading-none text-dim"
        style:top="{(y(mark.at) / HEIGHT) * 100}%"
      >
        {mark.label}
      </span>
    {/each}
  </div>
  {#if note !== undefined}
    <div class="mt-0.5 min-h-4 text-right font-mono text-[11px] text-dim tabular-nums">{note}</div>
  {/if}
</figure>
