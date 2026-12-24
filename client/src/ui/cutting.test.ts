import { describe, expect, it } from "vite-plus/test";

import { formatPower, formatSize, formatSweep } from "./cutting";

describe("the beam's settings", () => {
  it("read as plain numbers over the whole of their range", () => {
    // From 0.1 to 200 m/s: JavaScript's own two digits of 124 would read 1.2e+2.
    expect([0.1, 0.34, 1, 9.97, 12.4, 124, 200].map(formatSweep)).toEqual([
      "0.10 m/s",
      "0.34 m/s",
      "1.0 m/s",
      "10 m/s",
      "12 m/s",
      "124 m/s",
      "200 m/s",
    ]);
    const spots = [0, 0.0045, 0.045, 0.45, 1].map(formatSize);
    const powers = [0, 0.15, 0.999, 9.87].map(formatPower);
    expect([...spots, ...powers].join()).not.toMatch(/e[+-]/);
  });
});
