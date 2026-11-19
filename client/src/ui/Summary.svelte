<script lang="ts">
  import {
    formatClock,
    formatTonnes,
    RESOURCE_INFO,
    RESOURCES,
    slotColor,
    totalTonnes,
  } from "../game/resources";
  import type { MissionState } from "../net/protocol/MissionState";
  import type { PlayerId } from "../net/protocol/PlayerId";
  import type { PlayerState } from "../net/protocol/PlayerState";

  interface Props {
    mission: MissionState;
    players: readonly PlayerState[];
    playerId: PlayerId | null;
  }

  let { mission, players, playerId }: Props = $props();

  const rows = $derived(
    [...players]
      .sort((a, b) => totalTonnes(b.delivered) - totalTonnes(a.delivered))
      .map((p) => ({
        id: p.id,
        name: p.id === playerId ? `You · P${p.slot + 1}` : `Pilot ${p.slot + 1}`,
        color: slotColor(p.slot),
        delivered: p.delivered,
        total: totalTonnes(p.delivered),
      })),
  );
</script>

<section
  class="absolute top-1/2 left-1/2 w-[min(460px,calc(100vw-32px))] -translate-1/2 border border-t-2 border-line border-t-ok bg-space/80 px-6.5 py-5.5 text-center"
>
  <div class="label text-ok">Level 1 complete</div>
  <div class="mt-1.5 mb-3.5 text-2xl font-semibold tracking-[0.06em]">
    The Meridian is under way
  </div>
  <div class="text-xs tracking-[0.1em] text-dim uppercase">
    Mission time <span class="font-mono tabular-nums">{formatClock(mission.elapsed)}</span>
  </div>

  <div class="my-3.5 border-y border-line py-2.5 text-left">
    {#each rows as row (row.id)}
      <div
        class="grid grid-cols-[10px_1fr_auto_64px] items-center gap-2 py-0.5"
        style:--crew={row.color}
      >
        <span class="size-2.5 bg-(--crew) shadow-[0_0_8px_var(--crew)]"></span>
        <span class="text-xs tracking-wide">{row.name}</span>
        <span class="font-mono text-[11px]">
          {#each RESOURCES as r, i (r)}
            {#if i > 0}<span class="text-faint"> · </span>{/if}<span
              style:color={RESOURCE_INFO[r].color}>{formatTonnes(row.delivered[r])}</span
            >
          {/each}
        </span>
        <span class="text-right font-mono text-xs tabular-nums">{formatTonnes(row.total)} t</span>
      </div>
    {/each}
  </div>

  <div class="text-xs tracking-[0.1em] text-dim uppercase">
    Next belt in <span class="font-mono tabular-nums">{formatClock(mission.timer ?? 0)}</span>
  </div>
</section>
