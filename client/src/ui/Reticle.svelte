<script lang="ts">
  import { labelBeside } from "./aim-label";
  import type { AimedControl, ScreenOver } from "./state.svelte";

  interface Props {
    /** The mouse is captured; without it, a prompt says how to take it. */
    locked: boolean;
    /** The cab control under the line of sight. */
    aimed: AimedControl | null;
    /** Where that control is over the view, if it's a screen. */
    screen: ScreenOver | null;
  }

  /** The line of sight from the seat, and what it's on. */
  let { locked, aimed, screen }: Props = $props();

  let height = $state(0);
  /** A screen's label goes beside the screen, and after a moment: the player is there to read the page. */
  const beside = $derived(screen && labelBeside(screen, height));
</script>

<svelte:window bind:innerHeight={height} />

{#snippet words({ label, blocked }: AimedControl)}
  <div>{label}</div>
  {#if blocked !== null}
    <div class="text-caution">◆ {blocked}</div>
  {/if}
{/snippet}

<div class="absolute top-1/2 left-1/2 -translate-1/2">
  <div class="size-1 rounded-full bg-ink outline outline-ground/75"></div>
  {#if aimed}
    <div
      class={[
        "absolute top-1/2 left-1/2 size-5 -translate-1/2 rounded-full border-[1.5px]",
        aimed.blocked === null ? "border-ink" : "border-caution",
      ]}
    ></div>
  {/if}
</div>
{#if aimed && screen}
  {#key aimed.name}
    {#if beside}
      <div
        class={[
          "absolute animate-brief bg-ground/85 px-2 py-1 text-center font-readout text-xs whitespace-nowrap",
          "-translate-x-1/2",
          beside.over && "-translate-y-full",
        ]}
        style:left="{beside.x}px"
        style:top="{beside.y}px"
      >
        {@render words(aimed)}
      </div>
    {/if}
  {/key}
{:else if aimed}
  <div
    class="absolute top-[calc(50%+20px)] left-1/2 -translate-x-1/2 bg-ground/85 px-2 py-1 text-center font-readout text-xs whitespace-nowrap"
  >
    {@render words(aimed)}
  </div>
{:else if !locked}
  <div
    class="absolute top-[calc(50%+20px)] left-1/2 -translate-x-1/2 bg-ground/85 px-2 py-1 font-readout text-xs whitespace-nowrap"
  >
    Click to take the controls
  </div>
{/if}
