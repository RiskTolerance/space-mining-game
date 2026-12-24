/** Reports go out at most this often, ms: well within the time that makes a player idle. */
const REPORT_INTERVAL_MS = 5000;

/**
 * Calls `report` when the player touches the keys or the mouse, wherever on
 * the page, at most once every `REPORT_INTERVAL_MS`. A `report` that returns
 * false (nothing to send it on) is tried again at the next touch.
 */
export function watchActivity(
  target: EventTarget,
  report: () => boolean,
  now: () => number = () => performance.now(),
): void {
  let reportedAt = -Infinity;
  const touched = (event: Event): void => {
    if (event.type === "mousemove" && !moved(event as MouseEvent)) return;
    if (now() - reportedAt >= REPORT_INTERVAL_MS && report()) reportedAt = now();
  };
  // Capturing, so a panel that keeps an event to itself doesn't hide it.
  for (const type of ["keydown", "mousedown", "mousemove", "wheel"]) {
    target.addEventListener(type, touched, { capture: true, passive: true });
  }
}

/** Browsers send a mousemove without movement when the page changes under a still cursor. */
function moved(event: MouseEvent): boolean {
  return event.movementX !== 0 || event.movementY !== 0;
}
