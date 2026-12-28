/**
 * The shared look of every link-preview card: **Orbit, on a 1200×630 page.**
 *
 * A card is the site's Day edition (design.md §2), built from the marks every page carries
 * (`components/shell/orbit-signature.css`):
 *
 * 1. **The field.** The warm page with its halftone dots and a faint accent light, fading as it falls.
 * 2. **The brand row**, on the field: the favicon (`brandMark`), "RMH Studios", and the kind of page in the mono face
 *    after the satellite, an accent dot.
 * 3. **The panel.** One white sheet at the pool radius with the site's soft depth. The words sit in it; a picture runs
 *    to its edges, 8px in, at the radius that keeps the corners concentric; a panel with no picture carries the
 *    planet's rings. The measuring rule runs along its foot from an accent zero mark.
 * 4. **The footer**, on the field: stat pills, at most one filled with the accent, and the address.
 *
 * Type is the site's: PP Neue Montreal at 400 and 500, titles tracked at -0.025em, DM Mono for small data, no
 * letterspaced capitals. Everything geometric goes through `SCALE` (see `shared.server.ts`): a card is viewed at about
 * half its rendered size, so radii and rules are drawn at twice the token to arrive correct.
 *
 * ## Nothing clips
 *
 * Text that overflows its box paints over the rows around it. Run user text through `cardText`, cap its length, and size
 * type with `fitText` against `frameMetrics`. Label figures with words ("replies") rather than glyphs.
 */

import React from 'react';
import { OG_FONT_SITE, OG_FONT_SITE_MONO } from '@/lib/og/fonts.server';
import {
  ACCENT,
  ACCENT_FG,
  CANVAS,
  DIM,
  EDGE,
  HAIRLINE,
  HAIRLINE_W,
  INK,
  MUTED,
  RADIUS,
  RADIUS_CARD,
  RADIUS_PILL,
  RADIUS_POOL,
  SCALE,
  SURFACE,
  WELL,
} from '@/lib/og/shared.server';
import { readFileSync } from 'node:fs';
import path from 'node:path';

/* -------------------------------------------------------------------------- */
/* Card sizes                                                                 */
/* -------------------------------------------------------------------------- */

export const LANDSCAPE = {
  width: 1200,
  height: 630,
} as const;
export const STORY = {
  width: 1080,
  height: 1920,
} as const;

/* -------------------------------------------------------------------------- */
/* The mark                                                                   */
/* -------------------------------------------------------------------------- */

// Same lookup as the fonts (lib/og/fonts.server.ts): dev and tests run from the
// app root, the production image serves the built tree under .output/public.
const FAVICON_PATHS = [
  path.join(process.cwd(), 'public', 'favicon.svg'),
  path.join(process.cwd(), '.output', 'public', 'favicon.svg'),
  path.join(process.cwd(), 'dist', 'public', 'favicon.svg'),
];

/**
 * The favicon is its own white disc inside a margin (125 of a 150 viewBox). Its viewBox is narrowed to the disc, so
 * the flower fills the mark instead of floating in that margin inside the mark's own ring. A test holds this to the
 * picture (`__tests__/card.test.ts`).
 */
export const FAVICON_DISC = '12.5 12.5 125 125';

let faviconUri: string | null | undefined;

/**
 * The favicon as an SVG data URI, read once per process. It stays a vector: it is drawn at the size it has on the card, so
 * its hairline petals are drawn at the size the mark is, instead of a large bitmap shrunk into a few dozen pixels
 * (which aliased the strokes into blots).
 */
function faviconDataUri(): string | null {
  if (faviconUri !== undefined) return faviconUri;
  faviconUri = null;
  for (const file of FAVICON_PATHS) {
    try {
      const svg = readFileSync(file, 'utf8').replace(/viewBox="[^"]*"/, `viewBox="${FAVICON_DISC}"`);
      faviconUri = `data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}`;
      break;
    } catch {
      /* try the next root */
    }
  }
  return faviconUri;
}

