<script lang="ts">
  import { dayCount, formatAboard, formatNeeded, LINE_INFO } from "../../game/board";
  import { priceText, rateLeft } from "../../game/shop";
  import type { Briefing } from "../state.svelte";

  interface Props {
    briefing: Briefing;
    /** Which stop of the voyage it is, from 1. */
    stop: number;
  }

  /** The next stop, as the Meridian would arrive there if the crew bought nothing more. */
  let { briefing, stop }: Props = $props();

  const owed = $derived(
    briefing.lines.filter((l) => l.owed > 0).map((l) => ({ line: l.line, amount: l.owed })),
  );
</script>

<section aria-label="Next stop">
  <h3 class="label text-dim">Next stop</h3>
  <p class="mt-0.5 text-[15px] font-semibold tracking-[0.04em]">Stop {stop} · {briefing.name}</p>
  <table class="mt-1.5 w-full text-right">
    <thead class="text-xs text-dim">
      <tr class="[&>th]:pb-0.5 [&>th]:font-normal">
        <th class="text-left" scope="col">Tonnes</th>
        <th scope="col">Aboard</th>
        <th scope="col">Floor</th>
        <th scope="col">Target</th>
      </tr>
    </thead>
    <tbody>
      {#each briefing.lines as line (line.line)}
        <tr class="border-t border-line [&>*]:py-0.5" style:--res={LINE_INFO[line.line].color}>
          <th class="text-left font-normal text-(--res)" scope="row">{LINE_INFO[line.line].name}</th
          >
          <td class="font-mono tabular-nums">{formatAboard(line.held)}</td>
          <td class="font-mono text-dim tabular-nums">{formatNeeded(line.floor)}</td>
          <td class="font-mono tabular-nums">{formatNeeded(line.target)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <ul class="mt-1.5 flex flex-col gap-0.5 text-xs leading-snug text-dim">
    <li>Whatever the crew leaves in the stock counts at the next stop.</li>
    <li>
      The burn window has <span class="font-mono text-ink tabular-nums"
        >{dayCount(briefing.daysLeft)}</span
      >
      left on arrival, and the belt is
      <span class="font-mono text-ink tabular-nums">{briefing.spread.toFixed(1)}×</span> as wide as on
      day 0.
    </li>
    {#if briefing.lateDays > 0}
      <li class="text-caution">
        ◆ The Meridian arrives {dayCount(briefing.lateDays)} late, by the long way round.
      </li>
    {/if}
    {#if owed.length > 0}
      <li class="text-caution">◆ The targets include {priceText(owed)} owed from before.</li>
    {/if}
    {#if briefing.panelsDown > 0}
      <li class="text-caution">
        ◆ Each tug flies with {briefing.panelsDown} of its 3 radiator panels dead, until the nickel-iron
        owed is paid.
      </li>
    {/if}
    {#if briefing.refineryLost > 0}
      <li class="text-caution">
        ◆ The refinery works at {rateLeft(briefing.refineryLost)} of its rate, until the platinum ore
        owed is paid.
      </li>
    {/if}
  </ul>
</section>
