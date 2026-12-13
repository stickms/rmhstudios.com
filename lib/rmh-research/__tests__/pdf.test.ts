/**
 * The research reader's PDF fetcher (`scholar/pdf.server.ts`) with the network and storage replaced: which URLs it
 * tries and in what order, what it accepts as a PDF, what it remembers (only failures that say something about the
 * paper), the site's hourly budget, and the prune of old copies. Every case uses its own paper id, because the
 * stored-size cache and the failure cache live for the whole file.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@/lib/ssrf-guard.server', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/ssrf-guard.server')>();
  return { ...actual, safeFetch: vi.fn() };
});

vi.mock('@/lib/storage/s3.server', () => ({
  getObject: vi.fn(),
  getObjectSize: vi.fn(),
  putObject: vi.fn(),
  getObjectStream: vi.fn(),
  listObjectEntries: vi.fn(),
  deleteObject: vi.fn(),
}));

// The real limiter (in process, no Redis here), so a case can spend the site's hourly budget with one answer.
vi.mock('@/lib/rate-limit.server', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/rate-limit.server')>();
  return { ...actual, checkRateLimit: vi.fn(actual.checkRateLimit) };
});

vi.mock('@/lib/rmh-research/scholar/openalex.server', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/rmh-research/scholar/openalex.server')>();
  return { ...actual, pdfCandidates: vi.fn() };
});

vi.mock('@/lib/rmh-research/scholar/service.server', () => ({ fullWork: vi.fn() }));

import { checkRateLimit } from '@/lib/rate-limit.server';
import { SsrfError, safeFetch } from '@/lib/ssrf-guard.server';
import { deleteObject, getObject, getObjectSize, listObjectEntries, putObject } from '@/lib/storage/s3.server';
import {
  europePmcPdfUrl,
  MAX_PDF_CANDIDATES,
  mayRedistribute,
  pdfCandidates,
  pdfCandidatesOf,
  type RawWork,
} from '@/lib/rmh-research/scholar/openalex.server';
import { fullWork } from '@/lib/rmh-research/scholar/service.server';
import {
  ensurePdf,
  MAX_PDF_BYTES,
  normalizePdfId,
  pdfStorageKey,
  pruneStoredPdfs,
} from '@/lib/rmh-research/scholar/pdf.server';
import type { Work } from '@/lib/rmh-research/scholar/types';

const fetchMock = vi.mocked(safeFetch);
const candidatesMock = vi.mocked(pdfCandidates);

const PDF = Buffer.from('%PDF-1.7\n1 0 obj << /Type /Catalog >> endobj\ntrailer\n%%EOF\n', 'latin1');
const HTML = '<!doctype html><html><head><title>Just a moment...</title></head><body>Checking your browser</body></html>';

function pdfResponse(body: Buffer = PDF, type = 'application/pdf'): Response {
  return new Response(new Uint8Array(body), { status: 200, headers: { 'content-type': type } });
}

function candidates(...urls: string[]) {
  return { urls, landingUrl: 'https://doi.org/10.1000/example', hostUrl: urls[0] ?? null };
}

beforeEach(() => {
  fetchMock.mockReset();
  candidatesMock.mockReset();
  vi.mocked(fullWork).mockReset();
  vi.mocked(getObjectSize).mockReset().mockResolvedValue(null);
  vi.mocked(getObject).mockReset().mockResolvedValue(null);
  vi.mocked(putObject).mockReset().mockResolvedValue(undefined);
});

describe('pdfCandidatesOf', () => {
  const raw: RawWork = {
    id: 'https://openalex.org/W100',
    doi: 'https://doi.org/10.1000/xyz',
    ids: {
      openalex: 'https://openalex.org/W100',
      arxiv: 'https://arxiv.org/abs/1706.03762',
      pmcid: 'https://www.ncbi.nlm.nih.gov/pmc/articles/5815332',
    },
    best_oa_location: { is_oa: true, pdf_url: 'https://repo.example.org/best.pdf', landing_page_url: null, license: 'cc-by' },
    primary_location: {
      is_oa: true,
      pdf_url: 'https://publisher.example.com/article.pdf',
      landing_page_url: 'https://publisher.example.com/article',
      license: 'cc-by',
    },
    locations: [
      { is_oa: true, pdf_url: 'https://publisher.example.com/article.pdf', license: 'cc-by' },
      { is_oa: false, pdf_url: 'https://closed.example.com/paywalled.pdf', license: 'cc-by' },
      { is_oa: true, pdf_url: 'http://plain.example.org/insecure.pdf', license: 'cc-by' },
      { is_oa: true, pdf_url: 'https://user:secret@creds.example.org/x.pdf', license: 'cc-by' },
      { is_oa: true, pdf_url: 'https://arxiv.org/pdf/1706.03762', license: 'cc-by' },
      { is_oa: true, pdf_url: null, license: 'cc-by' },
      { is_oa: true, pdf_url: 'https://mirror.example.net/copy.pdf', license: 'cc-by' },
      { is_oa: true, pdf_url: null, landing_page_url: 'https://europepmc.org/article/PMC/PMC5815332', license: 'cc-by' },
    ],
  };

  it('orders arXiv, the best location, the other open locations, then Europe PMC; https only and deduplicated', () => {
    const got = pdfCandidatesOf(raw);
    expect(got.urls).toEqual([
      'https://arxiv.org/pdf/1706.03762',
      'https://repo.example.org/best.pdf',
      'https://publisher.example.com/article.pdf',
      'https://mirror.example.net/copy.pdf',
      'https://europepmc.org/articles/PMC5815332?pdf=render',
    ]);
    expect(got.landingUrl).toBe('https://publisher.example.com/article');
  });

  it('caps the list and keeps the last slot for Europe PMC', () => {
    const many: RawWork = {
      ...raw,
      locations: [
        ...(raw.locations ?? []),
        ...Array.from({ length: 10 }, (_, i) => ({ is_oa: true, pdf_url: `https://r${i}.example.org/p.pdf`, license: 'cc-by' })),
      ],
    };
    const got = pdfCandidatesOf(many).urls;
    expect(got).toHaveLength(MAX_PDF_CANDIDATES);
    expect(got[0]).toBe('https://arxiv.org/pdf/1706.03762');
    expect(got[MAX_PDF_CANDIDATES - 1]).toBe(europePmcPdfUrl('PMC5815332'));
  });

  it('falls back to the DOI for a landing page and lists nothing without an open copy', () => {
    const closed: RawWork = { doi: 'https://doi.org/10.1000/closed', locations: [{ is_oa: false, pdf_url: 'https://x.org/a.pdf' }] };
    expect(pdfCandidatesOf(closed)).toEqual({ urls: [], landingUrl: 'https://doi.org/10.1000/closed', hostUrl: null });
  });

  it('keeps only copies whose licence lets the site serve them, and links to the others at their host', () => {
    const nc: RawWork = {
      ids: { arxiv: 'https://arxiv.org/abs/2101.00001' },
      locations: [
        { is_oa: true, pdf_url: 'https://repo.example.org/nc.pdf', license: 'cc-by-nc' },
        { is_oa: true, pdf_url: 'https://arxiv.org/pdf/2101.00001', license: null },
      ],
    };
    expect(pdfCandidatesOf(nc)).toMatchObject({ urls: [], hostUrl: 'https://repo.example.org/nc.pdf' });
  });

  it('reads OpenAlex licence ids in either spelling and lets only redistributable licences through', () => {
    expect(mayRedistribute({ is_oa: true, license: 'cc-by' })).toBe(true);
    expect(mayRedistribute({ is_oa: true, license: 'https://openalex.org/licenses/public-domain' })).toBe(true);
    expect(mayRedistribute({ is_oa: true, license: 'CC0' })).toBe(true);
    for (const license of ['cc-by-nc', 'cc-by-nc-nd', 'cc-by-nc-sa', 'other-oa', 'publisher-specific-oa', 'mit', '', null]) {
      expect(mayRedistribute({ is_oa: true, license })).toBe(false);
    }
    expect(mayRedistribute({ is_oa: false, license: 'cc-by' })).toBe(false);
    expect(mayRedistribute(null)).toBe(false);
  });

  it('lists Europe PMC only when the PMC copy itself is openly licensed', () => {
    const pmc = (license: string | null): RawWork => ({
      ids: { pmcid: 'https://www.ncbi.nlm.nih.gov/pmc/articles/5815332' },
      locations: [{ is_oa: true, license, pdf_url: null, landing_page_url: 'https://www.ncbi.nlm.nih.gov/pmc/articles/PMC5815332' }],
    });
    expect(pdfCandidatesOf(pmc(null))).toMatchObject({
      urls: [],
      hostUrl: 'https://www.ncbi.nlm.nih.gov/pmc/articles/PMC5815332',
    });
    expect(pdfCandidatesOf(pmc('cc-by-nc')).urls).toEqual([]);
    expect(pdfCandidatesOf(pmc('cc-by')).urls).toEqual([europePmcPdfUrl('PMC5815332')]);
  });

  it('reads both spellings of a PMC id', () => {
    expect(europePmcPdfUrl('PMC123')).toBe('https://europepmc.org/articles/PMC123?pdf=render');
    expect(europePmcPdfUrl('https://www.ncbi.nlm.nih.gov/pmc/articles/123/')).toBe(
      'https://europepmc.org/articles/PMC123?pdf=render',
    );
    expect(europePmcPdfUrl('not-an-id')).toBeNull();
    expect(europePmcPdfUrl(null)).toBeNull();
  });
});

describe('ids', () => {
  it('accepts an OpenAlex work id or a PMID and nothing else', () => {
    expect(normalizePdfId('w123')).toBe('W123');
    expect(normalizePdfId(' PMID:42 ')).toBe('pmid:42');
    for (const bad of ['https://evil.example/x.pdf', 'A123', 'W1', 'doi:10.1/x', 'pmid:abc', '../W123', 'W123/../x']) {
      expect(normalizePdfId(bad), bad).toBeNull();
    }
    expect(pdfStorageKey('W123')).toBe('rmh-research/pdf/W123.pdf');
    expect(pdfStorageKey('pmid:42')).toBe('rmh-research/pdf/pmid-42.pdf');
  });

  it('refuses anything else without asking a source', async () => {
    await expect(ensurePdf('https://evil.example/file.pdf')).resolves.toEqual({
      ok: false,
      reason: 'none',
      landingUrl: null,
      hostUrl: null,
    });
    expect(candidatesMock).not.toHaveBeenCalled();
    expect(fetchMock).not.toHaveBeenCalled();
  });
});

describe('ensurePdf', () => {
  it('serves a stored copy without fetching', async () => {
    vi.mocked(getObjectSize).mockResolvedValue(4321);
    vi.mocked(getObject).mockResolvedValue({ body: Buffer.from('{"host":"arxiv.org"}'), contentType: 'application/json' });
    await expect(ensurePdf('W1001')).resolves.toEqual({
      ok: true,
      key: 'rmh-research/pdf/W1001.pdf',
      bytes: 4321,
      host: 'arxiv.org',
    });
    expect(getObjectSize).toHaveBeenCalledWith('rmh-research/pdf/W1001.pdf');
    expect(candidatesMock).not.toHaveBeenCalled();
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('fetches the first candidate that is a PDF, stores it, and asks with the site user agent', async () => {
    candidatesMock.mockResolvedValue(candidates('https://www.arxiv.org/pdf/1', 'https://second.example.org/p.pdf'));
    fetchMock.mockResolvedValueOnce(pdfResponse());
    const got = await ensurePdf('W1002');
    expect(got).toEqual({ ok: true, key: 'rmh-research/pdf/W1002.pdf', bytes: PDF.length, host: 'arxiv.org' });
    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url, init] = fetchMock.mock.calls[0]!;
    expect(url).toBe('https://www.arxiv.org/pdf/1');
    expect(init).toMatchObject({
      maxRedirects: 5,
      headers: {
        'User-Agent': 'rmhstudios-research/1.0 (+https://rmhstudios.com/rmh-research)',
        Accept: 'application/pdf,*/*;q=0.5',
        'Accept-Encoding': 'identity',
      },
    });
    expect(init?.timeoutMs).toBeLessThanOrEqual(20_000);
    expect(putObject).toHaveBeenCalledWith('rmh-research/pdf/W1002.pdf', PDF, 'application/pdf');
    // The host it came from is kept beside it.
    expect(vi.mocked(putObject).mock.calls[1]?.[0]).toBe('rmh-research/pdf/W1002.json');
  });

  it('judges by the magic bytes, not the declared type: a page labelled PDF is not one', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1', 'https://b.example.org/2'));
    fetchMock
      .mockResolvedValueOnce(pdfResponse(Buffer.from(HTML), 'application/pdf'))
      .mockResolvedValueOnce(pdfResponse(PDF, 'application/octet-stream'));
    const got = await ensurePdf('W1003');
    expect(got).toMatchObject({ ok: true, host: 'b.example.org' });
    expect(putObject).toHaveBeenCalledWith('rmh-research/pdf/W1003.pdf', PDF, 'application/pdf');
  });

  it('accepts a PDF whose header sits after a few bytes of junk, and refuses a zip that mentions one', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/zip', 'https://b.example.org/junk'));
    const zip = Buffer.concat([Buffer.from([0x50, 0x4b, 0x03, 0x04]), Buffer.from('%PDF-1.4 inside')]);
    const junk = Buffer.concat([Buffer.from('\r\n\r\n'), PDF]);
    fetchMock.mockResolvedValueOnce(pdfResponse(zip)).mockResolvedValueOnce(pdfResponse(junk));
    await expect(ensurePdf('W1004')).resolves.toMatchObject({ ok: true, host: 'b.example.org' });
  });

  it('reports an HTML landing page or bot check as not-pdf, without reading it', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1'));
    const html = pdfResponse(Buffer.from(HTML), 'text/html; charset=utf-8');
    fetchMock.mockResolvedValueOnce(html);
    await expect(ensurePdf('W1005')).resolves.toEqual({
      ok: false,
      reason: 'not-pdf',
      landingUrl: 'https://doi.org/10.1000/example',
      hostUrl: 'https://a.example.org/1',
    });
    expect(putObject).not.toHaveBeenCalled();
  });

  it('refuses a PDF over the cap, declared or streamed', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/big', 'https://b.example.org/chunked'));
    const declared = new Response('%PDF-', {
      status: 200,
      headers: { 'content-type': 'application/pdf', 'content-length': String(MAX_PDF_BYTES + 1) },
    });
    // No length header: the cap is found while reading.
    const chunk = new Uint8Array(8 * 1024 * 1024);
    let sent = 0;
    const streamed = new Response(
      new ReadableStream<Uint8Array>({
        pull(controller) {
          if (sent > MAX_PDF_BYTES) controller.close();
          else {
            sent += chunk.byteLength;
            controller.enqueue(chunk);
          }
        },
      }),
      { status: 200, headers: { 'content-type': 'application/pdf' } },
    );
    fetchMock.mockResolvedValueOnce(declared).mockResolvedValueOnce(streamed);
    await expect(ensurePdf('W1006')).resolves.toMatchObject({ ok: false, reason: 'too-large' });
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(putObject).not.toHaveBeenCalled();
  });

  it('falls through an unreachable source (a refused address, an error status, a broken connection) to the next', async () => {
    candidatesMock.mockResolvedValue(
      candidates('https://private.example.org/1', 'https://down.example.org/2', 'https://reset.example.org/3', 'https://ok.example.org/4'),
    );
    fetchMock
      .mockRejectedValueOnce(new SsrfError('Resolves to a private address'))
      .mockResolvedValueOnce(new Response('busy', { status: 503 }))
      .mockRejectedValueOnce(new TypeError('fetch failed'))
      .mockResolvedValueOnce(pdfResponse());
    await expect(ensurePdf('W1007')).resolves.toMatchObject({ ok: true, host: 'ok.example.org' });
    expect(fetchMock.mock.calls.map((c) => c[0])).toEqual([
      'https://private.example.org/1',
      'https://down.example.org/2',
      'https://reset.example.org/3',
      'https://ok.example.org/4',
    ]);
  });

  it('says unreachable when every source failed to answer', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1', 'https://b.example.org/2'));
    fetchMock.mockRejectedValueOnce(new SsrfError('Disallowed protocol: http:')).mockResolvedValueOnce(new Response('', { status: 404 }));
    await expect(ensurePdf('W1008')).resolves.toMatchObject({ ok: false, reason: 'unreachable' });
  });

  it('reports the most telling failure: a page beats a dead host', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1', 'https://b.example.org/2'));
    fetchMock
      .mockResolvedValueOnce(pdfResponse(Buffer.from(HTML), 'text/html'))
      .mockRejectedValueOnce(new TypeError('fetch failed'));
    await expect(ensurePdf('W1009')).resolves.toMatchObject({ ok: false, reason: 'not-pdf' });
  });

  it('remembers a failure and does not ask the sources again', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1'));
    fetchMock.mockImplementation(async () => pdfResponse(Buffer.from(HTML), 'text/html'));
    const first = await ensurePdf('W1010');
    const second = await ensurePdf('w1010');
    expect(first).toMatchObject({ ok: false, reason: 'not-pdf' });
    expect(second).toEqual(first);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(candidatesMock).toHaveBeenCalledTimes(1);
  });

  it('does not remember a failure of the index itself', async () => {
    candidatesMock.mockRejectedValueOnce(new Error('OpenAlex 503')).mockResolvedValueOnce(candidates('https://a.example.org/1'));
    fetchMock.mockResolvedValueOnce(pdfResponse());
    await expect(ensurePdf('W1011')).resolves.toMatchObject({ ok: false, reason: 'unreachable' });
    await expect(ensurePdf('W1011')).resolves.toMatchObject({ ok: true });
  });

  it('shares one fetch between concurrent requests for a paper', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1'));
    let release: (r: Response) => void = () => {};
    fetchMock.mockReturnValueOnce(new Promise<Response>((resolve) => (release = resolve)));
    const both = Promise.all([ensurePdf('W1012'), ensurePdf('W1012')]);
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    release(pdfResponse());
    const [a, b] = await both;
    expect(a).toMatchObject({ ok: true });
    expect(b).toEqual(a);
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('says none when no source lists an open PDF, with the landing page to offer', async () => {
    candidatesMock.mockResolvedValue({ urls: [], landingUrl: 'https://publisher.example.com/a', hostUrl: null });
    await expect(ensurePdf('W1013')).resolves.toEqual({
      ok: false,
      reason: 'none',
      landingUrl: 'https://publisher.example.com/a',
      hostUrl: null,
    });
    candidatesMock.mockResolvedValue(null);
    await expect(ensurePdf('W1014')).resolves.toEqual({ ok: false, reason: 'none', landingUrl: null, hostUrl: null });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('says licence when the free copies may be read but not kept, with the copy at its host', async () => {
    candidatesMock.mockResolvedValue({ urls: [], landingUrl: null, hostUrl: 'https://repo.example.org/nc.pdf' });
    await expect(ensurePdf('W1019')).resolves.toEqual({
      ok: false,
      reason: 'licence',
      landingUrl: null,
      hostUrl: 'https://repo.example.org/nc.pdf',
    });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('resolves a PMID through the work OpenAlex files it under, and stores it under the PMID', async () => {
    vi.mocked(fullWork).mockResolvedValue({ id: 'W2001', ids: { pmcid: null }, locations: { landingUrl: null } } as unknown as Work);
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1'));
    fetchMock.mockResolvedValueOnce(pdfResponse());
    await expect(ensurePdf('pmid:555')).resolves.toMatchObject({ ok: true, key: 'rmh-research/pdf/pmid-555.pdf' });
    expect(fullWork).toHaveBeenCalledWith('pmid:555');
    expect(candidatesMock).toHaveBeenCalledWith('W2001');
  });

  it('links a paper only PubMed knows to its PMC copy at Europe PMC, without keeping it (PubMed gives no licence)', async () => {
    vi.mocked(fullWork).mockResolvedValue({
      id: 'pmid:556',
      ids: { pmcid: 'PMC777' },
      locations: { landingUrl: 'https://pubmed.ncbi.nlm.nih.gov/556/' },
    } as unknown as Work);
    await expect(ensurePdf('pmid:556')).resolves.toEqual({
      ok: false,
      reason: 'licence',
      landingUrl: 'https://pubmed.ncbi.nlm.nih.gov/556/',
      hostUrl: 'https://europepmc.org/article/PMC/PMC777',
    });
    expect(candidatesMock).not.toHaveBeenCalled();
    expect(fetchMock).not.toHaveBeenCalled();
  });
});

describe('what a failure says about the paper', () => {
  it('remembers a paper whose every source answered with a 4xx', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1', 'https://b.example.org/2'));
    fetchMock.mockImplementation(async (url) => new Response('', { status: String(url).startsWith('https://a.') ? 404 : 410 }));
    const first = await ensurePdf('W1101');
    expect(first).toMatchObject({ ok: false, reason: 'unreachable' });
    await expect(ensurePdf('W1101')).resolves.toEqual(first);
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(candidatesMock).toHaveBeenCalledTimes(1);
  });

  it.each([
    ['a DNS failure', 'W1102', () => Promise.reject(new SsrfError('DNS resolution failed'))],
    ['a refused connection', 'W1103', () => Promise.reject(new TypeError('fetch failed'))],
    ['a 5xx', 'W1104', () => Promise.resolve(new Response('busy', { status: 503 }))],
    ['a 429', 'W1105', () => Promise.resolve(new Response('slow down', { status: 429 }))],
  ])('remembers %s for ten minutes only, then asks again', async (_what, id, fail) => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1'));
    fetchMock.mockImplementationOnce(fail).mockResolvedValueOnce(pdfResponse());
    vi.useFakeTimers();
    try {
      await expect(ensurePdf(id)).resolves.toMatchObject({ ok: false, reason: 'unreachable' });
      vi.setSystemTime(Date.now() + 9 * 60_000);
      await expect(ensurePdf(id)).resolves.toMatchObject({ ok: false, reason: 'unreachable' });
      expect(fetchMock).toHaveBeenCalledTimes(1);
      vi.setSystemTime(Date.now() + 2 * 60_000);
      await expect(ensurePdf(id)).resolves.toMatchObject({ ok: true, host: 'a.example.org' });
      expect(fetchMock).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it('remembers an attempt the shared deadline cut off mid-body for ten minutes only', async () => {
    candidatesMock.mockResolvedValue(candidates('https://slow.example.org/1'));
    vi.useFakeTimers();
    try {
      // The headers arrive; the body never finishes.
      fetchMock.mockResolvedValueOnce(
        new Response(new ReadableStream<Uint8Array>(), { status: 200, headers: { 'content-type': 'application/pdf' } }),
      );
      const first = ensurePdf('W1106');
      await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
      await vi.advanceTimersByTimeAsync(45_000);
      await expect(first).resolves.toMatchObject({ ok: false, reason: 'unreachable' });
      vi.setSystemTime(Date.now() + 10 * 60_000 + 1);
      fetchMock.mockResolvedValueOnce(pdfResponse());
      await expect(ensurePdf('W1106')).resolves.toMatchObject({ ok: true });
      expect(candidatesMock).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it('remembers a paper whose later sources the deadline left unasked for ten minutes only', async () => {
    candidatesMock.mockResolvedValue(candidates('https://slow.example.org/1', 'https://fine.example.org/2'));
    vi.useFakeTimers();
    try {
      // The first source takes 44 of the 45 seconds to say 404, which leaves too little for the second.
      fetchMock.mockImplementationOnce(async () => {
        await new Promise((resolve) => setTimeout(resolve, 44_000));
        return new Response('', { status: 404 });
      });
      const first = ensurePdf('W1107');
      await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
      await vi.advanceTimersByTimeAsync(44_000);
      await expect(first).resolves.toMatchObject({ ok: false, reason: 'unreachable' });
      expect(fetchMock).toHaveBeenCalledTimes(1);
      vi.setSystemTime(Date.now() + 10 * 60_000 + 1);
      fetchMock.mockResolvedValueOnce(new Response('', { status: 404 })).mockResolvedValueOnce(pdfResponse());
      await expect(ensurePdf('W1107')).resolves.toMatchObject({ ok: true, host: 'fine.example.org' });
    } finally {
      vi.useRealTimers();
    }
  });

  it('past the site-wide hourly budget, answers unreachable without fetching and does not remember it', async () => {
    candidatesMock.mockResolvedValue(candidates('https://a.example.org/1'));
    vi.mocked(checkRateLimit).mockResolvedValueOnce({
      allowed: false,
      retryAfter: 600,
      limit: 60,
      remaining: 0,
      reset: Date.now() + 600_000,
    });
    await expect(ensurePdf('W1108')).resolves.toMatchObject({ ok: false, reason: 'unreachable' });
    expect(fetchMock).not.toHaveBeenCalled();
    expect(checkRateLimit).toHaveBeenLastCalledWith(
      'site',
      expect.objectContaining({ limit: 60, windowMs: 3_600_000, applyMultiplier: false }),
    );
    fetchMock.mockResolvedValueOnce(pdfResponse());
    await expect(ensurePdf('W1108')).resolves.toMatchObject({ ok: true });
  });
});

describe('pruneStoredPdfs', () => {
  it('deletes the copies and notes older than 30 days, oldest first, and keeps the rest', async () => {
    const now = Date.parse('2026-12-13T04:37:00Z');
    const day = 86_400_000;
    vi.mocked(listObjectEntries).mockResolvedValue([
      { key: 'rmh-research/pdf/W1.pdf', lastModified: new Date(now - 31 * day) },
      { key: 'rmh-research/pdf/W1.json', lastModified: new Date(now - 31 * day) },
      { key: 'rmh-research/pdf/W2.pdf', lastModified: new Date(now - 29 * day) },
      { key: 'rmh-research/pdf/pmid-3.pdf', lastModified: new Date(now - 90 * day) },
      { key: 'rmh-research/pdf/W4.pdf', lastModified: null },
      { key: 'elsewhere/W5.pdf', lastModified: new Date(now - 90 * day) },
    ]);
    vi.mocked(deleteObject)
      .mockReset()
      .mockImplementation(async (key: string) => {
        if (key.endsWith('W1.json')) throw new Error('storage said no');
      });
    const summary = await pruneStoredPdfs(now);
    expect(listObjectEntries).toHaveBeenCalledWith('rmh-research/pdf/', expect.any(Number));
    expect(vi.mocked(deleteObject).mock.calls.map((c) => c[0])).toEqual([
      'rmh-research/pdf/pmid-3.pdf',
      'rmh-research/pdf/W1.pdf',
      'rmh-research/pdf/W1.json',
    ]);
    expect(summary).toEqual({ listed: 6, expired: 3, deleted: 2, failed: 1, capped: false });
  });
});
