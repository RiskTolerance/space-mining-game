<script lang="ts">
  import BoardView from "./BoardView.svelte";
  import type { BoardState, Ui } from "./state.svelte";

  /** The departure board over the view, while our tug is docked. */
  let { ui, board }: { ui: Ui; board: BoardState } = $props();
</script>

<!-- The section takes the page's focus, so Tab goes to the board's buttons first. -->
<section
  class="pointer-events-auto absolute top-1/2 left-1/2 w-[min(880px,calc(100vw-32px))] -translate-1/2 bg-line-strong p-px outline-none cut-corners text-shadow-none"
  aria-label="Departure board"
  tabindex="-1"
  {@attach (panel) => panel.focus()}
>
  <div class="max-h-[calc(100vh-32px)] overflow-y-auto bg-ground px-6 py-4.5 cut-corners">
    <BoardView
      {ui}
      {board}
      front={ui.panels.at(-1) === "board"}
      onclose={() => ui.act({ kind: "closePanel", panel: "board" })}
    />
  </div>
</section>
