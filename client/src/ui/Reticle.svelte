<script lang="ts">
  import type { AimedControl } from "./state.svelte";

  interface Props {
    /** The mouse is captured; without it, a prompt says how to take it. */
    locked: boolean;
    /** The cab control under the line of sight. */
    aimed: AimedControl | null;
  }

  /** The line of sight from the seat, and what it's on. */
  let { locked, aimed }: Props = $props();

  /** A screen's label goes after a moment, so it doesn't cover what the player looks at. */
  const brief = $derived(aimed !== null && aimed.name.startsWith("Screen · "));
</script>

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
{#if aimed}
  {#key aimed.name}
    <div
      class={[
        "absolute top-[calc(50%+20px)] left-1/2 -translate-x-1/2 bg-ground/85 px-2 py-1 text-center font-readout text-xs whitespace-nowrap",
        brief && "animate-brief",
      ]}
    >
      <div>{aimed.label}</div>
      {#if aimed.blocked !== null}
        <div class="text-caution">◆ {aimed.blocked}</div>
      {/if}
    </div>
  {/key}
{:else if !locked}
  <div
    class="absolute top-[calc(50%+20px)] left-1/2 -translate-x-1/2 bg-ground/85 px-2 py-1 font-readout text-xs whitespace-nowrap"
  >
    Click to take the controls
  </div>
{/if}
