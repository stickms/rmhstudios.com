/**
 * The RMH Research cards: the palette they restate from the microsite's stylesheet (Day), the measured stroke's rule,
 * the card path (DOI-safe, versioned) and a real render to a 1200 by 630 PNG with the microsite's faces.
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import sharp from 'sharp';
import { describe, expect, it } from 'vitest';
import {
  H,
  MEASURE_MAX,
  RESEARCH_PALETTE,
  W,
  renderResearchCard,
  researchCardKey,
  strokeLength,
  strokeWeight,
  type ResearchCardModel,
} from '@/lib/og/research-card.server';
import { researchCardPath } from '@/lib/rmh-research/og';
import { RESEARCH_CARD_VERSION } from '@/lib/og/static-card-index';

const css = readFileSync(resolve(process.cwd(), 'components/rmh-research/rmh-research.css'), 'utf8');
const dayToken = (name: string) => new RegExp(`--rr-${name}:\\s*(#[0-9a-fA-F]{6})`).exec(css)?.[1]?.toLowerCase();

const paper: ResearchCardModel = {
  cacheKey: 'paper:W1:12345',
  kind: 'object',
  kindWords: 'An object',
  detail: 'Computer Science',
  title: 'Attention Is All You Need',
  lines: ['Ashish Vaswani et al.', 'Neural Information Processing Systems, 2017'],
  measure: { value: '12,345', label: 'cited by', weight: strokeWeight(12345) },
  path: null,
};

describe('the research card', () => {
  it('restates the Day palette of the stylesheet', () => {
    expect(RESEARCH_PALETTE.ground).toBe(dayToken('ground'));
    expect(RESEARCH_PALETTE.ink).toBe(dayToken('ink'));
    expect(RESEARCH_PALETTE.ink2).toBe(dayToken('ink2'));
    expect(RESEARCH_PALETTE.ink3).toBe(dayToken('ink3'));
    expect(RESEARCH_PALETTE.hair).toBe(dayToken('hair'));
  });

  it('weighs a stroke by citation class and measures it on one linear scale', () => {
    expect([0, 9, 10, 99, 100, 999, 1000].map(strokeWeight)).toEqual([1, 1, 2, 2, 3, 3, 4]);
    expect(strokeLength(1)).toBe(MEASURE_MAX);
    expect(strokeLength(0.5)).toBe(MEASURE_MAX / 2);
    expect(strokeLength(0)).toBeGreaterThan(0);
    expect(strokeLength(7)).toBe(MEASURE_MAX);
  });

  it('keeps a DOI out of the path and carries the card family version', () => {
    expect(researchCardPath('paper', 'W1')).toBe(`/api/og/research/paper/W1?v=${RESEARCH_CARD_VERSION}`);
    expect(researchCardPath('paper', 'doi:10.1038/nature14539')).toBe(
      `/api/og/research/paper/address?id=doi%3A10.1038%2Fnature14539&v=${RESEARCH_CARD_VERSION}`,
    );
  });

  it('keys what it draws', () => {
    expect(researchCardKey(paper)).not.toBe(researchCardKey({ ...paper, cacheKey: 'paper:W1:12346' }));
  });

  it('renders a 1200 by 630 PNG for each kind', async () => {
    const field: ResearchCardModel = {
      cacheKey: 'field:27',
      kind: 'concept',
      kindWords: 'A concept',
      detail: 'a field of science',
      title: 'Medicine',
      lines: ['Search, read and cite the papers of medicine.'],
      measure: { value: '365,759', label: 'new articles, last three months', ratio: 1, weight: 4 },
      path: '/rmh-research/fields/medicine',
    };
    const author: ResearchCardModel = {
      cacheKey: 'author:A1',
      kind: 'object',
      kindWords: 'An object',
      detail: 'Computer Science',
      title: 'Jason R Priem',
      lines: ['OurResearch'],
      equation: { argument: 'Jason R Priem', value: '14' },
      measure: { value: '4,321', label: 'citations', weight: 4 },
      path: '/rmh-research/authors/A5023888391',
    };
    for (const [name, card] of [
      ['paper', paper],
      ['field', field],
      ['author', author],
    ] as const) {
      const png = await renderResearchCard(card);
      const meta = await sharp(png).metadata();
      expect([meta.width, meta.height], name).toEqual([W, H]);
      if (process.env.RR_CARD_OUT) writeFileSync(`${process.env.RR_CARD_OUT}/card-${name}.png`, png);
    }
  });
});
