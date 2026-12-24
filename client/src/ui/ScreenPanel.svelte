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
  <button
    type="button"
    class="pointer-events-auto absolute left-1/2 -translate-x-1/2 cursor-pointer label text-dim hover:text-ink"
    style:top="{rect.y + rect.height + 12}px"
    onclick={() => ui.act({ kind: "leaveScreen" })}
  >
    <kbd class="mr-1 border border-faint px-1 font-mono text-[10px]">Esc</kbd> back to your seat
  </button>
{/if}
