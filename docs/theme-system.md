# THOTH theme system

THOTH resolves application appearance in `src/lib/theme/` and writes semantic CSS custom properties to the document root. CSS variables are the authoritative runtime color source. `main.tsx` loads settings and applies the saved theme before mounting React; `useTheme` keeps the palette in sync with later settings and OS color changes in System mode.

## Tokens and component use

Use `--background`, `--surface`, `--surface-elevated`, `--surface-muted`, `--text-primary`, `--text-secondary`, `--text-muted`, `--border`, `--accent`, `--accent-foreground`, semantic status tokens, and `--interactive-*`. Tailwind aliases such as `bg-panel`, `text-paper`, `border-line`, and `text-success` map to these variables. Avoid component-local color literals except for game/source artwork and semantic data whose color has domain meaning.

Charts use `--chart-1` through `--chart-8`, `--chart-grid`, `--chart-axis`, and chart tooltip surface and border tokens. Apply series variables to chart marks and tokenized tick/tooltip styles so charts update with the active theme.

## Presets and persistence

`themePresets.ts` defines THOTH Classic, Obsidian, Midnight, Amethyst, Ember, Ivory, Arctic, and Sandstone. Every preset has dark and light values. Appearance settings use existing `app_settings` rows; absent or invalid persisted values resolve to THOTH Classic defaults. Rust validates allowed enums and six-digit HEX colors before persistence. No migration is required.

Custom accent is shared between schemes. Background, panel, elevated surface, and border overrides are saved independently for dark and light schemes. Switching mode preserves saved colors. Preset selection clears overrides. Reset palette clears the active scheme's custom values and accent; reset all restores THOTH Classic defaults.

## Derived colors and extension

Accent hover, muted, border, and interactive colors are generated from the selected accent. Supporting surface mixes and chart variants are derived in OKLCH, with RGB channels clamped on conversion. Status colors stay independent from accent. New components should use semantic Tailwind aliases or CSS variables, and charts should use `--chart-*` rather than fixed series colors.
