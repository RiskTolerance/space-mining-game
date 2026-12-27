import type { ScreenOver } from "./state.svelte";

/** Between a screen and its label, and the least room a label has at the view's edge, px. */
const GAP = 10;
const ROOM = 34;

/** Where a label goes: `y` is the label's lower edge if it stands `over` that line, or else its upper edge. */
export interface LabelPlace {
  x: number;
  y: number;
  over: boolean;
}

/**
 * Where the label of the aimed `screen` goes in a view `height` CSS pixels
 * tall: beside the screen, never across its page. The label goes on the side
 * of the glass, or on the other side where the view ends first. Null when the
 * page fills the view from top to bottom.
 */
export function labelBeside({ rect, overhead }: ScreenOver, height: number): LabelPlace | null {
  const x = rect.x + rect.width / 2;
  const over = { x, y: rect.y - GAP, over: true };
  const under = { x, y: rect.y + rect.height + GAP, over: false };
  const fits = ({ y, over }: LabelPlace) => (over ? y >= ROOM : y <= height - ROOM);
  return (overhead ? [under, over] : [over, under]).find(fits) ?? null;
}
