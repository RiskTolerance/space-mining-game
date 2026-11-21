<script lang="ts">
  import type { Seat } from "./state.svelte";

  interface Props {
    /** The seat the player sits in, if aboard. */
    seat: Seat | null;
    /** Which of the tug's controls are theirs (both when solo). */
    pilot: boolean;
    cutter: boolean;
  }

  let { seat, pilot, cutter }: Props = $props();

  interface Control {
    keys: string[];
    action: string;
  }

  const LOOK: Control[] = [{ keys: [], action: "mouse look · click to take the mouse" }];
  const FLY: Control[] = [
    { keys: ["W A S D", "Q E"], action: "thrust · toward where you look" },
    { keys: ["Shift"], action: "burn" },
    { keys: ["X"], action: "flight assist" },
  ];
  const CUT: Control[] = [
    { keys: ["F"], action: "scan the rock you look at" },
    { keys: ["1 2 3"], action: "cut a block" },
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
  const CREW: Control[] = [
    { keys: ["Tab"], action: "switch seat" },
    { keys: ["T"], action: "change tug · at the Meridian" },
    { keys: ["Esc"], action: "free the mouse · settings" },
    { keys: ["`"], action: "debug" },
  ];

  const list = $derived(
    seat === null
      ? [...LOOK, ...FLY, ...CUT, ...CREW]
      : [
          ...LOOK,
          ...(pilot && seat === "pilot" ? FLY : []),
          ...(cutter && seat === "cutter" ? KNOBS : []),
          ...(cutter ? CUT : []),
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
