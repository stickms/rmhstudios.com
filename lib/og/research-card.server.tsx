/**
 * The RMH Research link-preview cards (paper, researcher, field), drawn in the microsite's notation (Concept-script,
 * FINAL.md sections 3 and 8.12): Literata for every word, the judgement bar with its content stroke running over the
 * title, the kind mark in the Formula hand (a for an object, F(ξ) for a concept, f(ξ) for a function), and a measured
 * stroke where a count exists. Day colours only: an unfurl is one image.
 *
 * What a card says comes from the indexes, never from the request (`api/og.research.$kind.$id.server.ts`). A figure the
 * index does not have is left out; nothing is invented. The measured stroke follows the page's own rule: on a paper
 * and a researcher its weight is the citation class (1, 2, 3 or 4px) and its length is fixed, since one count has no
 * scale; on a field its length is the field's count on one linear scale against the largest field.
 *
 * The palette restates `--rr-*` in `components/rmh-research/rmh-research.css` (Day) by hand, because satori cannot
 * read CSS custom properties; `lib/og/__tests__/research-card.test.ts` holds them equal.
 */

import React from 'react';
import satori from '@/lib/og/satori.server';
import { dedupeOgRender, svgToPng } from './render.server';
import { OG_FONT_FORMULA, OG_FONT_LITERATA, researchFontFaces } from './fonts.server';
import { truncate, cardText } from './shared.server';
import { fitText } from './chrome.server';
import { lruL1 } from '@/lib/cached.server';

export const W = 1200;
export const H = 630;

/** `rmh-research.css`, Day: ground, ink, ink2 (7.1:1 on ground), ink3 (5.2:1), hair (decorative). */
export const RESEARCH_PALETTE = {
  ground: '#fbfbf8',
  ink: '#141414',
  ink2: '#565652',
  ink3: '#6b6b66',
  hair: '#d4d4ce',
} as const;
const P = RESEARCH_PALETTE;

const PAD_X = 72;
const PAD_Y = 56;
/** The judgement bar's width and the content stroke's thickness (`--rr-j`, `--rr-c`). */
const BAR = 6;
const STROKE = 3;
/** The longest a measured stroke is drawn. */
export const MEASURE_MAX = 420;

export type ResearchKind = 'object' | 'concept' | 'function';

const KIND_MARK: Record<ResearchKind, string> = { object: 'a', concept: 'F(ξ)', function: 'f(ξ)' };

export interface ResearchCardModel {
  /** Identity of what is drawn; two calls with the same key return the same bytes. */
  cacheKey: string;
  kind: ResearchKind;
  /** "An object", "A concept": the words beside the mark. */
  kindWords: string;
  /** What follows them: "Medicine", "conference paper". */
  detail?: string | null;
  title: string;
  /** Lines under the title: the byline, the venue. */
  lines?: string[];
  /** `r( name ) = 42`: the function sign and the equals in the Formula hand, the name and the value in Literata. */
  equation?: { argument: string; value: string } | null;
  /** A count, drawn as a measured stroke. */
  measure?: { value: string; label: string; weight?: 1 | 2 | 3 | 4; ratio?: number } | null;
  /** Footer path, without the origin. */
  path?: string | null;
}

/** Citation class to stroke weight: 1 to 9 is 1px, 10 to 99 is 2, 100 to 999 is 3, 1,000 or more is 4. */
export function strokeWeight(n: number): 1 | 2 | 3 | 4 {
  if (n >= 1000) return 4;
  if (n >= 100) return 3;
  if (n >= 10) return 2;
  return 1;
}

/** Length of a measured stroke for a value on a linear scale (one division by the largest). Never zero for a count. */
export function strokeLength(ratio: number): number {
  return Math.max(6, Math.round(MEASURE_MAX * Math.min(1, Math.max(0, ratio))));
}

/** The judgement bar with its content stroke leaving it, the logo of the microsite. */
function mark(h = 44): React.ReactElement {
  return (
    <div style={{ display: 'flex', position: 'relative', width: 30, height: h }}>
      <div style={{ display: 'flex', position: 'absolute', left: 0, top: 0, width: 4, height: h, background: P.ink }} />
      <div
        style={{
          display: 'flex',
          position: 'absolute',
          left: 0,
          top: h / 2 - 1.5,
          width: 30,
          height: 3,
          background: P.ink,
        }}
      />
    </div>
  );
}

function titleSize(title: string, hasRows: boolean): number {
  return fitText(title, {
    width: W - PAD_X * 2 - BAR - 30,
    height: hasRows ? 214 : 270,
    steps: [76, 66, 58, 50, 44, 38],
    lineHeight: 1.1,
  });
}

