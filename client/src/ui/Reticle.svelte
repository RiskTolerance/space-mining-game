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
</script>

<div class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2">
  <div class="size-1 rounded-full bg-ink/80"></div>
  {#if aimed}
    <div
      class={[
        "absolute top-1/2 left-1/2 size-5 -translate-1/2 rounded-full border",
        aimed.blocked === null ? "border-signal" : "border-warn/70",
      ]}
    ></div>
  {/if}
</div>
{#if aimed}
  <div
    class="absolute top-[calc(50%+24px)] left-1/2 -translate-x-1/2 text-center whitespace-nowrap"
  >
    <div class="text-sm tracking-[0.08em]">{aimed.label}</div>
    {#if aimed.blocked !== null}
      <div class="label text-warn">{aimed.blocked}</div>
    {/if}
  </div>
{:else if !locked}
  <div
    class="absolute top-[calc(50%+24px)] left-1/2 -translate-x-1/2 label whitespace-nowrap text-dim"
  >
    Click to take the controls
  </div>
{/if}
