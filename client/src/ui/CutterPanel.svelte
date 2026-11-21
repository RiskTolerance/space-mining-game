<script lang="ts">
  import { RESOURCE_INFO } from "../game/resources";
  import DespinPanel from "./DespinPanel.svelte";
  import KerfPanel from "./KerfPanel.svelte";
  import Panel from "./Panel.svelte";
  import ScanCard from "./ScanCard.svelte";
  import type { ScanState, ShipState } from "./state.svelte";

  interface Props {
    ship: ShipState;
    /** Our tug's last scan. */
    scan: ScanState | null;
    /** This player turns the cutter's knobs and aims it (the cutter seat). */
    hands: boolean;
  }

  let { ship, scan, hands }: Props = $props();

  const cutting = $derived(ship.cutting);
  const plan = $derived(
    cutting.mode === "kerf" && cutting.block !== null && scan?.rock === cutting.target
      ? (scan.blocks[cutting.block] ?? null)
      : null,
  );
  const auto = $derived(cutting.auto ? "Auto-cutter" : "By hand");
  const header = $derived.by(() => {
    if (cutting.mode === "kerf") {
      const name = scan ? RESOURCE_INFO[scan.resource].name : "";
      const which = cutting.block !== null ? ` · block ${cutting.block + 1}` : "";
      return { subtitle: `Kerf · ${name}${which}`, meta: `${Math.round(cutting.progress * 100)}%` };
    }
    if (cutting.mode === "despin") {
      return {
        subtitle: "Despin · the freed block",
        meta: `${Math.round(cutting.progress * 100)}%`,
      };
    }
    return { subtitle: scan ? `Scan · ${RESOURCE_INFO[scan.resource].name}` : "", meta: auto };
  });
</script>

{#if cutting.mode !== "idle" || scan}
  <Panel
    title="Cutter"
    subtitle={header.subtitle}
    meta={header.meta}
    side="right"
    place="bottom"
    class="w-[300px] max-lg:bottom-40 max-sm:hidden"
  >
    {#if cutting.mode === "kerf"}
      <KerfPanel {cutting} {plan} {hands} />
    {:else if cutting.mode === "despin"}
      <DespinPanel {cutting} {hands} />
    {:else if scan}
      <ScanCard {scan} />
    {/if}
    {#if cutting.mode !== "idle"}
      <div class="mt-2.5 flex justify-between border-t border-line pt-2 label text-faint">
        <span>{auto} · C to switch</span>
        <span>⌫ stop</span>
      </div>
    {/if}
  </Panel>
{/if}
