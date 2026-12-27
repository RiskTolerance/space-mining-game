import { decode, encode } from "./codec";
import type { ClientMsg } from "./protocol/ClientMsg";
import type { ServerMsg } from "./protocol/ServerMsg";

export type ConnectionStatus = "connecting" | "open" | "closed";

/** Everything except `pong`, which the connection consumes itself for RTT. */
export type InboundMsg = Exclude<ServerMsg, { type: "pong" }>;

export interface ConnectionHandlers {
  onMessage(msg: InboundMsg): void;
  onStatus?(status: ConnectionStatus): void;
}

const PING_INTERVAL_MS = 2000;
const RETRY_MIN_MS = 500;
const RETRY_MAX_MS = 5000;
const RTT_SMOOTHING = 0.2;

/** A WebSocket to the game server that reconnects with backoff and tracks RTT. */
export class Connection {
  status: ConnectionStatus = "closed";
  /** Smoothed round-trip time; null until the first pong. */
  rttMs: number | null = null;

  private readonly url: string;
  private readonly handlers: ConnectionHandlers;
  private socket: WebSocket | null = null;
  private retryMs = RETRY_MIN_MS;
  private retryTimer: number | undefined;
  private pingTimer: number | undefined;

  constructor(url: string, handlers: ConnectionHandlers) {
    this.url = url;
    this.handlers = handlers;
  }

  connect(): void {
    this.drop();
    this.setStatus("connecting");
    const socket = new WebSocket(this.url);
    this.socket = socket;

    // A socket that `drop` has let go of has nothing more to say.
    const current = () => this.socket === socket;

    socket.addEventListener("open", () => {
      if (!current()) return;
      this.retryMs = RETRY_MIN_MS;
      this.setStatus("open");
      this.ping();
      this.pingTimer = window.setInterval(() => this.ping(), PING_INTERVAL_MS);
    });

    socket.addEventListener("message", (event: MessageEvent) => {
      if (!current()) return;
      if (typeof event.data !== "string") return; // no binary frames yet
      let msg: ServerMsg;
      try {
        msg = decode(event.data);
      } catch (err) {
        console.warn("undecodable server message", err);
        return;
      }
      if (msg.type === "pong") {
        this.recordRtt(performance.now() - msg.clientTime);
        return;
      }
      this.handlers.onMessage(msg);
    });

    // An `error` event is always followed by `close`, so reconnecting lives here.
    socket.addEventListener("close", () => {
      if (!current()) return;
      this.drop();
      this.setStatus("closed");
      this.retryTimer = window.setTimeout(() => this.connect(), this.retryMs);
      this.retryMs = Math.min(this.retryMs * 2, RETRY_MAX_MS);
    });
  }

  /** Closes the connection, and leaves it closed until the next `connect`. */
  hangUp(): void {
    this.drop();
    this.retryMs = RETRY_MIN_MS;
    this.setStatus("closed");
  }

  /** Waits at least `ms` before the next reconnect attempt (e.g. the server is full). */
  holdOff(ms: number): void {
    this.retryMs = Math.max(this.retryMs, ms);
  }

  /** Hangs up now and tries again in `ms` or more. */
  reconnectLater(ms: number): void {
    this.holdOff(ms);
    this.socket?.close();
  }

  /** Returns false (and drops the message) if not connected. */
  send(msg: ClientMsg): boolean {
    if (this.socket?.readyState !== WebSocket.OPEN) return false;
    this.socket.send(encode(msg));
    return true;
  }

  /** Lets go of the socket, its timers and any reconnect to come. */
  private drop(): void {
    window.clearTimeout(this.retryTimer);
    window.clearInterval(this.pingTimer);
    const socket = this.socket;
    this.socket = null;
    this.rttMs = null;
    socket?.close();
  }

  private ping(): void {
    this.send({ type: "ping", clientTime: performance.now() });
  }

  private recordRtt(sample: number): void {
    this.rttMs = this.rttMs === null ? sample : this.rttMs + (sample - this.rttMs) * RTT_SMOOTHING;
  }

  private setStatus(status: ConnectionStatus): void {
    this.status = status;
    this.handlers.onStatus?.(status);
  }
}

/**
 * Hangs up when `page` goes away, so that the server frees the player's seat at
 * once, and connects again if the browser brings the same page back from its
 * back/forward cache.
 */
export function followPage(
  page: EventTarget,
  connection: Pick<Connection, "connect" | "hangUp">,
): void {
  page.addEventListener("pagehide", () => connection.hangUp());
  page.addEventListener("pageshow", (event) => {
    if ((event as PageTransitionEvent).persisted) connection.connect();
  });
}
