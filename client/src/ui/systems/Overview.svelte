<script lang="ts">
  import type { SystemsState, TugSystem } from "../state.svelte";
  import BayBoard from "./BayBoard.svelte";
  import Meter from "./Meter.svelte";
  import StatusTag from "./StatusTag.svelte";
  import { alertText, SYSTEM_NAMES } from "./words";

  interface Props {
    tug: SystemsState;
    onpick: (system: TugSystem) => void;
  }

  let { tug, onpick }: Props = $props();

  const percent = (v: number) => `${Math.round(v * 100)}%`;
</script>

<div class="flex h-full flex-col gap-5">
  <section>
    <h3 class="label text-dim">What the sensors report</h3>
    {#if tug.alerts.length === 0}
      <p class="mt-2 text-sm text-dim">No alerts from any of the five systems.</p>
    {:else}
      <ul class="mt-2 border-t border-line-strong/40">
        {#each tug.alerts as alert (`${alert.system} ${alert.symptom}`)}
          <li class="border-b border-line-strong/40">
            <button
              type="button"
              onclick={() => onpick(alert.system)}
              class="grid w-full cursor-pointer grid-cols-[90px_70px_1fr] items-center gap-3 py-1.5 text-left hover:bg-surface focus-visible:outline-2 focus-visible:outline-accent"
            >
              <span><StatusTag status={alert.status} /></span>
              <span class="text-dim">{SYSTEM_NAMES[alert.system]}</span>
              <span class="text-ink">{alertText(alert)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section>
    <h3 class="label text-dim">What the tug can do as it stands</h3>
    <div class="mt-2 grid grid-cols-3 gap-5">
      <Meter
        label="Laser power"
        reading={percent(tug.limits.cutterPower)}
        share={tug.limits.cutterPower}
      />
      <Meter label="Thrust" reading={percent(tug.limits.thrust)} share={tug.limits.thrust} />
      <Meter
        label="Scanner range"
        reading={percent(tug.limits.sensorRange)}
        share={tug.limits.sensorRange}
      />
    </div>
  </section>

  {#if tug.bay}
    <BayBoard bay={tug.bay} />
  {/if}
</div>