/**
 * The site's mark on a card: the favicon (`public/favicon.svg`), the same
 * picture a browser tab shows, so a shared link and the tab it opens carry one
 * logo. Drawn bare: the mark is the brand, not a picture in a box, so it takes
 * no ring (owner, 2026-11-23).
 */
export function brandMark(size: number, layoutSize: number = size): React.ReactElement {
  const src = faviconDataUri();
  // Drawn at `size` but laid out at `layoutSize`: the overhang is taken back by negative margins, so a larger mark
  // does not make the row it sits in any taller.
  const overhang = Math.max(0, (size - layoutSize) / 2);
  return (
    <div
      style={{
        display: 'flex',
        flexShrink: 0,
        width: size,
        height: size,
        marginTop: -overhang,
        marginBottom: -overhang,
      }}
    >
      {src ? (
        // Takumi is handed this tree, not the DOM: `alt` is inert here.
        <img src={src} alt="" width={size} height={size} />
      ) : null}
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* Type                                                                       */
/* -------------------------------------------------------------------------- */

/** The site's face, with its Cyrillic behind it. */
const SANS = `${OG_FONT_SITE}, ${OG_FONT_SITE} Cyrillic`;
/** The mono face, for small data (`t-meta`): the kind of page, a handle, a date, an address. */
export const MONO = `${OG_FONT_SITE_MONO}, ${SANS}`;

/** The site's soft depth, `--site-depth`, at card scale. */
const DEPTH = '0 2px 4px rgba(15, 16, 18, 0.06), 0 24px 64px -24px rgba(15, 16, 18, 0.18)';
const DEPTH_PILL = '0 2px 4px rgba(15, 16, 18, 0.05), 0 6px 16px -8px rgba(15, 16, 18, 0.14)';

/** A label over a title, or the kind of page in the story card: sentence case, no tracking. */
export function kicker(text: string, color = MUTED, scale = 1): React.ReactElement {
  return (
    <span
      style={{
        fontSize: 13 * SCALE * scale,
        fontWeight: 600,
        color,
      }}
    >
      {text}
    </span>
  );
}

/** The kind of page: the satellite, then the words in the mono face. */
function satellite(text: string, scale: number): React.ReactElement {
  const dot = 7 * SCALE * scale;
  return (
    <div style={{ display: 'flex', alignItems: 'center', gap: 7 * SCALE * scale }}>
      <div style={{ width: dot, height: dot, borderRadius: dot, backgroundColor: ACCENT }} />
      <span style={{ fontFamily: MONO, fontSize: 11.5 * SCALE * scale, color: MUTED }}>{text}</span>
    </div>
  );
}

/** Small data in the footer or under a name: an address, a handle, a date. */
export function meta(text: string, size: number = 11 * SCALE): React.ReactElement {
  return <span style={{ fontFamily: MONO, fontSize: size, color: DIM }}>{text}</span>;
}

/** Display tracking: `t-title`'s -0.025em at every size (design.md §3). */
export function displayTracking(_fontSize: number): string {
  return '-0.025em';
}

/**
 * PP Neue Montreal's average advance width as a fraction of the em, measured across the mixed-case prose these cards
 * carry (0.436 at 500), with a margin for the end of each wrapped line. Used to guess line counts.
 */
const AVG_ADVANCE = 0.47;

export interface FitOptions {
  /** Width available for the text, in px. */
  width: number;
  /** Height available for the text, in px. */
  height: number;
  /** Candidate font sizes, largest first. */
  steps: number[];
  lineHeight?: number;
  /** The face's average advance in em, for a card that keeps its app's own face. */
  advance?: number;
}

/**
 * Pick the largest step at which `text` still fits the box.
 *
 * **Takumi does not clip overflow** and offers no measurement API, so a body
 * that turns out one line too tall paints straight over the rows above and below
 * it — which is exactly how the old cards produced their overlapping text. This
 * estimates the wrap (`linesOf`) and steps the type down until the estimate fits. It is
 * approximate by construction, so callers should also cap the input length: the
 * estimate protects the layout, the cap protects the estimate.
 */
export function fitText(
  text: string,
  { width, height, steps, lineHeight = 1.28, advance = AVG_ADVANCE }: FitOptions,
): number {
  const fits = (size: number) => linesOf(text, width, size, advance) * size * lineHeight <= height;
  return steps.find(fits) ?? steps[steps.length - 1]!;
}

/** Scripts that break between any two characters, and are about twice as wide as a Latin letter. */
const WIDE = /[\u1100-\u11ff\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]|\p{Extended_Pictographic}/u;
const CYRILLIC = /\p{Script=Cyrillic}/u;

/**
 * How many lines `text` takes at `size`, by the average advance of its letters. Infinite when a word is wider than the
 * box: it cannot wrap, so it would run out of the side.
 */
export function linesOf(text: string, width: number, size: number, advance = AVG_ADVANCE): number {
  const room = width / (size * advance);
  let lines = 1;
  let at = 0;
  for (const word of text.split(/\s+/)) {
    const letters = [...word];
    const long = letters.reduce((sum, c) => sum + (WIDE.test(c) ? 2.1 : CYRILLIC.test(c) ? 1.25 : 1), 0);
    if (long > room && !letters.some((c) => WIDE.test(c))) return Infinity;
    if (long > room) {
      lines += Math.floor((at + long) / room);
      at = (at + long) % room;
    } else if (at + long > room) {
      lines += 1;
      at = long + 1;
    } else at += long + 1;
  }
  return lines;
}

/* -------------------------------------------------------------------------- */
/* Surfaces                                                                   */
/* -------------------------------------------------------------------------- */

/** How far a picture stands in from the panel's edges, and the radius that keeps its corners concentric with the panel's. */
const MEDIA_INSET = 8 * SCALE;
export const MEDIA_RADIUS = RADIUS_CARD;

export interface PaneBox {
  /** The room for the words. */
  width: number;
  height: number;
  /** The box a picture beside them is encoded for. */
  media: { width: number; height: number };
}

/**
 * The room in a panel of a frame's size: `pad` round the words, and beside them a picture that takes `mediaShare` of the
 * panel's width, or the planet's `rings`. A card has to know this before it picks a type size, and before it encodes the picture.
 */
export function paneBox(frame: FrameMetrics, pad: number, mediaShare = 0, rings = false): PaneBox {
  const media = mediaShare > 0 ? Math.round(frame.width * mediaShare) - MEDIA_INSET : 0;
  return {
    width: media || !rings ? frame.width - pad * 2 - (media ? media + MEDIA_INSET : 0) : frame.width - pad - RINGS * 0.88,
    height: frame.height - pad * 2,
    media: { width: media, height: frame.height - MEDIA_INSET * 2 },
  };
}

interface PaneOptions {
  /** Extra styles merged onto the box. */
  style?: React.CSSProperties;
  children: React.ReactNode;
}

interface PanelOptions extends PaneOptions {
  /** Round the words. */
  pad: number;
  /** The picture, encoded for `paneBox(…).media`. It stands at the panel's end. */
  media?: React.ReactNode;
  /** The planet's rings at the panel's end, where a picture would stand. Measure with `paneBox(…, rings)`. */
  rings?: boolean;
  /** As tall as what it holds, instead of filling the body: a story card's panel. */
  hug?: boolean;
}

/**
 * The panel: the white sheet a card's words and picture sit on. `style` lays out the words' own column. In a landscape
 * card it fills the body (`cardFrame`).
 */
export function pane({ style, pad, media, rings, hug, children }: PanelOptions): React.ReactElement {
  return (
    <div
      style={{
        display: 'flex',
        position: 'relative',
        flexGrow: hug ? 0 : 1,
        borderRadius: RADIUS_POOL,
        backgroundColor: SURFACE,
        boxShadow: DEPTH,
      }}
    >
      {rings ? planetRings() : null}
      {measuringRule(pad)}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          flexGrow: 1,
          flexBasis: 0,
          minWidth: 0,
          padding: pad,
          ...style,
        }}
      >
        {children}
      </div>
      {media ? (
        <div style={{ display: 'flex', flexShrink: 0, padding: MEDIA_INSET, paddingLeft: 0 }}>{media}</div>
      ) : null}
    </div>
  );
}

