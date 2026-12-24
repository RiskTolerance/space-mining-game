<script lang="ts">
  /** A key, as printed on the keyboard. */
  let { label }: { label: string } = $props();
</script>

<kbd class="mr-1 border border-faint px-1 font-mono text-[10px] text-dim">{label}</kbd>
