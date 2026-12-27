import { describe, expect, it } from "vite-plus/test";

import type { ThermalPage } from "../state.svelte";
import { heatOutlook } from "./words";

const page = (part: Partial<ThermalPage>) =>
  ({ sink: 0.4, derateFrom: 0.9, restIn: null, readyIn: null, ...part }) as ThermalPage;

describe("the line under the heat sink's meters", () => {
  it("counts down to when the beam must rest, and then to when the sink is cool", () => {
    expect(heatOutlook(page({ restIn: 72 })).text).toBe(
      "The beam must rest in 1 min 12 s at this rate.",
    );
    const hot = heatOutlook(page({ sink: 0.88, readyIn: 26 }));
    expect(hot).toEqual({
      text: "The heat sink's caution light goes out in 26 s.",
      caution: true,
    });
  });

  it("says so when the sink stays nearly full, or isn't filling", () => {
    expect(heatOutlook(page({ sink: 0.95 })).text).toMatch(/nearly full/);
    expect(heatOutlook(page({})).text).toMatch(/isn't filling/);
  });
});