const svgUri = (width: number, height: number, body: string) =>
  `data:image/svg+xml;base64,${Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${body}</svg>`,
  ).toString('base64')}`;

const TICK = 8 * SCALE;
const TICKS = 33;

/** The page head's measuring rule (`orbit-signature.css` §2): a tick every 8px, a tall one every 64, an accent zero. */
function measuringRule(left: number): React.ReactElement {
  const width = TICK * (TICKS - 1) + 2 * HAIRLINE_W;
  const height = 9 * SCALE;
  const ticks = Array.from({ length: TICKS }, (_, i) => {
    const tall = i % 8 === 0;
    const x = i * TICK + HAIRLINE_W / 2;
    const y = i === 0 || tall ? 0 : height - 4 * SCALE;
    const [stroke, w] = i === 0 ? [ACCENT, HAIRLINE_W * 2] : [tall ? EDGE : HAIRLINE, HAIRLINE_W];
    return `<path d="M${x + (i === 0 ? HAIRLINE_W / 2 : 0)} ${y}V${height}" stroke="${stroke}" stroke-width="${w}" opacity="${i === 0 ? 1 : 1 - (i / TICKS) ** 2}"/>`;
  });
  return (
    <img
      src={svgUri(width, height, ticks.join(''))}
      alt=""
      width={width}
      height={height}
      style={{ position: 'absolute', left, bottom: 0 }}
    />
  );
}

/** How far the rings reach in from the panel's end. */
const RINGS = 180 * SCALE;

/** The planet's rings, off the panel's far corner, with the satellite on the outer one. */
function planetRings(): React.ReactElement {
  const size = RINGS;
  const c = size;
  const ring = (r: number, extra = '') =>
    `<circle cx="${c}" cy="${c / 2}" r="${r}" fill="none" stroke="${HAIRLINE}" stroke-width="${HAIRLINE_W}" ${extra}/>`;
  const outer = size * 0.86;
  const dial = Array.from({ length: 60 }, (_, i) => {
    const a = (Math.PI * 2 * i) / 60;
    const [r1, r2] = [size * 0.7, size * (i % 5 === 0 ? 0.655 : 0.68)];
    const p = (r: number) => `${(c + r * Math.cos(a)).toFixed(1)} ${(c / 2 + r * Math.sin(a)).toFixed(1)}`;
    return `<path d="M${p(r1)}L${p(r2)}" stroke="${i % 5 === 0 ? EDGE : HAIRLINE}" stroke-width="${HAIRLINE_W}"/>`;
  }).join('');
  const at = Math.PI * 0.86;
  const dot = `<circle cx="${c + outer * Math.cos(at)}" cy="${c / 2 + outer * Math.sin(at)}" r="${6 * SCALE}" fill="${ACCENT}"/>`;
  return (
    <img
      src={svgUri(
        size,
        size,
        `${ring(size * 0.44)}${dial}${ring(outer, `stroke-dasharray="${HAIRLINE_W} ${6 * SCALE}"`)}${dot}`,
      )}
      alt=""
      width={size}
      height={size}
      style={{ position: 'absolute', right: 0, bottom: 0 }}
    />
  );
}

/** The field: the page's halftone dots under a faint accent light, fading as it falls (`orbit-signature.css` §1). */
function field(width: number, height: number): React.ReactElement {
  const step = 22 * SCALE;
  const fall = Math.min(height, 820 * SCALE);
  const body =
    `<defs><radialGradient id="l" cx="50%" cy="0%" r="70%"><stop offset="0" stop-color="${ACCENT}" stop-opacity=".12"/>` +
    `<stop offset="1" stop-color="${ACCENT}" stop-opacity="0"/></radialGradient>` +
    `<linearGradient id="f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/>` +
    `<stop offset="1" stop-color="#fff" stop-opacity=".35"/></linearGradient>` +
    `<pattern id="d" width="${step}" height="${step}" patternUnits="userSpaceOnUse">` +
    `<circle cx="${step / 2}" cy="${step / 2}" r="${SCALE}" fill="${INK}" fill-opacity=".17"/></pattern>` +
    `<mask id="m"><rect width="${width}" height="${fall}" fill="url(#f)"/></mask></defs>` +
    `<rect width="${width}" height="${height}" fill="url(#l)"/>` +
    `<rect width="${width}" height="${fall}" fill="url(#d)" mask="url(#m)"/>`;
  return (
    <img
      src={svgUri(width, height, body)}
      alt=""
      width={width}
      height={height}
      style={{ position: 'absolute', left: 0, top: 0 }}
    />
  );
}

