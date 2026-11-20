/** The player's own preferences, kept in this browser between visits. */
export interface Settings {
  resolution: Resolution;
}

/** How many pixels the 3D view renders. The HUD always uses the screen's full resolution. */
export type Resolution = "720p" | "1080p" | "1440p" | "native";

export const RESOLUTIONS: readonly {
  value: Resolution;
  label: string;
  /** Pixel budget; other window shapes get the same count. */
  pixels: number;
  note: string;
}[] = [
  { value: "720p", label: "720p", pixels: 1280 * 720, note: "Lightest · for integrated graphics" },
  { value: "1080p", label: "1080p", pixels: 1920 * 1080, note: "Default" },
  { value: "1440p", label: "1440p", pixels: 2560 * 1440, note: "Sharper · needs a stronger GPU" },
  { value: "native", label: "Native", pixels: Infinity, note: "Every pixel of your screen" },
];

export const DEFAULT_SETTINGS: Settings = { resolution: "1080p" };

const STORAGE_KEY = "space-sim.settings";

export function renderPixels(resolution: Resolution): number {
  return RESOLUTIONS.find((r) => r.value === resolution)?.pixels ?? 1920 * 1080;
}

export function loadSettings(): Settings {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    const resolution = (saved as Partial<Settings> | null)?.resolution;
    return {
      resolution: RESOLUTIONS.some((r) => r.value === resolution)
        ? resolution!
        : DEFAULT_SETTINGS.resolution,
    };
  } catch {
    return DEFAULT_SETTINGS; // storage blocked or unreadable
  }
}

export function saveSettings(settings: Settings): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // Storage blocked (private window, site data off): the choice lasts this visit.
  }
}
