/**
 * Theme Studio — the closed token contract (§14 of the Liquid Glass v2 optics
 * plan). A user theme is a **fixed, versioned map of colors + numbers** — never
 * CSS strings — so applying/publishing one can't inject styles or content. The
 * zod schema is `.strict()`, so unknown keys are rejected. Client-safe: used by
 * the editor, the runtime applier, and the API.
 *
 * **v2 — themes are tints of the glass (§14.1).** A theme supplies the scene
 * colors (`canvasBase` + three aurora `glow*`), the material tint (`tint` +
 * `tintAlpha` + `glintStrength`), and ink/accent, and the SYSTEM owns the glass
 * geometry (blur tiers, bevel, shadow composition, aurora keyframes, glint
 * mechanics). `themeCssVars()` derives the full `--site-*` contract from those
 * few knobs — so every user theme is automatically a correct glass tint and
 * future optics upgrades apply to every sold theme retroactively.
 *
 * v1 maps (9 flat colors + radius) **upcast on read** (`upcastTokens`, in
 * `./tokens-schema`) so existing drafts and purchases keep working — never a
 * breaking reject.
 */
import { parseHex, toHex, relativeLuminance, contrastRatio } from '@/lib/appearance/contrast';
import { clamp01 } from '@/lib/core/math';

export const THEME_TOKENS_VERSION = 2 as const;

// NOTE — this module must stay zod-free (the schemas live in
// `@/lib/themes/tokens-schema`, which imports FROM here). `Providers.tsx` needs
// exactly one binding from this file, `clearThemeTokens`, on every page. Because
// zod builds its schemas by CALLING `z.object(...)` at module scope, rolldown
// cannot treat those as side-effect-free and drop them, so that one import used
// to pull **69.7 KB of zod** onto the client critical path of every route to
// validate an optional localStorage blob. Keep validation on the other side of
// the split; only the theme studio and the API need it.

// tintAlpha clamps (§14.1): 0.04–0.30 on a dark base; up to 0.65 when canvasBase
// luminance is high (a bright frost over a bright scene needs more body to read).
export const TINT_ALPHA_MIN = 0.04;
export const TINT_ALPHA_MAX_DARK = 0.3;
export const TINT_ALPHA_MAX_LIGHT = 0.65;
/** The luminance above which canvasBase counts as a "light" scene. */
const LIGHT_CANVAS_LUMINANCE = 0.5;

/** The luminance-dependent tintAlpha ceiling for a base color (§14.1). */
export function maxTintAlpha(canvasBase: string): number {
  return relativeLuminance(canvasBase) >= LIGHT_CANVAS_LUMINANCE ? TINT_ALPHA_MAX_LIGHT : TINT_ALPHA_MAX_DARK;
}

/** Clamp a tint alpha into the luminance-dependent legal range for a base color. */
export function clampTintAlpha(alpha: number, canvasBase: string): number {
  return Math.min(Math.max(alpha, TINT_ALPHA_MIN), maxTintAlpha(canvasBase));
}

/**
 * The v2 token contract. Declared structurally rather than inferred from the zod
 * schema so this module carries no zod (see the note at the top of the file);
 * `tokens-schema.ts` pins its schema to this type, so the two cannot drift.
 */
export interface ThemeTokens {
  v: typeof THEME_TOKENS_VERSION;
  // The scene — base + three aurora glows (the radial GEOMETRY is a fixed
  // system template; the theme only colors it).
  canvasBase: string;
  glow1: string;
  glow2: string;
  glow3: string;
  // The material — one tint color + alpha + rim/glint strength.
  tint: string;
  tintAlpha: number;
  glintStrength: number;
  // Ink & accent (as v1).
  text: string;
  textMuted: string;
  border: string;
  accent: string;
  accentFg: string;
  radius: number;
}

/** The v1 contract (still parsed on read, then upcast — never written anew). */
export interface ThemeTokensV1 {
  v: 1;
  bg: string;
  surface: string;
  surfaceHover: string;
  text: string;
  textMuted: string;
  border: string;
  accent: string;
  accentFg: string;
  radius: number;
}

/** A sensible starting palette (Glass-Dark-ish) for a new draft. */
export const DEFAULT_THEME_TOKENS: ThemeTokens = {
  v: THEME_TOKENS_VERSION,
  canvasBase: '#0d1b2e',
  glow1: '#568cff',
  glow2: '#aa6cff',
  glow3: '#34d0bc',
  tint: '#ffffff',
  tintAlpha: 0.1,
  glintStrength: 1,
  text: '#f4f8ff',
  textMuted: '#c4d2ea',
  border: '#2b3d59',
  accent: '#6cc9ff',
  accentFg: '#042a41',
  radius: 18,
};

// ── color math (pure; deterministic hex/rgba, no color-mix) ──────────────────

