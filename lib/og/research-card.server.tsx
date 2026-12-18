/**
 * The RMH Research link-preview cards (paper, researcher, field), drawn in the microsite's notation (Concept-script,
 * FINAL.md sections 3 and 8.12): Literata for every word, the judgement bar with its content stroke running over the
 * title, the kind mark in the Formula hand (a for an object, F(ξ) for a concept, f(ξ) for a function), and a measured
 * stroke where a count exists. Day colours only: an unfurl is one image.
 *
 * What a card says comes from the indexes, never from the request (`api/og.research.$kind.$id.server.ts`). A figure the
 * index does not have is left out; nothing is invented. The measured stroke follows the page's own rule: on a paper
 * and a researcher the figure stands alone, since one count has no scale; on a field a bar beside it is the field's
 * count on one linear scale against the largest field.
 *
 * The card is the head of the paper: the same paper ground and ink, a kind word set small over a rule, the title, the
 * byline and one figure with its label. The palette restates `--pp-*` in `components/rmh-research/paper/paper.css`
 * (Day) by hand, because satori cannot read CSS custom properties; `lib/og/__tests__/research-card.test.ts` holds
 * them equal.
 */

import React from 'react';
import satori from '@/lib/og/satori.server';
import { dedupeOgRender, svgToPng } from './render.server';
import { OG_FONT_LITERATA, researchFontFaces } from './fonts.server';
import { truncate, cardText } from './shared.server';
import { fitText } from './chrome.server';
import { lruL1 } from '@/lib/cached.server';

export const W = 1200;
export const H = 630;

/** `paper.css`, Day: paper, ink, ink2, ink3 and hair. */
export const RESEARCH_PALETTE = {
  ground: '#f5f4ee',
  ink: '#131311',
  ink2: '#4d4d47',
  ink3: '#66665f',
  hair: '#d8d5cb',
} as const;
const P = RESEARCH_PALETTE;

const PAD_X = 72;
const PAD_Y = 56;
/** The rule over the title. */
const RULE = 2;
/** The longest a measured stroke is drawn. */
export const MEASURE_MAX = 420;

export interface ResearchCardModel {
  /** Identity of what is drawn; two calls with the same key return the same bytes. */
  cacheKey: string;
  /** "Paper", "Researcher", "Field": what the page is, set small over the rule. */
  kindWords: string;
  /** What follows them: "Medicine", "conference paper". */
  detail?: string | null;
  title: string;
  /** Lines under the title: the byline, the venue. */
  lines?: string[];
  /** The researcher's measured r-index, drawn as a line of its own. */
  equation?: { argument: string; value: string } | null;
  /** A count, drawn as a measured stroke. */
  measure?: { value: string; label: string; ratio?: number } | null;
  /** Footer path, without the origin. */
  path?: string | null;
}

/** Length of a measured stroke for a value on a linear scale (one division by the largest). Never zero for a count. */
export function strokeLength(ratio: number): number {
  return Math.max(6, Math.round(MEASURE_MAX * Math.min(1, Math.max(0, ratio))));
}

function titleSize(title: string, hasRows: boolean): number {
  return fitText(title, {
    width: W - PAD_X * 2,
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
      <span style={{ display: 'flex', fontSize: 28, fontWeight: 600, letterSpacing: -0.3 }}>RMH Research</span>

      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, justifyContent: 'center' }}>
        <span style={{ display: 'flex', fontSize: 24, color: P.ink2, marginBottom: 14 }}>
          {m.detail ? `${m.kindWords} · ${truncate(cardText(m.detail), 60)}` : m.kindWords}
        </span>
        <div style={{ display: 'flex', height: RULE, background: P.ink }} />
        <div style={{ display: 'flex', paddingTop: 22, paddingBottom: 6 }}>
          <span style={{ display: 'flex', fontSize: size, fontWeight: 600, lineHeight: 1.1, letterSpacing: -1 }}>
            {title}
          </span>
        </div>
        {lines.map((l, i) => (
          <div key={i} style={{ display: 'flex', marginTop: i === 0 ? 8 : 2 }}>
            <span style={{ display: 'flex', fontSize: 26, lineHeight: 1.35, color: P.ink2 }}>{l}</span>
          </div>
        ))}
        {m.equation ? (
          <div style={{ display: 'flex', marginTop: 14 }}>
            <span style={{ display: 'flex', alignItems: 'baseline', fontSize: 34, color: P.ink }}>
              <span style={{ display: 'flex', color: P.ink2 }}>r-index</span>
              <span style={{ display: 'flex', marginLeft: 12, fontWeight: 600 }}>{m.equation.value}</span>
            </span>
          </div>
        ) : null}

        {measure ? (
          <div style={{ display: 'flex', alignItems: 'center', marginTop: 28 }}>
            {measure.ratio != null ? (
              <div style={{ display: 'flex', width: len, height: 6, background: P.ink, marginRight: 22 }} />
            ) : null}
            <span style={{ display: 'flex', fontSize: 40, fontWeight: 600, letterSpacing: -0.5 }}>{measure.value}</span>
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
  return `rr-2:${m.cacheKey}`;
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
