<script lang="ts">
  import { controls } from "../game/crew";
  import { held } from "../game/dock";
  import Banner from "./Banner.svelte";
  import CrewPanel from "./CrewPanel.svelte";
  import CutterPanel from "./CutterPanel.svelte";
  import DebugPanel from "./DebugPanel.svelte";
  import HelpPanel from "./HelpPanel.svelte";
  import Markers from "./Markers.svelte";
  import MissionPanel from "./MissionPanel.svelte";
  import PilotCues from "./PilotCues.svelte";
  import Reticle from "./Reticle.svelte";
  import ScreenPanel from "./ScreenPanel.svelte";
  import SettingsPanel from "./SettingsPanel.svelte";
  import ShipPanel from "./ShipPanel.svelte";
  import type { Ui } from "./state.svelte";
  import Summary from "./Summary.svelte";
  import SystemLights from "./systems/SystemLights.svelte";
  import SystemsPanel from "./systems/SystemsPanel.svelte";

  let { ui }: { ui: Ui } = $props();

  const hud = $derived(ui.hud);
  const me = $derived(hud.players.find((p) => p.id === hud.playerId) ?? null);
  const myShip = $derived(me ? (hud.ships.find((s) => s.id === me.ship) ?? null) : null);
  const pilot = $derived(me !== null && myShip !== null && controls(myShip, me.id, "pilot"));
  const cutter = $derived(me !== null && myShip !== null && controls(myShip, me.id, "cutter"));
  const seat = $derived(hud.seat ?? me?.seat ?? null);
  const flying = $derived(myShip !== null && !held(myShip.dock));
  /** The level is still on: once the Meridian is leaving, the crew has nothing left to do. */
  const working = $derived(hud.mission?.phase === "mining" || hud.mission?.phase === "recall");
  /** The view is on a cab screen, which takes the place of the HUD. */
  const onScreen = $derived(ui.panels.includes("screen"));
</script>

<!-- The whole overlay ignores the pointer so clicks reach the 3D view (they take the mouse). -->
<div class="pointer-events-none fixed inset-0 overflow-hidden text-[13px] text-ink text-shadow-hud">
  {#if !onScreen}
    <Markers markers={ui.markers} />
    {#if me && ui.panels.length === 0}
      <Reticle locked={ui.pointerLocked} aimed={ui.aimed} />
    {/if}

    {#if hud.mission}
      <MissionPanel mission={hud.mission} />
    {/if}
    <CrewPanel ships={hud.ships} players={hud.players} playerId={hud.playerId} rules={hud.rules} />
    {#if me && working && ui.systems.own}
      <SystemLights tug={ui.systems.own} />
    {/if}
    {#if me && myShip && working && hud.rules}
      <ShipPanel
        {me}
        ship={myShip}
        rules={hud.rules}
        target={hud.target}
        scan={hud.scan}
        seat={seat ?? me.seat}
        speed={hud.speed}
        dockDistance={hud.dockDistance}
      />
      {#if pilot && flying}
        <PilotCues ship={myShip} rules={hud.rules} target={hud.target} scan={hud.scan} {cutter} />
      {/if}
      {#if cutter && flying}
        <CutterPanel ship={myShip} scan={hud.scan} hands={seat === "cutter"} />
      {/if}
    {/if}
    <HelpPanel seat={me ? seat : null} {pilot} {cutter} docked={myShip?.dock === "docked"} />
  {:else if ui.focus}
    <ScreenPanel {ui} focus={ui.focus} />
  {/if}
  <Banner {hud} {myShip} />
  {#if hud.mission?.phase === "complete"}
    <Summary
      mission={hud.mission}
      ships={hud.ships}
      players={hud.players}
      playerId={hud.playerId}
    />
  {/if}
  {#if ui.showDebug}
    <DebugPanel {hud} />
  {/if}
  {#if ui.showSystems && myShip}
    <SystemsPanel systems={ui.systems} {hud} ship={myShip} act={(action) => ui.act(action)} />
  {/if}
  {#if ui.showSettings}
    <SettingsPanel
      settings={ui.settings}
      renderSize={hud.renderSize}
      nativeSize={hud.nativeSize}
      onchange={(change) => ui.act({ kind: "settings", change })}
      onclose={() => ui.act({ kind: "closePanel", panel: "settings" })}
    />
  {/if}
</div>
