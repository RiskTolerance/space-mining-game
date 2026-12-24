import { Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import { Shake } from "../render/shake";
import { impactStrength } from "./impact";

const strength = (metresPerSecond: number) => impactStrength({ impulse: metresPerSecond * 60 });

describe("impactStrength", () => {
  it("runs from nothing to 1, harder for a harder blow", () => {
    const blows = [0, 0.4, 1, 5, 20, 50, 200].map(strength);
    expect(blows[0]).toBe(0);
    expect(blows.at(-1)).toBe(1);
    expect(blows).toEqual([...blows].sort((a, b) => a - b));
  });

  it("tells a nudge, a bump and a crash apart", () => {
    expect(strength(0.5)).toBeLessThan(0.2);
    expect(strength(5)).toBeGreaterThan(0.4);
    expect(strength(5)).toBeLessThan(0.6);
    expect(strength(30)).toBeGreaterThan(0.8);
  });
});

describe("Shake", () => {
  const after = (shake: Shake, seconds: number, dt = 1 / 60) => {
    let furthest = 0;
    for (let t = 0; t < seconds; t += dt) {
      shake.update(dt);
      furthest = Math.max(furthest, shake.offset.length());
    }
    return furthest;
  };
  const push = new Vector3(0, 0, 1);

  it("sways a couple of centimetres at most, and is still within a second", () => {
    const shake = new Shake();
    shake.hit(push, 1);
    const furthest = after(shake, 1);
    expect(furthest).toBeGreaterThan(0.01);
    expect(furthest).toBeLessThanOrEqual(0.025);
    expect(shake.offset.length()).toBe(0);
  });

  it("throws the head against the push first", () => {
    const shake = new Shake();
    shake.hit(push, 0.6);
    shake.update(1 / 60);
    expect(shake.offset.z).toBeLessThan(0);
  });

  it("stays mild however many blows come, and however slow the frames", () => {
    const shake = new Shake();
    for (let i = 0; i < 20; i++) {
      shake.hit(push, 1);
      expect(after(shake, 0.1, 0.1)).toBeLessThanOrEqual(0.0251);
    }
  });

  it("scales with the blow, and ignores a touch", () => {
    const sway = (s: number) => {
      const shake = new Shake();
      shake.hit(push, s);
      return after(shake, 0.5);
    };
    expect(sway(0.05)).toBe(0);
    expect(sway(0.3)).toBeLessThan(sway(0.9) / 2);
  });
});
