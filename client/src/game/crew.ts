import type { PlayerId } from "../net/protocol/PlayerId";
import type { PlayerState } from "../net/protocol/PlayerState";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";

export const SEATS: readonly Seat[] = ["pilot", "cutter"];

export const SEAT_NAMES: Record<Seat, string> = { pilot: "Pilot", cutter: "Cutter" };

export function tugName(tug: number): string {
  return `Tug ${tug + 1}`;
}

export function otherSeat(seat: Seat): Seat {
  return seat === "pilot" ? "cutter" : "pilot";
}

/** Who sits in `seat`, if anyone. */
export function holder(ship: ShipState, seat: Seat): PlayerId | null {
  return seat === "pilot" ? ship.pilot : ship.cutter;
}

export function crewed(ship: ShipState): boolean {
  return ship.pilot !== null || ship.cutter !== null;
}

/**
 * Whether `player` works the controls of `seat`: their own seat, or the empty
 * one in their tug (nothing covers an empty seat yet). Mirrors the server's
 * rule, which is what actually decides.
 */
export function controls(ship: ShipState, player: PlayerId, seat: Seat): boolean {
  const sitting = holder(ship, seat);
  return sitting === null ? holder(ship, otherSeat(seat)) === player : sitting === player;
}

/** How the UI names a crew member: "P2", or "You · P2" for the local player. */
export function crewLabel(
  player: PlayerId | null,
  players: readonly PlayerState[],
  me: PlayerId | null,
): string {
  if (player === null) return "empty";
  const p = players.find((x) => x.id === player);
  const name = p ? `P${p.slot + 1}` : "P?";
  return player === me ? `You · ${name}` : name;
}
