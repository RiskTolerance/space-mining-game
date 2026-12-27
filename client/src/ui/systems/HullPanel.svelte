<script lang="ts">
  import type {
    HullPage,
    HullPatch,
    ProbeReading,
    SwitchStates,
    SystemAction,
  } from "../state.svelte";
  import { panelKey } from "./keys";
  import Meter from "./Meter.svelte";
  import PanelButton from "./PanelButton.svelte";
  import Trend from "./Trend.svelte";
  import { HATCH_NAMES, panelName, ratePerMinute, ZONE_NAMES } from "./words";

  interface Props {
    page: HullPage;
    switches: SwitchStates;
    /** What this player's probe heard. */
    probes: readonly ProbeReading[];
    locked: boolean;
    act: (action: SystemAction) => void;
  }

  let { page, switches, probes, locked, act }: Props = $props();

  const HATCH_KEYS = ["Q", "W"];
  /** Hull panels in a row of a zone's grid. */
  const COLUMNS = 3;

  /** The panel the probe and the patches go on. */
  let picked = $state.raw({ zone: 0, panel: 0 });
  /** The buttons of the grid, by zone and panel. */
  const cells: HTMLButtonElement[][] = ZONE_NAMES.map(() => []);

  /**
   * One scale for all three zones, close enough to normal pressure that a slow
   * leak shows its slope, and stretched to hold the lowest zone.
   */
  const scale = $derived<[number, number]>([Math.min(100, ...page.pressureTrends.flat()), 101.6]);

  const kilopascals = (v: number) => `${v.toFixed(1)} kPa`;
  const patchOn = (zone: number, panel: number) =>
    page.patches.find((p) => p.zone === zone && p.panel === panel);
  const heard = (zone: number, panel: number) =>
    probes.find((p) => p.zone === zone && p.panel === panel)?.signal;

  function rate(zone: number): string {
    const change = ratePerMinute(page.pressureTrends[zone]!);
    if (change === null) return "";
    if (Math.abs(change) < 0.05) return "steady";
    return `${change > 0 ? "+" : "−"}${Math.abs(change).toFixed(1)} kPa/min`;
  }

  function probe(zone: number, panel: number) {
    picked = { zone, panel };
    if (!locked) act({ kind: "probe", zone, panel });
  }
  const patch = (kind: HullPatch) => act({ kind: "patch", ...picked, patch: kind });
  const setHatch = (hatch: number) =>
    act({ kind: "setHatch", hatch, open: !switches.hatches[hatch] });

  /**
   * Moves over the three zones as one wide grid of panels, and takes the
   * keyboard's focus along: a patch button that kept the focus would answer
   * Enter with another patch.
   */
  function move(right: number, down: number) {
    const clamp = (v: number, count: number) => Math.min(Math.max(v, 0), count - 1);
    const column = clamp(
      picked.zone * COLUMNS + (picked.panel % COLUMNS) + right,
      ZONE_NAMES.length * COLUMNS,
    );
    const row = clamp(
      Math.floor(picked.panel / COLUMNS) + down,
      Math.ceil(page.panelsPerZone / COLUMNS),
    );
    picked = { zone: Math.floor(column / COLUMNS), panel: row * COLUMNS + (column % COLUMNS) };
    cells[picked.zone]?.[picked.panel]?.focus();
  }

  /** Looking around works on either tug; the rest only on our own. */
  const MOVES: Record<string, () => void> = {
    ArrowLeft: () => move(-1, 0),
    ArrowRight: () => move(1, 0),
    ArrowUp: () => move(0, -1),
    ArrowDown: () => move(0, 1),
  };
  const TOOLS: Record<string, () => void> = {
    Enter: () => probe(picked.zone, picked.panel),
    Space: () => probe(picked.zone, picked.panel),
    KeyK: () => patch("kapton"),
    KeyE: () => patch("epoxy"),
    KeyQ: () => setHatch(0),
    KeyW: () => setHatch(1),
  };

  function onkeydown(e: KeyboardEvent) {
    const key = panelKey(e) ?? "";
    const press = MOVES[key] ?? (locked ? undefined : TOOLS[key]);
    if (!press) return;
    e.preventDefault();
    press();
  }
