/**
 * Shared plumbing for every OG card.
 *
 * The five card renderers (`post-image`, `post-story`, `profile-image`,
 * `replay-image`, `stat-card`) each carried their own byte-identical copy of the
 * font loader, the avatar fetcher, the text helpers and the palette. That was
 * not only five copies of the logic — each copy owned its own module-level
 * cache, so a process that rendered all five card types loaded the two
 * font faces five times and held five copies of them (plus five separate 200-entry
 * avatar LRUs) resident for the life of the process. Sharing the module shares
 * the caches, which is the point.
 */

import { loadOgImage } from '@/lib/og/media.server';
import { siteFontFaces } from '@/lib/og/fonts.server';

/* -------------------------------------------------------------------------- */
/* Fonts                                                                      */
/* -------------------------------------------------------------------------- */

/**
 * The site's faces, read from disk by `./fonts.server`. Kept async so the renderers' `await loadFonts()` call sites do
 * not change, and so a missing file is a rejected render rather than an import-time crash.
 */
export async function loadFonts(): Promise<void> {
  siteFontFaces();
}

/** The `fonts` of a card. */
export function cardFonts() {
  return siteFontFaces();
}

/* -------------------------------------------------------------------------- */
/* Avatars                                                                    */
/* -------------------------------------------------------------------------- */

/**
 * The largest an avatar is drawn on any card (the profile card's 52 × `SCALE`),
 * rounded up to the next power of two. One size for every caller, because the
 * point of a shared cache is that the profile card and the post card resolve
 * the same author to the same bytes.
 */
const AVATAR_PX = 128;

/**
 * An author's avatar as a `data:` URI, or null when it can't be resolved.
 *
 * This used to `safeFetch` the URL as stored, which meant it only ever worked
 * for the OAuth avatars and the CDN form: an uploaded avatar is stored as the
 * local proxy path `/api/profile/avatar/<file>`, and an https-only,
 * absolute-only guard rejects that — so every user who had actually set an
 * avatar rendered as their initial, and did so *only* on the deployments
 * without a CDN, which is the one place nobody looks at an unfurl. Going
 * through `loadOgImage` reads those out of object storage directly and
 * normalises the result to a PNG at one known size, so the format the user
 * happened to upload (webp, avif) stops being the renderer's problem.
 */
export async function fetchAvatarDataUri(url: string | null | undefined): Promise<string | null> {
  const image = await loadOgImage(url, {
    width: AVATAR_PX,
    height: AVATAR_PX,
    fit: 'cover',
    // Avatars are drawn inside a circular clip, so their own transparency has
    // to survive to the composite.
    alpha: true,
  });
  return image?.src ?? null;
}

/* -------------------------------------------------------------------------- */
/* Text + palette                                                             */
/* -------------------------------------------------------------------------- */

/**
 * Member text as a card draws it. Emoji and non-Latin text used to be stripped
 * here because the renderer had no face for them; `card.server` now loads Twemoji
 * for emoji (`fallback-glyphs.server`; a script the site's face lacks draws as a box), so this only collapses
 * runs of whitespace (a card line has no use for a blank line or a tab).
 */
export function cardText(s: string): string {
  return s.replace(/\s{2,}/g, ' ');
}

const graphemes = new Intl.Segmenter('en', { granularity: 'grapheme' });

/**
 * At most `n` characters, ending in an ellipsis when cut. Counted in graphemes, so
 * a cut never splits an emoji (a ZWJ family, a flag) or a surrogate pair into a box.
 */
export function truncate(s: string, n: number): string {
  const t = s.trim();
  if (t.length <= n) return t;
  const parts = Array.from(graphemes.segment(t), (g) => g.segment);
  return parts.length > n ? `${parts.slice(0, n - 1).join('').trimEnd()}…` : t;
}

/* -------------------------------------------------------------------------- */
/* Palette + scale                                                            */
/* -------------------------------------------------------------------------- */

/**
 * The card palette: the Day edition (design.md §2, `app/globals/tokens-themes.css`), restated by hand because a card has
 * no stylesheet. `lib/og/__tests__/frame.test.ts` holds these equal to the `:root` block.
 */
export const CANVAS = '#efeeea'; // --site-bg: the page
export const SURFACE = '#ffffff'; // --site-surface: the panel, a stat pill
export const INK = '#0f1012'; // --site-text
export const MUTED = '#5b5e64'; // --site-text-muted
/** There is no lighter grey for text: the dimmest text is the muted ink. */
export const DIM = MUTED;
export const ACCENT = '#b33507'; // --site-accent: the signal, once or twice on a card
export const ACCENT_FG = '#ffffff'; // --site-accent-fg
export const HAIRLINE = '#d9d6cf'; // --site-border: rules, rims, the fine ticks
export const EDGE = '#7d8088'; // --site-edge: the tall ticks
export const WELL = '#e6e4df'; // --site-bg-subtle: picture placeholder, quoted fragment
export const SUCCESS = '#136b32'; // --site-success: a gain (RMexcHange trade cards)
export const DANGER = '#c40016'; // --site-danger: a loss

/**
 * Everything geometric on a card is a site token times this.
 *
 * A 1200×630 card is displayed at roughly half that in every unfurl that
 * matters (Discord ~500px, Twitter ~600px, iMessage ~340px), so a 20px radius
 * and a 1px hairline drawn at card scale would arrive at the viewer as 10px and half
 * a pixel. Doubling the tokens means the card lands on the *rendered* value the
 * design specifies.
 */
export const SCALE = 2;
export const RADIUS_POOL = 28 * SCALE; // --site-radius-pool: the panel
export const RADIUS_CARD = 20 * SCALE; // --site-radius-card: the panel's picture, a plate
export const RADIUS = 10 * SCALE; // --site-radius: a tile in a grid, a quoted fragment
export const RADIUS_PILL = 999; // --site-radius-pill
export const HAIRLINE_W = 1 * SCALE; // a 1px rule
