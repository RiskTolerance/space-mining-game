<script lang="ts">
  import { keyLabel, KEYS } from "../../input/key-map";
  import { controls, crewLabel, tugName } from "../../game/crew";
  import type {
    HudState,
    ShipState,
    SystemAction,
    SystemsView,
    TugSystem,
    UiAction,
  } from "../state.svelte";
  import HullPanel from "./HullPanel.svelte";
  import JetsPanel from "./JetsPanel.svelte";
  import { clickWithoutFocus, panelKey } from "./keys";
  import OpticsPanel from "./OpticsPanel.svelte";
  import Overview from "./Overview.svelte";
  import PanelButton from "./PanelButton.svelte";
  import PowerPanel from "./PowerPanel.svelte";
  import StatusTag from "./StatusTag.svelte";
  import ThermalPanel from "./ThermalPanel.svelte";
  import {
    actionText,
    alertText,
    CIRCUIT_NAMES,
    hintSystem,
    hintText,
    refusalText,
    stepsFor,
    SYSTEM_NAMES,
    SYSTEMS,
    urgent,
  } from "./words";

  interface Props {
    systems: SystemsView;
    hud: HudState;
    /** The tug we're aboard. */
    ship: ShipState;
    act: (action: UiAction) => void;
  }

  let { systems, hud, ship, act }: Props = $props();

  /** The overview, then the five systems, by their number keys. */
  const PLACES: readonly (TugSystem | null)[] = [null, ...SYSTEMS];

  const locked = $derived(systems.patched !== null);
  /** The tug the panel is about. */
  const tug = $derived(locked ? systems.other : systems.own);
  const open = $derived(systems.open);
  /** The server answers a new panel in a moment; until then the last page is another system's. */
  const page = $derived(tug?.page?.system === open ? tug?.page : null);
  const otherTug = $derived(hud.ships.find((s) => s.id !== ship.id));
  const shownTug = $derived(locked ? otherTug : ship);

  /** What to work on: the open system's worst alert with steps, or any system's on the overview. */
  const trouble = $derived(
    tug?.alerts.find((a) => (open === null ? urgent(a.status) : a.system === open) && stepsFor(a)),
  );
  const log = $derived(systems.log.filter((entry) => entry.ship === shownTug?.id).reverse());

  const cutting = $derived(ship.cutting);
  const canCut = $derived(hud.playerId !== null && controls(ship, hud.playerId, "cutter"));

  const idle = (player: number | null) => hud.players.some((p) => p.id === player && p.idle);
  const name = (player: number | null) => crewLabel(player, hud.players, hud.playerId);
  /** Crewmates with that panel open and at work on it: an idle one is no help. */
  const others = (system: TugSystem | null) =>
    (tug?.panels ?? [])
      .filter((use) => use.system === system && use.player !== hud.playerId && !idle(use.player))
      .map((use) => name(use.player));

  const pick = (system: TugSystem | null) => act({ kind: "openSystem", system });
  const work = (action: SystemAction) => act({ kind: "interact", action });
  const close = () => act({ kind: "closePanel", panel: "systems" });
  const patch = () => {
    if (otherTug) act({ kind: "patchIn", ship: locked ? null : otherTug.id });
  };
  const toggleAuto = () => {
    if (canCut) act({ kind: "autoCutter", on: !cutting.auto });
  };

  function onkeydown(e: KeyboardEvent) {
    const key = panelKey(e);
    if (key === KEYS.systems) close();
    else if (key === "KeyO") patch();
    else if (key === KEYS.autoCutter) toggleAuto();
    else if (key?.startsWith("Digit")) {
      const place = PLACES[Number(key.slice("Digit".length))];
      if (place !== undefined) pick(place);
    }
  }
</script>

<svelte:window {onkeydown} onmousedown={clickWithoutFocus} />

<!-- The corners are cut at 45°, so the frame's line is a clipped box behind the panel. -->
<div
  class="pointer-events-auto absolute top-1/2 left-1/2 h-[min(660px,calc(100vh-32px))] w-[min(1180px,calc(100vw-32px))] -translate-1/2 bg-line-strong p-px cut-corners text-shadow-none"
