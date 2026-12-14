/**
 * The paper's folio (FINAL.md section 8.3): the text in the centre, what it rests on in the inner gloss and what rests
 * on it in the outer gloss, after the Talmud's page, and a lens switch that says how to read it: Text, With its
 * sources (from 1180px) or Its commentary, where each citing work can be opened one level deeper. The lens is kept in
 * this browser under `rr-lens`. The DOM order is the text, the inner gloss, then the outer gloss; the columns are
 * placed by the grid alone.
 */
import { useEffect, useId, useState, useSyncExternalStore, type ReactNode } from 'react';
import { keepPreviousData, useQuery, type UseQueryResult } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { readString, writeString } from '@/lib/core/persist';
import { citationsQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Work, WorkSummary } from '@/lib/rmh-research/scholar/types';
import type { WorkListResponse } from '@/lib/rmh-research/scholar.contract';
import { useArrival } from './arrive';
import { useFig } from './fig';
import { Address, Branch, citationWeight, sectionId, Tick, Tree } from './notation';
import { Byline, Pager, PaperA } from './rows';
import { nextUtcMidnight, useLocalTime } from './shared';
import { type CitationLists } from './work-data';

const LENS_KEY = 'rr-lens';
export type Lens = 'text' | 'sources' | 'commentary';
const LENSES: readonly Lens[] = ['text', 'sources', 'commentary'];
/** The folio needs room for two glosses and a measure: below this width only Text and Its commentary are offered. */
const FOLIO_QUERY = '(min-width: 1180px)';

function subscribeWide(cb: () => void) {
  const mq = window.matchMedia(FOLIO_QUERY);
  mq.addEventListener('change', cb);
  return () => mq.removeEventListener('change', cb);
}

/** True at 1180px and up. False on the server, so the first paint is the single column and the folio opens after. */
export function useWide(): boolean {
  return useSyncExternalStore(
    subscribeWide,
    () => window.matchMedia(FOLIO_QUERY).matches,
    () => false,
  );
}

/** The lens in use: the one kept in this browser, else With its sources where there is room, else Text. */
export function useLens() {
  const wide = useWide();
  const [kept, setKept] = useState<Lens | null>(null);
  useEffect(() => {
    const v = readString(LENS_KEY);
    if (v && (LENSES as readonly string[]).includes(v)) setKept(v as Lens);
  }, []);
  const lens: Lens = kept === 'commentary' ? 'commentary' : kept === 'text' ? 'text' : wide ? 'sources' : 'text';
  const set = (next: Lens) => {
    setKept(next);
    writeString(LENS_KEY, next);
  };
  return { lens, set, wide };
}

