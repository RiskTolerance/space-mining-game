<script lang="ts">
  import { STANDING_TEXT } from "../game/board";
  import type { Standing } from "./state.svelte";

  /** How a line stands, in words; caution always carries its ◆. */
  let { standing }: { standing: Standing } = $props();
</script>

<span
  class={[
    "whitespace-nowrap",
    standing === "metTarget" && "text-nominal",
    standing === "betweenFloorAndTarget" && "text-ink",
    standing === "belowFloor" && "text-caution",
  ]}
>
  {standing === "belowFloor" ? "◆ " : ""}{STANDING_TEXT[standing]}
</span>