export function researchCardElement(m: ResearchCardModel): React.ReactElement {
  const title = truncate(cardText(m.title), 150) || 'RMH Research';
  const lines = (m.lines ?? []).map((l) => truncate(cardText(l), 140)).filter(Boolean);
  const hasRows = lines.length > 0 || !!m.equation || !!m.measure;
  const size = titleSize(title, hasRows);
  const measure = m.measure;
  const len = measure?.ratio != null ? strokeLength(measure.ratio) : MEASURE_MAX;
  const host = 'rmhstudios.com';
  const footer = `${host}${m.path ?? ''}`;

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: W,
        height: H,
        background: P.ground,
        color: P.ink,
        fontFamily: OG_FONT_LITERATA,
        padding: `${PAD_Y}px ${PAD_X}px`,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center' }}>
        {mark()}
        <span style={{ display: 'flex', marginLeft: 16, fontSize: 28, fontWeight: 600, letterSpacing: -0.3 }}>
          RMH Research
        </span>
      </div>

      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, justifyContent: 'center' }}>
        <div style={{ display: 'flex', alignItems: 'baseline', marginBottom: 22 }}>
          <span style={{ display: 'flex', fontFamily: OG_FONT_FORMULA, fontSize: 40, lineHeight: 1, color: P.ink }}>
            {KIND_MARK[m.kind]}
          </span>
          <span style={{ display: 'flex', marginLeft: 16, fontSize: 24, color: P.ink2 }}>
            {m.detail ? `${m.kindWords} · ${truncate(cardText(m.detail), 60)}` : m.kindWords}
          </span>
        </div>

        {/* the judgement bar on the left, the content stroke over the title */}
        <div style={{ display: 'flex' }}>
          <div style={{ display: 'flex', width: BAR, background: P.ink, flexShrink: 0 }} />
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, paddingLeft: 0 }}>
            <div style={{ display: 'flex', height: STROKE, background: P.ink }} />
            <div style={{ display: 'flex', paddingLeft: 24, paddingTop: 20, paddingBottom: 6 }}>
              <span style={{ display: 'flex', fontSize: size, fontWeight: 600, lineHeight: 1.1, letterSpacing: -1 }}>
                {title}
              </span>
            </div>
            {lines.map((l, i) => (
              <div key={i} style={{ display: 'flex', paddingLeft: 24, marginTop: i === 0 ? 8 : 2 }}>
                <span style={{ display: 'flex', fontSize: 26, lineHeight: 1.35, color: P.ink2 }}>{l}</span>
              </div>
            ))}
            {m.equation ? (
              <div style={{ display: 'flex', paddingLeft: 24, marginTop: 14 }}>
                <span style={{ display: 'flex', alignItems: 'baseline', fontSize: 38, color: P.ink }}>
                  <span style={{ display: 'flex', fontFamily: OG_FONT_FORMULA }}>r(</span>
                  <span style={{ display: 'flex', marginLeft: 12 }}>{truncate(cardText(m.equation.argument), 40)}</span>
                  <span style={{ display: 'flex', fontFamily: OG_FONT_FORMULA, marginLeft: 12 }}>) =</span>
                  <span style={{ display: 'flex', marginLeft: 12, fontWeight: 600 }}>{m.equation.value}</span>
                </span>
              </div>
            ) : null}
          </div>
        </div>

        {measure ? (
          <div style={{ display: 'flex', alignItems: 'center', marginTop: 30, paddingLeft: BAR + 24 }}>
            <div style={{ display: 'flex', width: len, height: measure.weight ?? 4, background: P.ink }} />
            <span style={{ display: 'flex', marginLeft: 22, fontSize: 40, fontWeight: 600, letterSpacing: -0.5 }}>
              {measure.value}
            </span>
            <span style={{ display: 'flex', marginLeft: 12, fontSize: 24, color: P.ink2 }}>{measure.label}</span>
          </div>
        ) : null}
      </div>

      <div style={{ display: 'flex', borderTop: `1px solid ${P.hair}`, paddingTop: 16 }}>
        <span style={{ display: 'flex', fontSize: 20, color: P.ink3 }}>{truncate(footer, 90)}</span>
      </div>
    </div>
  );
}

const PNG_KEEP_MS = 24 * 60 * 60 * 1000;
const pngCache = lruL1('og:research-card', { maxEntries: 120, maxBytes: 24 * 1024 * 1024 });

export function researchCardKey(m: ResearchCardModel): string {
  return `rr-1:${m.cacheKey}`;
}

async function renderUncached(m: ResearchCardModel): Promise<Buffer> {
  const key = researchCardKey(m);
  const hit = pngCache.get<Buffer>(key);
  if (hit) return hit;
  const svg = await satori(researchCardElement(m), { width: W, height: H, fonts: researchFontFaces() });
  const png = await svgToPng(svg, W);
  pngCache.set(key, png, PNG_KEEP_MS, png.byteLength);
  return png;
}

// In-flight dedupe: concurrent requests for one card share a single render.
export function renderResearchCard(m: ResearchCardModel): Promise<Buffer> {
  return dedupeOgRender(`research:${researchCardKey(m)}`, () => renderUncached(m));
}
