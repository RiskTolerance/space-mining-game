<script lang="ts">
  import type { SwitchStates, SystemAction, ThermalPage } from "../state.svelte";
  import { panelKey } from "./keys";
  import Meter from "./Meter.svelte";
  import PanelButton from "./PanelButton.svelte";
  import Trend from "./Trend.svelte";
  import { ratePerMinute } from "./words";

  interface Props {
    page: ThermalPage;
    switches: SwitchStates;
    locked: boolean;
    act: (action: SystemAction) => void;
  }

  let { page, switches, locked, act }: Props = $props();

  const PANEL_KEYS = ["Q", "W", "E"];

  const percent = (v: number) => `${Math.round(v * 100)}%`;
  const kilograms = (v: number) => `${v.toFixed(1)} kg`;
  const change = $derived(ratePerMinute(page.coolantTrend));
  const loss = $derived.by(() => {
    if (change === null) return "";
    return change > -0.05 ? "steady" : `−${Math.abs(change).toFixed(1)} kg/min`;
  });
  /** One scale for all three bars, so what goes in and what comes out compare. */
  const most = $derived(Math.max(200, page.load, page.rejection + page.venting));

  const setPanel = (panel: number) =>
    act({ kind: "setPanel", panel, open: !switches.panels[panel] });
  const setPump = () => act({ kind: "setPump", pump: switches.pump === "a" ? "b" : "a" });
  const setVent = () => act({ kind: "setVent", open: !switches.vent });

  function onkeydown(e: KeyboardEvent) {
    const key = panelKey(e)?.replace("Key", "");
    if (!key || locked) return;
    if (PANEL_KEYS.includes(key)) setPanel(PANEL_KEYS.indexOf(key));
    else if (key === "A") setPump();
    else if (key === "V") setVent();
  }
</script>

<svelte:window {onkeydown} />

<div class="flex h-full flex-col gap-5">
  <div class="grid grid-cols-3 gap-5">
    <Trend
      label="Coolant"
      values={page.coolantTrend}
      now={page.coolant}
      range={[0, page.coolantFull]}
      marks={[{ at: page.coolantStarved, label: `flow suffers ${page.coolantStarved} kg` }]}
      format={kilograms}
      note={loss}
      class="h-32"
    />
    <Trend
      label="Coolant flow"
      values={page.flowTrend}
      now={page.flow}
      range={[0, 1]}
      marks={[{ at: 0.85, label: "caution 85%" }]}
      format={percent}
      class="h-32"
    />
    <Trend
      label="Heat sink"
      values={page.sinkTrend}
      now={page.sink}
      range={[0, 1]}
      marks={[{ at: page.derateFrom, label: `laser slows ${percent(page.derateFrom)}` }]}
      format={percent}
      note="{Math.round(page.sinkTemp)} K"
      class="h-32"
    />
  </div>

  <div class="grid grid-cols-2 gap-x-8 gap-y-5">
    <div class="flex flex-col gap-3">
      <h3 class="label text-dim">Radiator panels</h3>
      <div class="grid grid-cols-3 gap-2">
        {#each switches.panels as open, panel (panel)}
          <PanelButton
            key={PANEL_KEYS[panel]}
            normal={open}
            disabled={locked}
            onclick={() => setPanel(panel)}
          >
            <span>
              Panel {panel + 1}
              <span class="block text-[11px] text-dim">{open ? "open" : "shut off"}</span>
            </span>
          </PanelButton>
        {/each}
      </div>
      <h3 class="mt-2 label text-dim">Pump and vent</h3>
      <div class="grid grid-cols-2 gap-2">
        <PanelButton key="A" normal={switches.pump === "a"} disabled={locked} onclick={setPump}>
          <span>
            Pump {switches.pump.toUpperCase()} running
            <span class="block text-[11px] text-dim">
              switch to pump {switches.pump === "a" ? "B" : "A"}
            </span>
          </span>
        </PanelButton>
        <PanelButton key="V" normal={!switches.vent} disabled={locked} onclick={setVent}>
          <span>
            Vent {switches.vent ? "open" : "shut"}
            <span class="block text-[11px] text-dim">boils off feedwater</span>
          </span>
        </PanelButton>
      </div>
    </div>

    <div class="flex flex-col gap-3">
      <h3 class="label text-dim">Heat in and out</h3>
      <Meter
        label="In from the laser and cabin"
        reading="{page.load.toFixed(0)} MW"
        share={page.load / most}
      />
      <Meter
        label="Out through the radiators"
        reading="{page.rejection.toFixed(0)} MW"
        share={page.rejection / most}
      />
      <Meter
        label="Out through the vent"
        reading="{page.venting.toFixed(0)} MW"
        share={page.venting / most}
      />
      <Meter
        label="Feedwater for the vent"
        reading="{Math.round(page.feedwater)} / {page.feedwaterFull} kg"
        share={page.feedwater / page.feedwaterFull}
      />
    </div>
  </div>
</div>
