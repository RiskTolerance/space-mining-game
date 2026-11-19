<script lang="ts">
  import Banner from "./Banner.svelte";
  import CrewPanel from "./CrewPanel.svelte";
  import DebugPanel from "./DebugPanel.svelte";
  import HelpPanel from "./HelpPanel.svelte";
  import Markers from "./Markers.svelte";
  import MissionPanel from "./MissionPanel.svelte";
  import ShipPanel from "./ShipPanel.svelte";
  import type { Ui } from "./state.svelte";
  import Summary from "./Summary.svelte";

  let { ui }: { ui: Ui } = $props();

  const hud = $derived(ui.hud);
  const me = $derived(hud.players.find((p) => p.id === hud.playerId) ?? null);
</script>

<!-- The whole overlay ignores the pointer so drags reach the 3D view. -->
<div class="pointer-events-none fixed inset-0 overflow-hidden text-[13px] text-ink text-shadow-hud">
  <Markers markers={ui.markers} />

  {#if hud.mission}
    <MissionPanel mission={hud.mission} />
  {/if}
  <CrewPanel players={hud.players} playerId={hud.playerId} rules={hud.rules} />
  {#if me && !me.docked && hud.rules}
    <ShipPanel
      {me}
      rules={hud.rules}
      target={hud.target}
      speed={hud.speed}
      dockDistance={hud.dockDistance}
    />
  {/if}
  <Banner {hud} {me} />
  {#if hud.mission?.phase === "complete"}
    <Summary mission={hud.mission} players={hud.players} playerId={hud.playerId} />
  {/if}
  <HelpPanel />
  {#if ui.showDebug}
    <DebugPanel {hud} />
  {/if}
</div>
