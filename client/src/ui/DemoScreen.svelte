<script lang="ts">
  import type { ScreenPanelProps } from "./screen-panels";

  /**
   * A development-only panel over the demo screen (`?demo`): its corner marks
   * should sit on the screen's corners, typing in its field shouldn't fly the
   * tug, and its button sends an action.
   */
  let { ui, focus }: ScreenPanelProps = $props();

  const size = $derived(`${focus.rect.width.toFixed(1)} × ${focus.rect.height.toFixed(1)}`);
  const me = $derived(ui.hud.players.find((p) => p.id === ui.hud.playerId));
  const assist = $derived(ui.hud.ships.find((s) => s.id === me?.ship)?.assist ?? false);
</script>

<div class="relative flex h-full flex-col items-center justify-center gap-4 bg-space/80">
  <i class="absolute top-0 left-0 size-6 border-t-2 border-l-2 border-warn"></i>
  <i class="absolute top-0 right-0 size-6 border-t-2 border-r-2 border-warn"></i>
  <i class="absolute bottom-0 left-0 size-6 border-b-2 border-l-2 border-warn"></i>
  <i class="absolute right-0 bottom-0 size-6 border-r-2 border-b-2 border-warn"></i>

  <h2 class="text-[15px] font-semibold tracking-[0.18em] uppercase">{focus.screen}</h2>
  <p class="font-mono text-xs text-dim tabular-nums">{size} px</p>
  <label class="flex items-center gap-3 text-sm">
    Notes
    <input type="text" class="border border-line bg-panel px-2 py-1 font-mono text-sm" />
  </label>
  <button
    type="button"
    class="cursor-pointer border border-line px-3 py-1.5 text-sm hover:bg-white/5"
    aria-pressed={assist}
    onclick={() => ui.act({ kind: "assist" })}
  >
    Flight assist · {assist ? "on" : "off"}
  </button>
</div>
