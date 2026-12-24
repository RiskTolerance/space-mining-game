<script lang="ts">
  import { crewed } from "../game/crew";
  import { formatClock } from "../game/resources";
  import type { HudState, ShipState } from "./state.svelte";

  let { hud, myShip }: { hud: HudState; myShip: ShipState | null } = $props();

  /** Big centred message for connection trouble and the end-of-level phases. */
  const banner = $derived.by((): { title: string; detail: string } | null => {
    if (hud.mismatch) {
      const { server, client } = hud.mismatch;
      return {
        title: "Version mismatch",
        detail:
          server > client
            ? `The server is newer (protocol ${server}, this page ${client}) · reload the page`
            : `The server is older (protocol ${server}, this page ${client}) · restart it`,
      };
    }
    if (hud.full) {
      return {
        title: "Crew full",
        detail: `All ${hud.rules?.maxPlayers ?? 4} seats are taken. Waiting for one to open…`,
      };
    }
    if (hud.status !== "open") return { title: "Connecting", detail: "Reaching the game server…" };
    const mission = hud.mission;
    if (mission?.phase === "recall") {
      const tugs = hud.ships.filter(crewed);
      const aboard = tugs.filter((s) => s.dock !== "out").length;
      const clock = formatClock(mission.timer ?? 0);
      return {
        title: "Quotas met · all hands return",
        detail:
          myShip && myShip.dock !== "out"
            ? `Aboard. ${aboard}/${tugs.length} tugs back · departing in ${clock}`
            : `Fly into the Meridian's bay · drive ignition in ${clock}`,
      };
    }
    if (mission?.phase === "departing") {
      return { title: "All hands aboard", detail: "EEV Meridian · main drive ignition" };
    }
    return null;
  });
</script>

{#if banner}
  <div
    class="absolute top-[30%] left-1/2 w-max max-w-[calc(100vw-32px)] -translate-x-1/2 border-y border-line bg-linear-to-r from-transparent via-panel to-transparent px-7 py-3 text-center text-balance lg:top-[18%] lg:max-w-[min(560px,calc(100vw-680px))]"
  >
    <div class="text-[22px] font-semibold tracking-[0.22em] text-ok uppercase">{banner.title}</div>
    <div class="mt-1.5 label text-ink">{banner.detail}</div>
  </div>
{/if}
