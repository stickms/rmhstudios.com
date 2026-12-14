/**
 * Copies: OpenAlex's locations as the paper page's list of copies, with version and licence as given, one per landing
 * page, at most 12, and `reusable` only under a licence the site may store and serve.
 */
import { describe, expect, it } from 'vitest';
import { copiesOf, toWork, type RawWork } from '@/lib/rmh-research/scholar/openalex.server';

const raw: RawWork = {
  id: 'https://openalex.org/W2604941166',
  display_name: 'Towards new human rights in the age of neuroscience and neurotechnology',
  locations: [
    {
      landing_page_url: 'https://doi.org/10.1186/s40504-017-0050-1',
      pdf_url: 'https://lsspjournal.biomedcentral.com/track/pdf/10.1186/s40504-017-0050-1',
      is_oa: true,
      license: 'cc-by',
      version: 'publishedVersion',
      source: { display_name: 'Life Sciences Society and Policy', host_organization_name: 'BioMed Central' },
    },
    {
      landing_page_url: 'https://europepmc.org/article/PMC/5447561',
      pdf_url: null,
      is_oa: true,
      license: 'https://openalex.org/licenses/cc-by-nc-nd',
      version: 'acceptedVersion',
      source: { display_name: 'Europe PMC', host_organization_name: null },
    },
    // the same landing page again: listed once
    { landing_page_url: 'https://europepmc.org/article/PMC/5447561', is_oa: true, license: 'cc-by', version: 'publishedVersion', source: null },
    { landing_page_url: 'https://pubmed.ncbi.nlm.nih.gov/28444626', is_oa: false, license: null, version: null, source: { display_name: 'PubMed' } },
    { landing_page_url: null, pdf_url: null, is_oa: true, license: 'cc0' },
  ],
};

describe('copiesOf', () => {
  it('maps versions and licences as OpenAlex gives them, de-duplicated by landing page', () => {
    expect(copiesOf(raw)).toEqual([
      {
        host: 'Life Sciences Society and Policy',
        version: 'published',
        licence: 'cc-by',
        landingUrl: 'https://doi.org/10.1186/s40504-017-0050-1',
        pdfUrl: 'https://lsspjournal.biomedcentral.com/track/pdf/10.1186/s40504-017-0050-1',
        free: true,
        reusable: true,
      },
      {
        host: 'Europe PMC',
        version: 'accepted',
        licence: 'cc-by-nc-nd',
        landingUrl: 'https://europepmc.org/article/PMC/5447561',
        pdfUrl: null,
        free: true,
        reusable: false,
      },
      { host: 'PubMed', version: null, licence: null, landingUrl: 'https://pubmed.ncbi.nlm.nih.gov/28444626', pdfUrl: null, free: false, reusable: false },
    ]);
  });

  it('keeps at most 12', () => {
    const many: RawWork = {
      locations: Array.from({ length: 20 }, (_, i) => ({ landing_page_url: `https://repo.example/${i}`, is_oa: true, license: 'cc-by' })),
    };
    expect(copiesOf(many)).toHaveLength(12);
  });

  it('is on the full work record', () => {
    expect(toWork(raw).copies).toHaveLength(3);
    expect(toWork({ id: 'https://openalex.org/W1' }).copies).toEqual([]);
  });
});
