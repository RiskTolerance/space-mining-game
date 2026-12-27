import { afterEach, beforeEach, describe, expect, it, vi } from "vite-plus/test";

import { Connection, followPage } from "./connection";

/** A WebSocket whose server the test plays. */
class FakeSocket extends EventTarget {
  static readonly OPEN = 1;
  static all: FakeSocket[] = [];
  readyState = 0;
  readonly sent: unknown[] = [];

  constructor() {
    super();
    FakeSocket.all.push(this);
  }

  send(text: string): void {
    this.sent.push(JSON.parse(text));
  }

  close(): void {
    this.readyState = 2;
  }

  opens(): void {
    this.readyState = FakeSocket.OPEN;
    this.dispatchEvent(new Event("open"));
  }

  closes(): void {
    this.readyState = 3;
    this.dispatchEvent(new Event("close"));
  }
}

const last = () => FakeSocket.all.at(-1)!;

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("window", globalThis);
  vi.stubGlobal("WebSocket", FakeSocket);
  FakeSocket.all = [];
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** A page with an open connection. */
function connected() {
  const page = new EventTarget();
  const connection = new Connection("ws://game", { onMessage: () => {} });
  followPage(page, connection);
  connection.connect();
  last().opens();
  const leave = () => page.dispatchEvent(new Event("pagehide"));
  const show = (persisted: boolean) =>
    page.dispatchEvent(Object.assign(new Event("pageshow"), { persisted }));
  return { connection, leave, show };
}

describe("a page that goes away", () => {
  it("closes its connection at once and doesn't connect again", () => {
    const { connection, leave } = connected();
    leave();
    expect(last().readyState).toBe(2);
    expect(connection.status).toBe("closed");
    last().closes();
    vi.advanceTimersByTime(60_000);
    expect(FakeSocket.all).toHaveLength(1);
  });

  it("gives up a reconnect that was still to come", () => {
    const { leave } = connected();
    last().closes();
    leave();
    vi.advanceTimersByTime(60_000);
    expect(FakeSocket.all).toHaveLength(1);
  });

  it("connects again when the browser brings the same page back", () => {
    const { connection, leave, show } = connected();
    const old = last();
    leave();
    show(true);
    expect(FakeSocket.all).toHaveLength(2);
    last().opens();
    old.closes(); // The old socket's end comes late, and is nobody's news.
    expect(connection.status).toBe("open");
    vi.advanceTimersByTime(60_000);
    expect(FakeSocket.all).toHaveLength(2);
  });

  it("connects once when a page is new", () => {
    const { show } = connected();
    show(false);
    expect(FakeSocket.all).toHaveLength(1);
  });
});

describe("a lost connection", () => {
  it("is tried again by itself", () => {
    connected();
    last().closes();
    vi.advanceTimersByTime(1000);
    expect(FakeSocket.all).toHaveLength(2);
  });
});
