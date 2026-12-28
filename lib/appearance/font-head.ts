/** What a page's head needs to set it in the reader's faces. Used by the root route and by the pages Rust draws. */
import { FONT_ASSETS } from './font-assets.gen';
import { DEFAULT_FONTS, FONT_CATALOGUE, fontsInUse, type FontChoice } from './fonts';

/** The catalogue as the pre-paint fonts step reads it: face → sheet URL, `''` for a default in the site sheet. */
export const PREPAINT_FONTS = {
  t: Object.fromEntries(
    FONT_CATALOGUE.filter((f) => f.kind !== 'mono').map((f) => [
      f.id,
      f.id === DEFAULT_FONTS.main ? '' : FONT_ASSETS[f.id].sheet,
    ]),
  ),
  m: Object.fromEntries(
    FONT_CATALOGUE.filter((f) => f.kind === 'mono').map((f) => [
      f.id,
      f.id === DEFAULT_FONTS.mono ? '' : FONT_ASSETS[f.id].sheet,
    ]),
  ),
};

/**
 * The reader's faces for this page (lib/appearance/fonts.ts). The text faces in use get their Latin subset preloaded,
 * requested in parallel with the stylesheet rather than after it: a font declared inside a stylesheet is not
 * discoverable until that sheet has been downloaded AND parsed, and `font-display: swap` pays for the wait with a
 * fallback-to-webfont swap. Only the Latin subset is preloaded; the other subsets stay behind their `unicode-range`.
 * `crossOrigin` is REQUIRED even same-origin: fonts are fetched in CORS mode, and a preload without it is a second,
 * uncredentialed fetch instead of a warm cache hit. Mono faces are `optional` and not preloaded, as Geist Mono was not.
 *
 * The defaults (Neue Montreal and DM Mono) live in the site sheet; every other face in use links its own sheet, so a visitor fetches only
 * the faces they chose (owner, 2026-11-23).
 */
export function fontHeadLinks(fonts: FontChoice) {
  const reading = fonts.reading === 'same' ? fonts.main : fonts.reading;
  const text = [...new Set([fonts.main, reading])];
  return {
    preloads: text.map((id) => ({
      rel: 'preload',
      as: 'font',
      type: 'font/woff2',
      href: FONT_ASSETS[id].latin,
      crossOrigin: 'anonymous' as const,
    })),
    sheets: fontsInUse(fonts).map((id) => ({ rel: 'stylesheet', href: FONT_ASSETS[id].sheet })),
  };
}
