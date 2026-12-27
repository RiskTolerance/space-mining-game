import type { SeatToken } from "./protocol/SeatToken";

const STORAGE_KEY = "space-sim.seat";

/**
 * The tokens a page shows the server, so that a player who comes back gets
 * their own seat. Every page draws a token of its own, and the browser tab
 * keeps the token of the page that last had a seat. A reload finds that one
 * and shows both. A copy of the tab finds it too, but the first tab still
 * plays with it, so the server takes the copy's player for a new one.
 */
export class SeatPass {
  /** This page's own token, the same each time the page connects. */
  readonly token: SeatToken = drawn();
  /** The token of the page this tab showed before, until this page has a seat. */
  was: SeatToken | null = kept();

  /** The server gave this page a seat: from now on, the tab goes by this page's token. */
  seated(): void {
    this.was = null;
    try {
      sessionStorage.setItem(STORAGE_KEY, this.token);
    } catch {
      // Storage blocked: after a reload, the player gets whichever seat is free.
    }
  }
}

/** 32 hexadecimal digits that nobody can guess. */
function drawn(): SeatToken {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function kept(): SeatToken | null {
  try {
    const token = sessionStorage.getItem(STORAGE_KEY);
    // The server drops a connection whose greeting it can't read.
    return token !== null && /^[0-9a-f]{32}$/.test(token) ? token : null;
  } catch {
    return null;
  }
}
