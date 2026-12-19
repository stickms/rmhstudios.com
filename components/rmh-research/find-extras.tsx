/**
 * What the results page has beyond the sheets of its place, drawn in the flat document only (PlaceSheet does not render
 * it while the room runs, so Tab walks exactly what hangs): the search field, what the words were read as with its
 * checks, the filters in their column, the notices of what the sources held back, the researchers the words named, the
 * citations to copy and the sources note. The papers themselves are the place's sheets (places/results-place.ts).
 */
import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import type { FindResponse } from '@/lib/rmh-research/find.contract';
import type { ResearcherSummary, SearchNotice, SearchResult, WorkSearchResult } from '@/lib/rmh-research/scholar/types';
import { CiteThese } from './find-cite';
import { FindFilters } from './find-filters';
import { LabRows, PeopleRows } from './find-lab';
import { FindNotes, ReadChecks } from './find-read';
import { clearFilters, type FilterView, type LabView, type ReadView } from './find-view';
import { Act, Notice } from './paper/controls';
import { AskField } from './paper/AskField';
import { Part } from './paper/Sheet';
import { SourcesNote } from './SourcesNote';
import { nextUtcMidnight, useLocalTime, useNumber } from './shared';

const SEARCH = '/rmh-research/search';

/** The filters open from 861px, where they have a column of their own; below it they fold above the results. */
function useOpenWhenWide() {
  return useCallback((el: HTMLDetailsElement | null) => {
    if (!el) return;
    const wide = window.matchMedia('(min-width: 861px)');
    const sync = () => {
      if (wide.matches) el.open = true;
    };
    sync();
    wide.addEventListener('change', sync);
    el.addEventListener('toggle', sync);
  }, []);
}

/** What the sources held back, each in a sentence, with the reopening time in the reader's own clock. */
function Notices({ notices, until, top }: { notices: readonly SearchNotice[]; until: string | null; top: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  if (!notices.length && !top) return null;
  const time = local(until ?? nextUtcMidnight());
  const text = (n: SearchNotice) => {
    switch (n) {
      case 'openalex-resting':
        return t('rr-nt-openalex-resting', {
          defaultValue: 'OpenAlex has used today’s allowance. Results come from the other indexes until {{time}}.',
          time,
        });
      case 'openalex-search-resting':
        return t('rr-nt-search-resting', { defaultValue: 'OpenAlex search is resting for today. These are the joined results instead.' });
      case 'depth-limit':
        return t('rr-nt-depth', { defaultValue: 'That is as deep as the joined list goes. One index on its own pages further.' });
      case 'query-not-understood':
        return t('rr-nt-query-syntax', {
          defaultValue: 'This index could not read the query. Check its brackets and quotes, or search all indexes.',
        });
      default:
        return t('rr-nt-people-top', { defaultValue: 'Only the ten closest researchers are shown today. More return after {{time}}.', time });
    }
  };
  return (
    <div className="pp-sr-notes" role="status">
      {top ? (
        <Notice stamp={t('pp-sr-resting', { defaultValue: 'Resting' })}>
          <p suppressHydrationWarning>
            {t('rr-find-top', { defaultValue: 'Only the ten closest titles are shown today. The full list returns after {{time}}.', time })}
          </p>
        </Notice>
      ) : null}
      {notices.map((n) => (
        <Notice key={n}>
          <p suppressHydrationWarning>{text(n)}</p>
        </Notice>
      ))}
    </div>
  );
}

export interface ResultsExtraProps {
  s: ResearchSearch;
  q: string;
  find: FindResponse | null;
  filters: FilterView | null;
  /** The search's answer once it has one: papers or researchers. */
  data: SearchResult | undefined;
  /** The same answer when it is of papers. */
  works: WorkSearchResult | null;
  /** The sources are still answering or the answer has not come. */
  asking: boolean;
  failed: boolean;
  byWords: boolean;
  top: boolean;
  anyFilter: boolean;
  read: ReadView | null;
  readLine: string | null;
  lab: LabView | null;
  people: readonly ResearcherSummary[];
  keep: Omit<ResearchSearch, 'q' | 'page'>;
}

export function ResultsExtra(p: ResultsExtraProps) {
  const { t } = useTranslation('c-rmh-research');
  const filtersRef = useOpenWhenWide();
  const num = useNumber();
  const { data, works, read } = p;
  const answered = !!data && !p.asking && !p.failed;
  const empty = answered && data.results.length === 0;
  const hasChecks = !!read && read.items.some((it) => (it.status === 'applied' && it.remove) || ((it.status === 'recognised' || it.status === 'suggested') && it.apply));
  const filtersOn = p.filters?.on ?? 0;
  return (
    <>
      <Part label={t('rr-nav-search', { defaultValue: 'Search' })}>
        <div className="pp-sr-ask">
          {/* New words are a new question: the names picked and the filters removed for the last one do not carry. */}
          <AskField variant="page" initial={p.q} keep={p.keep} />
        </div>
        {p.readLine ? <p className="pp-sr-note">{p.readLine}</p> : null}
        {hasChecks && read ? <ReadChecks view={read} /> : null}
      </Part>
      {read ? <FindNotes view={read} /> : null}
      <div className="pp-sr">
        {answered ? (
          <details ref={filtersRef} className="pp-sr-filters">
            <summary className="pp-sr-summary">
              {filtersOn > 0
                ? t('pp-sr-filters-on', { defaultValue: 'Filters, {{n}} on', n: num(filtersOn) })
                : t('rr-sr-filters', { defaultValue: 'Filters' })}
            </summary>
            <FindFilters s={p.s} find={p.find} filters={p.filters} data={works} byWords={p.byWords} />
          </details>
        ) : (
          <div className="pp-sr-filters" />
        )}
        <div className="pp-sr-results">
          {answered ? (
            <>
              {/* The joined list's depth notice answers a page past its end; with nothing matched there is no list. */}
              <Notices notices={empty ? data.notices.filter((n) => n !== 'depth-limit') : data.notices} until={data.until} top={p.top} />
              {empty && p.anyFilter ? (
                <div>
                  <Act to={SEARCH} search={clearFilters(p.s, p.find)}>
                    {t('pp-sr-clear-filters', { defaultValue: 'Clear filters' })}
                  </Act>
                </div>
              ) : null}
              {!empty && (p.lab || p.people.length) ? (
                <section className="pp-sr-block" aria-labelledby="pp-sr-people-h">
                  <h2 className="pp-sr-h" id="pp-sr-people-h">
                    {t('rr-sr-people', { defaultValue: 'Researchers' })}
                  </h2>
                  {p.lab ? <LabRows lab={p.lab} people={p.people} /> : <PeopleRows people={p.people} />}
                </section>
              ) : null}
              {!empty && data.kind === 'works' ? <CiteThese works={data.results} /> : null}
              {works ? <SourcesNote result={works} /> : null}
            </>
          ) : null}
        </div>
      </div>
    </>
  );
}
