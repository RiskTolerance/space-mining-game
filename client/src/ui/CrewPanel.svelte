<script lang="ts">
  import { formatTonnes, slotColor, totalTonnes } from "../game/resources";
  import type { PlayerId } from "../net/protocol/PlayerId";
  import type { PlayerState } from "../net/protocol/PlayerState";
  import type { Rules } from "../net/protocol/Rules";
  import Panel from "./Panel.svelte";

  interface Props {
    players: readonly PlayerState[];
    playerId: PlayerId | null;
    rules: Rules | null;
  }

  let { players, playerId, rules }: Props = $props();

  const capacity = $derived(rules?.cargoCapacity ?? 1);
  const rows = $derived(
    [...players]
      .sort((a, b) => a.slot - b.slot)
      .map((p) => ({
        id: p.id,
        me: p.id === playerId,
        name: p.id === playerId ? `You · P${p.slot + 1}` : `Pilot ${p.slot + 1}`,
        color: slotColor(p.slot),
        hold: Math.min(totalTonnes(p.cargo) / capacity, 1),
        delivered: totalTonnes(p.delivered),
      })),
  );
</script>

<Panel
  title="Crew"
  meta="{players.length}/{rules?.maxPlayers ?? 4}"
  side="right"
  class="w-[250px] max-sm:hidden"
>
  {#each rows as row (row.id)}
    <div
      class="grid grid-cols-[10px_1fr_54px_64px] items-center gap-2 py-0.5"
      style:--crew={row.color}
    >
      <span class="size-2.5 bg-(--crew) shadow-[0_0_8px_var(--crew)]"></span>
      <span class={["text-xs tracking-wide", row.me ? "font-semibold text-ink" : "text-dim"]}>
        {row.name}
      </span>
      <span class="h-1 bg-white/8">
        <span class="block h-full bg-(--crew)" style:width="{row.hold * 100}%"></span>
      </span>
      <span class="text-right font-mono text-xs tabular-nums">{formatTonnes(row.delivered)} t</span>
    </div>
  {/each}
</Panel>
