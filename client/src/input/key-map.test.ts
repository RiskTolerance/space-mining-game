import { describe, expect, it } from "vite-plus/test";

import { type KeyName, keyLabel, keyLabels, KEYS, SEAT_KEYS } from "./key-map";

describe("the game's keys", () => {
  it("never share a place on the keyboard in one seat", () => {
    for (const [seat, keys] of Object.entries(SEAT_KEYS)) {
      const codes = Object.values(keys);
      const twice = codes.filter((code, i) => codes.indexOf(code) !== i);
      expect(twice, seat).toEqual([]);
    }
  });

  it("are shown as printed on the keyboard", () => {
    expect(keyLabels("stopCut", "back", "fire", "switchSeat", "burn")).toBe(
      "Bksp Esc Space Tab Shift",
    );
    for (const name of Object.keys(KEYS) as KeyName[]) {
      expect(keyLabel(name), name).toMatch(/^([A-Z0-9`]|Bksp|Esc|Space|Tab|Shift|right mouse)$/);
    }
  });
});
