/** The player's own preferences, kept in this browser between visits. */
export interface Settings {
  resolution: Resolution;
  bloom: Bloom;
  lighting: Lighting;
  /** Loudness of every sound, 0–1. */
  volume: number;
  /** No sound at all; `volume` keeps its place for when the sound comes back. */
  muted: boolean;
  /** Blows to the hull shake the cab. Null until the player says: then the system's wish decides. */
  shake: boolean | null;
}

interface Option<T extends string> {
  value: T;
  label: string;
  note: string;
}

/** How many pixels the 3D view renders. The HUD always uses the screen's full resolution. */
export type Resolution = "720p" | "1080p" | "1440p" | "native";

export const RESOLUTIONS: readonly (Option<Resolution> & {
  /** Pixel budget; other window shapes get the same count. */
  pixels: number;
})[] = [
  { value: "720p", label: "720p", pixels: 1280 * 720, note: "Lightest · for integrated graphics" },
  { value: "1080p", label: "1080p", pixels: 1920 * 1080, note: "Default" },
  { value: "1440p", label: "1440p", pixels: 2560 * 1440, note: "Sharper · needs a stronger GPU" },
  { value: "native", label: "Native", pixels: Infinity, note: "Every pixel of your screen" },
];

/** Glare around very bright light: the sun, drive plumes, the brightest stars. */
export type Bloom = "off" | "subtle" | "strong";

export const BLOOMS: readonly (Option<Bloom> & {
  /** Share of each pixel's light that spreads out. */
  strength: number;
  /** How far the sun's glare reaches; 1 is the default look. */
  glare: number;
})[] = [
  {
    value: "off",
    label: "Off",
    strength: 0,
    glare: 0.5,
    note: "Crisp · a tight glow on the sun only",
  },
  { value: "subtle", label: "Subtle", strength: 0.02, glare: 1, note: "Default" },
  { value: "strong", label: "Strong", strength: 0.05, glare: 1.6, note: "Cinematic glare" },
];

/** Shadow resolution and the detail of the light shafts through the dust. */
export type Lighting = "low" | "high";

export const LIGHTINGS: readonly Option<Lighting>[] = [
  { value: "low", label: "Low", note: "Softer shadows, coarser light shafts · lighter" },
  { value: "high", label: "High", note: "Default" },
];

export const DEFAULT_SETTINGS: Settings = {
  resolution: "1080p",
  bloom: "subtle",
  lighting: "high",
  volume: 0.7,
  muted: false,
  shake: null,
};

const reducedMotion =
  typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : null;

/** Whether the cab shakes: as the player chose, or not at all if their system asks for less motion. */
export function cabShakes({ shake }: Settings): boolean {
  return shake ?? !reducedMotion?.matches;
}

const STORAGE_KEY = "space-sim.settings";

export function renderPixels(resolution: Resolution): number {
  return RESOLUTIONS.find((r) => r.value === resolution)?.pixels ?? 1920 * 1080;
}

export function bloomLevel(bloom: Bloom): { strength: number; glare: number } {
  return BLOOMS.find((b) => b.value === bloom) ?? { strength: 0, glare: 1 };
}

export function loadSettings(): Settings {
  try {
    const saved = (JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") ??
      {}) as Partial<Settings>;
    // Anything missing or unknown (an older save, a removed option) falls back to the default.
    const pick = <T extends string>(
      options: readonly Option<T>[],
      value: T | undefined,
      fallback: T,
    ) => (options.some((o) => o.value === value) ? value! : fallback);
    return {
      resolution: pick(RESOLUTIONS, saved.resolution, DEFAULT_SETTINGS.resolution),
      bloom: pick(BLOOMS, saved.bloom, DEFAULT_SETTINGS.bloom),
      lighting: pick(LIGHTINGS, saved.lighting, DEFAULT_SETTINGS.lighting),
      volume:
        typeof saved.volume === "number" && saved.volume >= 0 && saved.volume <= 1
          ? saved.volume
          : DEFAULT_SETTINGS.volume,
      muted: typeof saved.muted === "boolean" ? saved.muted : DEFAULT_SETTINGS.muted,
      shake: typeof saved.shake === "boolean" ? saved.shake : DEFAULT_SETTINGS.shake,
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
