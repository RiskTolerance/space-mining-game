<script lang="ts">
  import { RESOURCE_INFO } from "../game/resources";
  import { FACE, PROSPECT, URGENT, WAYPOINT } from "./marks";
  import type { MarkerView } from "./state.svelte";

  let { markers }: { markers: MarkerView } = $props();

  const BRACKET_COLOR = {
    far: "var(--color-dim)",
    ready: "var(--color-nominal)",
    scanned: "var(--color-nominal)",
    cutting: "var(--color-accent)",
  } as const;
  const BLOCK_COLOR = {
    free: "var(--color-ink)",
    despin: "var(--color-accent)",
    ready: "var(--color-nominal)",
  } as const;

  /** The four corners of a box `size` wide round the origin, with arms `arm` long. */
  function corners(size: number, arm: number): string {
    const r = size / 2;
    return [
      [-1, -1],
      [1, -1],
      [1, 1],
      [-1, 1],
    ]
      .map(([x, y]) => `M${x! * (r - arm)} ${y! * r}H${x! * r}V${y! * (r - arm)}`)
      .join("");
  }
</script>

<!-- A mark over the world: every stroke has a dark edge, so it reads over sunlit rock and bright rings. -->
{#snippet mark(at: { x: number; y: number }, d: string, color: string, width = 2, dash = "")}
  <svg
    class="absolute top-0 left-0 overflow-visible fill-none will-change-transform"
    width="1"
    height="1"
    style:transform="translate({at.x}px, {at.y}px)"
  >
    <path {d} stroke="var(--color-ground)" stroke-opacity="0.75" stroke-width={width + 3} />
    <path {d} stroke={color} stroke-width={width} stroke-dasharray={dash} />
  </svg>
{/snippet}

<!-- Words that start `gap` pixels under the middle of a mark. -->
{#snippet words(
  at: { x: number; y: number },
  gap: number,
  label: string,
  color: string,
  hint = "",
  hintColor = "var(--color-ink)",
)}
  <div
    class="absolute top-0 left-0 will-change-transform"
    style:transform="translate({at.x}px, {at.y + gap}px)"
  >
    <div
      class="-translate-x-1/2 text-center font-readout text-xs whitespace-nowrap text-shadow-mark"
    >
      <div style:color>{label}</div>
      {#if hint}<div style:color={hintColor}>{hint}</div>{/if}
    </div>
  </div>
{/snippet}

{#if markers.bracket}
  {@const b = markers.bracket}
  {@render mark(b, corners(b.size, 12), BRACKET_COLOR[b.state])}
  {@render words(b, b.words, b.label, b.color, b.hint, BRACKET_COLOR[b.state])}
{/if}

{#if markers.block}
  {@const b = markers.block}
  <!-- A freed block: tighter corners than a rock's. -->
  {@render mark(b, corners(b.size, 8), BLOCK_COLOR[b.state], 1.5)}
  {@render words({ x: b.x, y: b.top }, 0, b.label, b.color)}
{/if}

{#if markers.capture}
  {@const c = markers.capture}
  {@const color = c.ready ? "var(--color-nominal)" : "var(--color-ink)"}
  <!-- The deck's catch point: bring the block here. -->
  {@render mark(c, "M-8 -8H8V8H-8ZM-4 0H4", color, 1.5, "4 3")}
  {@render words(c, 12, "DECK", color)}
{/if}

{#if markers.spot}
  {@const color = markers.spot.live ? "var(--color-accent)" : "var(--color-dim)"}
  <!-- The aiming dot: the laser is invisible, so this is where it lands. -->
  {@render mark(markers.spot, "M-6 0A6 6 0 1 0 6 0A6 6 0 1 0 -6 0", color)}
{/if}

{#if markers.despinAim}
  <!-- Where despin pulses should land: put the sight here. -->
  {@render mark(
    markers.despinAim,
    "M-9 0A9 9 0 1 0 9 0A9 9 0 1 0 -9 0M0 -15V-7M0 7V15M-15 0H-7M7 0H15",
    "var(--color-accent)",
  )}
{/if}

{#if markers.waypoint}
  {@const w = markers.waypoint}
  <!-- The Meridian's bay: larger once the crew should head there. -->
  {@const r = w.urgent ? URGENT : WAYPOINT}
  {@render mark(w, `M0 ${-r}L${r} 0L0 ${r}L${-r} 0Z`, "var(--color-nominal)", w.urgent ? 3 : 2)}
  {@render words(w, w.words, w.label, "var(--color-nominal)")}
{/if}

{#if markers.prospect}
  {@const p = markers.prospect}
  <!-- The nearest rock worth cutting: a small rock's corners round a dot. -->
  {@render mark(p, `${corners(2 * PROSPECT, 5)}M-1 0H1`, p.color)}
  {@render words(p, p.words, p.label, p.color)}
{/if}

{#each markers.faces as face (face.number)}
  {@const color = RESOURCE_INFO.ice.color}
  <!-- A cracked ice face, as a square of the crazing grid; faint while its rock is in the way. -->
  <div class={[face.hidden && "opacity-45"]}>
    {@render mark(
      face,
      `M${-FACE} ${-FACE}H${FACE}V${FACE}H${-FACE}ZM${-FACE} 0H${FACE}M0 ${-FACE}V${FACE}`,
      color,
      1.5,
    )}
    {@render words(face, face.words, face.label, color, face.detail)}
  </div>
{/each}

{#each markers.tags as tag (tag.tug)}
  {@render words(tag, 0, tag.label, "var(--color-crew)")}
{/each}