/** A quoted or embedded fragment of the page's own content: a well in the panel (`--site-bg`). */
export function inset({ style, children }: PaneOptions): React.ReactElement {
  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        backgroundColor: CANVAS,
        borderRadius: RADIUS,
        padding: 18 * SCALE,
        ...style,
      }}
    >
      {children}
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* Stat chips                                                                 */
/* -------------------------------------------------------------------------- */

export interface Stat {
  /** The figure — the thing worth reading at thumbnail size. */
  value: string;
  /** What it counts. */
  label: string;
  /** Fill the pill with the accent. One per card, at most. */
  lead?: boolean;
}

/**
 * The card's answer to "what does this page actually say?": a row of figures pulled off the page being linked to, as
 * pills. The headline figure takes the accent, so one number survives being shrunk to an iMessage thumbnail.
 */
export function statChips(stats: Stat[], scale = 1): React.ReactElement | null {
  const shown = stats.filter((s) => s.value);
  if (!shown.length) return null;
  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: 10 * SCALE,
      }}
    >
      {shown.map((s) => (
        <div
          key={`${s.label}:${s.value}`}
          style={{
            display: 'flex',
            alignItems: 'baseline',
            gap: 5 * SCALE,
            paddingLeft: 14 * SCALE * scale,
            paddingRight: 14 * SCALE * scale,
            paddingTop: 5 * SCALE * scale,
            paddingBottom: 6 * SCALE * scale,
            borderRadius: RADIUS_PILL,
            backgroundColor: s.lead ? ACCENT : SURFACE,
            boxShadow: DEPTH_PILL,
          }}
        >
          <span
            style={{
              fontSize: 15 * SCALE * scale,
              fontWeight: 600,
              letterSpacing: '-0.022em',
              color: s.lead ? ACCENT_FG : INK,
            }}
          >
            {s.value}
          </span>
          <span
            style={{
              fontSize: 11 * SCALE * scale,
              fontWeight: 500,
              color: s.lead ? ACCENT_FG : MUTED,
            }}
          >
            {s.label}
          </span>
        </div>
      ))}
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* Avatars                                                                    */
/* -------------------------------------------------------------------------- */

