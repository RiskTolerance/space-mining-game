// The single place messages are (de)serialized; mirrors `encode`/`decode` in
// server/src/protocol.rs. JSON for now; swap both sides together for binary.

import type { ClientMsg } from "./protocol/ClientMsg";
import type { ServerMsg } from "./protocol/ServerMsg";

export function encode(msg: ClientMsg): string {
  return JSON.stringify(msg);
}

export function decode(data: string): ServerMsg {
  // The server is trusted and its types are generated from the same source,
  // so we skip runtime validation.
  return JSON.parse(data) as ServerMsg;
}
