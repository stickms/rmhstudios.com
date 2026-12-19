/**
 * /rmh-research/search?q=..., the results of a search as a place on the silo wall. Papers or researchers, from one
 * joined list of the open indexes (Crossref, OpenAlex, PubMed, DataCite and arXiv, merged and ranked) or from one index
 * on its own, sorted by relevance, citations or date, narrowed by type, year, field and open access. Every filter is in
 * the address, so a search is a link. An identifier that resolves (a DOI, a PMID) opens its page instead.
 *
 * The page asks the understood search (`/api/research/find`), which reads the words first: an institution, a person, a
 * lab, years, a type. When it fails, the plain search (`/api/research/search`) is asked instead and the page is what it
 * was before. Slow indexes answer in passes: the first answer lists the sources still answering (`pending`), and the
 * page asks for the next pass until none are left or the third pass has come back (search-passes.ts). The pass is
 * never in the address. Nothing here asks on a hover or a scroll: the route's loader skips a preload, the scene's
 * search sheets are never loaded ahead, and the next page is a place reached only by the reader going there.
 *
 * `resultsPlace` (results-place.ts) makes the `Place` from the answer and `PlaceSheet` draws it as the document and
 * publishes it to the room. What only the document has is in find-extras.tsx.
 */
import { useEffect, useState } from 'react';
import { getRouteApi, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { findQueryOptions } from '@/lib/rmh-research/find.queries';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import { searchQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { SOURCES } from '@/lib/rmh-research/scholar/sources';
import { useFieldNames } from '../labels';
import { ResultsExtra } from '../find-extras';
import { useSortNames, useReadLine } from '../find-read';
import { filterView, labView, namedPeople, readView, withKey } from '../find-view';
import { paperLink } from '../paper-link';
import PlaceSheet from '../paper/PlaceSheet';
import { paperEntry } from '../silo/silo-data';
import { useSiloContent } from '../silo/silo-content';
import { nextPass, sameSearch, stillComing as rowsStillComing } from '../search-passes';
import { useListFormat, useNumber } from '../shared';
import { researcherEntry, resultsChoices, resultsPlace } from './results-place';

const route = getRouteApi('/rmh-research/search');

export default function ResultsPlace() {
  const { t } = useTranslation('c-rmh-research');
  const s = route.useSearch();
  const navigate = useNavigate();
  const num = useNumber();
  const list = useListFormat();
  const sortNames = useSortNames();
  const names = useFieldNames();
  const readLine = useReadLine();
  const { words } = useSiloContent({ quiet: true });
  const q = s.q ?? '';
  // The pass belongs to the search it was asked for, so a new search starts again at pass 0 in the same render.
  const searchKey = JSON.stringify({ ...s, q });
  const [passOf, setPassOf] = useState({ key: searchKey, pass: 0 });
  const pass = passOf.key === searchKey ? passOf.pass : 0;
  const findOpts = findQueryOptions({ ...s, q }, pass);
  const found = useQuery({
    ...findOpts,
    enabled: !!q,
    // While a later pass is asked, the earlier pass's rows stay up; a new search never shows the last one's rows.
    placeholderData: (prev, prevQuery) => (prevQuery && sameSearch(prevQuery.queryKey, findOpts.queryKey) ? prev : undefined),
  });
  // The understood search failed: the plain search answers, and the page is never worse than it was.
  const plainOnly = found.isError;
  const opts = searchQueryOptions({ ...s, q }, pass);
  const plain = useQuery({
    ...opts,
    enabled: !!q && plainOnly,
    placeholderData: (prev, prevQuery) => (prevQuery && sameSearch(prevQuery.queryKey, opts.queryKey) ? prev : undefined),
  });
  const find = plainOnly ? null : (found.data ?? null);
  const res = {
    data: plainOnly ? plain.data : found.data?.search,
    isPending: plainOnly ? plain.isPending : found.isPending,
    isError: plainOnly && plain.isError,
    isFetching: plainOnly ? plain.isFetching : found.isFetching,
    isPlaceholderData: plainOnly ? plain.isPlaceholderData : found.isPlaceholderData,
    refetch: () => void (plainOnly ? plain.refetch() : found.refetch()),
  };
  const answer = res.data?.kind === 'works' ? res.data : null;
  // Sources are still answering: ask the next pass, up to the last one. Only a search by words answers in passes.
  const next = nextPass(!find || find.mode === 'keyword' ? answer : null, pass, res.isPlaceholderData);
  useEffect(() => {
    if (next != null) setPassOf({ key: searchKey, pass: next });
  }, [next, searchKey]);
  // Rows are still coming: the place is loading, never empty.
  const stillComing = rowsStillComing(answer);
  const resolved = res.data?.resolved;

  // An identifier that resolved opens its page; the search stays in history behind it.
  useEffect(() => {
    if (!resolved) return;
    if (resolved.kind === 'author') {
      void navigate({ to: '/rmh-research/authors/$authorId', params: { authorId: resolved.id }, replace: true });
      return;
    }
    const link = paperLink(resolved.id);
    if (!link) return;
    if (link.kind === 'external') window.location.assign(link.href);
    else void navigate({ to: link.to, params: link.params, replace: true });
  }, [resolved, navigate]);

  const data = res.data;
  const works = answer;
  const page = s.page ?? 1;
  const pages = data ? Math.min(50, Math.max(Math.ceil(data.total / data.perPage), page + (data.hasMore ? 1 : 0))) : 0;
  const asking = res.isPending || stillComing;
  const settled = !!data && !asking;
  const read = find && settled ? readView(s, find) : null;
  const lab = find && settled ? labView(find) : null;
  const people = find && settled ? namedPeople(find) : [];
  const filters = find ? filterView(s, find) : null;
  const top = find?.mode === 'top';
  const byWords = !find || find.mode === 'keyword' || find.mode === 'identifier';
  const filtersOn = filters?.on ?? 0;
  const anyFilter = filtersOn > 0 || !!(s.type || s.oa || s.from != null || s.to != null || s.field || s.source || s.sort);
  const failed = !asking && (res.isError || !data);

  const sortWords = (sort: string | undefined) =>
    sort === 'cited'
      ? t('pp-sr-by-cited', { defaultValue: 'most cited first' })
      : sort === 'newest'
        ? t('pp-sr-by-newest', { defaultValue: 'newest first' })
        : t('pp-sr-by-relevance', { defaultValue: 'by relevance' });
  const count = (() => {
    // Nothing matched: the empty sheet says so, and a count above it would only repeat it.
    if (!settled || !data || data.results.length === 0) return '';
    const n = num(data.total);
    if (data.kind === 'authors') return t('pp-sr-count-people', { defaultValue_one: '{{n}} researcher', defaultValue: '{{n}} researchers', count: data.total, n });
    const head = works?.exactTotal
      ? t('pp-sr-count', { defaultValue_one: '{{n}} paper', defaultValue: '{{n}} papers', count: data.total, n })
      : t('pp-sr-count-best', { defaultValue_one: '{{n}} best match', defaultValue: '{{n}} best matches', count: data.total, n });
    const where = data.source === 'all' ? null : t('pp-sr-in-source', { defaultValue: 'in {{source}}', source: SOURCES[data.source].name });
    return [head, where, sortWords(works?.sortApplied)].filter(Boolean).join(' · ');
  })();
  const pending = works && works.pending.length > 0 && works.results.length > 0 ? works.pending.map((p) => SOURCES[p].name) : [];
  const typed = count
    ? pending.length
      ? `${count} · ${t('pp-sr-pending', { defaultValue_one: '{{list}} is still answering.', defaultValue: '{{list}} are still answering.', count: pending.length, list: list(pending) })}`
      : count
    : '';
  // The allowance: with only the ten closest titles shown today, the sheet says so in place of the count.
  const line = top && settled ? t('pp-pl-top', { defaultValue: 'Only the ten closest titles are shown today.' }) : typed;

  const keep = withKey(s, { q: undefined, institution: undefined, author: undefined, venue: undefined, drop: undefined });
  const choices = settled && !failed ? resultsChoices({ ...s, q }, find, {
    sort: t('pp-sr-sort', { defaultValue: 'Sort' }),
    sortNames,
    openAccess: t('pp-sr-open-access', { defaultValue: 'Open access' }),
    freeOnly: t('pp-sr-free-only', { defaultValue: 'Free to read only' }),
    show: t('pp-sr-show', { defaultValue: 'Show' }),
    researchers: (name) => t('pp-pl-researchers-named', { defaultValue: 'Researchers named {{q}}', q: name }),
    papers: (name) => t('pp-pl-papers-matching', { defaultValue: 'Papers matching {{q}}', q: name }),
  }) : [];
  const rows = !settled || !data ? [] : data.kind === 'works' ? data.results.map((w) => paperEntry('search', w, words)) : data.results.map((r) => researcherEntry(r, { researcher: words.researcher, field: (id) => names.field(id) }));
  const place = resultsPlace(
    {
      s: { ...s, q } as ResearchSearch,
      state: resolved || asking ? 'loading' : failed ? 'failed' : 'ready',
      rows,
      choices,
      paging: { page, perPage: data?.perPage ?? 20, total: data?.total ?? 0, hasNext: page < pages },
    },
    {
      title: `${t('rr-sr-for', { defaultValue: 'Results for' })} ${q}`,
      line,
      lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
      failed: t('pp-sr-failed', { defaultValue: 'The indexes did not answer.' }),
      none: t('pp-sr-none-help', { defaultValue: 'Nothing matched. Fewer words, another spelling or fewer filters usually finds it.' }),
      range: (from, to) => t('pp-pl-range', { defaultValue: 'Results {{from}} to {{to}}', from: num(from), to: num(to) }),
    },
  );

  return (
    <PlaceSheet
      place={place}
      kind={t('rr-nav-search', { defaultValue: 'Search' })}
      listLabel={data?.kind === 'authors' ? t('rr-sr-people', { defaultValue: 'Researchers' }) : t('rr-sr-papers', { defaultValue: 'Papers' })}
      retry={failed ? () => res.refetch() : undefined}
      extra={
        <ResultsExtra
          s={{ ...s, q }}
          q={q}
          find={find}
          filters={filters}
          data={data}
          works={works}
          asking={asking}
          failed={failed}
          byWords={byWords}
          top={top}
          anyFilter={anyFilter}
          read={read}
          readLine={read ? readLine(read) : null}
          lab={lab}
          people={people}
          keep={keep as Omit<ResearchSearch, 'q' | 'page'>}
        />
      }
    />
  );
}
