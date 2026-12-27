<script lang="ts">
  import type { ballot } from "../game/board";

  interface Props {
    /** What the votes are for, for a screen reader. */
    label: string;
    players: ReturnType<typeof ballot>;
  }

  /** Each connected player, and whether they have voted. */
  let { label, players }: Props = $props();
</script>

<ul class="flex flex-wrap gap-x-4 gap-y-1 text-xs" aria-label={label}>
  {#each players as player (player.id)}
    <li class={player.voted ? "text-ink" : "text-faint"}>
      <span class={["font-mono", player.voted && "text-accent"]} aria-hidden="true"
        >{player.voted ? "■" : "□"}</span
      >
      {player.name}{#if player.idle}<span class="ml-1 text-faint">· idle, skipped</span>{/if}
      <span class="sr-only">{player.voted ? "has voted" : "has not voted"}</span>
    </li>
  {/each}
</ul>
