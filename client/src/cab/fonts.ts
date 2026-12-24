import "@fontsource/b612/latin-400.css";
import "@fontsource/b612/latin-700.css";
import "@fontsource/b612-mono/latin-400.css";
import "@fontsource/b612-mono/latin-700.css";
import "@fontsource/sofia-sans-extra-condensed/latin-600.css";

import { FONTS } from "./ink";

/**
 * Loads the identity's typefaces, which a canvas can't draw with until they're
 * in memory: text drawn earlier would come out in the browser's own font.
 */
export async function loadCabFonts(): Promise<void> {
  const loads = Object.values(FONTS).map(({ weight, family }) =>
    document.fonts.load(`${weight} 20px ${family}`),
  );
  await Promise.all(loads);
}
