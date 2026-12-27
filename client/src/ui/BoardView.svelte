<script lang="ts">
  import {
    ballot,
    consequences,
    dayCount,
    formatAboard,
    formatDays,
    formatNeeded,
    holdText,
    LINE_INFO,
    nearestWait,
    presetWaits,
    standing,
    whenItPasses,
    wouldDecide,
  } from "../game/board";
  import { controls } from "../game/crew";
  import { keyLabel, KEYS } from "../input/key-map";
  import CrewNews from "./CrewNews.svelte";
  import FaceTable from "./FaceTable.svelte";
  import { researchList } from "../game/shop";
  import Key from "./Key.svelte";
  import StandingText from "./StandingText.svelte";
  import type { BoardState, Ui } from "./state.svelte";
  import VoteCard from "./VoteCard.svelte";

  interface Props {
    ui: Ui;
    board: BoardState;
    /** The board has the keyboard: its keys vote, turn the dial, launch and close it. */
    front: boolean;
    onclose: () => void;
  }

  /**
   * The departure board: what the Meridian holds, what waiting would do, and
   * the votes. The view fills its container, so it can sit in a panel or on a
   * cab screen.
   */
  let { ui, board, front, onclose }: Props = $props();

  /** A vote that would settle things needs a second press within this long, ms. */
  const ARMED_FOR = 4000;

  const hud = $derived(ui.hud);
  const me = $derived(hud.playerId);
  const myShip = $derived(
    hud.ships.find((s) => s.id === hud.players.find((p) => p.id === me)?.ship) ?? null,
  );
  const pilot = $derived(me !== null && myShip !== null && controls(myShip, me, "pilot"));
  const waits = $derived(hud.outlook?.waits ?? []);
  const leave = $derived(hud.outlook?.leave ?? null);

  /** The days the player turned the dial to; null follows the wait on the table. */
  let chosen = $state<number | null>(null);
  const dial = $derived(nearestWait(waits, chosen ?? board.wait ?? undefined));
  const preview = $derived(board.waitHolds.length === 0 ? (waits[dial] ?? null) : null);
  const onTable = $derived(board.wait !== null && nearestWait(waits, board.wait) === dial);

  /** The lines that would still be below their floors when a wait to the close ends the stop. */
  const fatal = $derived(
    preview?.forcesBurn
      ? preview.lines
          .filter((l) => standing(l) === "belowFloor")
          .map((l) => LINE_INFO[l.line].name)
          .join(", ")
      : "",
  );

  /** How long the burn window is, days. */
  const length = $derived(board.day + board.daysLeft);
  const share = (days: number) => `${(Math.min(days / length, 1) * 100).toFixed(2)}%`;

  const words = (holds: BoardState["waitHolds"]) =>
    holds.map((h) => holdText(h, hud.ships, hud.players, me));
  /** Who has voted for the wait on the table. */
  const proposers = $derived(
    ballot(board.waitVotes, hud.players, me)
      .filter((p) => p.voted)
      .map((p) => p.name)
      .join(", "),
  );
  const iWait = $derived(me !== null && onTable && board.waitVotes.includes(me));
  const iLeave = $derived(me !== null && board.leaveVotes.includes(me));
  const waitDecides = $derived(
    !iWait && wouldDecide(onTable ? board.waitVotes : [], hud.players, me),
  );
  const leaveDecides = $derived(!iLeave && wouldDecide(board.leaveVotes, hud.players, me));

  const waitPasses = $derived(
    whenItPasses(onTable ? board.waitVotes : [], hud.players, me, hud.rules),
  );
  const leavePasses = $derived(whenItPasses(board.leaveVotes, hud.players, me, hud.rules));

  /** What the first press asked for, while the board waits for the second. */
  let asked = $state<string | null>(null);
  // Somebody who turns idle changes what a second press does, so the board asks again.
  const waitAsk = $derived(`wait ${preview?.days.toFixed(0)} ${waitPasses}`);
  const leaveAsk = $derived(`leave ${leavePasses}`);
  const waitArmed = $derived(waitDecides && asked === waitAsk);
  const leaveArmed = $derived(leaveDecides && asked === leaveAsk);
  let disarm: ReturnType<typeof setTimeout> | undefined;

  /** Notes a first press, and forgets it if no second one follows. */
  function arm(ask: string) {
    asked = ask;
    clearTimeout(disarm);
    disarm = setTimeout(() => (asked = null), ARMED_FOR);
  }

  const waitLabel = $derived.by(() => {
    if (!preview) return "";
    const days = dayCount(preview.days);
    if (iWait) return "Take back your vote to wait";
    if (waitArmed) return `Press again: ${days} pass ${waitPasses}`;
    if (onTable) return `Vote to wait ${days}`;
    return board.wait === null ? `Propose waiting ${days}` : `Propose ${days} instead`;
  });
  const leaveLabel = $derived(
    iLeave
      ? "Take back your vote to leave"
      : leaveArmed
        ? `Press again: the Meridian leaves ${leavePasses}`
        : "Vote to leave",
  );

  function voteWait() {
    if (!preview) return;
    if (iWait) {
      ui.act({ kind: "voteWait", yes: false, days: board.wait ?? 0 });
    } else if (waitDecides && !waitArmed) {
      arm(waitAsk);
      return;
    } else if (onTable && board.wait !== null) {
      ui.act({ kind: "voteWait", yes: true, days: board.wait });
    } else {
      chosen = preview.days;
      ui.act({ kind: "proposeWait", days: preview.days });
    }
    asked = null;
  }

  function voteLeave() {
    if (board.leaveHolds.length > 0 && !iLeave) return;
    if (leaveDecides && !leaveArmed) {
      arm(leaveAsk);
      return;
    }
    ui.act({ kind: "voteLeave", yes: !iLeave });
    asked = null;
  }

  function turn(by: number) {
    const to = waits[Math.min(Math.max(dial + by, 0), waits.length - 1)];
    if (to) chosen = to.days;
  }

  /** Turns the dial to the wait on the table. */
  function showTable() {
    chosen = board.wait;
  }

  /** The research queue and the spares are in the shop, which comes back here when it closes. */
  function openShop() {
    ui.act({ kind: "openPanel", panel: "shop" });
  }

  function onkeydown(e: KeyboardEvent) {
    if (!front || e.metaKey || e.ctrlKey || e.altKey) return;
    const step = e.shiftKey ? 5 : 1;
    if (e.code === "ArrowLeft") turn(-step);
    else if (e.code === "ArrowRight") turn(step);
    else if (e.repeat) return;
    else if (e.code === "KeyV") voteWait();
    else if (e.code === "KeyG") voteLeave();
    else if (e.code === "KeyT" && board.wait !== null) showTable();
    else if (e.code === KEYS.launch && pilot) ui.act({ kind: "launch" });
    else if (e.code === KEYS.shop) openShop();
    else if (e.code === KEYS.board) onclose();
    else return;
    e.preventDefault();
  }