/** rgba() string for a hex color at a given alpha. */
function rgba(hexColor: string, alpha: number): string {
  const { r, g, b } = parseHex(hexColor);
  return `rgba(${r}, ${g}, ${b}, ${Math.round(clamp01(alpha) * 1000) / 1000})`;
}

/** Linear-RGB-ish blend of two hex colors, `t` of `b` into `a`. Returns hex. */
function mix(a: string, b: string, t: number): string {
  const ca = parseHex(a);
  const cb = parseHex(b);
  const k = clamp01(t);
  return toHex({
    r: ca.r + (cb.r - ca.r) * k,
    g: ca.g + (cb.g - ca.g) * k,
    b: ca.b + (cb.b - ca.b) * k,
  });
}

/** Composite a translucent `top` (at `alpha`) over an opaque `bottom`; hex out. */
function over(top: string, alpha: number, bottom: string): string {
  const ct = parseHex(top);
  const cb = parseHex(bottom);
  const k = clamp01(alpha);
  const ch = (t: number, b: number): number => t * k + b * (1 - k);
  return toHex({
    r: ch(ct.r, cb.r),
    g: ch(ct.g, cb.g),
    b: ch(ct.b, cb.b),
  });
}

// ── derivation (§14.1) ───────────────────────────────────────────────────────

/** The glow with the highest luminance — the brightest region of the canvas. */
function brightestGlow(t: ThemeTokens): string {
  return [t.glow1, t.glow2, t.glow3].reduce((a, b) => (relativeLuminance(b) > relativeLuminance(a) ? b : a));
}

/**
 * The effective surface a body of text sits on: the glass tint composited over
 * the brightest aurora glow over the base. This is the worst-case legibility
 * backdrop the §14.3 contrast gate checks `text`/`textMuted` against.
 */
export function effectiveTextBackdrop(t: ThemeTokens): string {
  const glowLit = over(brightestGlow(t), 0.3, t.canvasBase); // radial stop ~0.30
  return over(t.tint, t.tintAlpha, glowLit);
}

/**
 * Derive the `--site-*` contract from the closed token map (§14.1). Only Steel's section-2 names are written: the
 * glass, jelly, arc, shadow, canvas and aurora tokens the v2 map used to derive are gone (Steel T3), as are
 * `--site-surface-opaque`, `--site-border-bright`, `--site-text-dim` and `--site-accent-dim` (Appendix A). The map's
 * material field `glintStrength` is still accepted so stored themes keep parsing, and is unused; `tintAlpha` now
 * sets how strongly the tint shows in the surfaces, which are composited onto the base so they are opaque.
 *
 * The glows are the one exception to flat (R1 amendment, owner 2026-11-17): a bought theme keeps its colours as two
 * quiet gradients, so it reads as itself without leaving Steel. `--site-theme-wash` is a faint glow wash over the
 * whole page ground, held to the viewport as it scrolls (each glow at most 22% opacity, under the 30% the contrast gate already
 * assumes), and `--site-accent-fill` is a gentle 135deg sheen across the ink-primary button, from the accent into the
 * accent with a third of `glow2` mixed in. The sheen is dropped (`none`) when its far end would take `accentFg` below
 * AA, so the gradient can never cost a button its legibility. With no user theme neither variable is set and the
 * consumers fall back to the flat page.
 */
/**
 * The hover fill and picture placeholder. It used to be 8% of the tint over the canvas, and every light theme's tint
 * is white: on Paper, Mint, Sundial, Latte and Newsprint it came out at 1.01:1 against the page, so a ghost button had
 * no visible hover and a placeholder no edge. 5% ink over the canvas is the step Steel's own editions take (Day
 * #fafafa -> #f0f2f4, Night #0b0d10 -> #161a1f) and always shows, because the ink contrasts the canvas (A1). Whichever
 * of the two stands further from the canvas wins, so a dark theme whose tint already showed keeps its fill.
 */
function bgSubtle(t: ThemeTokens): string {
  const fromTint = over(t.tint, 0.08, t.canvasBase);
  const fromInk = over(t.text, 0.05, t.canvasBase);
  return contrastRatio(fromTint, t.canvasBase) >= contrastRatio(fromInk, t.canvasBase) ? fromTint : fromInk;
}

