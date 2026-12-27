<script lang="ts">
  import { ballot, whenItPasses, wouldDecide } from "../../game/board";
  import AskButton from "../AskButton.svelte";
  import Ballot from "../Ballot.svelte";
  import type { CampaignState, MissionState, Ui } from "../state.svelte";

  interface Props {
    ui: Ui;
    campaign: CampaignState;
    votes: MissionState["votes"];
    /** A tug still waits for a repair, so a vote to start asks once more. */
    held?: boolean;
    /** Shows the vote for a new expedition. */
    onrenew: () => void;
  }

  /** The vote to start the next stop, and the way to the vote for a new expedition. */
  let { ui, campaign, votes, held = false, onrenew }: Props = $props();

  const me = $derived(ui.hud.playerId);
  const players = $derived(ui.hud.players);
  const mine = $derived(me !== null && votes.start.includes(me));
  const decides = $derived(!mine && wouldDecide(votes.start, players, me));

  const passes = $derived(whenItPasses(votes.start, players, me, ui.hud.rules));

  const confirm = $derived.by(() => {
    if (mine) return undefined;
    if (held) return `Press again: start stop ${campaign.stop} with repairs on hold`;
    return decides ? `Press again: stop ${campaign.stop} starts ${passes}` : undefined;
  });
  const called = $derived(votes.newExpedition.length);
  let start = $state<AskButton>();

  export function press() {
    start?.press();
  }
</script>

{#if votes.countHeld !== null}
  <p class="text-xs text-caution">
    ◆ A crew member dropped out. Votes count again in
    <span class="font-mono tabular-nums">{Math.ceil(votes.countHeld)} s</span>.
  </p>
{/if}

{#if campaign.briefing}
  <section class="border border-line p-3" aria-label="Start the next stop">
    <h3 class="label text-dim">Start stop {campaign.stop}</h3>
    <p class="mt-1 text-xs leading-snug text-dim">
      The stop starts once everyone connected has voted for it, or without an idle player after a
      count.
    </p>
    <div class="mt-2">
      <Ballot label="Votes to start the stop" players={ballot(votes.start, players, me)} />
    </div>
    <div class="mt-2">
      <AskButton
        bind:this={start}
        key="G"
        label={mine ? "Take back your vote to start" : `Vote to start stop ${campaign.stop}`}
        {confirm}
        onpress={() => ui.act({ kind: "voteStart", yes: !mine })}
      />
    </div>
  </section>
{/if}

<button
  type="button"
  class={[
    "cursor-pointer self-start text-left text-xs hover:text-ink",
    called > 0 ? "text-caution" : "text-faint",
  ]}
  onclick={onrenew}
>
  {#if called > 0}
    ◆ {called === 1 ? "One player has" : `${called} players have`} voted for a new expedition. Show the
    vote…
  {:else}
    Start a new expedition…
  {/if}
</button>
