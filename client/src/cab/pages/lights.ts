import type { CabData } from "../cab-data";
import { type Drawing, INK, LEAST, WEIGHT } from "../ink";
import { SYSTEMS } from "../../ui/systems/words";

const LETTERS = { warning: "#ffffff", caution: INK.ground, note: INK.ink, dark: INK.faint };

/** Bare strip round the lamps: the bezel hides about 2 mm of one edge from the seat. */
const MARGIN = 6;

/** The strip of lamps over the Camera screen: the five systems, and MASTER for any warning. */
export function drawLights(d: Drawing, { lamps }: CabData): void {
  const names = [...SYSTEMS, "master"] as const;
  const pitch = d.width / names.length;
  names.forEach((name, i) => {
    const level = lamps[name];
    const [x, y] = [i * pitch + MARGIN, MARGIN];
    const [w, h] = [pitch - 2 * MARGIN, d.height - 2 * MARGIN];
    const box = [x, y, x + w, y, x + w, y + h, x, y + h];
    // Lit lamps are filled and dark ones only outlined, so colour isn't all that tells.
    if (level === "warning" || level === "caution") {
      d.solid(box, level === "warning" ? INK.warning : INK.caution);
    } else d.shape(box, level === "note" ? INK.ink : INK.cell, WEIGHT.hair);
    d.text(name.toUpperCase(), x + w / 2, d.height / 2 + LEAST.main.text / 2, {
      cap: LEAST.main.text,
      font: "title",
      spacing: 1,
      align: "center",
      color: LETTERS[level ?? "dark"],
      maxWidth: w - 6,
    });
  });
}
