<script lang="ts">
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
    { keys: ["W A S D", "Q E"], action: "thrust · toward where you look" },
    { keys: ["Shift"], action: "burn" },
    { keys: ["X"], action: "flight assist" },
  ];
  const CAB: Control[] = [
    { keys: ["click"], action: "work the switch or screen you look at" },
    { keys: ["V"], action: "next camera" },
    { keys: ["N"], action: "cabin lights" },
  ];
  const LAUNCH: Control = { keys: ["L"], action: "launch from the bay" };
  const BOARD: Control = { keys: ["B"], action: "departure board · wait or leave" };
  const SHOP: Control = { keys: ["U"], action: "shop · research · spare parts" };
  // The Beam screen lists the beam's own keys once the cutter works by hand.
  const CUT: Control[] = [
    { keys: ["F"], action: "scan the rock you look at" },
    { keys: ["1 2 3"], action: "cut a block" },
    { keys: ["4"], action: "craze an ice face · call it done" },
    { keys: ["Space"], action: "fire the beam · despin pulses" },
    { keys: ["C"], action: "auto-cutter on or off" },
    { keys: ["G"], action: "despin the nearest block" },
    { keys: ["⌫"], action: "stop the cut" },
  ];
  const SWITCH: Record<Seat, Control> = {
    pilot: { keys: ["Tab"], action: "switch seat · to cut" },
    cutter: { keys: ["Tab"], action: "switch seat · to fly" },
  };
  const CREW: Control[] = [
    { keys: ["R"], action: "tug systems · repairs" },
    { keys: ["T"], action: "change tug · at the Meridian" },
    { keys: ["Esc"], action: "free the mouse · settings" },
    { keys: ["H"], action: "show or hide this list" },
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
