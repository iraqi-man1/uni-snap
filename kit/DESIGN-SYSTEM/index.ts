/** Design constants for code that needs them (most styling is CSS variables, see tokens.css). */
export const RADII = { sm: 4, md: 6, lg: 8, xl: 10, "2xl": 12 } as const;

export const SIZES = {
  button: { sm: 32, md: 36, lg: 44 },
  input: 36,
  iconButton: 36,
} as const;

export const FONTS = {
  sans: "IBM Plex Sans Arabic",
  display: "Noto Kufi Arabic",
} as const;

export const KIT_CSS = "@blueprint/design/kit.css";
