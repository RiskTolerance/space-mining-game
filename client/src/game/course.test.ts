import { Euler, MathUtils, Quaternion, Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import { Course } from "./course";
import { Look } from "./look";

const DEG = MathUtils.DEG2RAD;
const DT = 1 / 60;
/** A cab with only a lower band: everything more than 19° down. */
const onCab = (d: Vector3) => Math.asin(MathUtils.clamp(d.y, -1, 1)) < -19 * DEG;

function pilot(steering = true) {
  const look = new Look();
  const course = new Course();
  const attitude = new Quaternion();
  /** `pointing`: the pilot holds the nose to their line of sight. */
  const state = { pointing: false };
  look.reset(attitude);
  course.reset(look.gaze);
  /** Degrees the course has moved, a frame at a time. */
  const steps: number[] = [];
  const frame = (dx = 0, dy = 0) => {
    look.update(dx, dy, attitude);
    const before = course.direction.clone();
    course.update(DT, look, dx, dy, onCab, steering, state.pointing);
    steps.push(course.direction.angleTo(before) / DEG);
  };
  return {
    look,
    course,
    attitude,
    state,
    steps,
    /** Turns the head by degrees right and down over `seconds`. */
    turn(right: number, down: number, seconds: number) {
      const frames = Math.round(seconds / DT);
      for (let i = 0; i < frames; i++) frame((right * DEG) / frames, (down * DEG) / frames);
    },
    wait(seconds: number) {
      for (let i = 0; i < seconds / DT; i++) frame();
    },
    /** Degrees between the course and a direction `down` from level and `right` of ahead. */
    off(right: number, down: number) {
      const wanted = new Vector3(
        Math.sin(right * DEG) * Math.cos(down * DEG),
        -Math.sin(down * DEG),
        -Math.cos(right * DEG) * Math.cos(down * DEG),
      );
      return course.forward().angleTo(wanted) / DEG;
    },
  };
}

describe("Course", () => {
  it("is the gaze while the pilot looks out of the window", () => {
    const p = pilot();
    p.turn(30, 10, 0.5);
    expect(p.course.held).toBe(false);
    expect(p.off(30, 10)).toBeLessThan(0.01);
    p.turn(-60, -20, 0.4);
    expect(p.off(-30, -10)).toBeLessThan(0.01);
  });

  it("stays where the pilot last looked out while they read a screen", () => {
    for (const seconds of [0.15, 0.25, 0.5]) {
      const p = pilot();
      p.turn(12, 2, 0.4);
      p.wait(0.5);
      p.turn(3, 26, seconds);
      expect(p.off(12, 2)).toBeLessThan(0.01);
      p.wait(5);
      expect(p.course.held).toBe(true);
      expect(p.off(12, 2)).toBeLessThan(0.01);
    }
  });

  it("hardly moves on the way to the screen", () => {
    const p = pilot();
    p.wait(0.2);
    p.steps.length = 0;
    p.turn(0, 26, 0.25);
    // The way out and the way back, added up.
    expect(p.steps.reduce((sum, step) => sum + step, 0)).toBeLessThan(12);
  });

  it("holds through a slow look down too", () => {
    const p = pilot();
    p.turn(0, 25, 1.5);
    p.wait(1);
    expect(p.course.held).toBe(true);
    expect(p.off(0, 19)).toBeLessThan(1);
  });

  it("eases back without a jump when the pilot looks up", () => {
    const p = pilot();
    p.turn(0, 26, 0.25);
    p.wait(2);
    p.steps.length = 0;
    p.turn(20, -26, 0.25);
    p.wait(1);
    expect(p.course.held).toBe(false);
    expect(p.off(20, 0)).toBeLessThan(0.01);
    expect(Math.max(...p.steps)).toBeLessThan(3);
  });

  it("takes the gaze at once when nothing is under way", () => {
    const p = pilot(false);
    p.turn(0, 26, 0.25);
    p.turn(20, -26, 0.25);
    p.wait(0.12);
    expect(p.course.held).toBe(false);
    expect(p.off(20, 0)).toBeLessThan(0.01);
  });

  it("holds when the tug turns a screen under a still gaze", () => {
    const p = pilot();
    p.turn(0, 10, 0.5);
    p.wait(0.5);
    // The nose comes up 15°, so the gaze is 25° down in the cab.
    for (let i = 1; i <= 30; i++) {
      p.attitude.setFromAxisAngle(new Vector3(1, 0, 0), (i / 30) * 15 * DEG);
      p.wait(DT);
    }
    expect(p.course.held).toBe(true);
    expect(p.off(0, 10)).toBeLessThan(0.01);
  });

  it("keeps up and right the tug's own when it rolls under a pilot who reads a screen", () => {
    const p = pilot();
    p.turn(12, 2, 0.4);
    p.wait(0.5);
    p.turn(3, 26, 0.25);
    p.wait(0.5);
    // A roll of 90° to the right, about the nose, takes a second and a half. The gaze
    // stays on the stars, so the pilot turns their head to keep to the screen.
    const before = p.course.forward();
    for (let i = 1; i <= 90; i++) {
      p.attitude.setFromAxisAngle(new Vector3(0, 0, -1), i * DEG);
      p.look.reset(p.attitude);
      p.look.update(0, 28 * DEG, p.attitude);
      p.wait(DT);
    }
    expect(p.course.held).toBe(true);
    expect(p.course.forward().angleTo(before) / DEG).toBeLessThan(0.01);
    const local = p.course.direction.clone().premultiply(p.attitude.clone().invert());
    expect(new Euler().setFromQuaternion(local, "YXZ").z).toBeCloseTo(0, 6);
  });

  it("follows the gaze across the cab while the pilot holds the nose to it", () => {
    const p = pilot();
    p.state.pointing = true;
    for (const seconds of [0.1, 0.5, 2]) {
      p.turn(0, 45, seconds);
      expect(p.off(0, 45)).toBeLessThan(0.01);
      expect([p.course.held, p.course.reading]).toEqual([false, false]);
      p.turn(0, -45, seconds);
    }
  });

  it("goes to the gaze when a pilot who reads a screen starts to hold the nose to it", () => {
    const p = pilot();
    p.turn(0, 40, 0.2);
    p.wait(0.5);
    expect(p.off(0, 0)).toBeLessThan(4);
    p.state.pointing = true;
    p.wait(DT);
    expect(p.off(0, 40)).toBeLessThan(0.01);
    expect(p.course.reading).toBe(false);

    p.state.pointing = false;
    p.wait(1);
    expect(p.off(0, 40)).toBeLessThan(0.01);
  });

  it("goes on steering through a quick turn that stays on the glass", () => {
    const p = pilot();
    p.turn(60, 0, 0.3);
    expect(p.course.held).toBe(false);
    expect(p.off(60, 0)).toBeLessThan(0.01);
  });

  it("comes back to where the pilot looked out, however soon they glance down again", () => {
    for (const down of [26, 41]) {
      for (const seconds of [0.12, 0.2, 0.35]) {
        for (const pause of [0, 0.03, 0.05, 0.1, 0.15, 0.2, 0.25, 0.4]) {
          const p = pilot();
          p.wait(0.5);
          p.turn(0, down, seconds);
          p.wait(1);
          p.turn(0, -down, seconds);
          p.wait(pause);
          p.turn(0, down, seconds);
          p.wait(2);
          expect(p.course.held).toBe(true);
          expect(p.off(0, 0), `${down}° in ${seconds} s after ${pause} s`).toBeLessThan(2.5);
        }
      }
    }
  });

  it("holds still through a quick second glance", () => {
    const frames = 7;
    for (const down of [26, 33, 41]) {
      for (let pause = 0; pause < 0.5; pause += DT) {
        const p = pilot();
        p.wait(0.5);
        p.turn(0, down, frames * DT);
        p.wait(1);
        p.turn(0, -down, frames * DT);
        p.wait(pause);
        for (let i = 0; i < frames; i++) p.turn(0, down / frames, DT);
        p.wait(DT);
        expect(p.off(0, 0), `${down}° after ${pause.toFixed(2)} s`).toBeLessThan(2.5);
      }
    }
  });

  it("goes along the nose in the berth only while the pilot reads a screen", () => {
    const p = pilot(false);
    p.turn(30, 0, 0.3);
    p.course.alongNose(p.attitude);
    expect(p.off(30, 0)).toBeLessThan(0.01);
    p.turn(0, 41, 0.3);
    p.course.alongNose(p.attitude);
    expect(p.off(0, 0)).toBeLessThan(0.01);
  });
});
