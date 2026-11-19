<script lang="ts">
  import { crewLabel, holder, SEAT_NAMES, SEATS, tugName } from "../game/crew";
  import { formatTonnes, totalTonnes, tugColor } from "../game/resources";
  import type { PlayerId } from "../net/protocol/PlayerId";
  import type { PlayerState } from "../net/protocol/PlayerState";
  import type { Rules } from "../net/protocol/Rules";
  import type { ShipState } from "../net/protocol/ShipState";
  import Panel from "./Panel.svelte";

  interface Props {
    ships: readonly ShipState[];
    players: readonly PlayerState[];
    playerId: PlayerId | null;
    rules: Rules | null;
  }

  let { ships, players, playerId, rules }: Props = $props();

  const capacity = $derived(rules?.cargoCapacity ?? 1);
  const tugs = $derived(
    [...ships]
      .sort((a, b) => a.tug - b.tug)
      .map((s) => ({
        id: s.id,
        name: tugName(s.tug),
        color: tugColor(s.tug),
        stowed: s.docked,
        hold: Math.min(totalTonnes(s.cargo) / capacity, 1),
        delivered: totalTonnes(s.delivered),
        seats: SEATS.map((seat) => {
          const who = holder(s, seat);
          return {
            seat,
            label: SEAT_NAMES[seat],
            who: crewLabel(who, players, playerId),
            me: who !== null && who === playerId,
            empty: who === null,
          };
        }),
      })),
  );
</script>

<Panel
  title="Crew"
  meta="{players.length}/{rules?.maxPlayers ?? 4}"
  side="right"
  class="w-[250px] max-sm:hidden"
>
  {#each tugs as tug (tug.id)}
    <div class="py-1" style:--crew={tug.color}>
      <div class="grid grid-cols-[10px_1fr_54px_64px] items-center gap-2 py-0.5">
        <span class="size-2.5 bg-(--crew) shadow-[0_0_8px_var(--crew)]"></span>
        <span class="text-xs tracking-wide text-ink">
          {tug.name}{#if tug.stowed}<span class="ml-1 text-faint">· in bay</span>{/if}
        </span>
        <span class="h-1 bg-white/8">
          <span class="block h-full bg-(--crew)" style:width="{tug.hold * 100}%"></span>
        </span>
        <span class="text-right font-mono text-xs tabular-nums"
          >{formatTonnes(tug.delivered)} t</span
        >
      </div>
      {#each tug.seats as s (s.seat)}
        <div class="grid grid-cols-[10px_52px_1fr] items-center gap-2 text-[11px]">
          <span></span>
          <span class="label text-faint">{s.label}</span>
          <span class={[s.me ? "font-semibold text-ink" : s.empty ? "text-faint" : "text-dim"]}>
            {s.who}
          </span>
        </div>
      {/each}
    </div>
  {/each}
</Panel>
