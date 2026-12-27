<script lang="ts">
  import { countWords } from "../game/board";
  import type { PlayerId, PlayerState, VoteCount } from "./state.svelte";

  interface Props {
    count: VoteCount;
    players: readonly PlayerState[];
    me: PlayerId | null;
    /** A panel is in front of the cab. */
    panel: boolean;
  }

  /**
   * The seconds until a vote passes without an idle player, and what stops the
   * count: over a panel at the top of the page, or else in the windscreen,
   * clear of the overhead screen and the crosshair.
   */
  let { count, players, me, panel }: Props = $props();

  const words = $derived(countWords(count, players, me));
</script>

<section
  class={[
    "absolute left-1/2 w-max max-w-[calc(100vw-32px)] -translate-x-1/2 border border-caution bg-ground px-5 py-2 text-center text-balance text-shadow-none",
    panel ? "top-2" : "top-[28%]",
  ]}
  aria-label="A vote counts down"
>
  <!-- A screen reader hears the reason once, not every second again. -->
  <p class="text-base font-semibold text-caution" role="timer">
    ◆ <span class="tabular-nums">{words.what}</span> · {words.who}
  </p>
  <p class="mt-0.5 text-xs text-ink" role="status">{words.stop}</p>
</section>
