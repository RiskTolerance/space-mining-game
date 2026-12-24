<script lang="ts">
  import { dayCount } from "../game/board";
  import { formatIce } from "../game/harvest";
  import { formatDistance, RESOURCE_INFO } from "../game/resources";
  import type { HarvestView, WaitPreview } from "./state.svelte";

  interface Props {
    harvest: HarvestView;
    /** The wait on the dial; null if the crew can't wait. */
    preview: WaitPreview | null;
  }

  let { harvest, preview }: Props = $props();

  /** Whether `days` from now falls inside the wait on the dial. */
  const within = (days: number | null) =>
    preview !== null && days !== null && days <= preview.days + 1e-6;
  const gives = $derived(preview?.faces.reduce((sum, t) => sum + t, 0) ?? 0);
</script>

<!-- What the crew cracked for the drones: what each face gives over the wait, and when it runs dry. -->
<section
  class="border-t border-line pt-2.5"
  aria-label="Cracked ice faces"
  style:--res={RESOURCE_INFO.ice.color}
>
  {#if harvest.faces.length === 0}
    <p class="text-xs text-dim">
      <span class="text-(--res)">Ice faces</span> · none cracked. The drones bring water only from ice
      faces a tug has crazed.
    </p>
  {:else}
    <div class="max-h-36 overflow-y-auto">
      <table class="w-full text-right text-xs">
        <thead class="label text-dim">
          <tr class="[&>th]:pb-1 [&>th]:font-normal">
            <th class="w-[24%] text-left" scope="col">Ice faces</th>
            <th class="w-[13%]" scope="col">Loose</th>
            <th class="w-[13%]" scope="col">Away</th>
            <th class="w-[14%] pr-5" scope="col">Ice left</th>
            {#if preview}
              <th class="border-l border-line text-accent" scope="col">
                Gives in {dayCount(preview.days)}
              </th>
            {/if}
            <th class="pl-5 text-left" scope="col">Runs dry</th>
          </tr>
        </thead>
        <tbody>
          {#each harvest.faces as face, i (face.number)}
            <tr class={["font-mono tabular-nums", face.left < 0.5 && "text-faint"]}>
              <th class="text-left font-normal text-(--res)" scope="row">F{face.number}</th>
              <td>{Math.round(face.loose * 100)}%</td>
              <td>{formatDistance(face.distance)}</td>
              <td class="pr-5">{formatIce(face.left)}</td>
              {#if preview}
                <td class="border-l border-line">{formatIce(preview.faces[i] ?? 0)}</td>
              {/if}
              <td class={["pl-5 text-left", within(face.dry) && face.dry !== 0 && "text-caution"]}>
                {#if face.dry === null}
                  not before the close
                {:else if face.dry === 0}
                  worked out
                {:else}
                  in {dayCount(face.dry)}
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="mt-1 text-xs text-dim">
      {#if preview}
        The drones bring <span class="font-mono text-ink tabular-nums">{formatIce(gives)}</span> of
        ice in {dayCount(preview.days)}.
      {/if}
      {#if within(harvest.dry)}
        <span class="text-caution">
          ◆ {harvest.dry === 0
            ? "No loose ice is left"
            : `The last loose ice is gone in ${dayCount(harvest.dry!)}`}
        </span>: after that a wait only raises the target.
      {/if}
    </p>
  {/if}
</section>
