// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string; [k: string]: unknown }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));

const { SourceCredits, RequiredCredits } = await import('@/components/rmh-research/SourceCredits');
const { SourcesNote } = await import('@/components/rmh-research/SourcesNote');
const { NCBI_COPYRIGHT_URL, NCBI_DISCLAIMER_URL } = await import('@/lib/rmh-research/scholar/sources');

const ARXIV = 'Thank you to arXiv for use of its open access interoperability.';
const NCBI = 'PubMed records come from the U.S. National Library of Medicine.';
const html = (el: ReturnType<typeof createElement>) => renderToString(el).replace(/<!-- -->/g, '');

describe('the sources named beside their data', () => {
  it('carries the NCBI line and both its links when PubMed gave the record', () => {
    const out = html(createElement(SourceCredits, { used: ['pubmed'], provenance: { record: 'pubmed', abstract: 'pubmed', citedBy: null } }));
    expect(out).toContain(NCBI);
    expect(out).toContain(`href="${NCBI_DISCLAIMER_URL}"`);
    expect(out).toContain(`href="${NCBI_COPYRIGHT_URL}"`);
    expect(out).toContain('NCBI disclaimer');
    expect(out).toContain('Copyright');
    expect(out).toContain('Record from <a class="pp-credit-name" href="https://pubmed.ncbi.nlm.nih.gov"');
  });

  it("carries arXiv's sentence verbatim when the paper has an arXiv id or record", () => {
    expect(html(createElement(SourceCredits, { used: ['openalex'], arxivId: '1706.03762' }))).toContain(ARXIV);
    expect(html(createElement(SourceCredits, { used: ['arxiv'], provenance: { record: 'arxiv', abstract: 'arxiv', citedBy: null } }))).toContain(ARXIV);
  });

  it('names Europe PMC', () => {
    const out = html(createElement(SourceCredits, { used: ['europepmc'] }));
    expect(out).toContain('Europe PMC');
    expect(out).toContain('href="https://europepmc.org"');
  });

  it('adds nothing for the open (CC0) sources beyond their names', () => {
    const out = html(createElement(SourceCredits, { used: ['openalex'], provenance: { record: 'openalex', abstract: 'openalex', citedBy: 'openalex' } }));
    expect(out).toContain('Record from');
    expect(out).not.toContain(NCBI);
    expect(out).not.toContain(ARXIV);
    expect(html(createElement(RequiredCredits, { ncbi: false, arxiv: false }))).toBe('');
  });

  it('under search results, gives the count and names the indexes that did not answer, and the notices PubMed and arXiv need', () => {
    const out = html(
      createElement(SourcesNote, {
        result: {
          kind: 'works',
          source: 'all',
          total: 1200,
          exactTotal: false,
          page: 1,
          perPage: 20,
          hasMore: false,
          results: [],
          years: [],
          yearsScope: 'results',
          sortApplied: 'relevance',
          typeApplied: 'any',
          sources: [
            { source: 'crossref', state: 'ok', total: 1200, reason: 'always' },
            { source: 'pubmed', state: 'empty', total: 0, reason: 'always' },
            { source: 'arxiv', state: 'pending', total: null, reason: 'results' },
            { source: 'datacite', state: 'skipped', skip: 'busy', total: null, reason: 'type' },
            { source: 'openalex', state: 'error', total: null, reason: 'always' },
          ],
          pending: ['arxiv'],
          pass: 0,
          notices: [],
          level: 'normal',
          until: null,
        },
      }),
    );
    expect(out).toContain('1,200 found');
    expect(out).toContain('OpenAlex did not answer.');
    expect(out).toContain('DataCite left out this time.');
    expect(out).not.toContain('Nothing found');
    expect(out).not.toContain('Still answering');
    expect(out).toContain(NCBI);
    expect(out).toContain(ARXIV);
    expect(out).toContain('How this list is ordered');
  });
});
