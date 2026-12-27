<script lang="ts">
  import type { SystemsState } from "../state.svelte";
  import StatusTag from "./StatusTag.svelte";
  import { hintText, SYSTEM_NAMES, SYSTEMS, systemWarnings } from "./words";

  let { tug }: { tug: SystemsState } = $props();

  /** The warnings the HUD spells out; the panel has them all. */
  const SPELLED_OUT = 2;

  const warnings = $derived(systemWarnings(tug));
  const worst = $derived(warnings[0]);
  const more = $derived(warnings.length - SPELLED_OUT);
</script>

<section
  class="absolute top-4 left-1/2 w-[min(420px,calc(100vw-640px))] min-w-80 -translate-x-1/2 max-sm:top-1/4"
  aria-label="Tug systems"
>
  <ul class="grid grid-cols-5 gap-1">
    {#each SYSTEMS as system, i (system)}
      {@const status = tug.lights[i]!}
      <li
        class={[
          "border-t-2 pt-1 text-center label",
          {
            "border-line text-dim": status === "nominal",
            "border-ink text-ink": status === "advisory",
            "border-caution text-caution": status === "caution",
            "border-warning bg-warning font-semibold text-white":
              status === "warning" || status === "failed",
          },
        ]}
      >
        {SYSTEM_NAMES[system]}{#if status !== "nominal"}<span class="sr-only">: {status}</span>{/if}
      </li>
    {/each}
  </ul>
  {#if worst}
    <div class="mt-2 border border-line bg-panel px-3 py-2 backdrop-blur-md" role="status">
      {#each warnings.slice(0, SPELLED_OUT) as { system, severity, text } (`${system} ${text}`)}
        <p class="flex items-baseline gap-2.5 py-0.5">
          <StatusTag status={severity} />
          <span class="text-ink">{text}</span>
        </p>
      {/each}
      {#if tug.hint}
        <p class="py-0.5 text-xs text-ink">
          The computer suggests a look at {hintText(tug.hint)}.
        </p>
      {/if}
      <p class="mt-0.5 text-xs text-dim">
        <kbd class="mr-0.5 border border-faint px-1 font-mono text-[10px]">M</kbd> systems, then
        <kbd class="mr-0.5 border border-faint px-1 font-mono text-[10px]"
          >{SYSTEMS.indexOf(worst.system) + 1}</kbd
        >
        {SYSTEM_NAMES[worst.system]}{#if more > 0}<span> · {more} more</span>{/if}
      </p>
    </div>
  {/if}
</section>
