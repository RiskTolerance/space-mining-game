<script lang="ts">
  const CONTROLS: { keys: string[]; action: string }[] = [
    { keys: ["W A S D", "Q E"], action: "thrust" },
    { keys: ["Shift"], action: "burn" },
    { keys: ["X"], action: "flight assist" },
    { keys: ["Space"], action: "mine" },
    { keys: ["Tab"], action: "switch seat" },
    { keys: ["T"], action: "change tug · at the Meridian" },
    { keys: [], action: "drag look · scroll zoom" },
    { keys: ["Esc"], action: "settings" },
    { keys: ["`"], action: "debug" },
  ];
</script>

<div
  class="absolute bottom-4 left-4 flex flex-col gap-1 text-[10px] tracking-[0.14em] text-faint uppercase max-lg:hidden"
>
  {#each CONTROLS as control (control.action)}
    <span>
      {#each control.keys as key (key)}
        <kbd class="mr-1 border border-faint px-1 font-mono text-[10px] text-dim">{key}</kbd>
      {/each}
      {control.action}
    </span>
  {/each}
</div>
