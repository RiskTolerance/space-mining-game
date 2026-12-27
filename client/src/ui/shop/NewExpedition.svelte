<script lang="ts">
  import { ballot, whenItPasses, wouldDecide } from "../../game/board";
  import AskButton from "../AskButton.svelte";
  import Ballot from "../Ballot.svelte";
  import type { MissionState, Ui } from "../state.svelte";

  interface Props {
    ui: Ui;
    votes: MissionState["votes"];
  }

  /** The vote for a new expedition, and what the crew would lose with this one. */
  let { ui, votes }: Props = $props();

  const me = $derived(ui.hud.playerId);
  const players = $derived(ui.hud.players);
  const mine = $derived(me !== null && votes.newExpedition.includes(me));
  const decides = $derived(!mine && wouldDecide(votes.newExpedition, players, me));
  const passes = $derived(whenItPasses(votes.newExpedition, players, me, ui.hud.rules));
</script>

<section class="flex flex-col gap-2 border border-warning p-3" aria-label="New expedition">
  <h3 class="-mx-1 bg-warning px-2 py-0.5 text-xs font-semibold text-white">
    Warning · A new expedition erases this one
  </h3>
  <p class="leading-snug">
    The crew would lose every upgrade, all research and the whole stock, and start again at the
    first stop. Nobody can bring this expedition back.
  </p>
  <p class="text-xs leading-snug text-dim">
    The new expedition starts once everyone connected has voted for it, or without an idle player
    after a count.
  </p>
  <Ballot label="Votes for a new expedition" players={ballot(votes.newExpedition, players, me)} />
  <AskButton
    label={mine ? "Take back your vote for a new expedition" : "Vote for a new expedition"}
    confirm={decides ? `Press again: this expedition ends ${passes}` : undefined}
    onpress={() => ui.act({ kind: "voteNewExpedition", yes: !mine })}
  />
</section>
