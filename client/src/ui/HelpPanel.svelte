<script lang="ts">
  import { keyLabel, keyLabels } from "../input/key-map";
  import Key from "./Key.svelte";
  import type { KeyGroup } from "./keys-list";
  import type { Seat } from "./state.svelte";

  interface Props {
    /** The groups of keys to list. */
    groups: readonly KeyGroup[];
    /** The seat the player sits in, if aboard. */
    seat: Seat | null;
  }

  let { groups, seat }: Props = $props();

  interface Control {
    keys: string[];
    action: string;
  }

  const LOOK: Control[] = [{ keys: ["mouse"], action: "look around · click to start" }];
  const FLY: Control[] = [
    { keys: [keyLabels("ahead", "left", "astern", "right")], action: "fly where you look" },
    { keys: [keyLabels("up", "down")], action: "rise · fall" },
    { keys: [keyLabels("rollLeft", "rollRight")], action: "roll left · right" },
    {
      keys: [keyLabel("turn")],
      action: `hold to turn the nose to where you look · or hold the ${keyLabel("turnButton")}`,
    },
    { keys: [keyLabel("burn")], action: "burn" },
    { keys: [keyLabel("assist")], action: "flight assist" },
  ];
  const CAB: Control[] = [
    { keys: ["click"], action: "work what you look at" },
    { keys: [keyLabel("camera")], action: "next camera" },
    { keys: [keyLabel("lights")], action: "cabin lights" },
  ];
  const LAUNCH: Control = { keys: [keyLabel("launch")], action: "launch from the bay" };
  const BOARD: Control = { keys: [keyLabel("board")], action: "board · wait or leave" };
  const SHOP: Control = { keys: [keyLabel("shop")], action: "shop · research · spares" };
  // The Beam screen lists the beam's own keys once the cutter works by hand.
  const CUT: Control[] = [
    { keys: [keyLabel("scan")], action: "scan the rock you look at" },
    { keys: [keyLabels("block1", "block2", "block3")], action: "cut a block" },
    { keys: [keyLabel("craze")], action: "craze an ice face · finish" },
    { keys: [keyLabel("fire")], action: "fire the beam · despin pulses" },
    { keys: [keyLabel("autoCutter")], action: "auto-cutter on or off" },
    { keys: [keyLabel("despin")], action: "despin the nearest block" },
    { keys: [keyLabel("stopCut")], action: "stop the cut" },
  ];
  const SWITCH: Record<Seat, Control> = {
    pilot: { keys: [keyLabel("switchSeat")], action: "switch seat · to cut" },
    cutter: { keys: [keyLabel("switchSeat")], action: "switch seat · to fly" },
  };
  const CREW: Control[] = [
    { keys: [keyLabel("systems")], action: "tug systems · repairs" },
    { keys: [keyLabel("changeTug")], action: "change tug · at the Meridian" },
    { keys: [keyLabel("back")], action: "free the mouse · settings" },
  ];
  const HELP: Control = { keys: [keyLabel("help")], action: "show or hide the list of keys" };

  const LISTS: Record<KeyGroup, Control[]> = {
    look: LOOK,
    launch: [LAUNCH],
    board: [BOARD],
    shop: [SHOP],
    fly: FLY,
    cut: CUT,
    cab: CAB,
    crew: CREW,
  };

  const list = $derived([
    ...groups.flatMap((group) => [
      ...(group === "crew" && seat ? [SWITCH[seat]] : []),
      ...LISTS[group],
    ]),
    HELP,
  ]);
</script>

<!--
  The backing keeps the list readable over sunlit rock and the giant's rings. The cab scales with the
  window: the list stays left of the handle of the seat's left screen, which starts at 20% of the width.
-->
<dl
  class="absolute bottom-3 left-3 grid max-w-[calc(20vw-1rem)] grid-cols-[auto_auto] items-baseline gap-x-2 gap-y-1 border border-line-strong bg-ground/90 px-2.5 py-2 font-readout text-[11px] leading-tight text-ink max-lg:hidden"
>
  {#each list as control (control.action)}
    <dt class="text-right whitespace-nowrap">
      {#each control.keys as key (key)}<Key label={key} />{/each}
    </dt>
    <dd>{control.action}</dd>
  {/each}
</dl>
