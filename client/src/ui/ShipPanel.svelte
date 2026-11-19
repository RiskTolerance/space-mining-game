<script lang="ts">
  import {
    formatDistance,
    formatTonnes,
    RESOURCE_INFO,
    RESOURCES,
    totalTonnes,
  } from "../game/resources";
  import type { Target } from "../game/targeting";
  import type { PlayerState } from "../net/protocol/PlayerState";
  import type { Rules } from "../net/protocol/Rules";

  interface Props {
    me: PlayerState;
    rules: Rules;
    target: Target | null;
    /** m/s */
    speed: number;
    /** Metres to the edge of the delivery zone (0 inside), or null if unknown. */
    dockDistance: number | null;
  }

  let { me, rules, target, speed, dockDistance }: Props = $props();

  const capacity = $derived(rules.cargoCapacity);
  const load = $derived(totalTonnes(me.cargo));

  /** The one line that tells the pilot what to do next. */
  const status = $derived.by((): { text: string; tone: "active" | "ready" | "warn" | "idle" } => {
    const inDock = dockDistance !== null && dockDistance <= 0;
    if (me.mining !== null && target) {
      const name = RESOURCE_INFO[target.asteroid.resource].name.toLowerCase();
      return {
        text: `Cutting ${name} · ${formatTonnes(target.asteroid.remaining)} t left in rock`,
        tone: "active",
      };
    }
    if (inDock && load > 0) return { text: "Unloading into the Meridian", tone: "active" };
    if (load >= capacity - 1e-6) {
      return { text: "Hold full · return to the Meridian's cargo bay", tone: "warn" };
    }
    if (target?.inRange) return { text: "In range · hold Space to mine", tone: "ready" };
    if (target) {
      const name = RESOURCE_INFO[target.asteroid.resource].name;
      return { text: `${name} ahead · close to ${rules.miningRange} m to mine`, tone: "idle" };
    }
    return { text: "Look at an asteroid to target it", tone: "idle" };
  });
</script>

<section
  class="absolute bottom-7 left-1/2 w-[440px] -translate-x-1/2 text-center max-sm:w-[calc(100vw-32px)]"
>
  <div
    class={[
      "mb-2.5 text-sm tracking-[0.08em]",
      {
        "text-ink": status.tone === "idle",
        "text-cut": status.tone === "active",
        "text-ok": status.tone === "ready",
        "animate-blink text-warn": status.tone === "warn",
      },
    ]}
  >
    {status.text}
  </div>

  <div
    class="grid grid-cols-[auto_1fr_auto] items-center gap-2.5 border border-line bg-panel px-3 py-2"
  >
    <span class="label text-dim">Hold</span>
    <div class="flex h-2.5 overflow-hidden bg-white/6 outline outline-white/5">
      {#each RESOURCES as r (r)}
        <div
          class="h-full bg-(--res) shadow-[inset_0_0_6px_rgb(0_0_0/0.4)] transition-[width] duration-200 ease-linear"
          style:--res={RESOURCE_INFO[r].color}
          style:width="{(me.cargo[r] / capacity) * 100}%"
        ></div>
      {/each}
    </div>
    <span class="font-mono text-xs tabular-nums">{formatTonnes(load)} / {capacity} t</span>
  </div>

  <div class="flex justify-between px-3 pt-1.5">
    <span>
      <span class="label text-dim">Speed</span>
      <span class="font-mono text-xs tabular-nums">{speed.toFixed(0)} m/s</span>
    </span>
    <span>
      <span class="label text-dim">Cargo bay</span>
      <span class="font-mono text-xs tabular-nums">
        {dockDistance === null ? "—" : dockDistance <= 0 ? "in bay" : formatDistance(dockDistance)}
      </span>
    </span>
  </div>
</section>
