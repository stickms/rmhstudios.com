/**
 * The RMH Deeplink link-preview card, one design for the front page and every page under it
 * (`/api/og/section/deeplink`).
 *
 * It keeps the site's own look (L8, as the med and elections cards do): the hatched lapis ground, a double gilt frame,
 * the title in IM Fell English in flat gilt, the subtitle in italic vellum, and the Zaman astrolabe printed as a gilt
 * mask on the lapis (the same `astrolabe-zaman-560.webp` the page uses, its ink moved to a gilt PNG with sharp, since
 * satori draws no CSS mask). Light on dark, flat colours only: an unfurl is one image.
 *
 * Words are fixed copy from `lib/og/static-cards.ts`, never text from a request. The palette restates `--dl-*` in
 * `components/deeplink/deeplink.css` by hand, because satori cannot read CSS custom properties.
 */

import React from 'react';
import sharp from 'sharp';
import satori from '@/lib/og/satori.server';
import { lruL1 } from '@/lib/cached.server';
import { dedupeOgRender, svgToPng } from './render.server';
import { imFellFontFaces, OG_FONT_IM_FELL } from './fonts.server';
import { readImageSource } from './media.server';
import { orFallback } from '@/lib/errors/settle';

export const W = 1200;
export const H = 630;

/** `deeplink.css` `.dl-root`. */
export const DEEPLINK_PALETTE = {
  lapis1: '#0b1640',
  lapis0: '#050b24',
  gilt: '#d9b65c',
  giltLo: '#8f6d27',
  giltHi: '#f6e3a1',
  vellum: '#f1e6c8',
  text: '#efe4c6',
} as const;
const P = DEEPLINK_PALETTE;

const ASTRO_SRC = '/deeplink/astrolabe-zaman-560.webp';
const ASTRO_W = 400;

let astroSize = { w: ASTRO_W, h: ASTRO_W };
let astroPromise: Promise<string | null> | null = null;
/** The astrolabe's ink as flat gilt on transparent: the picture's alpha channel under a gilt fill. */
function astrolabeDataUri(): Promise<string | null> {
  astroPromise ??= orFallback(async () => {
    const bytes = await readImageSource(ASTRO_SRC);
    if (!bytes) return null;
    const sized = sharp(bytes).resize({ width: ASTRO_W }).ensureAlpha();
    const { data, info } = await sized.raw().toBuffer({ resolveWithObject: true });
    // The picture's alpha, under a flat gilt fill.
    const gilt = [0xd9, 0xb6, 0x5c];
    const out = Buffer.alloc(data.length);
    for (let i = 0; i < data.length; i += 4) {
      out[i] = gilt[0]!;
      out[i + 1] = gilt[1]!;
      out[i + 2] = gilt[2]!;
      out[i + 3] = data[i + 3]!;
    }
    const png = await sharp(out, { raw: { width: info.width, height: info.height, channels: 4 } })
      .png()
      .toBuffer();
    astroSize = { w: info.width, h: info.height };
    return `data:image/png;base64,${png.toString('base64')}`;
  }, null, { source: 'og:deeplink-astrolabe' });
  return astroPromise;
}

const pngCache = lruL1('og:deeplink-card', { maxEntries: 40, maxBytes: 8 * 1024 * 1024 });
const PNG_KEEP_MS = 30 * 60 * 1000;

export interface DeeplinkCardInput {
  eyebrow: string;
  title: string;
  subtitle: string;
}

/** What the card draws, as data. Exported for tests. */
export function deeplinkCardModel(d: DeeplinkCardInput) {
  return { eyebrow: d.eyebrow.toUpperCase(), title: d.title, subtitle: d.subtitle };
}

export function renderDeeplinkCard(d: DeeplinkCardInput): Promise<Buffer> {
  const key = `${d.eyebrow}|${d.title}|${d.subtitle}`;
  const hit = pngCache.get<Buffer>(key);
  if (hit) return Promise.resolve(hit);
  return dedupeOgRender(`deeplink:${key}`, async () => {
    const m = deeplinkCardModel(d);
    const astro = await astrolabeDataUri();
    const tree = (
      <div
        style={{
          display: 'flex',
          width: W,
          height: H,
          position: 'relative',
          backgroundColor: P.lapis1,
          backgroundImage:
            'repeating-linear-gradient(135deg, rgba(255,255,255,0.025) 0px, rgba(255,255,255,0.025) 1px, rgba(255,255,255,0) 1px, rgba(255,255,255,0) 7px)',
          fontFamily: OG_FONT_IM_FELL,
          color: P.text,
        }}
      >
        {astro ? (
          <img
            src={astro}
            width={astroSize.w}
            height={astroSize.h}
            style={{ position: 'absolute', right: 40, top: 60, opacity: 0.85 }}
            alt=""
          />
        ) : null}
        <div
          style={{
            display: 'flex',
            position: 'absolute',
            left: 24,
            top: 24,
            right: 24,
            bottom: 24,
            border: `4px double ${P.gilt}`,
          }}
        />
        <div
          style={{
            display: 'flex',
            position: 'absolute',
            left: 42,
            top: 42,
            right: 42,
            bottom: 42,
            border: `1px solid ${P.giltLo}`,
          }}
        />
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            justifyContent: 'center',
            position: 'absolute',
            left: 96,
            top: 96,
            bottom: 96,
            width: 700,
          }}
        >
          <div style={{ display: 'flex', fontSize: 26, letterSpacing: 4, color: P.gilt }}>{m.eyebrow}</div>
          <div
            style={{
              display: 'flex',
              marginTop: 22,
              fontSize: 104,
              lineHeight: 1.02,
              color: P.gilt,
              fontStyle: 'normal',
            }}
          >
            {m.title}
          </div>
          <div
            style={{
              display: 'flex',
              marginTop: 30,
              fontSize: 36,
              lineHeight: 1.3,
              color: P.vellum,
              fontStyle: 'italic',
            }}
          >
            {m.subtitle}
          </div>
        </div>
      </div>
    );
    const svg = await satori(tree, { width: W, height: H, fonts: imFellFontFaces() });
    const png = await svgToPng(svg, W);
    pngCache.set(key, png, PNG_KEEP_MS, png.byteLength);
    return png;
  });
}
