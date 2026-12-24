import { Vector3 } from "three";
import { describe, expect, it } from "vite-plus/test";

import type { CabData } from "./cab-data";
import { FeedPicker, IDLE, LIVE, usefulFeed } from "./feeds";
import { BLOCK, cab, rock, SCAN, situation, type TugLike } from "./testing";

/** A tug coming home, `metres` below its berth. */
function homeward(metres: number, like: TugLike = {}): CabData {
  const s = situation(like);
  s.ownShip!.position.copy(new Vector3(0, -metres, 0));
  s.ownShip!.velocity.set(0, 4, 0);
  return cab({ ...like, s: { ownShip: s.ownShip } });
}
const feedOf = (data: CabData) => usefulFeed(data, data.seat).feed;

describe("the Camera screen", () => {
  it("picks the camera that helps with what the seat is doing", () => {
    expect(feedOf(cab({ ship: { dock: "docked" } }))).toBe("CamBay");
    expect(feedOf(homeward(150))).toBe("CamDock");
    expect(feedOf(homeward(15))).toBe("CamBay");
    expect(feedOf(cab({ seat: "cutter", cutting: { mode: "kerf" } }))).toBe("CamHead");
    expect(feedOf(cab({ seat: "cutter", ship: { catch: BLOCK } }))).toBe("CamDeck");
    expect(feedOf(cab())).toBe("CamDock");
    expect(feedOf(cab({ s: { load: 12 } }))).toBe("CamDeck");
    const scanned = { seat: "cutter", s: { scan: SCAN }, target: rock(50) } as const;
    expect(feedOf(cab(scanned))).toBe("CamHead");
  });

  it("films quickly only while somebody works by the picture", () => {
    expect(usefulFeed(homeward(150), "pilot").rate).toBe(LIVE);
    expect(usefulFeed(cab(), "pilot").rate).toBe(IDLE);
    expect(usefulFeed(cab({ ship: { dock: "docked" } }), "pilot").rate).toBe(IDLE);
  });

  it("keeps the camera a player asked for until their task changes", () => {
    const picker = new FeedPicker();
    const flying = cab();
    expect(picker.pick(flying)).toMatchObject({ feed: "CamDock", byHand: false });
    picker.next(flying);
    expect(picker.pick(flying)).toMatchObject({ feed: "CamDeck", byHand: true });
    expect(picker.pick(cab({ cutting: { mode: "kerf" } }))).toMatchObject({
      feed: "CamHead",
      byHand: false,
    });
    expect(picker.pick(flying)).toMatchObject({ feed: "CamDock", byHand: false });
  });

  it("picks by itself again once the player has gone round every camera", () => {
    const picker = new FeedPicker();
    const flying = cab();
    picker.pick(flying);
    const seen = [1, 2, 3].map(() => {
      picker.next(flying);
      return picker.pick(flying);
    });
    expect(seen.map(({ feed }) => feed)).toEqual(["CamDeck", "CamHead", "CamDock"]);
    expect(seen.at(-1)!.byHand).toBe(false);
  });

  it("offers the Meridian's own cameras only within their range", () => {
    const seen = (data: CabData) => {
      const picker = new FeedPicker();
      return Array.from({ length: 6 }, () => {
        const { feed } = picker.pick(data);
        picker.next(data);
        return feed;
      });
    };
    expect(seen(cab())).not.toContain("CamMouth");
    expect(seen(homeward(500))).toContain("CamMouth");
  });
});
