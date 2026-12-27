<script lang="ts">
  import type { Circuit, PowerPage, SwitchStates, SystemAction } from "../state.svelte";
  import { panelKey } from "./keys";
  import PanelButton from "./PanelButton.svelte";
  import Trend from "./Trend.svelte";
  import { CIRCUIT_LOSS, CIRCUIT_NAMES, CIRCUITS } from "./words";

  interface Props {
    page: PowerPage;
    switches: SwitchStates;
    /** Each circuit's current over the last few seconds, A. */
    currents: readonly (readonly number[])[];
    locked: boolean;
    act: (action: SystemAction) => void;
  }

  let { page, switches, currents, locked, act }: Props = $props();

  const KEYS = ["A", "S", "D", "F", "G"];

  const amps = (v: number) => `${v < 100 ? v.toFixed(1) : Math.round(v)} A`;
  const volts = (v: number) => `${Math.round(v)} V`;

  const setMain = () => act({ kind: "setMain", closed: !switches.main });
  const setBus = () => act({ kind: "setBus", bus: switches.bus === "a" ? "b" : "a" });
  const setBreaker = (circuit: Circuit, i: number) =>
    act({ kind: "setBreaker", circuit, closed: !switches.breakers[i] });
  const reroute = (circuit: Circuit) => act({ kind: "reroute", circuit });

  function onkeydown(e: KeyboardEvent) {
    const key = panelKey(e)?.replace("Key", "");
    if (!key || locked) return;
    const i = KEYS.indexOf(key);
    const circuit = CIRCUITS[i];
    if (circuit) {
      if (e.shiftKey) reroute(circuit);
      else setBreaker(circuit, i);
    } else if (key === "P") setMain();
    else if (key === "B") setBus();
  }
</script>

<svelte:window {onkeydown} />

<div class="flex h-full flex-col gap-4">
  <div class="grid grid-cols-[1fr_1fr_1.3fr] items-start gap-5">
    <div class="flex flex-col gap-1.5">
      <h3 class="label text-dim">Main breaker</h3>
      <PanelButton key="P" normal={switches.main} disabled={locked} onclick={setMain}>
        <span>
          Main {switches.main ? "closed" : "open"}
          <span class="block text-[11px] text-dim">
            {switches.main ? "feeds all five circuits" : "the whole tug is dark"}
          </span>
        </span>
      </PanelButton>
    </div>
    <div class="flex flex-col gap-1.5">
      <h3 class="label text-dim">Supply</h3>
      <PanelButton key="B" normal={switches.bus === "a"} disabled={locked} onclick={setBus}>
        <span>
          Bus {switches.bus.toUpperCase()}
          <span class="block text-[11px] text-dim">
            {switches.bus === "a" ? "bus B is the spare" : "the laser runs at 70%"}
          </span>
        </span>
      </PanelButton>
    </div>
    <Trend
      label="Bus voltage"
      values={page.voltageTrend}
      now={page.busVoltage}
      range={[page.busNominal * 0.75, page.busNominal * 1.05]}
      marks={[{ at: page.busNominal, label: volts(page.busNominal) }]}
      format={volts}
      class="h-12"
    />
  </div>

  <table class="w-full table-fixed border-collapse text-left">
    <caption class="sr-only">Circuits</caption>
    <thead>
      <tr class="label text-dim [&>th]:pb-1.5 [&>th]:font-normal">
        <th class="w-[27%]">Circuit</th>
        <th class="w-[21%]">Breaker</th>
        <th class="w-[26%]">Current</th>
        <th class="w-[26%]">Harness</th>
      </tr>
    </thead>
    <tbody>
      {#each CIRCUITS as circuit, i (circuit)}
        {@const closed = switches.breakers[i]!}
        {@const trace = currents[i] ?? []}
        <tr class="border-t border-line-strong/40 [&>td]:py-2 [&>td]:pr-3">
          <td>
            <div class="text-ink">{CIRCUIT_NAMES[circuit]}</div>
            <div class="text-[11px] text-dim">without: {CIRCUIT_LOSS[circuit]}</div>
          </td>
          <td>
            <PanelButton
              key={KEYS[i]}
              normal={closed}
              disabled={locked || page.burnt[i]}
              class="w-full"
              onclick={() => setBreaker(circuit, i)}
            >
              {page.burnt[i] ? "Burnt out" : closed ? "Closed" : "Open"}
            </PanelButton>
          </td>
          <td>
            <Trend
              label="now"
              values={trace}
              now={page.currents[i]!}
              range={[0, Math.max(...trace, 1) * 1.25]}
              format={amps}
              every={0.1}
              class="h-6"
            />
          </td>
          <td>
            {#if page.rerouted[i]}
              <span class="text-ink">On the spare</span>
              <span class="block text-[11px] text-dim">carries 60% of the load</span>
            {:else}
              <PanelButton
                key="⇧{KEYS[i]}"
                disabled={locked || closed || page.burnt[i]}
                class="w-full"
                onclick={() => reroute(circuit)}
              >
                {closed ? "Main harness" : "Reroute to spare"}
              </PanelButton>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>
