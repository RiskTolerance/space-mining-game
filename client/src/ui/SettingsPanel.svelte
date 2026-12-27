<script lang="ts">
  import { keyLabel } from "../input/key-map";
  import SettingGroup from "./SettingGroup.svelte";
  import { BLOOMS, cabShakes, LIGHTINGS, RESOLUTIONS, type Settings } from "./settings";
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

  const percent = $derived(Math.round(settings.volume * 100));
  const size = (s: Size) => `${s.width} × ${s.height}`;
</script>

<!-- The game keeps running underneath: it's co-op, so nothing pauses. -->
<section
  class="pointer-events-auto absolute top-1/2 left-1/2 max-h-[calc(100vh-32px)] w-[min(420px,calc(100vw-32px))] -translate-1/2 overflow-y-auto border border-t-2 border-line border-t-signal bg-space/85 px-5 pt-4 pb-4.5 backdrop-blur-md"
  aria-labelledby="settings-title"
>
  <header class="mb-3 flex items-baseline justify-between gap-4">
    <h2 id="settings-title" class="text-[15px] font-semibold tracking-[0.18em] uppercase">
      Settings
    </h2>
    <button type="button" class="cursor-pointer label text-dim hover:text-ink" onclick={onclose}>
      <kbd class="mr-1 border border-faint px-1 font-mono text-[10px]">{keyLabel("back")}</kbd> close
    </button>
  </header>

  <div class="flex flex-col gap-4">
    <div>
      <SettingGroup
        legend="3D resolution"
        name="resolution"
        options={RESOLUTIONS}
        value={settings.resolution}
        onchange={(resolution) => onchange({ resolution })}
        extra={(value) => (value === "native" ? size(nativeSize) : undefined)}
      />
      <p class="mt-2 text-xs leading-relaxed text-dim">
        Rendering <span class="font-mono text-ink tabular-nums">{size(renderSize)}</span>. Higher
        costs more GPU time; the HUD stays sharp either way.
      </p>
    </div>

    <SettingGroup
      legend="Bloom"
      name="bloom"
      options={BLOOMS}
      value={settings.bloom}
      onchange={(bloom) => onchange({ bloom })}
    />

    <SettingGroup
      legend="Lighting"
      name="lighting"
      options={LIGHTINGS}
      value={settings.lighting}
      onchange={(lighting) => onchange({ lighting })}
    />

    <fieldset>
      <legend class="mb-1.5 label text-dim">Sound</legend>
      <div class="flex items-center gap-2.5 px-2 py-1.5">
        <label for="settings-volume" class="w-14 text-sm tracking-wide">Volume</label>
        <input
          id="settings-volume"
          type="range"
          min="0"
          max="100"
          step="5"
          value={percent}
          oninput={(event) => onchange({ volume: event.currentTarget.valueAsNumber / 100 })}
          class="min-w-0 flex-1 cursor-pointer accent-signal"
        />
        <span class="w-10 text-right font-mono text-xs text-dim tabular-nums">
          {settings.muted ? "muted" : `${percent}%`}
        </span>
      </div>
      <label
        class="flex cursor-pointer items-baseline gap-2.5 border border-transparent px-2 py-1.5 hover:bg-white/5"
      >
        <input
          type="checkbox"
          checked={settings.muted}
          onchange={(event) => onchange({ muted: event.currentTarget.checked })}
          class="translate-y-px accent-signal"
        />
        <span class="w-14 text-sm tracking-wide">Mute</span>
        <span class="text-xs text-dim">Silences the tug and its console</span>
      </label>
    </fieldset>

    <fieldset>
      <legend class="mb-1.5 label text-dim">Motion</legend>
      <label
        class="flex cursor-pointer items-baseline gap-2.5 border border-transparent px-2 py-1.5 hover:bg-white/5"
      >
        <input
          type="checkbox"
          checked={cabShakes(settings)}
          onchange={(event) => onchange({ shake: event.currentTarget.checked })}
          class="translate-y-px accent-signal"
        />
        <span class="w-14 text-sm tracking-wide">Shake</span>
        <span class="text-xs text-dim">The cab sways when the hull is struck</span>
      </label>
    </fieldset>
  </div>
</section>
