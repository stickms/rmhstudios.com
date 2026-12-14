/**
 * How many works fall under some conditions: the composer's live counts. Every OpenAlex call goes through `oaGet` and
 * its credit lanes, and the cost rule is fixed here:
 *
 *   - Words (with or without filters): OpenAlex's `/autocomplete/works?q=…&filter=…`, read for `meta.count`. It is
 *     free (kind `autocomplete`, lane `free`) and counts works whose TITLE matches, so the basis is 'titles'. It never
 *     asks `search=`, which costs 10 credits: a count must never spend what a search does.
 *   - Filters alone (a field, years, open access, a type): a list with `per_page=1&select=id`, read for `meta.count`.
 *     One credit, admitted through the `page` lane; when the gate refuses, the count is null with reason 'budget'.
 *   - PubMed, only where the reader picked it: esearch with `retmax=0`, the count and nothing else.
 *
 * A condition a source cannot count (a field on PubMed, a NOT or other syntax on a title match) is null with reason
 * 'source', never a guess. A transient failure (the source down, busy or resting) throws `SourceError`, so the caller
 * does not cache it.
 */
import { groupSafe, parseQueryTerms } from './search/query';
import { oaGet, oaWorkFilter } from './openalex.server';
import { SourceError, sourceFetch } from './net/http.server';
import { PACE } from './net/pace.server';
import { pubmedTerm } from './pubmed.server';
import type { TypeFilter } from './sources';

export interface CountInput {
  q?: string | undefined;
  field?: number | undefined;
  from?: number | undefined;
  to?: number | undefined;
  oa?: '1' | undefined;
  type?: Exclude<TypeFilter, 'any'> | undefined;
  /** Only 'pubmed' changes how the count is made. */
  source?: string | undefined;
}

export interface CountResult {
  count: number | null;
  basis: 'titles' | 'filters' | 'pubmed';
  reason?: 'budget' | 'source';
}

interface RawCount {
  meta?: { count?: number | null } | null;
}

const TITLE_Q_MAX = 80;

const uncounted = (basis: CountResult['basis'], reason: 'budget' | 'source'): CountResult => ({ count: null, basis, reason });

async function pubmedCount(input: CountInput, signal?: AbortSignal): Promise<CountResult> {
  // PubMed has no field filter, and no words means nothing to ask it.
  if (input.field || !input.q) return uncounted('pubmed', 'source');
  const term = pubmedTerm({
    q: input.q,
    from: input.from ?? null,
    to: input.to ?? null,
    type: input.type ?? 'any',
    oaOnly: input.oa === '1',
  });
  const url = new URL('https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi');
  url.searchParams.set('db', 'pubmed');
  url.searchParams.set('term', groupSafe(term));
  url.searchParams.set('retmax', '0');
  url.searchParams.set('retmode', 'json');
  url.searchParams.set('tool', 'rmhstudios-research');
  const rule = PACE.pubmed!;
  const res = await sourceFetch(url, { source: 'pubmed', timeoutMs: rule.timeoutMs, maxWaitMs: rule.pageMaxWaitMs, retries: 1, signal, accept: 'json' });
  if (!res) return uncounted('pubmed', 'source');
  let n: number;
  try {
    n = Number((JSON.parse(res.body) as { esearchresult?: { count?: string } }).esearchresult?.count);
  } catch {
    throw new SourceError('pubmed', 200, 'down', 'pubmed answered with a body that is not JSON');
  }
  return Number.isFinite(n) ? { count: n, basis: 'pubmed' } : uncounted('pubmed', 'source');
}

async function openAlexCount(input: CountInput, signal?: AbortSignal): Promise<CountResult> {
  const filter = oaWorkFilter({
    from: input.from ?? null,
    to: input.to ?? null,
    oa: input.oa === '1',
    field: input.field ?? null,
    type: input.type ?? 'any',
  });
  const words = input.q?.trim() ?? '';
  try {
    if (words) {
      // A title match takes plain words: a NOT, AND, OR, bracket or field tag would be counted as letters.
      const { operators } = parseQueryTerms(words);
      if (operators || /["()[\]]/.test(words)) return uncounted('titles', 'source');
      const res = await oaGet<RawCount>(
        '/autocomplete/works',
        { q: words.slice(0, TITLE_Q_MAX), filter: filter || undefined },
        { lane: 'free', kind: 'autocomplete', signal },
      );
      const n = res?.meta?.count;
      return typeof n === 'number' ? { count: n, basis: 'titles' } : uncounted('titles', 'source');
    }
    if (!filter) return uncounted('filters', 'source');
    const res = await oaGet<RawCount>('/works', { filter, per_page: 1, select: 'id' }, { lane: 'page', kind: 'list', signal });
    const n = res?.meta?.count;
    return typeof n === 'number' ? { count: n, basis: 'filters' } : uncounted('filters', 'source');
  } catch (err) {
    // The credit gate is closed (or OpenAlex refused the day's budget): not counted, and the page says "counted on search".
    if (err instanceof SourceError && err.source === 'openalex' && err.kind === 'budget') return uncounted(words ? 'titles' : 'filters', 'budget');
    // A request OpenAlex refused as malformed will never work: not counted, and the answer may be kept.
    if (err instanceof SourceError && err.kind === 'bad-request') return uncounted(words ? 'titles' : 'filters', 'source');
    throw err;
  }
}

/** The count for some conditions. Throws `SourceError` when a source is down, busy or resting (not kept). */
export function countWorksFor(input: CountInput, signal?: AbortSignal): Promise<CountResult> {
  return input.source === 'pubmed' ? pubmedCount(input, signal) : openAlexCount(input, signal);
}