/** An avatar, or the initial in a well when there isn't one, ringed so a white picture doesn't dissolve into the panel. */
export function avatarDisc(dataUri: string | null, initial: string, size: number): React.ReactElement {
  if (dataUri) {
    return (
      <div
        style={{
          display: 'flex',
          position: 'relative',
          width: size,
          height: size,
        }}
      >
        {/* This tree is handed to Takumi, not to the DOM — `alt` is inert here,
            and the card's text alternative is the route's `og:image:alt`. */}
        <img
          src={dataUri}
          alt=""
          width={size}
          height={size}
          style={{
            borderRadius: size,
          }}
        />
        <div
          style={{
            position: 'absolute',
            left: 0,
            top: 0,
            width: size,
            height: size,
            borderRadius: size,
            border: `${HAIRLINE_W}px solid ${HAIRLINE}`,
          }}
        />
      </div>
    );
  }
  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        width: size,
        height: size,
        borderRadius: size,
        backgroundColor: WELL,
        border: `${HAIRLINE_W}px solid ${HAIRLINE}`,
        color: INK,
        fontSize: size * 0.42,
        fontWeight: 600,
      }}
    >
      {initial}
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* Pictures                                                                   */
/* -------------------------------------------------------------------------- */

/**
 * A picture on a card: the bitmap, under a hairline rim so a picture that is white at its edges does not dissolve into
 * the panel. The rim is a sibling overlay, not a `border` on the `<img>`: a border would sit outside the width Takumi was
 * told to lay out and push a collage's tiles past their box.
 *
 * `image` carries the size it was encoded at (see `lib/og/media.server`), so it is always drawn at its real pixel size.
 */
