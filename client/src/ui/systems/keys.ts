/**
 * The key a panel should act on, by its place on the keyboard
 * (`KeyboardEvent.code`), or null: a held key's repeats and the browser's
 * shortcuts aren't for the panel, nor are Space and Enter on a button, which
 * press that button.
 */
export function panelKey(e: KeyboardEvent): string | null {
  if (e.repeat || e.metaKey || e.ctrlKey || e.altKey) return null;
  const presses = e.code === "Space" || e.code === "Enter";
  if (presses && e.target instanceof HTMLButtonElement) return null;
  return e.code;
}
