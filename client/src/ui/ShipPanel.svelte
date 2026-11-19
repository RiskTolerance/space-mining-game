<script lang="ts">
  import { controls } from "../game/crew";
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
  import type { ShipState } from "../net/protocol/ShipState";

  interface Props {
    me: PlayerState;
    /** The tug we're aboard. */
    ship: ShipState;
    rules: Rules;
    target: Target | null;
    /** m/s */
    speed: number;
    /** Metres to the edge of the delivery zone (0 inside), or null if unknown. */
    dockDistance: number | null;
  }

  let { me, ship, rules, target, speed, dockDistance }: Props = $props();

  const capacity = $derived(rules.cargoCapacity);
  const load = $derived(totalTonnes(ship.cargo));
  const pilot = $derived(controls(ship, me.id, "pilot"));
  const cutter = $derived(controls(ship, me.id, "cutter"));
  const role = $derived(
    pilot && cutter ? "Solo · fly and cut" : pilot ? "Pilot · you fly" : "Cutter · you mine",
  );

  /** The one line that tells this seat what to do next. */
  const status = $derived.by((): { text: string; tone: "active" | "ready" | "warn" | "idle" } => {
    const inDock = dockDistance !== null && dockDistance <= 0;
    if (ship.mining !== null && target) {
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
    if (!cutter) {
      return { text: `Fly your cutter within ${rules.miningRange} m of a rock`, tone: "idle" };
    }
    if (target?.inRange) return { text: "In range · hold Space to mine", tone: "ready" };
    if (target) {
      const name = RESOURCE_INFO[target.asteroid.resource].name;
      return pilot
        ? { text: `${name} ahead · close to ${rules.miningRange} m to mine`, tone: "idle" }
        : {
            text: `${name} · ${formatDistance(target.distance)} out · your pilot closes to ${rules.miningRange} m`,
            tone: "idle",
          };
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
          style:width="{(ship.cargo[r] / capacity) * 100}%"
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
      <span class="label text-dim">Seat</span>
      <span class="text-xs">{role}</span>
    </span>
    <span>
      <span class="label text-dim">Cargo bay</span>
      <span class="font-mono text-xs tabular-nums">
        {dockDistance === null ? "—" : dockDistance <= 0 ? "in bay" : formatDistance(dockDistance)}
      </span>
    </span>
  </div>
</section>
