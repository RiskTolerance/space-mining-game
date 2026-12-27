<script lang="ts">
  import { controls } from "../game/crew";
  import Banner from "./Banner.svelte";
  import BoardPanel from "./BoardPanel.svelte";
  import DebugPanel from "./DebugPanel.svelte";
  import HelpPanel from "./HelpPanel.svelte";
  import Markers from "./Markers.svelte";
  import Reticle from "./Reticle.svelte";
  import ScreenPanel from "./ScreenPanel.svelte";
  import SettingsPanel from "./SettingsPanel.svelte";
  import ShopPanel from "./shop/ShopPanel.svelte";
  import type { Ui } from "./state.svelte";
  import Summary from "./Summary.svelte";
  import SystemsPanel from "./systems/SystemsPanel.svelte";
  import TimeSkip from "./TimeSkip.svelte";
  import VoteCountdown from "./VoteCountdown.svelte";

  let { ui }: { ui: Ui } = $props();

  const hud = $derived(ui.hud);
  const me = $derived(hud.players.find((p) => p.id === hud.playerId) ?? null);
  const myShip = $derived(me ? (hud.ships.find((s) => s.id === me.ship) ?? null) : null);
  const pilot = $derived(me !== null && myShip !== null && controls(myShip, me.id, "pilot"));
  const cutter = $derived(me !== null && myShip !== null && controls(myShip, me.id, "cutter"));
  const seat = $derived(hud.seat ?? me?.seat ?? null);
  const docked = $derived(myShip?.dock === "docked");
  /** The stop is still on: once the Meridian is leaving, the crew has nothing left to do. */
  const working = $derived(hud.mission?.phase === "onStation");
  /** The Meridian is between two stops, and the crew is in the shop. */
  const betweenStops = $derived(hud.mission?.phase === "shop");
  /** The panel with the keyboard. The board and the shop show only in front, and alone. */
  const front = $derived(ui.panels.at(-1) ?? null);
  const wide = $derived(front === "board" || front === "shop");
  const departure = $derived(hud.mission?.departure ?? null);
  /** The view is on a cab screen, which takes the place of the HUD. */
  const onScreen = $derived(ui.panels.includes("screen"));
  /** The list of keys makes way for the repair panels, the systems page, the board and the shop. */
  const showKeys = $derived(
    ui.showHelp && !ui.onRepair && !ui.showSystems && !ui.showBoard && !ui.showShop,
  );
</script>

<!-- The whole overlay ignores the pointer so clicks reach the 3D view (they take the mouse). -->
<div class="pointer-events-none fixed inset-0 overflow-hidden text-[13px] text-ink text-shadow-hud">
  {#if !onScreen}
    {#if !ui.onCab}
      <Markers markers={ui.markers} />
    {/if}
    {#if me && ui.panels.length === 0}
      <Reticle locked={ui.pointerLocked} aimed={ui.aimed} />
    {/if}

    {#if showKeys}
      <HelpPanel
        seat={me ? seat : null}
        {pilot}
        {cutter}
        docked={docked && working}
        shop={betweenStops || (docked && working)}
      />
    {/if}
  {:else if ui.focus}
    <ScreenPanel {ui} focus={ui.focus} front={ui.panels.at(-1) === "screen"} />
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
  <!-- In front of every panel: a vote is about to pass without somebody. -->
  {#if hud.mission?.count}
    <VoteCountdown
      count={hud.mission.count}
      players={hud.players}
      me={hud.playerId}
      panel={ui.panels.length > 0}
    />
  {/if}
</div>