export function framedImage(
  image: {
    src: string;
    width: number;
    height: number;
  },
  radius: number = MEDIA_RADIUS,
  overlay?: React.ReactNode,
): React.ReactElement {
  return (
    <div
      style={{
        display: 'flex',
        position: 'relative',
        width: image.width,
        height: image.height,
      }}
    >
      {/* Takumi is handed this tree, not the DOM: `alt` is inert here, and the
          card's text alternative is the route's `og:image:alt`. */}
      <img
        src={image.src}
        alt=""
        width={image.width}
        height={image.height}
        style={{
          borderRadius: radius,
        }}
      />
      <div
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          width: image.width,
          height: image.height,
          borderRadius: radius,
          border: `${HAIRLINE_W}px solid rgba(15, 16, 18, 0.08)`,
        }}
      />
      {overlay ?? null}
    </div>
  );
}

/**
 * The small ink pill that labels a picture — "GIF" over an animation, whose
 * one visible frame otherwise looks like a still photo.
 *
 * Positioned by the caller; it is absolute so it can sit inside a `framedImage`
 * without being measured as part of the tile.
 */
export function mediaTag(text: string, inset: number): React.ReactElement {
  return (
    <div
      style={{
        position: 'absolute',
        left: inset,
        bottom: inset,
        display: 'flex',
        alignItems: 'center',
        paddingLeft: 9 * SCALE,
        paddingRight: 9 * SCALE,
        paddingTop: 3 * SCALE,
        paddingBottom: 4 * SCALE,
        borderRadius: RADIUS_PILL,
        backgroundColor: INK,
        color: ACCENT_FG,
        fontSize: 11 * SCALE,
        fontWeight: 600,
        letterSpacing: '0',
      }}
    >
      {text}
    </div>
  );
}

/**
 * The verified check, drawn rather than typed.
 *
 * There is no emoji font (and no icon font) in this pipeline, so the badge is a
 * filled disc with an "L" rotated 45° inside it — two borders on one box. The
 * shape degrades honestly: if a renderer ever drops `transform`, what is left is
 * a mark inside a disc rather than a missing-glyph box.
 */
export function verifiedBadge(size: number): React.ReactElement {
  const arm = Math.round(size * 0.34);
  const weight = Math.max(2, Math.round(size * 0.12));
  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        width: size,
        height: size,
        borderRadius: size,
        backgroundColor: ACCENT,
      }}
    >
      <div
        style={{
          width: arm,
          height: arm * 0.62,
          marginBottom: arm * 0.24,
          borderLeft: `${weight}px solid ${ACCENT_FG}`,
          borderBottom: `${weight}px solid ${ACCENT_FG}`,
          transform: 'rotate(-45deg)',
        }}
      />
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* The card frame                                                             */
/* -------------------------------------------------------------------------- */

/* -------------------------------------------------------------------------- */
/* Frame metrics                                                              */
/* -------------------------------------------------------------------------- */

const PAD = 20 * SCALE;
const PAD_STORY = 44 * SCALE;
/* The brand row is a label, not the subject: kept small so the body (the post, the
   profile, the game) owns the card at the ~500px an unfurl is shown at. */
const MARK = 16 * SCALE;
const MARK_STORY = 30 * SCALE;
/** How much larger the mark is drawn than the room the brand row gives it (see `brandMark`). */
const MARK_GROW = 1.375;
/** The chip row / URL line at the bottom. Tallest thing that goes there. */
const FOOTER = 27 * SCALE;
/** Gap between the brand row, the panel and the footer. */
const GUTTER = 13 * SCALE;

