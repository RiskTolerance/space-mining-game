import type { ConnectionStatus } from "../net/connection";
import type { PlayerId } from "../net/protocol/PlayerId";

export interface HudState {
  status: ConnectionStatus;
  playerId: PlayerId | null;
  rttMs: number | null;
  tick: number | null;
  entities: number;
  fps: number;
}

const REFRESH_MS = 250;

/** Debug overlay. Throttled so the numbers are readable. */
export class Hud {
  private readonly el: HTMLElement;
  private lastRender = -Infinity;

  constructor(el: HTMLElement) {
    this.el = el;
  }

  update(state: HudState, now: number): void {
    if (now - this.lastRender < REFRESH_MS) return;
    this.lastRender = now;

    const dash = "—";
    this.el.textContent = [
      `server  ${state.status}`,
      `player  ${state.playerId ?? dash}`,
      `rtt     ${state.rttMs === null ? dash : `${state.rttMs.toFixed(0)} ms`}`,
      `tick    ${state.tick ?? dash}`,
      `ships   ${state.entities}`,
      `fps     ${state.fps.toFixed(0)}`,
      ``,
      `WASD move · Q/E down/up · drag to look · scroll to zoom`,
    ].join("\n");
  }
}
