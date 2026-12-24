<script lang="ts">
  import { screenPanel } from "./screen-panels";
  import type { FocusView, Ui } from "./state.svelte";

  /**
   * The panel for the cab screen the view is on, exactly over that screen,
   * once the view has settled. The panel's root should fill its box; the box
   * is a size container, so `cqw` and `cqh` units scale with the screen.
   */
  let { ui, focus }: { ui: Ui; focus: FocusView } = $props();

  const Contents = $derived(screenPanel(focus.screen));
  const rect = $derived(focus.rect);
  const frame = $derived(focus.frame);
</script>

{#if Contents}
  <section
    aria-label={focus.screen.split(" · ").at(-1)}
    class={[
      "[container-type:size] pointer-events-auto absolute overflow-hidden transition-opacity duration-150",
      focus.settled ? "opacity-100" : "invisible opacity-0",
    ]}
    style:left="{rect.x}px"
    style:top="{rect.y}px"
    style:width="{rect.width}px"
    style:height="{rect.height}px"
  >
    <Contents {ui} {focus} />
  </section>
{/if}
{#if focus.settled}
  {#if ui.aimed}
    <div
      class="absolute left-1/2 -translate-x-1/2 bg-ground/85 px-2 py-1 font-readout text-xs whitespace-nowrap"
      style:bottom="calc(100% - {frame.y - 8}px)"
    >
      {ui.aimed.label}
      {#if ui.aimed.blocked !== null}
        <span class="ml-1 text-caution">◆ {ui.aimed.blocked}</span>
      {/if}
    </div>
  {/if}
  <button
    type="button"
    class="pointer-events-auto absolute bottom-2 left-1/2 -translate-x-1/2 cursor-pointer bg-ground/85 px-2 py-1 label text-dim hover:text-ink"
    onclick={() => ui.act({ kind: "leaveScreen" })}
  >
    <kbd class="mr-1 border border-faint px-1 font-mono text-[10px]">Esc</kbd> back to your seat
  </button>
{/if}
