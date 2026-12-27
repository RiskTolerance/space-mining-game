import { describe, expect, it } from "vite-plus/test";

import type { ShipState } from "../net/protocol/ShipState";
import { softkeyName } from "./softkeys";
import { SwitchWatch } from "./switch-watch";
import { situation } from "./testing";

const tug = (ship: Partial<ShipState>) => situation({ ship }).myShip!;

describe("SwitchWatch", () => {
  it("tells which switches somebody worked in either tug", () => {
    const watch = new SwitchWatch();
    expect(watch.worked([tug({}), tug({ id: 2 })])).toEqual([]);
    expect(watch.worked([tug({}), tug({ id: 2, assist: false })])).toEqual([
      { ship: 2, key: softkeyName("pilot", 1) },
    ]);
    expect(watch.worked([tug({}), tug({ id: 2, assist: false })])).toEqual([]);
  });

  it("takes no change from before a new connection for a press", () => {
    const watch = new SwitchWatch();
    watch.worked([tug({ dock: "docked" })]);
    watch.reset();
    expect(watch.worked([tug({ dock: "out", assist: false })])).toEqual([]);
  });
});
