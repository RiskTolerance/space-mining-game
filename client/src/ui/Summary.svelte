<script lang="ts">
  import {
    consequences,
    dayCount,
    formatAboard,
    formatDays,
    formatNeeded,
    LINE_INFO,
  } from "../game/board";
  import { crewed, crewLabel, holder, SEATS, tugName } from "../game/crew";
  import { formatClock, formatTonnes, totalTonnes, tugColor } from "../game/resources";
  import { researchList } from "../game/shop";
  import StandingText from "./StandingText.svelte";
  import type {
    Catalogue,
    DepartureState,
    MissionState,
    PlayerId,
    PlayerState,
    ShipState,
  } from "./state.svelte";

  interface Props {
    mission: MissionState;
    departure: DepartureState;
    catalogue: Catalogue | null;
    ships: readonly ShipState[];
    players: readonly PlayerState[];
    playerId: PlayerId | null;
  }

  let { mission, departure, catalogue, ships, players, playerId }: Props = $props();

  /** Each tug that hauled anything or has crew, best haul first. */
  const tugs = $derived(
    ships
      .filter((s) => crewed(s) || totalTonnes(s.delivered) > 0)
      .sort((a, b) => totalTonnes(b.delivered) - totalTonnes(a.delivered))
      .map((s) => {
        const crew = SEATS.flatMap((seat) => {
          const who = holder(s, seat);
          return who === null ? [] : [crewLabel(who, players, playerId)];
        });
        return {
          id: s.id,
          name: crew.length > 0 ? `${tugName(s.tug)} · ${crew.join(", ")}` : tugName(s.tug),
          color: tugColor(s.tug),
          total: totalTonnes(s.delivered),
        };
      }),
  );

  const why = $derived(
    departure.reason === "voted" ? "The crew voted to leave" : "The burn window closed",
  );
  const waited = $derived(
    departure.waited > 0 ? `after waiting ${dayCount(departure.waited)}` : "without waiting",
  );
</script>

<section
  class="absolute top-1/2 left-1/2 w-[min(600px,calc(100vw-32px))] -translate-1/2 bg-line-strong p-px cut-corners text-shadow-none"
  aria-labelledby="summary-title"
>
  <div class="max-h-[calc(100vh-32px)] overflow-y-auto bg-ground px-6.5 py-5 cut-corners">
    {#if departure.ended}
      <h2
        id="summary-title"
        class="-mx-1 bg-warning px-3 py-1.5 text-xl font-semibold tracking-[0.06em] text-white"
      >
        The expedition is over
      </h2>
      <p class="mt-2 text-xs leading-relaxed">
        The Meridian burned with a line below its floor and can't make the next stop.
      </p>
    {:else}
      <h2 id="summary-title" class="text-xl font-semibold tracking-[0.06em]">
        The Meridian is under way
      </h2>
    {/if}
    <p class="mt-1.5 text-xs text-dim">
      {why} on window day <span class="font-mono tabular-nums">{formatDays(departure.day)}</span>,
      {waited}. The stop took
      <span class="font-mono tabular-nums">{formatClock(mission.elapsed)}</span> of play.
    </p>

    <table class="mt-3.5 w-full text-right">
      <thead class="label text-dim">
        <tr class="[&>th]:pb-1 [&>th]:font-normal">
          <th class="text-left" scope="col">Tonnes</th>
          <th scope="col">Aboard</th>
          <th scope="col">Floor</th>
          <th scope="col">Target</th>
          <th class="pl-5 text-left" scope="col">At the burn</th>
        </tr>
      </thead>
      <tbody>
        {#each departure.lines as line (line.line)}
          <tr class="border-t border-line [&>td]:py-1" style:--res={LINE_INFO[line.line].color}>
            <th class="py-1 text-left font-normal text-(--res)" scope="row">
              {LINE_INFO[line.line].name}
            </th>
            <td class="font-mono tabular-nums">{formatAboard(line.held)}</td>
            <td class="font-mono text-dim tabular-nums">{formatNeeded(line.floor)}</td>
            <td class="font-mono tabular-nums">{formatNeeded(line.target)}</td>
            <td class="pl-5 text-left text-xs"><StandingText standing={line.standing} /></td>
          </tr>
        {/each}
      </tbody>
    </table>

    {#if !departure.ended}
      <h3 class="mt-3.5 label text-dim">What the next stop starts with</h3>
      <ul class="mt-1 text-xs leading-relaxed">
        {#each consequences(departure) as c (c.text)}
          <li class={c.cost ? "text-caution" : "text-ink"}>{c.cost ? "◆ " : ""}{c.text}</li>
        {:else}
          <li class="text-nominal">Every target was met. The Meridian owes nothing.</li>
        {/each}
        {#if departure.researched.length > 0}
          <li class="text-nominal">
            The lab finishes {researchList(departure.researched, catalogue)} on the way.
          </li>
        {/if}
      </ul>
    {/if}

    <h3 class="mt-3.5 label text-dim">Hauled by</h3>
    <ul class="mt-1 text-xs">
      {#each tugs as tug (tug.id)}
        <li class="flex items-center gap-2 py-0.5" style:--crew={tug.color}>
          <span class="size-2.5 bg-(--crew)" aria-hidden="true"></span>
          <span class="flex-1">{tug.name}</span>
          <span class="font-mono tabular-nums">{formatTonnes(tug.total)} t</span>
        </li>
      {/each}
    </ul>

    <p class="mt-3.5 border-t border-line pt-3 text-xs text-dim">
      {departure.ended ? "A new expedition starts in" : "The shop opens in"}
      <span class="font-mono text-ink tabular-nums">{formatClock(mission.timer ?? 0)}</span>
    </p>
  </div>
</section>
