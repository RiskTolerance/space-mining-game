<script lang="ts">
  import type { Target } from "../game/targeting";
  import { BLOCKED, CATCH, CATCH_NEAR } from "./cutting";
  import type { Rules, ScanState, ShipState } from "./state.svelte";

  interface Props {
    ship: ShipState;
    rules: Rules;
    target: Target | null;
    scan: ScanState | null;
    /** This player works the cutter too (solo), so the cutter's keys are theirs. */
    cutter: boolean;
  }

  let { ship, rules, target, scan, cutter }: Props = $props();

  /** Metres between the tape's numbered ticks. */
  const TICK = 20;

  /** The standoff to hold: on a cut, or lining up on a scanned face. */
  const tape = $derived.by(() => {
    const c = ship.cutting;
    if (c.mode === "kerf" || c.mode === "crazing") {
      return {
        standoff: c.standoff,
        band: c.band,
        focal: c.focalBand[1] - c.focalBand[0] < c.band[1] - c.band[0] ? c.focalBand : null,
        blocked: c.blocked,
        accel: c.stationAccel,
      };
    }
    const work = scan && (scan.blocks.length > 0 || c.crazeCheck === "ready");
    if (c.mode === "idle" && work && target?.asteroid.id === scan.rock) {
      return {
        standoff: target.distance,
        band: scan.band,
        focal: null,
        blocked: null,
        accel: null,
      };
    }
    return null;
  });
  const top = $derived(rules.beamRange);
  const ticks = $derived(Array.from({ length: Math.floor(top / TICK) + 1 }, (_, i) => i * TICK));
  const at = (m: number) => Math.min(Math.max(m / top, 0), 1) * 100;
  const hold = $derived.by(() => {
    if (!tape) return null;
    const [lo, hi] = tape.focal ?? tape.band;
    if (tape.standoff < lo)
      return { text: `Back off · ${(lo - tape.standoff).toFixed(0)} m`, ok: false };
    if (tape.standoff > hi)
      return { text: `Close in · ${(tape.standoff - hi).toFixed(0)} m`, ok: false };
    return { text: "Hold here", ok: true };
  });

  const block = $derived(
    !tape && ship.catch && ship.catch.distance <= CATCH_NEAR ? ship.catch : null,
  );
  const checks = $derived(
    block
      ? [
          {
            label: "Drift",
            value: block.relativeSpeed,
            limit: rules.catchSpeed,
            unit: "m/s",
            digits: 2,
          },
          {
            label: "Tumble",
            value: block.tipSpeed,
            limit: rules.catchTipSpeed,
            unit: "m/s",
            digits: 2,
          },
          { label: "Reach", value: block.distance, limit: rules.catchReach, unit: "m", digits: 1 },
        ]
      : [],
  );
  const verdict = $derived.by(() => {
    if (!block) return null;
    const v = CATCH[block.check];
    if (block.check === "tumbling" && !cutter)
      return { ...v, text: "Tumbling · your cutter despins it" };
    return v;
  });
</script>

{#if tape && hold}
  <!-- The standoff tape: where the tug is against the band the material needs. -->
  <div class="absolute top-1/2 left-[calc(50%+96px)] -translate-y-1/2 max-sm:hidden">
    <div class="mb-1.5 label text-dim">Standoff</div>
    <div class="relative h-[170px] w-[92px]">
      <div class="absolute inset-y-0 left-[46px] w-1.5 bg-white/6 outline outline-white/5"></div>
      <div
        class="absolute left-[46px] w-1.5 bg-ok/60"
        style:bottom="{at(tape.band[0])}%"
        style:top="{100 - at(tape.band[1])}%"
      ></div>
      {#if tape.focal}
        <!-- The narrower span over which the spot holds focus (metal). -->
        <div
          class="absolute left-[55px] w-1.5 border-y border-r border-ink"
          style:bottom="{at(tape.focal[0])}%"
          style:top="{100 - at(tape.focal[1])}%"
        ></div>
      {/if}
      {#each ticks as tick (tick)}
        <div
          class="absolute left-[66px] translate-y-1/2 font-mono text-[9px] text-faint tabular-nums"
          style:bottom="{at(tick)}%"
        >
          {tick}
        </div>
      {/each}
      <div
        class={[
          "absolute left-0 flex translate-y-1/2 items-center gap-0.5 font-mono text-xs tabular-nums",
          hold.ok ? "text-ok" : "text-warn",
        ]}
        style:bottom="{at(tape.standoff)}%"
      >
        <span class="w-[34px] text-right">{tape.standoff.toFixed(0)}</span>
        <span class="text-[10px]">▶</span>
      </div>
    </div>
    <div class="mt-2 w-[190px] text-xs">
      <div class={hold.ok ? "text-ok" : "text-warn"}>{hold.ok ? "" : "◆ "}{hold.text}</div>
      {#if tape.blocked}
        <div class="text-warn">◆ {BLOCKED[tape.blocked].pilot}</div>
      {/if}
      {#if tape.accel !== null}
        {@const lathe = tape.accel > rules.finePointingAccel}
        <div class="font-mono text-[11px] whitespace-nowrap text-dim tabular-nums">
          {lathe ? "Lathe" : "Spin-match"} · {tape.accel.toFixed(2)} / {rules.finePointingAccel} m/s²
        </div>
        {#if lathe}
          <div class="text-[11px] text-faint">
            Too fast to follow · the face comes round once a turn
          </div>
        {/if}
      {/if}
    </div>
  </div>
{:else if block && verdict}
  <!-- The catch cue: drift, tumble and reach against what the deck can take. -->
  <div class="absolute top-1/2 left-[calc(50%+96px)] w-[200px] -translate-y-1/2 max-sm:hidden">
    <div class="mb-1.5 label text-dim">Catch</div>
    {#each checks as c (c.label)}
      {@const ok = c.value <= c.limit}
      <div class="mb-1.5">
        <div class="flex justify-between font-mono text-[11px] tabular-nums">
          <span class="label text-dim">{c.label}</span>
          <span class={ok ? "text-ok" : "text-ink"}>
            {c.value.toFixed(c.digits)}
            {c.unit}
            <span class="text-faint">/ {c.limit} {c.unit}</span>
          </span>
        </div>
        <div class="relative mt-0.5 h-1 bg-white/6">
          <div
            class={["h-full", ok ? "bg-ok" : "bg-dim"]}
            style:width="{Math.min(c.value / (2 * c.limit), 1) * 100}%"
          ></div>
          <div class="absolute -inset-y-0.5 left-1/2 w-px bg-ink/70"></div>
        </div>
      </div>
    {/each}
    <div
      class={[
        "mt-1 text-xs",
        { "text-ok": verdict.tone === "ok", "text-warn": verdict.tone === "caution" },
      ]}
    >
      {verdict.tone === "caution" ? "◆ " : ""}{verdict.text}
    </div>
  </div>
{/if}
