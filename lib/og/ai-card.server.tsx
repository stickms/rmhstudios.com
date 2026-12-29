/**
 * The Adaptive Intelligence link-preview cards, one per page of the microsite (`/api/og/section/<file>` for every card
 * whose path is under `/adaptive-intelligence`).
 *
 * They keep the microsite's own look (L8, as the med and deeplink cards do), which is a keynote slide: the page's own
 * ground (light grey `#f5f5f7` for a paper page, black for a screen page), the swirl mark small beside "Adaptive
 * Intelligence", the page's eyebrow in its accent, one large semibold headline in Inter tracked tight whose second
 * sentence is the hero's grey turn, and the page's photograph or plate set full bleed on the right. A page with no
 * picture of its own gets the headline centred instead. Flat colours only: an unfurl is one image.
 *
 * Words are fixed copy from `lib/og/static-cards.ts`, never text from a request. The palette restates `--ai-*` in
 * `components/rmhtech/shell.css` by hand, because a card loads no stylesheet
 * (`lib/og/__tests__/ai-card.test.ts` holds them equal, and holds every text pair to 4.5:1).
 */

import React from 'react';
import sharp from 'sharp';
import { renderCard } from '@/lib/og/card.server';
import { lruL1 } from '@/lib/cached.server';
import { dedupeOgRender } from './render.server';
import { OG_FONT_INTER, interFontFaces } from './fonts.server';
import { readImageSource } from './media.server';
import { fitText } from './chrome.server';

export const W = 1200;
export const H = 630;

/** `shell.css` `.tmc-root`: the two grounds and the inks each one takes. */
export const AI_PALETTE = {
  paper: '#f5f5f7',
  screen: '#000000',
  ink: '#1d1d1f',
  ink2: '#424245',
  meta: '#6e6e73',
  accent: '#a34000',
  onScreen: '#f5f5f7',
  muted: '#a1a1a6',
  accentScreen: '#ff9f0a',
} as const;
const P = AI_PALETTE;

export type AiCardGround = 'paper' | 'screen';

/**
 * The cards drawn on the black ground: the pages whose `AiPage` is a screen (`components/rmhtech/registry.ts`). Every
 * other card is on paper. The registry is a component module, which lib may not import, so this restates it.
 */
export const AI_SCREEN_CARDS: ReadonlySet<string> = new Set(['ai-fly', 'ai-models']);

export function aiCardGround(file: string): AiCardGround {
  return AI_SCREEN_CARDS.has(file) ? 'screen' : 'paper';
}

/** The inks of one ground. */
export function aiInks(ground: AiCardGround) {
  return ground === 'screen'
    ? { bg: P.screen, ink: P.onScreen, ink2: P.muted, turn: P.muted, meta: P.muted, accent: P.accentScreen }
    : { bg: P.paper, ink: P.ink, ink2: P.ink2, turn: P.meta, meta: P.meta, accent: P.accent };
}

const MARK_SRC = '/brand/adaptive-intelligence-mark.svg';
/** The bar's mark: near-white swirl on a black disc (`.ai-brand-mark`). */
const MARK = 52;
const PAD = 64;
/** The picture's column, full bleed on the right. */
const ART_W = 500;
/** A generous average advance for Inter 600 tracked at -0.04em, for the one word that must fit a line. */
const LONG_WORD_ADVANCE = 0.56;

/**
 * Hand crops for prints that the column cannot take by saliency. `x` and `y` are where the subject stands, as fractions
 * of the print's width and height; `zoom` scales the print past the column's height. The wide (16:9) stage prints: cut
 * to the tall column, sharp's attention crop picks the brightest thing on stage (the lights) over the man in black.
 * Gotfryd's 1984 portrait is taken in closer, so the badge on the Macintosh's front is out of the frame: no Apple mark
 * on any card.
 */
interface ArtCrop {
  x: number;
  y?: number;
  zoom?: number;
}
const ART_CROP: Readonly<Record<string, ArtCrop>> = {
  'leopard-2008': { x: 0.47 },
  'lasica-2007': { x: 0.4 },
  'wraps-up-2007': { x: 0.5 },
  'gotfryd-1984': { x: 0.5, y: 0, zoom: 1.4 },
};

function cropFor(src: string): ArtCrop | undefined {
  const stem = src.split('/').pop() ?? '';
  return Object.entries(ART_CROP).find(([id]) => stem.startsWith(`${id}-`) || stem === `${id}.webp`)?.[1];
}

// In-process because a PNG is not worth a Redis round trip, and the copy is fixed per file: 40 cards at most.
const pngCache = lruL1('og:ai-card', { maxEntries: 40, maxBytes: 16 * 1024 * 1024 });
const PNG_KEEP_MS = 30 * 60 * 1000;

