<script lang="ts">
  import { formatClock } from "../game/resources";
  import type { PlayerState } from "../net/protocol/PlayerState";
  import type { HudState } from "./state.svelte";

  let { hud, me }: { hud: HudState; me: PlayerState | null } = $props();

  /** Big centred message for connection trouble and the end-of-level phases. */
  const banner = $derived.by((): { title: string; detail: string } | null => {
    if (hud.full) {
      return {
        title: "Crew full",
        detail: `All ${hud.rules?.maxPlayers ?? 4} seats are taken. Waiting for one to open…`,
      };
    }
    if (hud.status !== "open") return { title: "Connecting", detail: "Reaching the game server…" };
    const mission = hud.mission;
    if (mission?.phase === "recall") {
      const aboard = hud.players.filter((p) => p.docked).length;
      const clock = formatClock(mission.timer ?? 0);
      return {
        title: "Quotas met · all hands return",
        detail: me?.docked
          ? `Aboard. ${aboard}/${hud.players.length} ships docked · departing in ${clock}`
          : `Fly into the cargo bay · drive ignition in ${clock}`,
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
    class="absolute top-[18%] left-1/2 -translate-x-1/2 border-y border-line bg-linear-to-r from-transparent via-panel to-transparent px-7 py-3 text-center whitespace-nowrap"
  >
    <div class="text-[22px] font-semibold tracking-[0.22em] text-ok uppercase">{banner.title}</div>
    <div class="mt-1.5 label text-ink">{banner.detail}</div>
  </div>
{/if}
