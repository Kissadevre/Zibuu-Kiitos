import { definePreset } from "@primeuix/themes";
import Aura from "@primeuix/themes/aura";
import type { ITheme } from "@xterm/xterm";

export const colors = {
  primary: {
    50: "#effbff",
    100: "#d9f5ff",
    200: "#b2ebff",
    300: "#88dfff",
    400: "#5bcefa",
    500: "#35b6e7",
    600: "#168bb8",
    700: "#176585",
    800: "#17536e",
    900: "#16465d",
    950: "#082b40",
  },
  surface: {
    0: "#ffffff",
    50: "#f8fbff",
    100: "#edf2fa",
    200: "#d8e0ee",
    300: "#b3bfd5",
    400: "#8c94ad",
    500: "#5b6584",
    600: "#414d70",
    700: "#2a3657",
    800: "#1b2744",
    900: "#111831",
    950: "#080d22",
  },
  ink: "#08143b",
  primaryDark: "#74d8ff",
  secondary: "#f5a9b8",
  secondaryDark: "#ffb5c8",
  accent: "#a78bfa",
  accentDark: "#b9a5ff",
  textDark: "#f7f9ff",
  up: "#22c55e",
  upLight: "#16a34a",
  upPastel: "#a8e6cf",
  upInk: "#205443",
  warning: "#f59e0b",
  warningLight: "#b45309",
  warningPastel: "#ffe6a7",
  warningInk: "#614900",
  danger: "#ef4444",
  dangerLight: "#dc2626",
  dangerPastel: "#f5b6c2",
  dangerInk: "#702d3d",
  pausedPastel: "#d8d3f2",
  pausedInk: "#423d63",
  infoPastel: "#a7e3fa",
  infoInk: "#185269",
  zabbix: ["#97aab3", "#7499ff", "#ffc859", "#ffa059", "#e97659", "#e45959"],
};
export const radii = { control: "8px", card: "12px", welcome: "24px" };
export const fonts = {
  ui: '"Nunito Sans", sans-serif',
  mono: '"JetBrains Mono", monospace',
};
export const preset = definePreset(Aura, {
  primitive: {
    borderRadius: {
      sm: radii.control,
      md: radii.control,
      lg: radii.card,
      xl: radii.card,
    },
  },
  semantic: {
    primary: colors.primary,
    colorScheme: {
      light: {
        surface: colors.surface,
        primary: {
          color: colors.primary[400],
          contrastColor: colors.ink,
          hoverColor: colors.primary[300],
          activeColor: colors.primary[500],
        },
        highlight: { background: colors.primary[100], color: colors.ink },
      },
      dark: {
        surface: colors.surface,
        primary: {
          color: colors.primaryDark,
          contrastColor: colors.ink,
          hoverColor: colors.primary[200],
          activeColor: colors.primary[400],
        },
        highlight: { background: colors.surface[700], color: colors.textDark },
      },
    },
  },
});
export const terminalThemes: Record<string, ITheme> = {
  "zibuu-night": {
    background: colors.surface[950],
    foreground: colors.textDark,
    cursor: colors.primaryDark,
    selectionBackground: "#74d8ff4d",
    black: colors.surface[900],
    red: colors.danger,
    green: colors.up,
    yellow: colors.warning,
    blue: colors.primaryDark,
    magenta: colors.accentDark,
    cyan: "#5eead4",
    white: "#d8e0ee",
    brightBlack: colors.surface[400],
    brightRed: "#f87171",
    brightGreen: "#86efac",
    brightYellow: "#fde68a",
    brightBlue: "#b2ebff",
    brightMagenta: "#d8b4fe",
    brightCyan: "#99f6e4",
    brightWhite: "#ffffff",
  },
  dracula: {
    background: "#282a36",
    foreground: "#f8f8f2",
    cursor: "#f8f8f2",
    selectionBackground: "#44475a",
    black: "#21222c",
    red: "#ff5555",
    green: "#50fa7b",
    yellow: "#f1fa8c",
    blue: "#bd93f9",
    magenta: "#ff79c6",
    cyan: "#8be9fd",
    white: "#f8f8f2",
  },
  solarized: {
    background: "#002b36",
    foreground: "#839496",
    cursor: "#93a1a1",
    selectionBackground: "#073642",
    black: "#073642",
    red: "#dc322f",
    green: "#859900",
    yellow: "#b58900",
    blue: "#268bd2",
    magenta: "#d33682",
    cyan: "#2aa198",
    white: "#eee8d5",
  },
  light: {
    background: "#f8fbff",
    foreground: colors.ink,
    cursor: colors.primary[700],
    selectionBackground: colors.primary[100],
    black: colors.ink,
    red: colors.dangerLight,
    green: colors.upLight,
    yellow: colors.warningLight,
    blue: colors.primary[700],
    magenta: "#7c3aed",
    cyan: "#0e7490",
    white: colors.surface[200],
  },
};
export function applyAppearance(theme: string, density = "comfortable") {
  document.documentElement.classList.toggle(
    "dark",
    theme === "dark" ||
      (theme === "system" &&
        matchMedia("(prefers-color-scheme: dark)").matches),
  );
  document.documentElement.dataset.density = density;
}
