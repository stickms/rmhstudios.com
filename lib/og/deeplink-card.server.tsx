/**
 * The RMH Deeplink link-preview card, one design for the front page and every page under it
 * (`/api/og/section/deeplink`).
 *
 * It keeps the site's own look (L8, as the med and elections cards do), which is now the clinic: the cool white ground,
 * a white leaf with a hairline edge, the title in Geist in graphite ink, the eyebrow in Geist Mono in the one teal
 * accent, and a short accent rule. Flat colours only: an unfurl is one image.
 *
 * Words are fixed copy from `lib/og/static-cards.ts`, never text from a request. The palette restates `--dl-*` in
 * `components/deeplink/deeplink.css` by hand, because satori cannot read CSS custom properties.
 */

import React from 'react';
import satori from '@/lib/og/satori.server';
import { lruL1 } from '@/lib/cached.server';
import { dedupeOgRender, svgToPng } from './render.server';
import { OG_FONT_MONO, OG_FONT_SANS, satoriFontFaces } from './fonts.server';

export const W = 1200;
export const H = 630;

/** `deeplink.css` `.dl-root`. */
export const DEEPLINK_PALETTE = {
  ground: '#eef1f3',
  leaf: '#ffffff',
  hairline: '#d3dae0',
  ink: '#0c1116',
  soft: '#46505a',
  accent: '#005f57',
} as const;
const P = DEEPLINK_PALETTE;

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
    const tree = (
      <div
        style={{
          display: 'flex',
          width: W,
          height: H,
          padding: 40,
          backgroundColor: P.ground,
          fontFamily: OG_FONT_SANS,
          color: P.ink,
        }}
      >
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            justifyContent: 'center',
            flexGrow: 1,
            padding: '0 72px',
            backgroundColor: P.leaf,
            border: `1px solid ${P.hairline}`,
            borderRadius: 28,
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center' }}>
            <div style={{ display: 'flex', width: 56, height: 3, backgroundColor: P.accent, marginRight: 20 }} />
            <div style={{ display: 'flex', fontFamily: OG_FONT_MONO, fontSize: 24, letterSpacing: 4, color: P.accent }}>
              {m.eyebrow}
            </div>
          </div>
          <div
            style={{
              display: 'flex',
              marginTop: 28,
              fontSize: m.title.length > 28 ? 76 : 100,
              fontWeight: 600,
              letterSpacing: -2,
              lineHeight: 1.04,
            }}
          >
            {m.title}
          </div>
          <div style={{ display: 'flex', marginTop: 28, maxWidth: 860, fontSize: 32, lineHeight: 1.35, color: P.soft }}>
            {m.subtitle}
          </div>
        </div>
      </div>
    );
    const svg = await satori(tree, {
      width: W,
      height: H,
      fonts: satoriFontFaces({ weights: [400, 600], mono: true }),
    });
    const png = await svgToPng(svg, W);
    pngCache.set(key, png, PNG_KEEP_MS, png.byteLength);
    return png;
  });
}
