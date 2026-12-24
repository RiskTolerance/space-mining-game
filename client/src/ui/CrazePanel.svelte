<script lang="ts">
  import { formatIce } from "../game/harvest";
  import { RESOURCE_INFO } from "../game/resources";
  import { BLOCKED, formatPower } from "./cutting";
  import type { CrazeState, CutterState } from "./state.svelte";

  interface Props {
    cutting: CutterState;
    craze: CrazeState;
    /** Share of the face that has to come loose before it counts as cracked. */
    minLoose: number;
    /** This player aims the beam and sets its power (the cutter seat, by hand). */
    hands: boolean;
  }

  let { cutting, craze, minLoose, hands }: Props = $props();

  const cells = $derived(
    craze.heat.map((heat, i) => {
      const [row, column] = [Math.floor(i / 8), i % 8];
      const bit = (rows: readonly number[]) => (((rows[row] ?? 0) >> column) & 1) === 1;
      return {
        heat: Math.min(heat / craze.burstHeat, 1),
        loose: bit(craze.loose),
        pocket: bit(craze.pockets),
        aimed: row === craze.cell[0] && column === craze.cell[1],
      };
    }),
  );
  const enough = $derived(cutting.progress >= minLoose);
  const cue = $derived.by(() => {
    if (cutting.auto) return "The auto-cutter works every other cell";
    if (enough) return "4 calls it done · more loose ice is more water";
    return "Heat every other cell · cracks run where hot meets cold";
  });
</script>

<!-- The face as an 8 × 8 grid, seen as the crew sees it: warm cells, loose ice and gas pockets. -->
<div class="flex gap-3" style:--res={RESOURCE_INFO.ice.color}>
  <div class="grid size-[136px] shrink-0 grid-cols-8 gap-px" aria-hidden="true">
    {#each cells as cell, i (i)}
      <div
        class={[
          "relative",
          cell.loose ? "bg-(--res)/70" : "bg-white/6",
          cell.aimed && "outline-[1.5px] outline-laser",
        ]}
      >
        {#if !cell.loose}
          <div class="absolute inset-0 bg-laser" style:opacity={cell.heat * 0.85}></div>
          {#if cell.pocket}
            <span
              class={[
                "absolute inset-0 grid place-items-center text-[8px] leading-none",
                cell.heat > 0.6 ? "text-white" : "text-warn",
              ]}>◆</span
            >
          {/if}
        {/if}
      </div>
    {/each}
  </div>

  <dl class="flex min-w-0 grow flex-col gap-1.5 text-xs">
    <div>
      <dt class="label text-dim">Loose</dt>
      <dd class={["font-mono text-lg tabular-nums", enough ? "text-ok" : "text-ink"]}>
        {Math.round(cutting.progress * 100)}%
        <span class="text-[11px] text-faint">of {Math.round(minLoose * 100)}</span>
      </dd>
    </div>
    <div>
      <dt class="label text-dim">Gives</dt>
      <dd class="font-mono tabular-nums">{craze.water > 0 ? formatIce(craze.water) : "—"}</dd>
    </div>
    <div>
      <dt class="label text-dim">Bursts</dt>
      <dd class={["font-mono tabular-nums", craze.bursts > 0 && "text-warn"]}>
        {craze.bursts > 0 ? `◆ ${craze.bursts}` : "none"}
      </dd>
    </div>
  </dl>
</div>

<!-- The mark is where the face counts as cracked. -->
<div class="relative mt-2.5 h-1 bg-white/6">
  <div
    class={["h-full", enough ? "bg-ok" : "bg-laser"]}
    style:width="{cutting.progress * 100}%"
  ></div>
  <div class="absolute -top-0.5 h-2 w-0.5 bg-ink" style:left="{minLoose * 100}%"></div>
</div>

<div class="mt-2 min-h-[34px] text-xs">
  {#if cutting.blocked}
    <span class="text-warn">◆ Paused · {BLOCKED[cutting.blocked].cutter}</span>
  {:else}
    <span class={enough ? "text-ok" : "text-dim"}>{cue}</span>
  {/if}
</div>

<div class="mt-1 flex justify-between font-mono text-[11px] text-dim tabular-nums">
  <span>
    {cutting.standoff.toFixed(0)} m
    <span class="text-faint">of {cutting.band[0].toFixed(0)}–{cutting.band[1].toFixed(0)}</span>
  </span>
  <span>
    {formatPower(cutting.power)}
    {#if hands && !cutting.auto}
      <kbd class="ml-1 border border-faint px-1 text-[9px] text-faint">W S</kbd>
    {/if}
  </span>
</div>
