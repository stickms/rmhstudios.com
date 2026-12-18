// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { doiAddressFromSplat, paperLink, paperPath } from '@/components/rmh-research/paper-link';

describe('paperLink: where a paper address leads', () => {
  it('sends an OpenAlex work id to $paperId', () => {
    expect(paperLink('W2626778328')).toEqual({ kind: 'route', to: '/rmh-research/paper/$paperId', params: { paperId: 'W2626778328' } });
    expect(paperLink('w2626778328')).toMatchObject({ params: { paperId: 'W2626778328' } });
  });

  it('sends pmid:, pmcid: and arxiv: without a slash to $paperId', () => {
    expect(paperLink('pmid:32015507')).toMatchObject({ to: '/rmh-research/paper/$paperId', params: { paperId: 'pmid:32015507' } });
    expect(paperLink('pmcid:PMC5815332')).toMatchObject({ to: '/rmh-research/paper/$paperId', params: { paperId: 'pmcid:PMC5815332' } });
    expect(paperLink('arxiv:1706.03762')).toMatchObject({ to: '/rmh-research/paper/$paperId', params: { paperId: 'arxiv:1706.03762' } });
  });

  it('sends a DOI to the splat route with its segments kept, never into $paperId', () => {
    const link = paperLink('doi:10.1038/nature14539');
    expect(link).toEqual({ kind: 'route', to: '/rmh-research/paper/doi/$', params: { _splat: '10.1038/nature14539' } });
    expect(paperPath(link!)).toBe('/rmh-research/paper/doi/10.1038/nature14539');
    // A DOI with more slashes keeps them all, in lower case.
    expect(paperLink('doi:10.1000/ABC/def.2')).toMatchObject({ params: { _splat: '10.1000/abc/def.2' } });
  });

  it('sends an arXiv id with a slash to the arXiv abstract page', () => {
    expect(paperLink('arxiv:hep-th/9901001')).toEqual({ kind: 'external', href: 'https://arxiv.org/abs/hep-th/9901001' });
  });

  it("sends '' to the row's landing URL, and only an http one", () => {
    expect(paperLink('', 'https://example.org/paper')).toEqual({ kind: 'external', href: 'https://example.org/paper' });
    expect(paperLink('', 'javascript:alert(1)')).toBeNull();
    expect(paperLink('')).toBeNull();
  });

  it('encodes a DOI path the way the router does: slashes kept, everything else encoded', () => {
    const link = paperLink('doi:10.1002/(sici)1097-4636<1>');
    expect(paperPath(link!)).toBe('/rmh-research/paper/doi/10.1002/(sici)1097-4636%3C1%3E');
    expect(paperPath(link!)).not.toContain('%2F');
  });

  it('reads a splat back as its DOI address', () => {
    expect(doiAddressFromSplat('10.1038/Nature14539')).toBe('doi:10.1038/nature14539');
    expect(doiAddressFromSplat('/10.1038/nature14539/')).toBe('doi:10.1038/nature14539');
  });
});

describe('paperTarget: a paper address as a kit link', () => {
  it('gives a route with its params, a plain address, or nothing', async () => {
    const { paperTarget } = await import('@/components/rmh-research/paper-link');
    expect(paperTarget('W2626778328')).toEqual({ to: '/rmh-research/paper/$paperId', params: { paperId: 'W2626778328' } });
    expect(paperTarget('doi:10.1038/nature14539')).toEqual({ to: '/rmh-research/paper/doi/$', params: { _splat: '10.1038/nature14539' } });
    expect(paperTarget('', 'https://example.org/p')).toEqual({ href: 'https://example.org/p' });
    expect(paperTarget('', null)).toBeNull();
  });
});
