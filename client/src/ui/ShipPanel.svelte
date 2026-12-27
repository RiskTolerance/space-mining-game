<script lang="ts">
  import { controls } from "../game/crew";
  import { dockReadout } from "../game/dock";
  import { bingo } from "../game/propellant";
  import {
    formatDistance,
    formatTonnes,
    RESOURCE_INFO,
    RESOURCES,
    totalTonnes,
  } from "../game/resources";
  import type { Target } from "../game/targeting";
  import { BLOCKED, CATCH_NEAR, mustMoveRound, REGIME } from "./cutting";
  import type { PlayerState, Rules, ScanState, Seat, ShipState } from "./state.svelte";

  interface Props {
    me: PlayerState;
    /** The tug we're aboard. */
    ship: ShipState;
    rules: Rules;
    target: Target | null;
    /** Our tug's last scan. */
    scan: ScanState | null;
    seat: Seat;
    /** m/s */
    speed: number;
    /** Metres to the edge of the delivery zone (0 inside), or null if unknown. */
    dockDistance: number | null;
    /** The other tug is coming in across the way out that our pilot tried to launch along. */
    launchHeld: boolean;
    /** The vote the docked crew has started, if any. */
    call: string | null;
  }

  let { me, ship, rules, target, scan, seat, speed, dockDistance, launchHeld, call }: Props =
    $props();

  const capacity = $derived(rules.cargoCapacity);
  const load = $derived(totalTonnes(ship.cargo));
  const pilot = $derived(controls(ship, me.id, "pilot"));
  const cutter = $derived(controls(ship, me.id, "cutter"));
  const tanks = $derived(rules.propellantCapacity);
  const shortOfPropellant = $derived(bingo(ship));
  const role = $derived(
    pilot && cutter
      ? seat === "cutter"
        ? "Solo · cutting by hand"
        : "Solo · fly and cut"
      : pilot
        ? "Pilot · you fly"
        : "Cutter · you cut",
  );

  /** The one line that tells this seat what to do next. */
  const status = $derived.by((): { text: string; tone: "active" | "ready" | "warn" | "idle" } => {
    const c = ship.cutting;
    const flies = pilot && seat === "pilot";
    if (ship.dock === "docked") {
      if (launchHeld) {
        return {
          text: "Can't launch yet · the other tug is coming in across your way out",
          tone: "warn",
        };
      }
      return pilot
        ? { text: "Docked · L to launch · B for the departure board", tone: "ready" }
        : { text: "Docked · your pilot launches · B for the departure board", tone: "idle" };
    }
    if (ship.dock === "berthing") {
      return { text: "Berthing · the Meridian is drawing the tug in", tone: "active" };
    }
    if (ship.propellant <= 0) {
      return { text: "Tanks dry · cold gas only · crawl back to the Meridian", tone: "warn" };
    }
    if (shortOfPropellant) {
      return {
        text: `Bingo propellant · head home now · about ${formatTonnes(ship.propellantHome)} t to get back`,
        tone: "warn",
      };
    }
    if (c.mode === "kerf") {
      if (c.blocked) return { text: BLOCKED[c.blocked][flies ? "pilot" : "cutter"], tone: "warn" };
      const auto = c.auto ? " · auto-cutter" : "";
      return {
        text: `Cutting · ${Math.round(c.progress * 100)}% · ${REGIME[c.regime].word.toLowerCase()}${auto}`,
        tone: c.regime === "window" ? "active" : "idle",
      };
    }
    if (c.mode === "crazing") {
      if (c.blocked) return { text: BLOCKED[c.blocked][flies ? "pilot" : "cutter"], tone: "warn" };
      const done = c.progress >= rules.minLoose ? " · 4 to call it done" : "";
      const auto = c.auto ? " · auto-cutter" : "";
      return {
        text: `Crazing · ${Math.round(c.progress * 100)}% loose${cutter ? done : ""}${auto}`,
        tone: c.firing ? "active" : "idle",
      };
    }
    if (c.mode === "despin") {
      if (mustMoveRound(c)) {
        return {
          text: flies
            ? "Its spin is along the beam · move round it"
            : "Spin along the beam · your pilot moves round",
          tone: "warn",
        };
      }
      return {
        text: `Despinning the block · ${c.spin.toFixed(2)} rad/s${c.auto ? " · auto-cutter" : " · hold Space on the aim"}`,
        tone: "active",
      };
    }
    const block = ship.catch;
    if (block && block.distance <= CATCH_NEAR) {
      const why = {
        ready: "catching",
        noRoom: "hold too full for it",
        outOfReach: `${formatDistance(block.distance)} off the deck · bring the deck under it`,
        tooFast: `${block.relativeSpeed.toFixed(2)} m/s · match its drift under ${rules.catchSpeed} m/s`,
        tumbling: `tumbling · corners at ${block.tipSpeed.toFixed(2)} m/s · G to despin`,
      }[block.check];
      return { text: `Block · ${why}`, tone: block.check === "ready" ? "ready" : "idle" };
    }
    if (ship.dock === "alongside" && load > 0) {
      return { text: "Unloading into the Meridian", tone: "active" };
    }
    if (load >= capacity - 1e-6) {
      return { text: "Hold full · return to the Meridian's bay", tone: "warn" };
    }
    if (scan && scan.blocks.length > 0) {
      const name = RESOURCE_INFO[scan.resource].name;
      const offers =
        c.crazeCheck === "ready" ? "4 to craze · 1–3 to cut a block" : "1–3 to cut a block";
      return cutter
        ? { text: `${name} face scanned · ${offers}`, tone: "ready" }
        : { text: `${name} face scanned · your cutter picks a block`, tone: "idle" };
    }
    if (target?.inRange && target.inArc) {
      return cutter
        ? { text: "In reach · V to scan the face", tone: "ready" }
        : { text: "In reach · hold the tug here while your cutter scans", tone: "idle" };
    }
    if (target?.inRange) {
      const name = RESOURCE_INFO[target.asteroid.resource].name;
      return flies
        ? {
            text: `${name} is behind the beam director · look at it and tap W to turn`,
            tone: "idle",
          }
        : { text: `${name} is behind the beam director · your pilot turns the nose`, tone: "idle" };
    }
    if (target) {
      const name = RESOURCE_INFO[target.asteroid.resource].name;
      const range = Math.round(target.reach);
      return flies
        ? {
            text: `${name} · ${formatDistance(target.distance)} · close to ${range} m to scan`,
            tone: "idle",
          }
        : {
            text: `${name} · ${formatDistance(target.distance)} out · your pilot closes to ${range} m`,
            tone: "idle",
          };
    }
    if (ship.dock === "alongside" && flies) {
      return {
        text: `Alongside · fly into the bay under ${rules.berthSpeed} m/s to dock`,
        tone: "idle",
      };
    }
    return { text: "Look at an asteroid to target it", tone: "idle" };
  });
</script>

<section
  class="absolute bottom-7 left-1/2 w-[440px] -translate-x-1/2 text-center max-sm:w-[calc(100vw-32px)]"
>
  {#if call}
    <div class="mb-1 text-sm tracking-[0.08em] text-accent">{call}</div>
  {/if}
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
          shortOfPropellant || ship.propellant <= 0 ? "bg-warn" : "bg-prop",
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
        {dockReadout(ship.dock, dockDistance)}
      </span>
    </span>
  </div>
</section>
