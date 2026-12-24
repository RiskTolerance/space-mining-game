<script lang="ts">
  import { dayCount, formatAboard, formatNeeded, LINE_INFO } from "../game/board";
  import HarvestLines from "./HarvestLines.svelte";
  import Key from "./Key.svelte";
  import Panel from "./Panel.svelte";
  import type { BoardState, HarvestView } from "./state.svelte";

  interface Props {
    board: BoardState;
    /** The ice drones' work, once the server has said. */
    harvest: HarvestView | null;
    /** Opens the departure board; null while our tug isn't docked. */
    onopen: (() => void) | null;
  }

  /** What to bring home, how long the window has left and what the drones are at: all a pilot needs. */
  let { board, harvest, onopen }: Props = $props();

  const closing = $derived(board.daysLeft < 5);
</script>

<Panel title="EEV Meridian" class="w-[250px] max-sm:w-[calc(100vw-64px)]">
  <div class={["-mt-1 mb-2.5 text-xs", closing ? "text-caution" : "text-dim"]}>
    {closing ? "◆ Caution · " : ""}Window closes in
    <span class="font-mono tabular-nums">{dayCount(board.daysLeft)}</span>
  </div>
  {#each board.lines as line (line.line)}
    <div class="mt-2" style:--res={LINE_INFO[line.line].color}>
      <div class="mb-1 flex justify-between text-xs">
        <span class="text-(--res)">{LINE_INFO[line.line].name}</span>
        <span class="font-mono tabular-nums">
          {#if line.standing === "metTarget"}<span class="text-nominal">✓</span>{/if}
          {formatAboard(line.held)} / {formatNeeded(line.target)} t
        </span>
      </div>
      <!-- The mark is the floor: the least the Meridian can leave with. -->
      <div class="relative h-1 bg-white/8">
        <div
          class="h-full bg-(--res) transition-[width] duration-250 ease-out"
          style:width="{line.target > 0 ? Math.min(line.held / line.target, 1) * 100 : 100}%"
        ></div>
        {#if line.target > 0}
          <div
            class="absolute -top-0.5 h-2 w-0.5 bg-ink"
            style:left="{(line.floor / line.target) * 100}%"
          ></div>
        {/if}
      </div>
    </div>
  {/each}
  {#if harvest && harvest.limit !== "off"}
    <HarvestLines {harvest} />
  {/if}
  {#if onopen}
    <button
      type="button"
      class="pointer-events-auto mt-3 cursor-pointer label text-dim hover:text-ink"
      onclick={onopen}
    >
      <Key label="B" /> departure board
    </button>
  {/if}
</Panel>
