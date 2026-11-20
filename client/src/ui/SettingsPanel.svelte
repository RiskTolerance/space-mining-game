<script lang="ts">
  import { RESOLUTIONS, type Settings } from "./settings";
  import type { Size } from "./state.svelte";

  interface Props {
    settings: Settings;
    /** The 3D view as rendered, in device pixels. */
    renderSize: Size;
    /** The screen's own resolution for this window. */
    nativeSize: Size;
    onchange: (change: Partial<Settings>) => void;
    onclose: () => void;
  }

  let { settings, renderSize, nativeSize, onchange, onclose }: Props = $props();

  const size = (s: Size) => `${s.width} × ${s.height}`;
</script>

<!-- The game keeps running underneath: it's co-op, so nothing pauses. -->
<section
  class="pointer-events-auto absolute top-1/2 left-1/2 w-[min(400px,calc(100vw-32px))] -translate-1/2 border border-t-2 border-line border-t-signal bg-space/85 px-5 pt-4 pb-4.5 backdrop-blur-md"
  aria-labelledby="settings-title"
>
  <header class="mb-3 flex items-baseline justify-between gap-4">
    <h2 id="settings-title" class="text-[15px] font-semibold tracking-[0.18em] uppercase">
      Settings
    </h2>
    <button type="button" class="cursor-pointer label text-dim hover:text-ink" onclick={onclose}>
      <kbd class="mr-1 border border-faint px-1 font-mono text-[10px]">Esc</kbd> close
    </button>
  </header>

  <fieldset>
    <legend class="mb-1.5 label text-dim">3D resolution</legend>
    {#each RESOLUTIONS as option (option.value)}
      <label
        class="flex cursor-pointer items-baseline gap-2.5 border border-transparent px-2 py-1.5 hover:bg-white/5 has-checked:border-line has-checked:bg-white/6"
      >
        <input
          type="radio"
          name="resolution"
          value={option.value}
          checked={settings.resolution === option.value}
          onchange={() => onchange({ resolution: option.value })}
          class="translate-y-px accent-signal"
        />
        <span class="w-14 text-sm tracking-wide">{option.label}</span>
        <span class="text-xs text-dim">
          {option.note}{#if option.value === "native"}
            · <span class="font-mono tabular-nums">{size(nativeSize)}</span>{/if}
        </span>
      </label>
    {/each}
  </fieldset>

  <p class="mt-3 text-xs leading-relaxed text-dim">
    Rendering <span class="font-mono text-ink tabular-nums">{size(renderSize)}</span>. Higher costs
    more GPU time; the HUD stays sharp either way.
  </p>
</section>
