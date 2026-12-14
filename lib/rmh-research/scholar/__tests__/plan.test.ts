import { describe, expect, it } from 'vitest';
import { memoFrom, planSources, type PlanInput } from '../search/plan';
import type { WorkSummary } from '../types';

const input = (over: Partial<PlanInput> = {}): PlanInput => ({ source: 'all', sort: 'relevance', type: 'any', field: null, batch: 0, ...over });
const names = (p: ReturnType<typeof planSources>) => p.map((s) => `${s.source}:${s.mode}:${s.reason}`);

describe('planSources', () => {
  it('asks Crossref, OpenAlex titles and PubMed with no field', () => {
    expect(names(planSources(input(), null))).toEqual(['crossref:inline:always', 'openalex-titles:inline:always', 'pubmed:inline:always']);
  });
  it('sends computing to arXiv in the background, not to PubMed', () => {
    expect(names(planSources(input({ field: 17 }), null))).toEqual(['crossref:inline:always', 'openalex-titles:inline:always', 'arxiv:background:field']);
  });
  it('gives the humanities Crossref and titles only', () => {
    expect(names(planSources(input({ field: 12 }), null))).toEqual(['crossref:inline:always', 'openalex-titles:inline:always']);
  });
  it('asks DataCite for datasets, and only DataCite for software', () => {
    expect(planSources(input({ type: 'dataset' }), null).map((s) => s.source)).toEqual(['crossref', 'openalex-titles', 'datacite']);
    expect(planSources(input({ type: 'software' }), null).map((s) => s.source)).toEqual(['datacite']);
  });
  it('leaves titles out of newest and of later batches', () => {
    expect(planSources(input({ sort: 'newest' }), null).map((s) => s.source)).not.toContain('openalex-titles');
    expect(planSources(input({ batch: 1 }), null).map((s) => s.source)).not.toContain('openalex-titles');
  });
  it('starts arXiv from the route memo', () => {
    const memo = { lifeShare: 0.1, arxivShare: 0.35, at: '2026-12-13T00:00:00Z' };
    expect(names(planSources(input(), memo))).toContain('arxiv:background:results');
    const preprints = { ...memo, arxivShare: 0.2 };
    expect(planSources(input(), preprints).map((s) => s.source)).not.toContain('arxiv');
    expect(planSources(input({ type: 'preprint' }), preprints).map((s) => s.source)).toContain('arxiv');
  });
});

describe('memoFrom', () => {
  const row = (field: number | null) => ({ field: field ? { id: field, name: 'x' } : null }) as WorkSummary;
  it('takes the shares of the rows that have a field', () => {
    const memo = memoFrom([row(17), row(17), row(11), row(12), row(null)], new Date('2026-12-13T00:00:00Z'));
    expect(memo).toEqual({ lifeShare: 0.25, arxivShare: 0.5, at: '2026-12-13T00:00:00.000Z' });
  });
  it('is null without a field', () => {
    expect(memoFrom([row(null)])).toBeNull();
  });
});
