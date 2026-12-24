import { Euler, Quaternion } from "three";
import { describe, expect, it } from "vite-plus/test";

import { LookReport } from "./look-report";

/** A report's head, `yaw` to the right and `pitch` up. */
const head = (yaw: number, pitch: number) =>
  new Quaternion().setFromEuler(new Euler(pitch, -yaw, 0, "YXZ"));

/** A report and what it sent, rounded. */
function reporting() {
  const sent: number[][] = [];
  const report = new LookReport((at) => sent.push(at.map((v) => Math.round(v * 1000) / 1000)) > 0);
  return { sent, report };
}

describe("where we look, for the crewmate", () => {
  it("is told when the head turns, at most eight times a second", () => {
    const { sent, report } = reporting();
    report.update(1000, head(0.5, 0));
    report.update(1016, head(0.6, 0));
    report.update(1100, head(0.7, 0));
    expect(sent).toEqual([[0.5, 0]]);
    report.update(1130, head(0.8, 0.1));
    expect(sent).toEqual([
      [0.5, 0],
      [0.8, 0.1],
    ]);
  });

  it("isn't repeated while the head holds still, but is told again after a new connection", () => {
    const { sent, report } = reporting();
    report.update(1000, head(0.5, 0));
    report.update(2000, head(0.505, 0));
    expect(sent).toHaveLength(1);
    report.reset();
    report.update(3000, head(0.5, 0));
    expect(sent).toHaveLength(2);
  });
});
