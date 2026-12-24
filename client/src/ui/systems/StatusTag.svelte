<script lang="ts">
  import type { SystemStatus } from "../state.svelte";
  import { STATUS_WORDS } from "./words";

  let { status }: { status: SystemStatus } = $props();

  /** A shape as well as a colour, so the status reads without either alone. */
  const MARKS: Record<SystemStatus, string> = {
    nominal: "",
    advisory: "○",
    caution: "◆",
    warning: "▲",
    failed: "✕",
  };
</script>

<span
  class={[
    "inline-flex items-center gap-1 label whitespace-nowrap",
    {
      "text-dim": status === "nominal",
      "text-ink": status === "advisory",
      "text-caution": status === "caution",
      "bg-warning px-1.5 py-px font-semibold text-white text-shadow-none":
        status === "warning" || status === "failed",
    },
  ]}
>
  {#if MARKS[status]}<span aria-hidden="true">{MARKS[status]}</span>{/if}{STATUS_WORDS[status]}
</span>
