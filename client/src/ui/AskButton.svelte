<script lang="ts">
  import { onDestroy } from "svelte";

  interface Props {
    /** What a press does. */
    label: string;
    /** What the second press does; without it, the first press acts at once. */
    confirm?: string;
    /** The key that presses the button. */
    key?: string;
    onpress: () => void;
  }

  /** A button that can ask for a second press, for things that can't be taken back. */
  let { label, confirm, key, onpress }: Props = $props();

  /** The second press has to follow within this long, ms. */
  const ARMED_FOR = 4000;

  /** The question the first press asked. A different one starts over. */
  let asked = $state<string | null>(null);
  const armed = $derived(confirm !== undefined && asked === confirm);
  let disarm: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(disarm));

  export function press() {
    clearTimeout(disarm);
    if (confirm !== undefined && !armed) {
      asked = confirm;
      disarm = setTimeout(() => (asked = null), ARMED_FOR);
      return;
    }
    asked = null;
    onpress();
  }
</script>

<button
  type="button"
  class={[
    "w-full cursor-pointer border px-3 py-1.5 text-left text-sm",
    armed
      ? "border-accent bg-accent text-ground"
      : "border-line-strong text-ink hover:border-accent hover:bg-accent/10",
  ]}
  onclick={press}
>
  {#if key}
    <kbd
      class={[
        "mr-1.5 border px-1 font-mono text-[10px]",
        armed ? "border-ground" : "border-faint text-dim",
      ]}>{key}</kbd
    >
  {/if}
  {armed ? confirm : label}
</button>
