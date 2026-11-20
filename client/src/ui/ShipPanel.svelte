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
  import type { PlayerState, Rules, ShipState } from "./state.svelte";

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

  /** Warn once the tanks hold less than this multiple of the propellant needed to get home. */
  const BINGO_MARGIN = 1.25;

  const capacity = $derived(rules.cargoCapacity);
  const load = $derived(totalTonnes(ship.cargo));
  const pilot = $derived(controls(ship, me.id, "pilot"));
  const cutter = $derived(controls(ship, me.id, "cutter"));
  const tanks = $derived(rules.propellantCapacity);
  const bingo = $derived(
    ship.propellantHome > 0 && ship.propellant < ship.propellantHome * BINGO_MARGIN,
  );
  const role = $derived(
    pilot && cutter ? "Solo · fly and cut" : pilot ? "Pilot · you fly" : "Cutter · you mine",
  );

  /** The one line that tells this seat what to do next. */
  const status = $derived.by((): { text: string; tone: "active" | "ready" | "warn" | "idle" } => {
    const inDock = dockDistance !== null && dockDistance <= 0;
    if (ship.propellant <= 0) {
      return { text: "Tanks dry · cold gas only · crawl back to the Meridian", tone: "warn" };
    }
    if (bingo) {
      return {
        text: `Bingo propellant · head home now · about ${formatTonnes(ship.propellantHome)} t to get back`,
        tone: "warn",
      };
    }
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
      return {
        text: `Fly your cutter within ${rules.miningRange} m of a rock, nose toward it`,
        tone: "idle",
      };
    }
    if (target?.inRange && target.inArc) {
      return { text: "In range · hold Space to mine", tone: "ready" };
    }
    if (target?.inRange) {
      const name = RESOURCE_INFO[target.asteroid.resource].name;
      return pilot
        ? { text: `${name} is behind the laser · look at it and tap W to turn`, tone: "idle" }
        : { text: `${name} is behind the laser · your pilot turns the nose`, tone: "idle" };
    }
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
    class="grid grid-cols-[auto_1fr_auto] items-center gap-x-2.5 gap-y-1.5 border border-line bg-panel px-3 py-2"
  >
    <span class="text-left label text-dim">Hold</span>
    <div class="flex h-2.5 overflow-hidden bg-white/6 outline outline-white/5">
      {#each RESOURCES as r (r)}
        <div
          class="h-full bg-(--res) shadow-[inset_0_0_6px_rgb(0_0_0/0.4)] transition-[width] duration-200 ease-linear"
          style:--res={RESOURCE_INFO[r].color}
          style:width="{(ship.cargo[r] / capacity) * 100}%"
        ></div>
      {/each}
    </div>
    <span class="text-right font-mono text-xs tabular-nums"
      >{formatTonnes(load)} / {capacity} t</span
    >

    <span class="text-left label text-dim">Prop</span>
    <div class="relative h-2.5 overflow-hidden bg-white/6 outline outline-white/5">
      <div
        class={[
          "h-full shadow-[inset_0_0_6px_rgb(0_0_0/0.4)] transition-[width] duration-200 ease-linear",
          bingo || ship.propellant <= 0 ? "bg-warn" : "bg-prop",
        ]}
        style:width="{(ship.propellant / tanks) * 100}%"
      ></div>
      {#if ship.propellantHome > 0}
        <!-- What it takes to get home from here: keep the bar to the right of this. -->
        <div
          class="absolute top-0 h-full w-0.5 bg-warn"
          style:left="{Math.min(ship.propellantHome / tanks, 1) * 100}%"
        ></div>
      {/if}
    </div>
    <span class="text-right font-mono text-xs tabular-nums">
      {formatTonnes(ship.propellant)} t · Δv {ship.deltaV.toFixed(0)} m/s
    </span>
  </div>

  <div class="flex justify-between px-3 pt-1.5">
    <span>
      <span class="label text-dim">Speed</span>
      {#if ship.speedLimit !== null}
        <!-- The flight computer's limit: what full thrust can stop in a couple of seconds. -->
        <span class="font-mono text-xs tabular-nums">
          {speed.toFixed(0)} / {ship.speedLimit.toFixed(0)} m/s
        </span>
      {:else}
        <span class="font-mono text-xs tabular-nums">{speed.toFixed(0)} m/s</span>
        <span class="text-xs text-warn">· assist off</span>
      {/if}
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
