<script lang="ts">
  import { screenSystem } from "../game/system-controls";
  import { keyLabel, KEYS } from "../input/key-map";
  import { screenPanel } from "./screen-panels";
  import type { FocusView, Ui } from "./state.svelte";
  import { clickWithoutFocus, panelKey } from "./systems/keys";
  import { refusalText, SYSTEM_NAMES } from "./systems/words";

  /**
   * The panel for the cab screen the view is on, exactly over that screen,
   * once the view has settled. The panel's root should fill its box; the box
   * is a size container, so `cqw` and `cqh` units scale with the screen. The
   * foot of the view says where to go from here, unless another panel is in
   * `front` of the screen.
   */
  let { ui, focus, front }: { ui: Ui; focus: FocusView; front: boolean } = $props();

  const Contents = $derived(screenPanel(focus.screen));
  const rect = $derived(focus.rect);
  const frame = $derived(focus.frame);
  /** The system a repair panel is for: the systems panel has the rest of its controls. */
  const system = $derived(screenSystem(focus.screen));
  const refusal = $derived(system && ui.systems.refusal);
  /** The crew's news. Main shows it by itself. */
  const news = $derived(focus.screen.endsWith("Main") ? null : ui.hud.news);

  function onkeydown(e: KeyboardEvent) {
    if (front && system && panelKey(e) === KEYS.systems) ui.act({ kind: "openSystem", system });
  }
</script>

<svelte:window {onkeydown} onmousedown={clickWithoutFocus} />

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
{#if focus.settled && front}
  {#if ui.aimed || refusal || news}
    <div
      class="absolute left-1/2 -translate-x-1/2 bg-ground/85 px-2 py-1 text-center font-readout text-xs whitespace-nowrap"
      style:bottom="calc(100% - {frame.y - 8}px)"
      role="status"
    >
      {#if refusal}
        <span class="text-caution">◆ {refusalText(refusal.action, refusal.reason)}</span>
      {:else if news}
        <span class="text-accent">{news.text}</span>
      {:else if ui.aimed}
        {ui.aimed.label}
        {#if ui.aimed.blocked !== null}
          <span class="ml-1 text-caution">◆ {ui.aimed.blocked}</span>
        {/if}
      {/if}
    </div>
  {/if}
  <div class="pointer-events-auto absolute bottom-2 left-1/2 flex -translate-x-1/2 bg-ground/85">
    {#if system}
      <button
        type="button"
        class="cursor-pointer px-2 py-1 label text-dim hover:text-ink"
        onclick={() => ui.act({ kind: "openSystem", system })}
      >
        <kbd class="mr-1 border border-faint px-1 font-mono text-[10px]">{keyLabel("systems")}</kbd>
        everything on {SYSTEM_NAMES[system]}
      </button>
    {/if}
    <button
      type="button"
      class="cursor-pointer px-2 py-1 label text-dim hover:text-ink"
      onclick={() => ui.act({ kind: "leaveScreen" })}
    >
      <kbd class="mr-1 border border-faint px-1 font-mono text-[10px]">{keyLabel("back")}</kbd> back to
      your seat
    </button>
  </div>
{/if}