function LensSwitch({ lens, wide, onPick }: { lens: Lens; wide: boolean; onPick: (l: Lens) => void }) {
  const { t } = useTranslation('c-rmh-research');
  const name = useId();
  const options: { id: Lens; label: string }[] = [
    { id: 'text', label: t('rr-wk-lens-text', { defaultValue: 'Text' }) },
    ...(wide ? [{ id: 'sources' as const, label: t('rr-wk-lens-sources', { defaultValue: 'With its sources' }) }] : []),
    { id: 'commentary', label: t('rr-wk-lens-commentary', { defaultValue: 'Its commentary' }) },
  ];
  return (
    <fieldset className="wk-lens">
      <legend className="wk-lens__legend">{t('rr-wk-lens', { defaultValue: 'Read it as' })}</legend>
      <div className="wk-lens__opts">
        {options.map((o) => (
          <label key={o.id} className="wk-lens__opt">
            <input type="radio" name={name} value={o.id} checked={o.id === lens} onChange={() => onPick(o.id)} className="rr-vh" />
            <span>{o.label}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}

/** Whether a listed work is dated outside its time: a reference after the paper, or a citing work before it. */
export function datedOutside(dir: 'cited-by' | 'references', paperYear: number | null, rowYear: number | null): boolean {
  if (paperYear == null || rowYear == null) return false;
  return dir === 'references' ? rowYear > paperYear : rowYear < paperYear;
}

/** One work hanging off a trunk: its branch weighs by citation class, and one dated outside its time is dotted. */
function ExtRow({
  w,
  dir,
  paperYear,
  order,
  below,
}: {
  w: WorkSummary;
  dir: 'cited-by' | 'references';
  paperYear: number | null;
  order: number;
  below?: ReactNode;
}) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const outside = datedOutside(dir, paperYear, w.year);
  return (
    <Branch weight={citationWeight(w.citedBy)} order={order} className={outside ? 'wk-outside' : undefined}>
      <div className="wk-row">
        <div className="wk-row__main">
          <p className="wk-row__t">
            <PaperA id={w.id} landing={w.locations.landingUrl} className="rr-src">
              {w.title || t('rr-untitled', { defaultValue: 'Untitled' })}
            </PaperA>
          </p>
          <p className="wk-row__m">
            {w.authors.length ? <Byline work={w} limit={3} /> : null}
            {w.venue ? <span className="rr-src">{w.venue}</span> : null}
            {w.year ? <span className="rr-num">{w.year}</span> : null}
            {outside && w.year ? <span className="wk-dated">{t('rr-wk-dated', { defaultValue: 'dated {{year}}', year: w.year })}</span> : null}
          </p>
          {below}
        </div>
        <p className="wk-row__c">
          <span className="rr-num">{fig(w.citedBy)}</span>
          <small>{t('rr-unit-cited', { defaultValue: 'cited' })}</small>
        </p>
      </div>
    </Branch>
  );
}

function GlossSkeleton() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <ol className="wk-skeleton" aria-busy="true" aria-label={t('rr-loading', { defaultValue: 'Loading' })}>
      {Array.from({ length: 6 }, (_, i) => (
        <li key={i} className="wk-skeleton__row">
          <span className="rr-skel" style={{ width: `${82 - (i % 3) * 14}%`, height: 18 }} />
          <span className="rr-skel" style={{ width: '48%', height: 14 }} />
        </li>
      ))}
    </ol>
  );
}

/** A failure scoped to its own column: a tick, a sentence and Try again. */
function GlossError({ onRetry }: { onRetry: () => void }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <div className="wk-gloss__error" role="alert">
      <Tick label={t('rr-wk-gloss-failed-mark', { defaultValue: 'Failed' })} />
      <p>{t('rr-source-error', { defaultValue: 'The index did not answer. It is usually back within a minute.' })}</p>
      <button type="button" className="rr-btn rr-btn--sm" onClick={onRetry}>
        {t('rr-retry', { defaultValue: 'Try again' })}
      </button>
    </div>
  );
}

const GLOSS_ROWS = 12;

/** One gloss: the first twelve references or citing works, most cited first, with the way to all of them. */
function Gloss({
  work,
  dir,
  n,
  query,
  held,
  onAsk,
  onAll,
}: {
  work: Work;
  dir: 'cited-by' | 'references';
  n: '3' | '4';
  query: UseQueryResult<WorkListResponse>;
  held: boolean;
  onAsk: () => void;
  onAll: (dir: 'cited-by' | 'references') => void;
}) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const local = useLocalTime();
  const hid = `${sectionId(n)}-h`;
  const title = dir === 'references' ? t('rr-wk-rests-on', { defaultValue: 'What it rests on' }) : t('rr-wk-rests-on-it', { defaultValue: 'What rests on it' });
  const total = query.data?.total ?? (dir === 'references' ? work.referenceCount : work.citedBy);
  const arrive = useArrival(!query.isPending || held);
  const rows = (query.data?.results ?? []).slice(0, GLOSS_ROWS);
  const lede =
    dir === 'references'
      ? t('rr-wk-refs-lede', { defaultValue: 'It cites {{n}} works. The most cited first.', n: fig(total) })
      : t('rr-wk-cites-lede', { defaultValue: '{{n}} works in the citations index. The most cited first.', n: fig(total) });
  const all = t('rr-wk-all', { defaultValue: 'All {{n}}', n: fig(total) });
  return (
    <section id={sectionId(n)} className="wk-gloss" data-dir={dir} aria-labelledby={hid}>
      <div className="rr-addressed">
        <Address n={n} title={title} />
        <h2 id={hid} className="wk-h">
          {title}
        </h2>
      </div>
      <p className="wk-lede">{lede}</p>
      {held ? (
        <div className="wk-gloss__held">
          <button type="button" className="rr-btn" onClick={onAsk}>
            {t('rr-wk-show-cites', { defaultValue: 'Show citing papers' })}
          </button>
        </div>
      ) : query.isPending ? (
        <GlossSkeleton />
      ) : query.isError ? (
        <GlossError onRetry={() => void query.refetch()} />
      ) : rows.length === 0 ? (
        <p className="wk-none">
          {dir === 'references'
            ? t('rr-wk-no-refs', { defaultValue: 'The index lists no references for this paper.' })
            : t('rr-wk-no-cites', { defaultValue: 'No citing papers in the index yet.' })}
        </p>
      ) : (
        <>
          {query.data?.mode === 'top' ? (
            <p className="wk-note" suppressHydrationWarning>
              {dir === 'cited-by'
                ? t('rr-wk-cites-top', {
                    defaultValue: 'The ten most cited citing papers. The full list returns after {{time}}.',
                    time: local(query.data.until ?? nextUtcMidnight()),
                  })
                : t('rr-rs-works-top', {
                    defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
                    time: local(query.data.until ?? nextUtcMidnight()),
                  })}
            </p>
          ) : null}
          <Tree as="ol" className={`wk-tree ${arrive}`} aria-labelledby={hid}>
            {rows.map((w, i) => (
              <ExtRow key={w.id || `${w.title}-${i}`} w={w} dir={dir} paperYear={work.year} order={i} />
            ))}
          </Tree>
          {total > rows.length ? (
            <p className="wk-more">
              <button type="button" className="wk-word" onClick={() => onAll(dir)}>
                {all}
              </button>
            </p>
          ) : null}
        </>
      )}
    </section>
  );
}

