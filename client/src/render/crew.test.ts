import { describe, expect, it } from "vite-plus/test";

import { headTurn, type HeadLimits } from "./crew";

const LIMITS: HeadLimits = { turns: [0, 0.5, 1.5], up: [0.1, 0.2, 0.4], down: [0.2, 0.1, 0.3] };

describe("a crewmate's head", () => {
  it("follows the player's gaze within the helmet's reach", () => {
    expect(headTurn(LIMITS, 0.3, 0.05)).toEqual([0.3, 0.05]);
    expect(headTurn(LIMITS, -0.3, -0.05)).toEqual([-0.3, -0.05]);
  });

  it("tilts as far as the helmet can at that turn, the same to either side", () => {
    expect(headTurn(LIMITS, 0, 1)[1]).toBeCloseTo(0.1);
    expect(headTurn(LIMITS, 0.25, 1)[1]).toBeCloseTo(0.15);
    expect(headTurn(LIMITS, -1, 1)[1]).toBeCloseTo(0.3);
    expect(headTurn(LIMITS, 0.5, -1)[1]).toBeCloseTo(-0.1);
  });

  it("stops at the headrest when the player looks behind the seat", () => {
    const [yaw, pitch] = headTurn(LIMITS, -3, 1);
    expect(yaw).toBe(-1.5);
    expect(pitch).toBeCloseTo(0.4);
  });
});