export interface FrameMetrics {
  /** Width available to the body, inside the frame's padding. */
  width: number;
  /** Height available to the body, between the brand row and the footer. */
  height: number;
  /** The frame's own padding, for cards that need to align to it. */
  pad: number;
  gutter: number;
}

/**
 * What `cardFrame` will actually leave for the body.
 *
 * Exported because Takumi has no layout feedback: a card has to know how much
 * room it has BEFORE it picks a type size (see `fitText`). Keeping the
 * arithmetic here — rather than as a magic number in each renderer — is what
 * stops the two drifting apart the next time the frame's padding changes.
 */
export function frameMetrics(width: number, height: number, centred = false): FrameMetrics {
  const pad = centred ? PAD_STORY : PAD;
  const mark = centred ? MARK_STORY : MARK;
  return {
    width: width - pad * 2,
    height: height - pad * 2 - mark - FOOTER - GUTTER * 2,
    pad,
    gutter: GUTTER,
  };
}

export interface CardFrameOptions {
  width: number;
  height: number;
  /** What kind of page this is — rendered beside the wordmark. */
  eyebrow?: string;
  /** The card body. Given `flex: 1`, so it owns the space between the rows. */
  children: React.ReactNode;
  /** Bottom-left slot: the URL by default, chips or a byline when supplied. */
  footerLeft?: React.ReactNode;
  /** Bottom-right slot. */
  footerRight?: React.ReactNode;
  /** Stack the header centred, for the 1080×1920 story variant. */
  centred?: boolean;
}

/**
 * The frame every card shares: the field, the brand row, the body, the footer.
 *
 * Callers supply only what is specific to the page being linked to: a new card type is a panel and a list of stats.
 */
export function cardFrame({
  width,
  height,
  eyebrow,
  children,
  footerLeft,
  footerRight,
  centred = false,
}: CardFrameOptions): React.ReactElement {
  const pad = centred ? PAD_STORY : PAD;
  const markSize = centred ? MARK_STORY : MARK;

  return (
    <div
      style={{
        position: 'relative',
        width,
        height,
        display: 'flex',
        flexDirection: 'column',
        backgroundColor: CANVAS,
        padding: pad,
        fontFamily: SANS,
      }}
    >
      {/* Positioned, so it paints over anything after it that is not: each row below is. */}
      {field(width, height)}

      {/* Brand row */}
      <div
        style={{
          position: 'relative',
          display: 'flex',
          alignItems: 'center',
          justifyContent: centred ? 'center' : 'space-between',
          gap: 12 * SCALE,
          height: markSize,
        }}
      >
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: (centred ? 10 : 8) * SCALE,
          }}
        >
          {brandMark(Math.round(markSize * MARK_GROW), markSize)}
          <span
            style={{
              fontSize: (centred ? 20 : 13) * SCALE,
              fontWeight: 600,
              letterSpacing: '-0.01em',
              color: INK,
            }}
          >
            RMH Studios
          </span>
        </div>
        {eyebrow && !centred ? satellite(eyebrow, 1) : null}
      </div>

      {/* Body */}
      <div
        style={{
          position: 'relative',
          display: 'flex',
          flexDirection: 'column',
          flex: 1,
          justifyContent: 'center',
          minHeight: 0,
          marginTop: GUTTER,
          marginBottom: GUTTER,
        }}
      >
        {centred && eyebrow ? (
          <div style={{ display: 'flex', justifyContent: 'center', marginBottom: 20 * SCALE }}>
            {satellite(eyebrow, 1.6)}
          </div>
        ) : null}
        {children}
      </div>

      {/* Footer */}
      <div
        style={{
          position: 'relative',
          display: 'flex',
          alignItems: 'center',
          justifyContent: centred ? 'center' : 'space-between',
          gap: 12 * SCALE,
          height: FOOTER,
        }}
      >
        {footerLeft ?? meta('rmhstudios.com', (centred ? 18 : 11) * SCALE)}
        {footerRight ?? null}
      </div>
    </div>
  );
}
