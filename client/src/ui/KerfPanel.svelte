<script lang="ts">
  import {
    BLOCKED,
    formatKelvin,
    formatLineEnergy,
    formatPower,
    formatSize,
    REGIME,
  } from "./cutting";
  import LogGauge from "./LogGauge.svelte";
  import SegmentStrip from "./SegmentStrip.svelte";
  import type { BlockPlanState, CutterState } from "./state.svelte";

  interface Props {
    cutting: CutterState;
    /** The scanned block being cut, if this client has the scan. */
    plan: BlockPlanState | null;
    /** This player turns the knobs (the cutter seat, by hand). */
    hands: boolean;
  }

  let { cutting, plan, hands }: Props = $props();

  const regime = $derived(REGIME[cutting.regime]);
  /** A focal band narrower than the material's band is worth holding to (metal). */
  const focusMatters = $derived(
    cutting.focalBand[1] - cutting.focalBand[0] < cutting.band[1] - cutting.band[0],
  );
  const settings = $derived([
    { label: "Power", keys: "W S", value: formatPower(cutting.power) },
    { label: "Sweep", keys: "A D", value: `${cutting.sweep.toPrecision(2)} m/s` },
    { label: "Spot", keys: "Q E", value: formatSize(cutting.spot) },
    { label: "Focus", keys: "wheel", value: `${cutting.focus.toFixed(0)} m` },
  ]);
</script>

<!-- The cut line, what the beam is doing to the face, and the knobs that set it. -->
{#if plan}
  <SegmentStrip segments={plan.segments} current={cutting.segment[0]} glazed={cutting.glazed} />
{/if}
<div class="mt-1.5 h-1 bg-white/6">
  <div class="h-full bg-laser" style:width="{cutting.progress * 100}%"></div>
</div>

<div class="mt-2.5 min-h-[42px]">
  {#if cutting.blocked}
    <div class="text-sm tracking-[0.08em] text-warn">◆ Paused</div>
    <div class="text-xs text-warn">{BLOCKED[cutting.blocked].cutter}</div>
  {:else}
    <div
      class={[
        "text-sm tracking-[0.08em]",
        { "text-ok": regime.tone === "ok", "text-warn": regime.tone === "caution" },
      ]}
    >
      {regime.tone === "caution" ? "◆ " : ""}{regime.word}
    </div>
    <div class="text-xs text-dim">
      {cutting.auto ? "The auto-cutter holds the window" : regime.cue}
    </div>
  {/if}
</div>

<div class="mt-2 flex flex-col gap-2">
  <LogGauge
    label="Charge"
    value={cutting.charge}
    text={formatKelvin(cutting.charge)}
    band={cutting.window}
    bandText="window {formatKelvin(cutting.window[0])}–{formatKelvin(cutting.window[1])}"
    span={4}
  />
  <LogGauge
    label="Line energy"
    value={cutting.lineEnergy}
    text={formatLineEnergy(cutting.lineEnergy)}
    band={cutting.lineBand}
    bandText="band {formatLineEnergy(cutting.lineBand[0])}–{formatLineEnergy(cutting.lineBand[1])}"
  />
</div>

<div class="mt-2.5 grid grid-cols-4 gap-1.5 border-t border-line pt-2">
  {#each settings as s (s.label)}
    <div class="flex flex-col">
      <span class="label text-dim">{s.label}</span>
      <span class="font-mono text-xs tabular-nums">{s.value}</span>
      {#if hands && !cutting.auto}
        <kbd class="mt-0.5 self-start border border-faint px-1 font-mono text-[9px] text-faint">
          {s.keys}
        </kbd>
      {/if}
    </div>
  {/each}
</div>

<div class="mt-2 flex justify-between font-mono text-[11px] text-dim tabular-nums">
  <span>
    {cutting.standoff.toFixed(0)} m
    <span class="text-faint">of {cutting.band[0].toFixed(0)}–{cutting.band[1].toFixed(0)}</span>
    {#if focusMatters}
      <span class="text-faint">
        · focus {cutting.focalBand[0].toFixed(0)}–{cutting.focalBand[1].toFixed(0)}
      </span>
    {/if}
  </span>
  <span class={cutting.quality < 0.7 ? "text-warn" : ""}>
    quality {Math.round(cutting.quality * 100)}%
  </span>
</div>
