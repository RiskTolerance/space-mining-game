<script lang="ts">
  import { ballot, wouldDecide } from "../../game/board";
  import AskButton from "../AskButton.svelte";
  import Ballot from "../Ballot.svelte";
  import type { CampaignState, MissionState, Ui } from "../state.svelte";

  interface Props {
    ui: Ui;
    campaign: CampaignState;
    votes: MissionState["votes"];
    /** A tug still waits for a repair, so a vote to start asks once more. */
    held?: boolean;
  }

  /** The votes the crew takes in the shop: to start the next stop, or a new expedition. */
  let { ui, campaign, votes, held = false }: Props = $props();

  const me = $derived(ui.hud.playerId);
  const players = $derived(ui.hud.players);
  const iStart = $derived(me !== null && votes.start.includes(me));
  const iRenew = $derived(me !== null && votes.newExpedition.includes(me));
  const startDecides = $derived(!iStart && wouldDecide(votes.start, players, me));
  const renewDecides = $derived(!iRenew && wouldDecide(votes.newExpedition, players, me));

  const startConfirm = $derived.by(() => {
    if (iStart) return undefined;
    if (held) return `Press again: start stop ${campaign.stop} with repairs on hold`;
    return startDecides ? `Press again: stop ${campaign.stop} starts now` : undefined;
  });

  /** The player asked to see the vote for a new expedition. */
  let asked = $state(false);
  /** That vote also shows as soon as anyone casts one. */
  const renewing = $derived(asked || votes.newExpedition.length > 0);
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
      The stop starts once everyone connected has voted for it. Idle players are skipped.
    </p>
    <div class="mt-2">
      <Ballot label="Votes to start the stop" players={ballot(votes.start, players, me)} />
    </div>
    <div class="mt-2">
      <AskButton
        bind:this={start}
        key="G"
        label={iStart ? "Take back your vote to start" : `Vote to start stop ${campaign.stop}`}
        confirm={startConfirm}
        onpress={() => ui.act({ kind: "voteStart", yes: !iStart })}
      />
    </div>
  </section>
{/if}

{#if renewing}
  <section class="border border-warning p-3" aria-label="New expedition">
    <h3 class="-mx-1 bg-warning px-2 py-0.5 text-xs font-semibold text-white">
      Warning · A new expedition erases this one
    </h3>
    <p class="mt-1.5 text-xs leading-snug">
      The crew would lose every upgrade, all research and the whole stock, and start again at the
      first stop. Nobody can bring this expedition back.
    </p>
    <div class="mt-2">
      <Ballot
        label="Votes for a new expedition"
        players={ballot(votes.newExpedition, players, me)}
      />
    </div>
    <div class="mt-2 flex flex-col gap-1.5">
      <AskButton
        label={iRenew ? "Take back your vote for a new expedition" : "Vote for a new expedition"}
        confirm={renewDecides ? "Press again: this expedition ends now" : undefined}
        onpress={() => ui.act({ kind: "voteNewExpedition", yes: !iRenew })}
      />
      {#if votes.newExpedition.length === 0}
        <button
          type="button"
          class="cursor-pointer text-left text-xs text-dim hover:text-ink"
          onclick={() => (asked = false)}
        >
          Keep this expedition
        </button>
      {/if}
    </div>
  </section>
{:else}
  <button
    type="button"
    class="cursor-pointer self-start text-xs text-faint hover:text-ink"
    onclick={() => (asked = true)}
  >
    Start a new expedition…
  </button>
{/if}
