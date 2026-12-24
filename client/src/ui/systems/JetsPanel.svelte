<script lang="ts">
  import type { JetsPage, SwitchStates, SystemAction } from "../state.svelte";
  import { panelKey } from "./keys";
  import Meter from "./Meter.svelte";
  import PanelButton from "./PanelButton.svelte";
  import Trend from "./Trend.svelte";
  import { JET_NAMES } from "./words";

  interface Props {
    page: JetsPage;
    switches: SwitchStates;
    locked: boolean;
    act: (action: SystemAction) => void;
  }

  let { page, switches, locked, act }: Props = $props();

  const KEYS = ["A", "S", "D", "F", "G", "H"];

  const kelvin = (v: number) => `${Math.round(v)} K`;
  const setJet = (jet: number) => act({ kind: "setJet", jet, enabled: !switches.jets[jet] });

  function onkeydown(e: KeyboardEvent) {
    const jet = KEYS.indexOf(panelKey(e)?.replace("Key", "") ?? "");
    if (jet >= 0 && !locked) setJet(jet);
  }
</script>

<svelte:window {onkeydown} />

<div class="flex h-full flex-col gap-5">
  <div class="grid grid-cols-3 gap-4">
    {#each JET_NAMES as name, jet (name)}
      <section class="flex flex-col gap-2 border border-line-strong/60 p-3" aria-label="{name} jet">
        <Trend
          label="{name} jet"
          values={page.tempTrends[jet]!}
          now={page.temps[jet]!}
          range={[280, page.safeTemp + 40]}
          marks={[{ at: page.safeTemp, label: `hot ${page.safeTemp} K` }]}
          format={kelvin}
          class="h-20"
        />
        <PanelButton
          key={KEYS[jet]}
          normal={switches.jets[jet]}
          disabled={locked}
          onclick={() => setJet(jet)}
        >
          <span class="flex-1">Jet {switches.jets[jet] ? "on" : "off"}</span>
          <span class="text-[11px] text-dim">switch {switches.jets[jet] ? "off" : "on"}</span>
        </PanelButton>
      </section>
    {/each}
  </div>
  <div class="w-1/2">
    <Meter
      label="How much the jets are firing"
      reading="{Math.round(page.duty * 100)}% of the time"
      share={page.duty}
    />
    <p class="mt-2 text-xs text-dim">Each jet is named for the way it pushes the tug.</p>
  </div>
</div>
