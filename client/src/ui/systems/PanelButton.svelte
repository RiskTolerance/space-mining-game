<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** The key that does the same, as printed on the keyboard. */
    key?: string;
    /** For a switch: whether it stands as it normally does. An odd one gets a heavier edge. */
    normal?: boolean;
    disabled?: boolean;
    class?: string;
    onclick: () => void;
    children: Snippet;
  }

  let {
    key,
    normal = true,
    disabled = false,
    class: className,
    onclick,
    children,
  }: Props = $props();
</script>

<button
  type="button"
  {disabled}
  {onclick}
  class={[
    "flex min-h-8 items-center gap-2 border px-2.5 py-1 text-left text-[13px] focus-visible:outline-2 focus-visible:outline-accent",
    normal ? "border-line-strong/60 bg-surface" : "border-ink bg-ink/10",
    disabled ? "text-dim" : "cursor-pointer text-ink hover:border-accent",
    className,
  ]}
>
  {#if key}
    <kbd class="border border-faint px-1 font-mono text-[10px] text-dim">{key}</kbd>
  {/if}
  {@render children()}
</button>
