<script lang="ts">
  import type { Snippet } from "svelte";

  import type { ballot as ballotOf } from "../game/board";
  import Ballot from "./Ballot.svelte";

  interface Props {
    title: string;
    /** Each connected player, whether they voted for this, and whether they are idle. */
    ballot: ReturnType<typeof ballotOf>;
    /** Why nobody can vote for this now; empty when the vote is open. */
    holds: readonly string[];
    /** The player has voted for this, which they can take back whatever holds it. */
    mine: boolean;
    /** The key that votes. */
    key: string;
    /** What the vote button does now; empty hides it. */
    label: string;
    /** The button waits for a second press, because this vote settles it. */
    armed: boolean;
    onvote: () => void;
    children: Snippet;
  }

  let { title, ballot, holds, mine, key, label, armed, onvote, children }: Props = $props();
</script>

<section class="flex min-w-0 flex-1 flex-col border border-line p-3" aria-label={title}>
  <h3 class="label text-dim">{title}</h3>
  <div class="mt-2 flex-1">
    {@render children()}
  </div>

  <div class="mt-3"><Ballot label="Votes: {title}" players={ballot} /></div>

  {#if holds.length > 0}
    <ul class="mt-2.5 border-t border-line pt-2 text-xs leading-relaxed text-caution">
      {#each holds as hold (hold)}
        <li>◆ {hold}</li>
      {/each}
    </ul>
  {/if}
  {#if label && (holds.length === 0 || mine)}
    <button
      type="button"
      class={[
        "mt-2.5 w-full cursor-pointer border px-3 py-1.5 text-left text-sm",
        armed
          ? "border-accent bg-accent text-ground"
          : "border-line-strong text-ink hover:border-accent hover:bg-accent/10",
      ]}
      onclick={onvote}
    >
      <kbd
        class={[
          "mr-1.5 border px-1 font-mono text-[10px]",
          armed ? "border-ground" : "border-faint text-dim",
        ]}>{key}</kbd
      >
      {label}
    </button>
  {/if}
</section>
