/** @type {import('tailwindcss').Config} */
// Content must list apps/ and lib/ directly, not rely on render.js (the bundle
// built from them) matching "./*.js" — that made the CSS build depend on build
// order. Every theme key below has a call site; add none speculatively.
//
// Colors mirror src/styles/tokens.css, so a utility class and a var() land on
// the same value. accent.green / accent.red are gone: the tracker now names its
// states in CSS (.status-*) instead of reaching for a pure #ff0000.
module.exports = {
  content: [
    "./*.html",
    "./apps/**/*.{ts,js}",
    "./lib/**/*.{ts,js}",
    "./src/**/*.{ts,js}",
    "./*.{ts,js}",
  ],
  theme: {
    extend: {
      colors: {
        text: {
          primary: "oklch(0.93 0.006 265)",
          secondary: "oklch(0.66 0.01 265)",
          dim: "oklch(0.48 0.01 265)",
        },
        accent: {
          DEFAULT: "oklch(0.78 0.14 250)",
        },
        border: {
          DEFAULT: "oklch(0.3 0.012 265)",
        },
      },
      fontFamily: {
        sans: [
          "ui-sans-serif",
          "-apple-system",
          "BlinkMacSystemFont",
          "Segoe UI",
          "Inter",
          "sans-serif",
        ],
        mono: ["IBM Plex Mono", "ui-monospace", "monospace"],
      },
      fontSize: {
        xs: ["0.75rem", { lineHeight: "1rem" }],
      },
    },
  },
  plugins: [],
};
