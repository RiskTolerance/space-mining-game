<script lang="ts">
  import type { HudState } from "./state.svelte";

  let { hud }: { hud: HudState } = $props();

  const ms = (value: number) => `${value.toFixed(2)} ms`;

  const lines = $derived.by(() => {
    const d = hud.debug;
    const dash = "—";
    return [
      ["server", hud.status],
      ["player", hud.playerId ?? dash],
      ["rtt", d.rttMs === null ? dash : `${d.rttMs.toFixed(0)} ms`],
      ["tick", d.tick ?? dash],
      ["ents", d.entities],
      ["rocks", d.asteroids],
      [
        "frame",
        ms(d.frame.frameMs) +
          (d.frame.frameMs > 0 ? ` · ${(1000 / d.frame.frameMs).toFixed(0)} fps` : ""),
      ],
      ["cpu", ms(d.frame.cpuMs)],
      ["gpu", d.frame.gpuMs === null ? "n/a" : ms(d.frame.gpuMs)],
      ["res", `${hud.renderSize.width}×${hud.renderSize.height}`],
    ] as const;
  });
</script>

<dl
  class="absolute right-4 bottom-4 grid grid-cols-[auto_auto] gap-x-3 font-mono text-[11px] leading-normal text-dim"
>
  {#each lines as [name, value] (name)}
    <dt>{name}</dt>
    <dd>{value}</dd>
  {/each}
</dl>
