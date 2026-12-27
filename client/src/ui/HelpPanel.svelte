<script lang="ts">
  import { keyLabel, keyLabels } from "../input/key-map";
  import Key from "./Key.svelte";
  import type { Seat } from "./state.svelte";

  interface Props {
    /**
     * The seat the player sits in, if aboard. It decides what's listed: the
     * flight keys in the pilot's seat, the cutter's in the cutter's. (Solo,
     * the cutter's job keys work from the pilot's seat too, unlisted.)
     */
    seat: Seat | null;
    /** Which of the tug's controls are theirs (both when solo). */
    pilot: boolean;
    cutter: boolean;
    /** The tug is in its berth. */
    docked: boolean;
    /** The shop's panel can be opened. */
    shop: boolean;
  }

  let { seat, pilot, cutter, docked, shop }: Props = $props();

  interface Control {
    keys: string[];
    action: string;
  }

  const LOOK: Control[] = [{ keys: ["mouse"], action: "look around · click to take the mouse" }];
  const FLY: Control[] = [
    {
      keys: [keyLabels("ahead", "left", "astern", "right"), keyLabels("down", "up")],
      action: "thrust · toward where you look",
    },
    { keys: [keyLabel("burn")], action: "burn" },
    { keys: [keyLabel("assist")], action: "flight assist" },
  ];
  const CAB: Control[] = [
    { keys: ["click"], action: "work the switch or screen you look at" },
    { keys: [keyLabel("camera")], action: "next camera" },
    { keys: [keyLabel("lights")], action: "cabin lights" },
  ];
  const LAUNCH: Control = { keys: [keyLabel("launch")], action: "launch from the bay" };
  const BOARD: Control = { keys: [keyLabel("board")], action: "departure board · wait or leave" };
  const SHOP: Control = { keys: [keyLabel("shop")], action: "shop · research · spare parts" };
  // The Beam screen lists the beam's own keys once the cutter works by hand.
  const CUT: Control[] = [
    { keys: [keyLabel("scan")], action: "scan the rock you look at" },
    { keys: [keyLabels("block1", "block2", "block3")], action: "cut a block" },
    { keys: [keyLabel("craze")], action: "craze an ice face · call it done" },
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
    { keys: [keyLabel("help")], action: "show or hide this list" },
  ];

  const list = $derived(
    seat === null
      ? [...LOOK, ...FLY, ...CUT, ...CREW]
      : [
          ...LOOK,
          ...(pilot && docked ? [LAUNCH] : []),
          ...(docked ? [BOARD] : []),
          ...(shop ? [SHOP] : []),
          ...(pilot && seat === "pilot" ? FLY : []),
          ...(cutter && seat === "cutter" ? CUT : []),
          ...CAB,
          SWITCH[seat],
          ...CREW,
        ],
  );
</script>

<!-- The backing keeps the list readable over sunlit rock and the giant's rings. -->
<dl
  class="absolute bottom-4 left-4 grid grid-cols-[auto_auto] items-baseline gap-x-2.5 gap-y-1 border border-line-strong bg-ground/90 px-3 py-2.5 font-readout text-[11px] text-ink max-lg:hidden"
>
  {#each list as control (control.action)}
    <dt class="text-right whitespace-nowrap">
      {#each control.keys as key (key)}<Key label={key} />{/each}
    </dt>
    <dd>{control.action}</dd>
  {/each}
</dl>
