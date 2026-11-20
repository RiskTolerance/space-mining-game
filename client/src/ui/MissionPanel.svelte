<script lang="ts">
  import { formatClock, formatTonnes, RESOURCE_INFO, RESOURCES } from "../game/resources";
  import Panel from "./Panel.svelte";
  import type { MissionPhase, MissionState } from "./state.svelte";

  let { mission }: { mission: MissionState } = $props();

  const PHASE_TEXT: Record<MissionPhase, string> = {
    mining: "Fill the hold, haul it home",
    recall: "Quotas met · return to the Meridian",
    departing: "Main drive ignition",
    complete: "Under way",
  };

  const quotas = $derived(
    RESOURCES.map((r) => {
      const delivered = mission.delivered[r];
      const required = mission.required[r];
      return {
        resource: r,
        ...RESOURCE_INFO[r],
        delivered: Math.min(delivered, required),
        required,
        share: required > 0 ? Math.min(delivered / required, 1) : 1,
        met: delivered >= required,
      };
    }),
  );
</script>

<Panel
  title="EEV Meridian"
  subtitle="Belt resupply · Level 1"
  meta="T+ {formatClock(mission.elapsed)}"
  class="w-[300px] max-sm:w-[calc(100vw-64px)]"
>
  <div
    class={[
      "mb-2.5 border-b border-line pb-2.5 label",
      mission.phase === "recall" ? "text-ok" : "text-signal",
    ]}
  >
    {PHASE_TEXT[mission.phase]}
  </div>

  {#each quotas as q (q.resource)}
    <div class="mt-2.5 first:mt-0" style:--res={q.color}>
      <div class="mb-1 flex justify-between">
        <span class="label text-(--res)">
          {q.name}
          {#if q.met}<span class="text-ok">&nbsp;✓ met</span>{/if}
        </span>
        <span class="font-mono text-xs tabular-nums">
          {formatTonnes(q.delivered)} / {formatTonnes(q.required)} t
        </span>
      </div>
      <div class="h-1.5 overflow-hidden bg-white/6 outline outline-white/5">
        <div
          class="h-full bg-(--res) shadow-[0_0_10px_var(--res)] transition-[width] duration-250 ease-out"
          style:width="{q.share * 100}%"
        ></div>
      </div>
    </div>
  {/each}

  <div class="mt-3 flex justify-between border-t border-line pt-2 label text-faint">
    <span>Tug propellant issued</span>
    <span class="font-mono normal-case tabular-nums"
      >{formatTonnes(mission.propellantIssued)} t</span
    >
  </div>
</Panel>