>
  <section
    class="grid h-full grid-cols-[180px_1fr_240px] grid-rows-[auto_1fr_auto] bg-ground cut-corners"
    aria-labelledby="systems-title"
  >
    <header
      class="col-span-3 flex items-center justify-between gap-4 border-b border-line-strong/60 px-5 py-2.5"
    >
      <h2 id="systems-title" class="text-[15px] font-semibold tracking-[0.14em] uppercase">
        {shownTug ? tugName(shownTug.tug) : "Tug"} · {open ? SYSTEM_NAMES[open] : "All systems"}
        {#if locked}
          <span class="ml-2 border border-line-strong px-1.5 py-px label text-dim">Read only</span>
        {/if}
      </h2>
      <div class="flex items-center gap-5 pr-4">
        {#if otherTug}
          <button
            type="button"
            class="cursor-pointer label text-dim hover:text-ink"
            onclick={patch}
          >
            <kbd class="mr-1 border border-faint px-1 font-mono text-[10px]">O</kbd>
            {locked ? "back to our tug" : `read ${tugName(otherTug.tug)}'s systems`}
          </button>
        {/if}
        <button type="button" class="cursor-pointer label text-dim hover:text-ink" onclick={close}>
          <kbd class="mr-1 border border-faint px-1 font-mono text-[10px]">{keyLabel("back")}</kbd> close
        </button>
      </div>
    </header>

    <nav class="flex flex-col border-r border-line-strong/60 py-3" aria-label="Systems">
      {#each PLACES as system, i (system)}
        {@const light = system && tug?.lights[SYSTEMS.indexOf(system)]}
        <button
          type="button"
          aria-current={open === system}
          onclick={() => pick(system)}
          class={[
            "grid min-h-13 cursor-pointer grid-cols-[18px_1fr] items-center gap-x-2.5 border-l-3 px-3 py-1.5 text-left focus-visible:outline-2 focus-visible:outline-accent",
            open === system
              ? "border-accent bg-surface text-ink"
              : "border-transparent text-dim hover:text-ink",
          ]}
        >
          <kbd class="border border-faint text-center font-mono text-[10px] text-dim">{i}</kbd>
          <span class="flex items-center justify-between gap-x-2 text-sm">
            {system ? SYSTEM_NAMES[system] : "Overview"}
            {#if light}<StatusTag status={light} />{/if}
          </span>
          {#if others(system).length > 0}
            <span class="col-start-2 text-[11px] text-dim">{others(system).join(", ")} is here</span
            >
          {/if}
        </button>
      {/each}
    </nav>

    <div class="min-h-0 overflow-y-auto p-5">
      {#if !tug}
        <p class="text-dim">Waiting for the tug's sensors…</p>
      {:else if open === null}
        <Overview {tug} onpick={pick} />
      {:else if page?.system === "optics"}
        <OpticsPanel {page} {locked} act={work} />
      {:else if page?.system === "thermal"}
        <ThermalPanel {page} switches={tug.switches} {locked} act={work} />
      {:else if page?.system === "power"}
        <PowerPanel
          {page}
          switches={tug.switches}
          currents={systems.currents}
          {locked}
          act={work}
        />
      {:else if page?.system === "hull"}
        <HullPanel
          {page}
          switches={tug.switches}
          probes={locked ? [] : systems.probes}
          {locked}
          act={work}
        />
      {:else if page?.system === "jets"}
        <JetsPanel {page} switches={tug.switches} {locked} act={work} />
      {/if}
    </div>

    <aside class="flex min-h-0 flex-col gap-4 overflow-y-auto border-l border-line-strong/60 p-4">
      {#if tug?.hint && (open === null || hintSystem(tug.hint) === open)}
        <p class="border-l-3 border-accent pl-2.5 text-[13px] text-ink">
          The computer suggests a look at {hintText(tug.hint)}.
        </p>
      {/if}
      {#if trouble}
        <section>
          <StatusTag status={trouble.status} />
          <h3 class="mt-1.5 text-[13px] text-ink">{alertText(trouble)}</h3>
          <ol
            class="mt-2 flex list-outside list-decimal flex-col gap-1.5 pl-4 text-xs leading-relaxed text-dim"
          >
            {#each stepsFor(trouble) ?? [] as step (step)}
              <li>{step}</li>
            {/each}
          </ol>
        </section>
      {:else if tug && open !== null}
        <section>
          <h3 class="label text-dim">{SYSTEM_NAMES[open]}</h3>
          {#each tug.alerts.filter((a) => a.system === open) as note (note.symptom)}
            <p class="mt-1.5 text-[13px] text-ink">{alertText(note)}</p>
          {:else}
            <p class="mt-1.5 text-[13px] text-dim">
              No alerts here. Watch the trends: some faults show there first.
            </p>
          {/each}
        </section>
      {/if}
      {#if log.length > 0}
        <section class="mt-auto">
          <h3 class="label text-dim">Crew log</h3>
          <ul class="mt-1.5 flex flex-col gap-1 text-xs text-dim">
            {#each log as { id, event } (id)}
              {#if event.kind === "acted"}
                <li>{name(event.player)} {actionText(event.action)}</li>
              {:else if event.kind === "tripped"}
                <li class="text-ink">
                  {event.circuit ? `${CIRCUIT_NAMES[event.circuit]} breaker` : "Main breaker"} tripped
                </li>
              {/if}
            {/each}
          </ul>
        </section>
      {/if}
    </aside>

    <footer
      class="col-span-3 flex min-h-12 items-center justify-between gap-5 border-t border-line-strong/60 px-5 py-1.5"
    >
      <p role="status" class="text-[13px] text-ink">
        {#if systems.refusal}
          {refusalText(systems.refusal.action, systems.refusal.reason)}
        {:else if hud.news && !hud.news.logged}
          <span class="text-accent">{hud.news.text}</span>
        {/if}
      </p>
      <div class="flex items-center gap-3">
        <span class="text-xs text-dim">Laser {cutting.firing ? "firing" : "off"}</span>
        {#if canCut}
          <PanelButton key={keyLabel("autoCutter")} onclick={toggleAuto}>
            {cutting.auto ? "Hold fire" : "Give the auto-cutter the beam"}
          </PanelButton>
        {:else}
          <span class="text-xs text-dim"
            >{name(ship.cutter)}{idle(ship.cutter) ? " is idle, and" : ""} has the beam</span
          >
        {/if}
      </div>
    </footer>
  </section>
</div>