/** One citing work's own five most cited citing works, hung one level deeper. One cached call per opening. */
function Descent({ w, panelId, paperYear }: { w: WorkSummary; panelId: string; paperYear: number | null }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const q = useQuery(citationsQueryOptions(w.id, 'cited-by', 1));
  const arrive = useArrival(!q.isPending);
  return (
    <div id={panelId} className="wk-descent">
      {q.isPending ? (
        <GlossSkeleton />
      ) : q.isError ? (
        <GlossError onRetry={() => void q.refetch()} />
      ) : q.data.results.length === 0 ? (
        <p className="wk-none">{t('rr-wk-no-cites', { defaultValue: 'No citing papers in the index yet.' })}</p>
      ) : (
        <>
          <Tree as="ol" className={`wk-tree wk-tree--deep ${arrive}`} aria-label={t('rr-wk-descent', { defaultValue: 'Works citing {{title}}', title: w.title })}>
            {q.data.results.slice(0, 5).map((d, i) => (
              <ExtRow key={d.id || `${d.title}-${i}`} w={d} dir="cited-by" paperYear={w.year ?? paperYear} order={i} />
            ))}
          </Tree>
          {q.data.total > 5 ? (
            <p className="wk-more">
              <PaperA id={w.id} landing={w.locations.landingUrl} className="wk-word">
                {t('rr-wk-descent-all', { defaultValue: 'All {{n}} on its page', n: fig(q.data.total) })}
              </PaperA>
            </p>
          ) : null}
        </>
      )}
    </div>
  );
}

function CommentaryRow({ w, dir, paperYear, order }: { w: WorkSummary; dir: 'cited-by' | 'references'; paperYear: number | null; order: number }) {
  const { t } = useTranslation('c-rmh-research');
  const panel = useId();
  const [open, setOpen] = useState(false);
  const canOpen = /^W\d+$/i.test(w.id) && w.citedBy > 0;
  return (
    <ExtRow
      w={w}
      dir={dir}
      paperYear={paperYear}
      order={order}
      below={
        canOpen ? (
          <>
            <button type="button" className="wk-word wk-open" aria-expanded={open} aria-controls={panel} onClick={() => setOpen(!open)}>
              {t('rr-wk-open-commentary', { defaultValue: 'Open its commentary' })}
            </button>
            {open ? <Descent w={w} panelId={panel} paperYear={paperYear} /> : null}
          </>
        ) : null
      }
    />
  );
}

