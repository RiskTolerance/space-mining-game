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

/**
 * Keeps a click in the panel from giving its button the keyboard: Enter and
 * Space would press that button again, whatever the panel's keys say. Tab
 * still reaches every button.
 */
export function clickWithoutFocus(e: MouseEvent): void {
  if (!(e.target instanceof Element) || !e.target.closest("button")) return;
  e.preventDefault();
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
}
