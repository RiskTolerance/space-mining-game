<script lang="ts">
  /** The line of sight from the seat, and a prompt to take the mouse when it isn't captured. */
  let { locked }: { locked: boolean } = $props();
</script>

<div class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2">
  <div class="size-1 rounded-full bg-ink/80"></div>
</div>
{#if !locked}
  <div
    class="absolute top-[calc(50%+24px)] left-1/2 -translate-x-1/2 label whitespace-nowrap text-dim"
  >
    Click to take the controls
  </div>
{/if}