/** Its commentary: the citing works (or the references), full width, paged, each one a place to descend from. */
function Commentary({ work, dir, onDir }: { work: Work; dir: 'cited-by' | 'references'; onDir: (d: 'cited-by' | 'references') => void }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const local = useLocalTime();
  const [page, setPage] = useState(1);
  const list = useQuery({ ...citationsQueryOptions(work.id, dir, page), placeholderData: keepPreviousData });
  const arrive = useArrival(!list.isPending);
  const pages = list.data ? Math.min(50, Math.ceil(list.data.total / list.data.perPage)) : 0;
  const title = t('rr-wk-commentary', { defaultValue: 'Its commentary' });
  return (
    <section className="wk-commentary" aria-labelledby="wk-commentary-h">
      <header className="wk-commentary__head">
        <h2 id="wk-commentary-h" className="wk-h">
          {title}
        </h2>
        <div className="wk-dirs" role="group" aria-label={title}>
          {(['cited-by', 'references'] as const).map((d) => (
            <button
              key={d}
              type="button"
              className="wk-word wk-dir"
              aria-pressed={dir === d}
              onClick={() => {
                onDir(d);
                setPage(1);
              }}
            >
              {d === 'cited-by' ? t('rr-wk-rests-on-it', { defaultValue: 'What rests on it' }) : t('rr-wk-rests-on', { defaultValue: 'What it rests on' })}
              {' '}
              <span className="rr-num">{fig(dir === d && list.data ? list.data.total : d === 'cited-by' ? work.citedBy : work.referenceCount)}</span>
            </button>
          ))}
        </div>
      </header>
      {list.isPending ? (
        <GlossSkeleton />
      ) : list.isError ? (
        <GlossError onRetry={() => void list.refetch()} />
      ) : list.data.results.length === 0 ? (
        <p className="wk-none">
          {dir === 'cited-by'
            ? t('rr-wk-no-cites', { defaultValue: 'No citing papers in the index yet.' })
            : t('rr-wk-no-refs', { defaultValue: 'The index lists no references for this paper.' })}
        </p>
      ) : (
        <>
          {list.data.mode === 'top' ? (
            <p className="wk-note" suppressHydrationWarning>
              {t('rr-rs-works-top', {
                defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
                time: local(list.data.until ?? nextUtcMidnight()),
              })}
            </p>
          ) : null}
          <Tree as="ol" className={`wk-tree wk-tree--wide ${arrive}`} aria-label={title} aria-busy={list.isFetching}>
            {list.data.results.map((w, i) => (
              <CommentaryRow key={w.id || `${w.title}-${i}`} w={w} dir={dir} paperYear={work.year} order={i} />
            ))}
          </Tree>
          {list.data.mode === 'top' ? null : (
            <Pager
              page={page}
              pages={pages}
              prev={
                page > 1 ? (
                  <button type="button" className="rr-btn" onClick={() => setPage(page - 1)}>
                    {t('rr-prev', { defaultValue: 'Previous' })}
                  </button>
                ) : (
                  <span />
                )
              }
              next={
                page < pages ? (
                  <button type="button" className="rr-btn" onClick={() => setPage(page + 1)}>
                    {t('rr-next', { defaultValue: 'Next' })}
                  </button>
                ) : (
                  <span />
                )
              }
            />
          )}
        </>
      )}
    </section>
  );
}

/**
 * The folio. `text` is sections 2 and 2.1 (the abstract and what RMH worked out), which stand in the centre in every
 * lens but the commentary. A record that is not OpenAlex's has no lists, so it has no lens and only the text.
 */
export function Folio({ work, lists, text }: { work: Work; lists: CitationLists; text: ReactNode }) {
  const { lens, set, wide } = useLens();
  const [dir, setDir] = useState<'cited-by' | 'references'>(work.citedBy > 0 ? 'cited-by' : 'references');
  if (!lists.open) return <div className="wk-folio" data-lens="text"><div className="wk-centre">{text}</div></div>;
  const openCommentary = (d: 'cited-by' | 'references') => {
    setDir(d);
    set('commentary');
  };
  return (
    <div className="wk-folio" data-lens={lens} ref={lists.ref}>
      <LensSwitch lens={lens} wide={wide} onPick={set} />
      {lens === 'commentary' ? (
        <Commentary work={work} dir={dir} onDir={setDir} />
      ) : (
        <div className="wk-folio__grid">
          <div className="wk-centre">{text}</div>
          <Gloss work={work} dir="references" n="3" query={lists.refs} held={lists.held} onAsk={lists.ask} onAll={openCommentary} />
          <Gloss work={work} dir="cited-by" n="4" query={lists.citing} held={lists.held} onAsk={lists.ask} onAll={openCommentary} />
        </div>
      )}
    </div>
  );
}