</script>

<svelte:window {onkeydown} />

<div class="flex h-full flex-col gap-5">
  <div class="grid grid-cols-3 gap-3">
    {#each ZONE_NAMES as name, zone (name)}
      <section class="border border-line-strong/60 p-3" aria-label={name}>
        <Trend
          label={name}
          values={page.pressureTrends[zone]!}
          now={page.pressures[zone]!}
          range={scale}
          marks={zone === 0 ? [{ at: page.helmetPressure, label: "helmets" }] : []}
          format={kilopascals}
          note={rate(zone)}
          class="h-16"
        />
        <div class="mt-2 grid grid-cols-3 gap-1.5">
          {#each { length: page.panelsPerZone }, panel (panel)}
            {@const signal = heard(zone, panel)}
            {@const fix = patchOn(zone, panel)}
            {@const here = picked.zone === zone && picked.panel === panel}
            <button
              type="button"
              aria-label="Probe {panelName(zone, panel)}"
              aria-pressed={here}
              bind:this={cells[zone]![panel]}
              onclick={() => probe(zone, panel)}
              class={[
                "relative h-14 overflow-hidden border bg-surface p-1 text-left focus-visible:outline-2 focus-visible:outline-accent",
                here ? "border-accent" : "border-line-strong/60",
                locked ? "" : "cursor-pointer hover:border-ink",
              ]}
            >
              {#if signal !== undefined}
                <span class="absolute inset-x-0 bottom-0 bg-ink/35" style:height="{signal * 100}%"
                ></span>
                <span class="absolute top-1 right-1 font-mono text-[11px] text-ink tabular-nums">
                  {Math.round(signal * 100)}
                </span>
              {/if}
              <span class="absolute top-1 left-1 text-[11px] text-dim">{panel + 1}</span>
              {#if fix}
                <span
                  class="absolute inset-x-0 bottom-0 bg-ground/90 text-center text-[10px] text-ink"
                >
                  {fix.patch === "kapton" ? "Kapton" : "Epoxy"}{fix.curing === null
                    ? ""
                    : ` ${Math.ceil(fix.curing)} s`}
                </span>
              {/if}
            </button>
          {/each}
        </div>
      </section>
    {/each}
  </div>

  <div class="grid grid-cols-3 gap-5">
    <div class="flex flex-col gap-2">
      <h3 class="label text-dim">Hatches</h3>
      {#each switches.hatches as open, hatch (hatch)}
        <PanelButton
          key={HATCH_KEYS[hatch]}
          normal={open}
          disabled={locked}
          onclick={() => setHatch(hatch)}
        >
          <span class="flex-1">{HATCH_NAMES[hatch]}</span>
          <span class="text-[11px] text-dim">{open ? "open" : "shut"}</span>
        </PanelButton>
      {/each}
    </div>
    <div class="flex flex-col gap-2">
      <h3 class="label text-dim">Tools · {panelName(picked.zone, picked.panel)}</h3>
      <PanelButton key="Enter" disabled={locked} onclick={() => probe(picked.zone, picked.panel)}>
        Probe for a hiss
      </PanelButton>
      <div class="grid grid-cols-2 gap-2">
        <PanelButton key="K" disabled={locked} onclick={() => patch("kapton")}>
          Kapton · {page.kapton}
        </PanelButton>
        <PanelButton key="E" disabled={locked} onclick={() => patch("epoxy")}>
          Epoxy · {page.epoxy}
        </PanelButton>
      </div>
    </div>
    <div class="flex flex-col gap-3">
      <Trend
        label="Make-up air flowing"
        values={page.makeupFlowTrend}
        now={page.makeupFlow}
        range={[0, 2]}
        format={(v) => `${v.toFixed(2)} g/s`}
        class="h-10"
      />
      <Meter
        label="Make-up air left"
        reading="{page.makeup.toFixed(1)} / {page.makeupFull} kg"
        share={page.makeup / page.makeupFull}
      />
    </div>
  </div>
</div>
