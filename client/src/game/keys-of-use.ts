import { KEY_GROUPS, type KeyGroup } from "../ui/keys-list";
import type { Situation } from "./session";
import type { Rocks } from "./targeting";

/**
 * The groups of keys that are of use to the player now, in the list's order.
 * A lone player works the cutter's jobs from the pilot's seat too, so those
 * keys are of use there once a rock is in the scanners' reach.
 */
export function keysOfUse(
  { me, myShip, mission, canPilot, canCut, scan }: Situation,
  { target, prospect }: Pick<Rocks, "target" | "prospect">,
): KeyGroup[] {
  if (!me) return ["look", "fly", "cut", "crew"];
  const docked = myShip?.dock === "docked" && mission?.phase === "onStation";
  const flies = canPilot && me.seat === "pilot";
  const working = scan !== null || (myShip !== null && myShip.cutting.mode !== "idle");
  const atRock = working || target?.inRange === true || prospect?.inRange === true;
  const use: Record<KeyGroup, boolean> = {
    look: true,
    launch: docked && canPilot,
    board: docked,
    shop: docked || mission?.phase === "shop",
    fly: flies,
    cut: canCut && (me.seat === "cutter" || atRock),
    cab: true,
    crew: true,
  };
  return KEY_GROUPS.filter((group) => use[group]);
}
