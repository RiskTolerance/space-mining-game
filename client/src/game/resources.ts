import type { Resource } from "../net/protocol/Resource";
import type { Tonnes } from "../net/protocol/Tonnes";

export const RESOURCES: readonly Resource[] = ["ice", "iron", "platinum"];

/** How each resource is named and coloured in the UI and effects. */
export const RESOURCE_INFO: Record<Resource, { name: string; short: string; color: string }> = {
  ice: { name: "Water ice", short: "ICE", color: "#9fd6ff" },
  iron: { name: "Nickel-iron", short: "NiFe", color: "#b39a74" },
  platinum: { name: "Platinum", short: "PGM", color: "#d9cffc" },
};

/** Tug paint, by tug number. Matches the hull accent colours and marks each tug's crew in the UI. */
export const TUG_COLORS = ["#4fd1ff", "#ffb347", "#7ee081", "#ff6fa8"] as const;

export function tugColor(tug: number): string {
  return TUG_COLORS[tug % TUG_COLORS.length]!;
}

export function totalTonnes(t: Tonnes): number {
  return t.ice + t.iron + t.platinum;
}

export function formatTonnes(t: number): string {
  return t >= 100 ? t.toFixed(0) : t.toFixed(1);
}

export function formatDistance(metres: number): string {
  return metres >= 1000 ? `${(metres / 1000).toFixed(2)} km` : `${metres.toFixed(0)} m`;
}

export function formatClock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
