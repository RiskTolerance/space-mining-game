import { Euler, type Quaternion } from "three";

/** Reports go out at most this often, ms, and only once the head has turned this far, radians. */
const INTERVAL_MS = 120;
const TURNED = 0.02;

/** Tells the server which way the player's head is turned, for the rest of the crew to see. */
export class LookReport {
  private readonly send: (head: [number, number]) => boolean;
  private readonly euler = new Euler(0, 0, 0, "YXZ");
  private sent: [number, number] = [0, 0];
  private sentAt = -Infinity;

  /** `send` returns false when there's nothing to send on, and the report waits. */
  constructor(send: (head: [number, number]) => boolean) {
    this.send = send;
  }

  /** The server starts every player off looking straight ahead. */
  reset(): void {
    this.sent = [0, 0];
  }

  /** Once a frame; `head` is the gaze relative to the seat. */
  update(now: number, head: Quaternion): void {
    if (now - this.sentAt < INTERVAL_MS) return;
    this.euler.setFromQuaternion(head, "YXZ");
    const [yaw, pitch] = [-this.euler.y, this.euler.x];
    const [wasYaw, wasPitch] = this.sent;
    if (Math.max(Math.abs(yaw - wasYaw), Math.abs(pitch - wasPitch)) < TURNED) return;
    if (!this.send([yaw, pitch])) return;
    this.sent = [yaw, pitch];
    this.sentAt = now;
  }
}