/** How light a colour is to the eye: the L of OKLCH, 0 to 1. */
function lightness(hex: string): number {
  const n = Number.parseInt(hex.slice(1), 16);
  const [r, g, b] = [n >> 16, (n >> 8) & 255, n & 255].map((byte) => {
    const s = byte / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
}

/** How light a page's own colour is, mixed into that ground: near it, and further off on paper than on a dark page. */
function groundLightness(canvasBase: string): number {
  const l = lightness(canvasBase);
  return 0.36 + (l < 0.5 ? 0.3 : 0.46) * l;
}

export function themeCssVars(tokens: ThemeTokens): Record<string, string> {
  const t = tokens;

  // Surfaces — the tint composited onto the base, so every surface is opaque (R1: no translucency; an overlay over
  // content must stay readable). Same rising strength the v2 map used.
  const surface = over(t.tint, t.tintAlpha, t.canvasBase);
  const surfaceHover = over(t.tint, Math.min(t.tintAlpha * 1.7, 0.9), t.canvasBase);
  const surfaceActive = over(t.tint, Math.min(t.tintAlpha * 2.4, 0.95), t.canvasBase);

  return {
    '--site-bg': t.canvasBase,
    '--site-bg-subtle': bgSubtle(t),
    '--site-surface': surface,
    '--site-surface-hover': surfaceHover,
    '--site-surface-active': surfaceActive,
    '--site-border': t.border,
    '--site-text': t.text,
    '--site-text-muted': t.textMuted,
    '--site-accent': t.accent,
    '--site-accent-fg': t.accentFg,
    '--site-accent-hover': `color-mix(in oklab, ${t.accent} 82%, #000)`,
    '--site-radius': `${t.radius}px`,
    '--site-radius-sm': `${Math.round(t.radius * 0.66)}px`,
    '--site-theme-wash': themeWash(t),
    '--site-accent-fill': accentFill(t),
    '--site-theme-edge': themeEdge(t),
    '--site-theme-ramp-top': `linear-gradient(to bottom, ${themeEdge(t)}, transparent)`,
    '--site-theme-ramp-bottom': `linear-gradient(to top, ${themeEdge(t)}, transparent)`,
    // What page grounds and the planet are mixed from (tokens-themes.css, THE THEME'S COLOURS).
    '--site-glow-1': t.glow1,
    '--site-glow-2': t.glow2,
    '--site-glow-3': t.glow3,
    '--site-glow-4': t.accent,
    '--site-ground-l': groundLightness(t.canvasBase).toFixed(3),
  };
}

/** A faint wash of the three glows behind the whole page ground, held to the viewport (R1 amendment). */
function themeWash(t: ThemeTokens): string {
  return [
    `radial-gradient(60% 55% at 0% 0%, ${rgba(t.glow1, 0.22)}, transparent 70%)`,
    `radial-gradient(55% 50% at 100% 0%, ${rgba(t.glow2, 0.18)}, transparent 70%)`,
    `radial-gradient(70% 45% at 50% 100%, ${rgba(t.glow3, 0.12)}, transparent 70%)`,
  ].join(', ');
}

/**
 * The ONE flat colour for Safari's strips, iOS only (base-interaction.css), and the colour the page's first and last rows
 * ramp from. At rest the strips behind the status bar and the floating tab bar are OUTSIDE the document (the probes in
 * scripts/ios-sim/probes: the document's first row sits at the strip's edge, a fixed layer cannot reach into the strip),
 * and Safari fills them with a single flat colour taken from <body>'s background-color; only scrolled content passes
 * under the bars. So the gradient cannot reach the strips at rest.
 *
 * This colour is the page ground, `canvasBase`. It used to be the average of the wash along the top and bottom edges,
 * but the wash is stretched over the whole document and each glow fades to nothing, so away from the document's two ends
 * the page IS the ground. A strip tinted with the glow average was a different colour from the page under it, and showed
 * as a line above the tab bar whenever you scrolled (measured on a device and in the simulator: the strip was about 5
 * levels darker than the page). The ramps still start the first and last rows at exactly the strip colour and ramp into
 * the wash, so the page meets each strip with no line at rest either.
 */
function themeEdge(t: ThemeTokens): string {
  return t.canvasBase;
}

/** The ink-primary sheen: accent into accent-plus-a-third-of-glow2, or `none` if that would fail AA. */
function accentFill(t: ThemeTokens): string {
  const end = over(t.glow2, 0.35, t.accent);
  if (contrastRatio(t.accentFg, end) < 4.5) return 'none';
  return `linear-gradient(135deg, ${t.accent}, ${end})`;
}

/** The `--site-*` variable NAMES a theme sets (so a removal can clear them all). */
export const THEME_VAR_NAMES: readonly string[] = Object.keys(themeCssVars(DEFAULT_THEME_TOKENS));

/**
 * A derived, cacheable blob for site-wide runtime application (§14.1): the id,
 * the solid document background (`canvasBase`, for the browser bar / no-flash),
 * and the pre-derived `--site-*` vars. Persisted under `rmh-user-theme` so the
 * no-flash script can paint the theme before hydration.
 */
export interface AppliedUserTheme {
  id: string;
  bg: string;
  vars: Record<string, string>;
  /**
   * The derivation version that produced `vars` (THEME_DERIVATION_VERSION). The cache holds derived values only, so
   * when the derivation changes (the R1-amendment gradients, opaque surfaces) an older cache keeps painting the old
   * look on every page. Providers re-derives a cache whose stamp is missing or older.
   */
  dv?: number;
}

/** Bump when `themeCssVars` changes what it emits, so every cached applied theme is re-derived once. */
export const THEME_DERIVATION_VERSION = 9;

/** True when a cached applied theme was derived by an older (or unstamped) derivation. */
export function isStaleAppliedTheme(theme: AppliedUserTheme): boolean {
  return theme.dv !== THEME_DERIVATION_VERSION;
}

export function deriveAppliedTheme(id: string, tokens: ThemeTokens): AppliedUserTheme {
  return {
    id,
    bg: tokens.canvasBase,
    vars: themeCssVars(tokens),
    dv: THEME_DERIVATION_VERSION,
  };
}

/** Clear every `--site-*` a theme sets, restoring the underlying theme cascade. */
export function clearThemeTokens(el: HTMLElement): void {
  for (const name of THEME_VAR_NAMES) el.style.removeProperty(name);
}

/**
 * A transient site-wide preview (try-before-buy / preview-on-site) — the applied
 * blob plus optional storefront metadata the floating confirm bar shows (name,
 * price, whether a Buy action applies). Runtime application only reads `vars`/`bg`.
 */
export interface AppliedUserThemePreview extends AppliedUserTheme {
  name?: string;
  priceCoins?: number | null;
  purchasable?: boolean;
}

// ── v1 → v2 upcast (§14.1) ───────────────────────────────────────────────────

/**
 * Deterministic v1 → v2 conversion (§14.1): glows are derived from accent/bg
 * mixes, the tint keeps the v1 surface color, and tintAlpha comes from the v1
 * surface-vs-bg luminance delta (clamped to the base's legal range). Ink/accent
 * carry over 1:1. Pure and reversible enough for a round-trip test.
 */
export function upcastV1(v1: ThemeTokensV1): ThemeTokens {
  const delta = Math.abs(relativeLuminance(v1.surface) - relativeLuminance(v1.bg));
  return {
    v: THEME_TOKENS_VERSION,
    canvasBase: v1.bg,
    glow1: mix(v1.bg, v1.accent, 0.35),
    glow2: mix(v1.bg, v1.accent, 0.2),
    glow3: mix(v1.bg, v1.surface, 0.5),
    tint: v1.surface,
    tintAlpha: clampTintAlpha(0.1 + delta * 1.5, v1.bg),
    glintStrength: 1,
    text: v1.text,
    textMuted: v1.textMuted,
    border: v1.border,
    accent: v1.accent,
    accentFg: v1.accentFg,
    radius: v1.radius,
  };
}

// ── contrast gate (§14.3) — pure math, shared by editor + publish API ─────────
const AA = 4.5;
const AA_LARGE = 3;

export interface ThemeLintIssue {
  pair: string;
  ratio: number;
  need: number;
}

/**
 * The failing WCAG contrast pairs for a theme (empty = passes the gate). Checks
 * text/muted against the glass tint over the brightest glow (the worst-case
 * legible backdrop) and accentFg against accent (§14.3).
 */
export function lintThemeContrast(tokens: ThemeTokens): ThemeLintIssue[] {
  const backdrop = effectiveTextBackdrop(tokens);
  const checks: {
    pair: string;
    a: string;
    b: string;
    need: number;
  }[] = [
    {
      pair: 'text-on-glass',
      a: tokens.text,
      b: backdrop,
      need: AA,
    },
    {
      pair: 'muted-on-glass',
      a: tokens.textMuted,
      b: backdrop,
      need: AA_LARGE,
    },
    {
      pair: 'accentFg-on-accent',
      a: tokens.accentFg,
      b: tokens.accent,
      need: AA,
    },
  ];
  const issues: ThemeLintIssue[] = [];
  for (const c of checks) {
    const ratio = Math.round(contrastRatio(c.a, c.b) * 10) / 10;
    if (ratio < c.need)
      issues.push({
        pair: c.pair,
        ratio,
        need: c.need,
      });
  }
  return issues;
}

/** True when a theme clears every AA pair — the publish gate (editor + server). */
export function canPublish(tokens: ThemeTokens): boolean {
  return lintThemeContrast(tokens).length === 0;
}

export const THEME_PRICE_MIN = 200;
export const THEME_PRICE_MAX = 5000;

export interface UserThemeView {
  id: string;
  name: string;
  tokens: ThemeTokens;
  status: string;
  priceCoins: number | null;
  sales: number;
  author?: {
    name: string | null;
    handle: string | null;
  };
  owned?: boolean;
  isAuthor?: boolean;
}
