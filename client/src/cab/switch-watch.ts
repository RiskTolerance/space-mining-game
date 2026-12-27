import type { EntityId } from "../net/protocol/EntityId";
import type { ShipState } from "../net/protocol/ShipState";
import { switchesPressed } from "./softkeys";

/** Tells which softkeys somebody has worked in either tug, from one frame to the next. */
export class SwitchWatch {
  /** Each tug as of the last frame. */
  private readonly last = new Map<EntityId, ShipState>();

  /** The softkeys worked since the last call, given the tugs as they are now. */
  worked(ships: readonly ShipState[]): { ship: EntityId; key: string }[] {
    return ships.flatMap((ship) => {
      const keys = switchesPressed(this.last.get(ship.id), ship);
      this.last.set(ship.id, ship);
      return keys.map((key) => ({ ship: ship.id, key }));
    });
  }

  /** Forgets the tugs: nobody here saw what changed in them while the connection was down. */
  reset(): void {
    this.last.clear();
  }
}
