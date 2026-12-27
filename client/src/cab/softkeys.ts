import type { CabControl } from "../game/cab-controls";
import type { KeyName } from "../input/key-map";
import type { Seat } from "../net/protocol/Seat";
import type { ShipState } from "../net/protocol/ShipState";
import { CATCH_NEAR } from "../ui/cutting";
import type { CabData } from "./cab-data";

/** What the cutter's third key does now: a face done, a face crazed, or a block's spin stopped. */
function thirdKey(ship: ShipState): "done" | "craze" | "despin" {
  const { mode, crazeCheck } = ship.cutting;
  if (mode === "crazing") return "done";
  const block = ship.catch !== null && ship.catch.distance <= CATCH_NEAR;
  return mode === "idle" && crazeCheck === "ready" && !block ? "craze" : "despin";
}

/** Enough of the face being crazed is loose for the cutter to call it done. */
const enoughLoose = (ship: ShipState) => (ship.cutting.craze?.water ?? 0) > 0;

/** One of the four keys under a seat's Main screen. */
export interface Softkey {
  /** The keyboard key that does the same now, for the label. */
  key: (data: CabData) => KeyName;
  /** What the key does now, in a word or two, on Main's bottom line over the key. */
  label: (data: CabData) => string;
  /** The key's lamp: `on` in progress or switched on, `off`, or `blocked` when the key does nothing now. */
  state: (data: CabData) => "on" | "off" | "blocked";
  control: Omit<CabControl, "seats">;
}

/** What each seat's keys do, from left to right. */
export const SOFTKEYS: Record<Seat, readonly Softkey[]> = {
  pilot: [
    {
      key: () => "launch",
      label: () => "LAUNCH",
      state: ({ ship }) => (ship.dock === "docked" ? "on" : "blocked"),
      control: {
        label: "Launch",
        blocked: ({ myShip }) => (myShip?.dock === "docked" ? null : "Not in the berth"),
        press: () => ({ kind: "launch" }),
      },
    },
    {
      key: () => "assist",
      label: () => "ASSIST",
      state: ({ ship }) => (ship.assist ? "on" : "off"),
      control: {
        label: ({ myShip }) => `Flight assist · ${myShip?.assist ? "on" : "off"}`,
        press: () => ({ kind: "assist" }),
      },
    },
    {
      key: () => "camera",
      label: () => "CAMERA",
      state: () => "off",
      control: { label: "Next camera", press: () => ({ kind: "nextCamera" }) },
    },
    {
      key: () => "lights",
      label: () => "LIGHTS",
      state: ({ cabinLights }) => (cabinLights ? "on" : "off"),
      control: { label: "Cabin lights", press: () => ({ kind: "cabinLights" }) },
    },
  ],
  cutter: [
    {
      key: () => "autoCutter",
      label: () => "AUTO",
      state: ({ ship }) => (ship.cutting.auto ? "on" : "off"),
      control: {
        label: ({ myShip }) => `Auto-cutter · ${myShip?.cutting.auto ? "on" : "off"}`,
        blocked: ({ flying }) => (flying ? null : "The tug is in its berth"),
        press: () => ({ kind: "autoCutter" }),
      },
    },
    {
      // One softkey starts a job and stops it, so the way to stop is where the hand is.
      key: ({ ship }) => (ship.cutting.mode === "idle" ? "scan" : "stopCut"),
      label: ({ ship }) => (ship.cutting.mode === "idle" ? "SCAN" : "STOP"),
      state: ({ ship, target }) =>
        ship.cutting.mode !== "idle" ? "on" : target?.inRange && target.inArc ? "off" : "blocked",
      control: {
        label: ({ myShip }) =>
          myShip?.cutting.mode === "idle" ? "Scan the rock you last looked at" : "Stop the beam",
        blocked: ({ flying }) => (flying ? null : "The tug is in its berth"),
        press: ({ myShip }) => ({ kind: myShip?.cutting.mode === "idle" ? "scan" : "stopCut" }),
      },
    },
    {
      // The third softkey also has the ice face: to craze it, then to call it done.
      key: ({ ship }) => (thirdKey(ship) === "despin" ? "despin" : "craze"),
      label: ({ ship }) => ({ done: "DONE", craze: "CRAZE", despin: "DESPIN" })[thirdKey(ship)],
      state: ({ ship }) => {
        const does = thirdKey(ship);
        if (does === "craze") return "off";
        if (does === "done") return enoughLoose(ship) ? "on" : "blocked";
        return ship.cutting.mode === "despin" ? "on" : ship.catch ? "off" : "blocked";
      },
      control: {
        label: ({ myShip }) =>
          ({
            done: "Call the ice face done",
            craze: "Craze the ice face for the drones",
            despin: "Stop the block's spin",
          })[myShip ? thirdKey(myShip) : "despin"],
        blocked: ({ myShip }) => {
          const does = myShip ? thirdKey(myShip) : "despin";
          if (does === "despin") return myShip?.catch ? null : "No free block near the deck";
          return does === "craze" || enoughLoose(myShip!)
            ? null
            : "Too little of the face is loose";
        },
        press: ({ myShip }) => ({
          kind: myShip && thirdKey(myShip) !== "despin" ? "craze" : "despin",
        }),
      },
    },
    {
      key: () => "camera",
      label: () => "CAMERA",
      state: () => "off",
      control: { label: "Next camera", press: () => ({ kind: "nextCamera" }) },
    },
  ],
};

export function softkeyName(seat: Seat, index: number): string {
  return `Control · ${seat === "pilot" ? "Pilot" : "Cutter"} · Softkey ${index + 1}`;
}

/** The name of `seat`'s key for something only this client knows about, which no `ShipState` tells. */
export function softkeyFor(seat: Seat, label: "Next camera" | "Cabin lights"): string {
  return softkeyName(
    seat,
    SOFTKEYS[seat].findIndex(({ control }) => control.label === label),
  );
}

/**
 * The keys somebody aboard `after` has worked since `before`, told by what
 * the tug does now: so a crewmate's presses show, and ones on the keyboard.
 */
export function switchesPressed(before: ShipState | undefined, after: ShipState): string[] {
  if (!before || before === after) return [];
  const [was, is] = [before.cutting, after.cutting];
  const stopped = was.mode !== "idle" && is.mode === "idle";
  // A face with enough loose ice counts as cracked, not given up.
  const done = was.mode === "crazing" && enoughLoose(before);
  const keys: [boolean, Seat, number][] = [
    [before.dock === "docked" && after.dock !== "docked", "pilot", 0],
    [before.assist !== after.assist, "pilot", 1],
    [was.auto !== is.auto, "cutter", 0],
    // The beam stops by itself when a job is done.
    [stopped && !done && was.progress < 0.98, "cutter", 1],
    [was.mode !== "despin" && is.mode === "despin", "cutter", 2],
    [was.mode !== "crazing" && is.mode === "crazing", "cutter", 2],
    // The auto-cutter calls a face done without the key.
    [stopped && done && !was.auto, "cutter", 2],
  ];
  return keys.filter(([worked]) => worked).map(([, seat, i]) => softkeyName(seat, i));
}