export interface AiCardInput {
  file: string;
  eyebrow: string;
  title: string;
  subtitle: string;
  path: string;
  art?: string | null;
}

/**
 * What the card draws, as data. Exported for tests. The title's first sentence is the headline in ink; anything after
 * it is the hero's turn, in the grey the page sets it in.
 */
export function aiCardModel(d: AiCardInput) {
  const split = d.title.search(/[.?]\s/);
  const head = split === -1 ? d.title : d.title.slice(0, split + 1);
  const turn = split === -1 ? '' : d.title.slice(split + 2);
  return {
    ground: aiCardGround(d.file),
    eyebrow: d.eyebrow,
    head,
    turn,
    subtitle: d.subtitle,
    url: `rmhstudios.com${d.path}`,
    hasArt: Boolean(d.art),
    /** A one-bit Atkinson print is cropped at its own scale, never resampled, so the dither stays crisp. */
    bitmap: Boolean(d.art && /\/bitmap-[^/]*$/.test(d.art)),
  };
}

let markPromise: Promise<string | null> | null = null;

/** The mark as a PNG data URI: the SVG is 80 KB of paths, too heavy to hand Takumi on every render. */
function markDataUri(): Promise<string | null> {
  markPromise ??= (async () => {
    const svg = await readImageSource(MARK_SRC);
    if (!svg) return null;
    const px = MARK * 2;
    const png = await sharp(svg, { density: 300 })
      .resize(px, px, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
      .png()
      .toBuffer();
    return `data:image/png;base64,${png.toString('base64')}`;
  })().catch(() => {
    markPromise = null;
    return null;
  });
  return markPromise;
}

/**
 * The page's picture at exactly the column's size. On paper the photograph's white is taken down to the paper's
 * grey, so the print meets the ground with no seam; black stays black.
 */
async function artDataUri(src: string, ground: AiCardGround, bitmap: boolean): Promise<string | null> {
  const bytes = await readImageSource(src);
  if (!bytes) return null;
  try {
    let img = sharp(bytes, { failOn: 'none' }).rotate();
    const crop = cropFor(src);
    if (bitmap) {
      const meta = await img.metadata();
      const w = meta.width ?? 0;
      const h = meta.height ?? 0;
      if (w >= ART_W && h >= H) {
        img = img.extract({ left: Math.floor((w - ART_W) / 2), top: Math.floor((h - H) / 2), width: ART_W, height: H });
      } else {
        img = img.resize(ART_W, H, { fit: 'cover', kernel: 'nearest' });
      }
    } else if (crop) {
      // Scale to the column's height (or past it), then cut the column around the subject.
      const scaled = await img
        .resize({ height: Math.round(H * (crop.zoom ?? 1)) })
        .toBuffer({ resolveWithObject: true });
      const { width: sw, height: sh } = scaled.info;
      const left = Math.round(crop.x * sw - ART_W / 2);
      const top = Math.round((crop.y ?? 0.5) * sh - H / 2);
      img = sharp(scaled.data).extract({
        left: Math.max(0, Math.min(sw - ART_W, left)),
        top: Math.max(0, Math.min(sh - H, top)),
        width: ART_W,
        height: H,
      });
    } else {
      img = img.resize(ART_W, H, { fit: 'cover', position: 'attention' });
    }
    img = img.flatten({ background: '#ffffff' });
    if (ground === 'paper') img = img.linear([245 / 255, 245 / 255, 247 / 255], [0, 0, 0]);
    const out = bitmap
      ? await img.png({ palette: true }).toBuffer()
      : await img.jpeg({ quality: 84, mozjpeg: true }).toBuffer();
    return `data:image/${bitmap ? 'png' : 'jpeg'};base64,${out.toString('base64')}`;
  } catch {
    return null;
  }
}

/** The headline, word by word so the turn can take its own colour and the line still wraps as one. */
function headline(m: ReturnType<typeof aiCardModel>, size: number, centred: boolean, inks: ReturnType<typeof aiInks>) {
  const words = [
    ...m.head.split(' ').map((w) => ({ w, c: inks.ink })),
    ...(m.turn ? m.turn.split(' ').map((w) => ({ w, c: inks.turn })) : []),
  ];
  return (
    <div
      key="title"
      style={{
        display: 'flex',
        flexWrap: 'wrap',
        justifyContent: centred ? 'center' : 'flex-start',
        marginTop: 18,
        fontSize: size,
        fontWeight: 600,
        lineHeight: 1.06,
        letterSpacing: `${(-0.04 * size).toFixed(2)}px`,
      }}
    >
      {words.map(({ w, c }, i) => (
        <span key={i} style={{ color: c, marginRight: i === words.length - 1 ? 0 : Math.round(size * 0.24) }}>
          {w}
        </span>
      ))}
    </div>
  );
}

export function renderAiCard(d: AiCardInput): Promise<Buffer> {
  const key = `${d.file}|${d.eyebrow}|${d.title}|${d.subtitle}|${d.art ?? ''}`;
  const hit = pngCache.get<Buffer>(key);
  if (hit) return Promise.resolve(hit);
  return dedupeOgRender(`ai:${key}`, async () => {
    const m = aiCardModel(d);
    const inks = aiInks(m.ground);
    const [mark, art] = await Promise.all([
      markDataUri(),
      d.art ? artDataUri(d.art, m.ground, m.bitmap) : Promise.resolve(null),
    ]);
    const withArt = Boolean(art);
    const textW = withArt ? W - ART_W - PAD * 2 : W - PAD * 2 - 80;
    const titleText = m.turn ? `${m.head} ${m.turn}` : m.head;
    const fitted = fitText(titleText, {
      width: textW,
      height: withArt ? 216 : 200,
      steps: withArt ? [80, 72, 66, 60, 54, 50, 46] : [96, 88, 80, 72, 64, 58],
      lineHeight: 1.06,
      advance: 0.49,
    });
    // fitText reckons by characters per line, but a word never breaks: the longest one ("integrate-and-fire.") has to
    // fit the column on its own, at a wide letter's advance.
    const longest = Math.max(...titleText.split(' ').map((w) => w.length));
    const titleSize = Math.min(fitted, Math.floor(textW / (longest * LONG_WORD_ADVANCE)));
    const subW = withArt ? textW : 900;
    const subSize = fitText(m.subtitle, {
      width: subW,
      height: 116,
      steps: [30, 28, 26, 24],
      lineHeight: 1.36,
      advance: 0.49,
    });

    const brand = (
      <div key="brand" style={{ display: 'flex', alignItems: 'center' }}>
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            width: MARK,
            height: MARK,
            borderRadius: MARK,
            backgroundColor: '#000000',
          }}
        >
          {mark ? <img src={mark} width={MARK - 12} height={MARK - 12} alt="" /> : null}
        </div>
        <div
          style={{
            display: 'flex',
            marginLeft: 16,
            fontSize: 27,
            fontWeight: 600,
            letterSpacing: '-0.4px',
            color: inks.ink,
          }}
        >
          Adaptive Intelligence
        </div>
      </div>
    );
    const centred = !withArt;
    const body = (
      <div
        key="body"
        style={{
          display: 'flex',
          flexDirection: 'column',
          alignItems: centred ? 'center' : 'flex-start',
          width: centred ? W - PAD * 2 : textW,
          textAlign: centred ? 'center' : 'left',
        }}
      >
        {[
          <div
            key="eyebrow"
            style={{ display: 'flex', fontSize: 30, fontWeight: 600, letterSpacing: '-0.45px', color: inks.accent }}
          >
            {m.eyebrow}
          </div>,
          headline(m, titleSize, centred, inks),
          <div
            key="sub"
            style={{
              display: 'flex',
              marginTop: 24,
              maxWidth: subW,
              fontSize: subSize,
              fontWeight: 400,
              lineHeight: 1.36,
              letterSpacing: `${(-0.012 * subSize).toFixed(2)}px`,
              color: inks.ink2,
              justifyContent: centred ? 'center' : 'flex-start',
            }}
          >
            {m.subtitle}
          </div>,
        ]}
      </div>
    );
    // One line always: a long address steps down rather than wrapping into the body above it.
    const footSize = fitText(m.url, {
      width: textW,
      height: 30,
      steps: [21, 20, 19, 18, 17, 16],
      lineHeight: 1.3,
      advance: 0.49,
    });
    const foot = (
      <div key="foot" style={{ display: 'flex', fontSize: footSize, color: inks.meta, whiteSpace: 'nowrap' }}>
        {m.url}
      </div>
    );
    const column = (
      <div
        key="column"
        style={{
          display: 'flex',
          flexDirection: 'column',
          justifyContent: 'space-between',
          alignItems: centred ? 'center' : 'flex-start',
          width: withArt ? W - ART_W : W,
          height: H,
          padding: `${PAD - 8}px ${PAD}px ${PAD - 14}px`,
        }}
      >
        {[brand, body, foot]}
      </div>
    );
    const tree = (
      <div
        style={{
          display: 'flex',
          width: W,
          height: H,
          backgroundColor: inks.bg,
          fontFamily: OG_FONT_INTER,
          color: inks.ink,
        }}
      >
        {withArt
          ? [
              column,
              <img key="art" src={art as string} width={ART_W} height={H} alt="" style={{ width: ART_W, height: H }} />,
            ]
          : [column]}
      </div>
    );
    const png = await renderCard(tree, { width: W, height: H, fonts: interFontFaces() });
    pngCache.set(key, png, PNG_KEEP_MS, png.byteLength);
    return png;
  });
}
