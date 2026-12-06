import { createDarkTheme, createLightTheme, type BrandVariants } from "@fluentui/react-components";

export const appearanceColors = {
  blue: { label: "Blue", fill: "#006fbe", dark: "#86c8ff" },
  sky: { label: "Sky", fill: "#08758f", dark: "#82d5f0" },
  cobalt: { label: "Cobalt", fill: "#3457ab", dark: "#a7b8ff" },
  navy: { label: "Navy", fill: "#28446f", dark: "#9eb5d9" },
  teal: { label: "Teal", fill: "#087267", dark: "#77dacb" },
  mint: { label: "Mint", fill: "#26765b", dark: "#9fe5c8" },
  green: { label: "Green", fill: "#2f733f", dark: "#9cdda9" },
  forest: { label: "Forest", fill: "#245636", dark: "#81ba91" },
  olive: { label: "Olive", fill: "#646d20", dark: "#c6d784" },
  indigo: { label: "Indigo", fill: "#4e48a4", dark: "#b2a9f9" },
  violet: { label: "Violet", fill: "#7350ae", dark: "#c7abff" },
  plum: { label: "Plum", fill: "#7f427c", dark: "#d9a8d8" },
  rose: { label: "Rose", fill: "#a33864", dark: "#ffabd0" },
  raspberry: { label: "Raspberry", fill: "#983c82", dark: "#f39ad8" },
  red: { label: "Red", fill: "#b13a35", dark: "#ff9e94" },
  copper: { label: "Copper", fill: "#a34a27", dark: "#eea781" },
  amber: { label: "Amber", fill: "#8d500b", dark: "#ffc37d" },
  slate: { label: "Slate", fill: "#526579", dark: "#b5c5d9" },
} as const;

export type AppearanceColor = keyof typeof appearanceColors;

export interface AppearancePreferences {
  mode: "light" | "dark";
  iconColor: AppearanceColor;
  accentColor: AppearanceColor;
}

export const defaultAppearance: AppearancePreferences = {
  mode: "light",
  iconColor: "blue",
  accentColor: "blue",
};

const storageKey = "rollcall.appearance";

function isAppearanceColor(value: unknown): value is AppearanceColor {
  return typeof value === "string" && Object.prototype.hasOwnProperty.call(appearanceColors, value);
}

export function readAppearance(): AppearancePreferences {
  try {
    const value = JSON.parse(localStorage.getItem(storageKey) ?? "null") as Partial<AppearancePreferences> | null;
    if (value && typeof value === "object") {
      return {
        mode: value.mode === "dark" ? "dark" : "light",
        iconColor: isAppearanceColor(value.iconColor) ? value.iconColor : defaultAppearance.iconColor,
        accentColor: isAppearanceColor(value.accentColor) ? value.accentColor : defaultAppearance.accentColor,
      };
    }
  } catch {
    // Use the defaults when storage is unavailable or preferences are invalid.
  }
  return defaultAppearance;
}

export function saveAppearance(appearance: AppearancePreferences) {
  try {
    localStorage.setItem(storageKey, JSON.stringify(appearance));
  } catch {
    // Appearance still applies for the current window if storage is unavailable.
  }
}

function mix(color: string, level: number) {
  const target = level < 80 ? 0 : 255;
  const weight = level < 80 ? (80 - level) / 80 : (level - 80) / 90;
  return "#" + [1, 3, 5].map((offset) => {
    const channel = parseInt(color.slice(offset, offset + 2), 16);
    return Math.round(channel + (target - channel) * weight).toString(16).padStart(2, "0");
  }).join("");
}

export function accentValues(appearance: AppearancePreferences) {
  const accent = appearanceColors[appearance.accentColor];
  const icon = appearanceColors[appearance.iconColor];
  return {
    fill: accent.fill,
    foreground: appearance.mode === "dark" ? accent.dark : accent.fill,
    icon: appearance.mode === "dark" ? icon.dark : icon.fill,
    hover: mix(accent.fill, 70),
    pressed: mix(accent.fill, 60),
  };
}

export function createAppearanceTheme(appearance: AppearancePreferences) {
  const accent = accentValues(appearance);
  const palette = Object.fromEntries(
    Array.from({ length: 16 }, (_, index) => {
      const level = (index + 1) * 10;
      return [level, mix(accent.fill, level)];
    }),
  ) as BrandVariants;
  const theme = appearance.mode === "dark" ? createDarkTheme(palette) : createLightTheme(palette);
  return {
    ...theme,
    colorNeutralForeground1: "var(--rc-text-primary)",
    colorNeutralForeground2: "var(--rc-text-secondary)",
    colorNeutralBackground1: "var(--rc-surface-card)",
    colorBrandBackground: accent.fill,
    colorBrandBackgroundHover: accent.hover,
    colorBrandBackgroundPressed: accent.pressed,
    colorBrandBackgroundSelected: accent.hover,
    colorBrandForeground1: accent.foreground,
    colorBrandForegroundLink: accent.foreground,
    colorCompoundBrandForeground1: accent.foreground,
    colorCompoundBrandBackground: accent.foreground,
    colorCompoundBrandStroke: accent.foreground,
    fontFamilyBase: "var(--rc-font-family)",
    fontSizeBase200: "13px",
    fontSizeBase300: "15px",
    lineHeightBase200: "18px",
    lineHeightBase300: "22px",
  };
}

