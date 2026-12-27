<script lang="ts">
  import { voteCall } from "../game/board";
  import { controls } from "../game/crew";
  import { held } from "../game/dock";
  import Banner from "./Banner.svelte";
  import BetweenStops from "./BetweenStops.svelte";
  import BoardPanel from "./BoardPanel.svelte";
  import CrewPanel from "./CrewPanel.svelte";
  import CutterPanel from "./CutterPanel.svelte";
  import DebugPanel from "./DebugPanel.svelte";
  import HelpPanel from "./HelpPanel.svelte";
  import Markers from "./Markers.svelte";
  import PilotCues from "./PilotCues.svelte";
  import Reticle from "./Reticle.svelte";
  import ScreenPanel from "./ScreenPanel.svelte";
  import SettingsPanel from "./SettingsPanel.svelte";
  import ShipPanel from "./ShipPanel.svelte";
  import ShopPanel from "./shop/ShopPanel.svelte";
  import type { Ui } from "./state.svelte";
  import Summary from "./Summary.svelte";
  import SystemLights from "./systems/SystemLights.svelte";
  import SystemsPanel from "./systems/SystemsPanel.svelte";
  import TimeSkip from "./TimeSkip.svelte";
  import WindowPanel from "./WindowPanel.svelte";

  let { ui }: { ui: Ui } = $props();

  const hud = $derived(ui.hud);
  const me = $derived(hud.players.find((p) => p.id === hud.playerId) ?? null);
  const myShip = $derived(me ? (hud.ships.find((s) => s.id === me.ship) ?? null) : null);
  const pilot = $derived(me !== null && myShip !== null && controls(myShip, me.id, "pilot"));
  const cutter = $derived(me !== null && myShip !== null && controls(myShip, me.id, "cutter"));
  const seat = $derived(hud.seat ?? me?.seat ?? null);
  const flying = $derived(myShip !== null && !held(myShip.dock));
  const docked = $derived(myShip?.dock === "docked");
  /** The stop is still on: once the Meridian is leaving, the crew has nothing left to do. */
  const working = $derived(hud.mission?.phase === "onStation");
  /** The Meridian is between two stops, and the crew is in the shop. */
  const betweenStops = $derived(hud.mission?.phase === "shop");
  /** The panel with the keyboard. The board and the shop show only in front, and alone. */
  const front = $derived(ui.panels.at(-1) ?? null);
  const wide = $derived(front === "board" || front === "shop");
  /** The departure board or the shop is open, so the panels beside the view step aside. */
  const covered = $derived(ui.showBoard || ui.showShop);
  const departure = $derived(hud.mission?.departure ?? null);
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

    {#if betweenStops && !covered}
      <BetweenStops {hud} onopen={() => ui.act({ kind: "openPanel", panel: "shop" })} />
    {/if}
    {#if hud.mission && working && !covered}
      <WindowPanel
        board={hud.mission.board}
        harvest={hud.harvest}
        onopen={docked ? () => ui.act({ kind: "openPanel", panel: "board" }) : null}
      />
    {/if}
    {#if !covered}
      <CrewPanel
        ships={hud.ships}
        players={hud.players}
        playerId={hud.playerId}
        rules={hud.rules}
      />
    {/if}
    {#if me && working && ui.systems.own && !covered && !ui.showSystems}
      <SystemLights tug={ui.systems.own} />
    {/if}
    {#if me && myShip && working && hud.rules && !covered}
      <ShipPanel
        {me}
        ship={myShip}
        rules={hud.rules}
        target={hud.target}
        scan={hud.scan}
        seat={seat ?? me.seat}
        speed={hud.speed}
        dockDistance={hud.dockDistance}
        launchHeld={hud.launchHeld}
        call={docked && hud.mission ? voteCall(hud.mission, hud.players, hud.playerId) : null}
      />
      {#if pilot && flying}
        <PilotCues ship={myShip} rules={hud.rules} target={hud.target} scan={hud.scan} {cutter} />
      {/if}
      {#if cutter && flying}
        <CutterPanel
          ship={myShip}
          scan={hud.scan}
          rock={hud.target?.asteroid ?? null}
          minLoose={hud.rules.minLoose}
          hands={seat === "cutter"}
        />
      {/if}
    {/if}
    {#if !covered}
      <HelpPanel
        seat={me ? seat : null}
        {pilot}
        {cutter}
        docked={docked && working}
        shop={betweenStops || (docked && working)}
      />
    {/if}
  {:else if ui.focus}
    <ScreenPanel {ui} focus={ui.focus} />
  {/if}
  <Banner {hud} />
  {#if hud.mission && front === "board" && working && docked}
    <BoardPanel {ui} board={hud.mission.board} />
  {/if}
  {#if hud.mission && hud.campaign && hud.catalogue && front === "shop"}
    <ShopPanel {ui} campaign={hud.campaign} catalogue={hud.catalogue} mission={hud.mission} />
  {/if}
  {#if hud.mission?.phase === "complete" && departure}
    <Summary
      mission={hud.mission}
      {departure}
      catalogue={hud.catalogue}
      ships={hud.ships}
      players={hud.players}
      playerId={hud.playerId}
    />
  {/if}
  {#if ui.skipped}
    {#key ui.skipped.tick}
      <TimeSkip wait={ui.skipped} catalogue={hud.catalogue} />
    {/key}
  {/if}
  {#if ui.showDebug}
    <DebugPanel {hud} />
  {/if}
  {#if ui.showSystems && myShip && !wide}
    <SystemsPanel systems={ui.systems} {hud} ship={myShip} act={(action) => ui.act(action)} />
  {/if}
  {#if ui.showSettings && !wide}
    <SettingsPanel
      settings={ui.settings}
      renderSize={hud.renderSize}
      nativeSize={hud.nativeSize}
      onchange={(change) => ui.act({ kind: "settings", change })}
      onclose={() => ui.act({ kind: "closePanel", panel: "settings" })}
    />
  {/if}
</div>
