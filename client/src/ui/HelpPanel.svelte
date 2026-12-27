<script lang="ts">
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

  const LOOK: Control[] = [{ keys: [], action: "mouse look · click to take the mouse" }];
  const FLY: Control[] = [
    { keys: ["W A S D"], action: "thrust · toward where you look" },
    { keys: ["R F"], action: "thrust up · down" },
    { keys: ["Q E"], action: "roll left · right" },
    { keys: ["right mouse", "Z"], action: "hold to turn the nose to where you look" },
    { keys: ["Shift"], action: "burn" },
    { keys: ["X"], action: "flight assist" },
  ];
  const LAUNCH: Control = { keys: ["L"], action: "launch from the bay" };
  const BOARD: Control = { keys: ["B"], action: "departure board · wait or leave" };
  const SHOP: Control = { keys: ["U"], action: "shop · research · spare parts" };
  const CUT: Control[] = [
    { keys: ["V"], action: "scan the rock you look at" },
    { keys: ["1 2 3"], action: "cut a block" },
    { keys: ["4"], action: "craze an ice face · call it done" },
    { keys: ["Space"], action: "fire the beam · despin pulses" },
    { keys: ["C"], action: "auto-cutter on or off" },
    { keys: ["G"], action: "despin the nearest block" },
    { keys: ["⌫"], action: "stop the cut" },
  ];
  /** The cutter seat's knobs, when cutting by hand. */
  const KNOBS: Control[] = [
    { keys: ["W S"], action: "power" },
    { keys: ["A D"], action: "sweep" },
    { keys: ["Q E"], action: "spot" },
    { keys: ["wheel"], action: "focus" },
  ];
  const SWITCH: Record<Seat, Control> = {
    pilot: { keys: ["Tab"], action: "switch seat · to cut" },
    cutter: { keys: ["Tab"], action: "switch seat · to fly" },
  };
  const CREW: Control[] = [
    { keys: ["M"], action: "tug systems · repairs" },
    { keys: ["T"], action: "change tug · at the Meridian" },
    { keys: ["Esc"], action: "free the mouse · settings" },
    { keys: ["`"], action: "debug" },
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
          ...(cutter && seat === "cutter" ? [...CUT, ...KNOBS] : []),
          SWITCH[seat],
          ...CREW,
        ],
  );
</script>

<div
  class="absolute bottom-4 left-4 flex flex-col gap-1 text-[10px] tracking-[0.14em] text-faint uppercase max-lg:hidden"
>
  {#each list as control (control.action)}
    <span>
      {#each control.keys as key (key)}
        <kbd class="mr-1 border border-faint px-1 font-mono text-[10px] text-dim">{key}</kbd>
      {/each}
      {control.action}
    </span>
  {/each}
</div>