</script>

<svelte:window {onkeydown} />

<div class="flex flex-col gap-3.5 text-[13px] text-ink">
  <header class="flex items-baseline justify-between gap-4">
    <h2 class="text-[15px] font-semibold tracking-[0.18em] uppercase">Departure board</h2>
    <div class="flex gap-5">
      {#if pilot}
        <button
          type="button"
          class="cursor-pointer label text-ink hover:text-accent"
          onclick={() => ui.act({ kind: "launch" })}
          ><Key label={keyLabel("launch")} /> launch</button
        >
      {/if}
      <button type="button" class="cursor-pointer label text-dim hover:text-ink" onclick={openShop}
        ><Key label={keyLabel("shop")} /> research · spare parts</button
      >
      <button type="button" class="cursor-pointer label text-dim hover:text-ink" onclick={onclose}>
        <Key label={keyLabel("board")} /> close
      </button>
    </div>
  </header>
  <CrewNews news={hud.news} />

  <section aria-label="Burn window">
    <div class="flex flex-wrap items-baseline justify-between gap-x-4">
      <span>
        Burn window · day <span class="font-mono tabular-nums">{formatDays(board.day)}</span> of
        <span class="font-mono tabular-nums">{formatDays(length)}</span>
      </span>
      <span class={board.daysLeft < 5 ? "text-caution" : "text-dim"}>
        {board.daysLeft < 5 ? "◆ Caution · " : ""}The Meridian burns in
        <span class="font-mono tabular-nums">{dayCount(board.daysLeft)}</span>, ready or not
      </span>
    </div>
    <div class="mt-1.5 flex h-2 bg-white/8" aria-hidden="true">
      <div class="bg-line-strong" style:width={share(board.day)}></div>
      {#if preview}
        <div class="bg-accent" style:width={share(preview.days)}></div>
      {/if}
    </div>
    <p class="mt-1.5 text-xs text-dim">
      The belt is <span class="font-mono text-ink tabular-nums">{board.spread.toFixed(1)}×</span>
      as wide as on day 0{#if preview}{" and would be "}<span
          class="font-mono text-accent tabular-nums">{preview.spread.toFixed(1)}×</span
        >{` after ${dayCount(preview.days)}`}{/if}: a wider belt means longer hauls.
    </p>
  </section>

  <table class="w-full text-right">
    <thead class="label text-dim">
      <tr class="[&>th]:pb-1 [&>th]:font-normal">
        <th class="text-left" scope="col">Tonnes</th>
        <th scope="col">Aboard</th>
        <th scope="col">Floor</th>
        <th scope="col">Target</th>
        <th class="pl-5 text-left" scope="col">Now</th>
        {#if preview}
          <th class="border-l border-line text-accent" scope="col">Aboard</th>
          <th class="text-accent" scope="col">Target</th>
          <th class="pl-5 text-left text-accent" scope="col">After {dayCount(preview.days)}</th>
        {/if}
      </tr>
    </thead>
    <tbody>
      {#each board.lines as line (line.line)}
        {@const info = LINE_INFO[line.line]}
        {@const later = preview?.lines.find((l) => l.line === line.line)}
        <tr class="border-t border-line [&>td]:py-1.5 [&>td]:align-top" style:--res={info.color}>
          <th class="w-[24%] py-1.5 text-left font-normal" scope="row">
            <span class="text-(--res)">{info.name}</span>
            <span class="relative mt-1 block h-1 bg-white/8" aria-hidden="true">
              <span
                class="block h-full bg-(--res)"
                style:width="{line.target > 0 ? Math.min(line.held / line.target, 1) * 100 : 100}%"
              ></span>
              {#if line.target > 0}
                <span
                  class="absolute -top-0.5 h-2 w-0.5 bg-ink"
                  style:left="{(line.floor / line.target) * 100}%"
                ></span>
              {/if}
            </span>
          </th>
          <td class="font-mono tabular-nums">{formatAboard(line.held)}</td>
          <td class="font-mono text-dim tabular-nums">{formatNeeded(line.floor)}</td>
          <td class="font-mono tabular-nums">{formatNeeded(line.target)}</td>
          <td class="pl-5 text-left text-xs"><StandingText standing={line.standing} /></td>
          {#if later}
            <td class="border-l border-line font-mono tabular-nums">{formatAboard(later.held)}</td>
            <td class="font-mono tabular-nums">{formatNeeded(later.target)}</td>
            <td class="pl-5 text-left text-xs"><StandingText standing={standing(later)} /></td>
          {/if}
        </tr>
      {/each}
    </tbody>
  </table>

  {#if hud.harvest && hud.harvest.limit !== "off"}
    <FaceTable harvest={hud.harvest} {preview} />
  {/if}

  {#if board.notes.length > 0}
    <dl class="flex flex-col gap-1 border-t border-line pt-2.5 text-xs">
      {#each board.notes as note (note.label)}
        <div class="flex gap-3">
          <dt class={["w-[24%] shrink-0", note.caution ? "text-caution" : "text-dim"]}>
            {note.caution ? "◆ " : ""}{note.label}
          </dt>
          <dd><span class="font-mono tabular-nums">{note.value}</span> · {note.detail}</dd>
        </div>
      {/each}
    </dl>
  {/if}

  {#if board.countHeld !== null}
    <p class="text-xs text-caution">
      ◆ A crew member dropped out. Votes count again in
      <span class="font-mono tabular-nums">{Math.ceil(board.countHeld)} s</span>.
    </p>
  {/if}

  {#if hud.missedVote}
    <p class="text-xs text-caution" role="status">
      ◆ Your vote to wait {dayCount(hud.missedVote.days)} didn't count: the wait on the table had changed
      to {dayCount(hud.missedVote.now)}.
    </p>
  {/if}

  <div class="flex gap-3 max-sm:flex-col">
    <VoteCard
      title="Wait"
      ballot={ballot(onTable ? board.waitVotes : [], hud.players, me)}
      holds={words(board.waitHolds)}
      mine={iWait}
      key="V"
      label={waitLabel}
      armed={waitArmed}
      onvote={voteWait}
    >
      {#if preview}
        <div class="flex items-center gap-2">
          <button
            type="button"
            class="cursor-pointer border border-line-strong px-2 hover:border-accent"
            aria-label="One day less"
            onclick={() => turn(-1)}>←</button
          >
          <output class="w-20 text-center font-mono text-lg text-accent tabular-nums"
            >{dayCount(preview.days)}</output
          >
          <button
            type="button"
            class="cursor-pointer border border-line-strong px-2 hover:border-accent"
            aria-label="One day more"
            onclick={() => turn(1)}>→</button
          >
          <div class="ml-1 flex flex-wrap gap-1 font-mono text-xs">
            {#each presetWaits(waits) as w (w.forcesBurn ? "close" : w.days)}
              <button
                type="button"
                class={[
                  "cursor-pointer border px-1.5 py-0.5 hover:border-accent",
                  w === preview ? "border-accent text-accent" : "border-line text-dim",
                ]}
                aria-label={w.forcesBurn ? "Wait to the close" : `Wait ${dayCount(w.days)}`}
                onclick={() => (chosen = w.days)}>{w.forcesBurn ? "close" : w.days}</button
              >
            {/each}
          </div>
        </div>
        {#if board.wait !== null && !onTable}
          <button
            type="button"
            class="mt-2 cursor-pointer text-xs text-accent hover:underline"
            onclick={showTable}
          >
            <Key label="T" />
            {proposers} proposed {dayCount(board.wait)} · show that wait
          </button>
        {/if}
        <p class="mt-2 text-xs leading-relaxed text-dim">
          {#if fatal}
            <span class="bg-warning px-1.5 py-0.5 text-white">Warning · the expedition ends</span>
            The window closes, and the Meridian burns below her floor: {fatal}.
          {:else if preview.forcesBurn}
            <span class="text-caution">◆ Caution · the window closes.</span> The Meridian leaves with
            whatever is aboard after the wait.
          {:else}
            <span class="font-mono tabular-nums">{dayCount(preview.daysLeft)}</span> of the window would
            be left.
          {/if}
        </p>
        {#if preview.researched.length > 0}
          <p class="mt-1 text-xs text-nominal">
            The lab would finish {researchList(preview.researched, hud.catalogue)} during the wait.
          </p>
        {/if}
      {:else if board.waitHolds.length === 0}
        <p class="text-xs text-dim">Working out what a wait would bring…</p>
      {/if}
    </VoteCard>

    <VoteCard
      title="Leave now"
      ballot={ballot(board.leaveVotes, hud.players, me)}
      holds={words(board.leaveHolds)}
      mine={iLeave}
      key="G"
      label={leaveLabel}
      armed={leaveArmed}
      onvote={voteLeave}
    >
      {#if board.leaveHolds.length > 0}
        <p class="text-xs leading-relaxed text-dim">
          The Meridian can leave once every line is at its floor and every crewed tug is docked.
        </p>
      {:else if leave}
        <ul class="text-xs leading-relaxed">
          {#each consequences(leave) as c (c.text)}
            <li class={c.cost ? "text-caution" : "text-dim"}>{c.cost ? "◆ " : ""}{c.text}</li>
          {:else}
            <li class="text-nominal">Every target is met. The Meridian owes nothing.</li>
          {/each}
          {#if leave.researched.length > 0}
            <li class="text-dim">
              The lab finishes {researchList(leave.researched, hud.catalogue)} on the way to the next
              stop.
            </li>
          {/if}
        </ul>
      {/if}
    </VoteCard>
  </div>

  <p class="text-xs leading-relaxed text-faint">
    Floor: the least the Meridian can leave with. Target: enough to arrive on time and owe nothing.
    <br />Everyone connected has to vote the same way. A vote can pass without an idle player, after
    a count.
    <Key label="←" /><Key label="→" /> turn the days, with <Key label="Shift" /> five at a time.
  </p>
</div>
