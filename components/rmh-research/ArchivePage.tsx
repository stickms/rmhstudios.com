/**
 * /rmh-research/archive: a library's card catalogue drawer. Sheet: ./pages/archive.css (`ar-`).
 *
 * A working tool, so no scenes. Every piece of state is in the URL
 * (`parseArchiveSearch` in lib/rmh-research/search.ts), so a search is a link,
 * renders on the server, and the forms work as plain GET forms before the page
 * hydrates. Filters are real links marked `aria-current`: the twelve guide-card
 * tabs across the top of the drawer are the field filter, the rail beside it
 * holds the query, the year ruler (a histogram whose bars are links) and the
 * rest. Each result is a typed catalogue card with a call number.
 */
import { useMemo, useState, type FormEvent, type ReactNode } from 'react';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ARCHIVE_STATS, authorsOf, getAuthor, papersPerYear, resonanceOf } from '@/lib/rmh-research/catalog';
import { authorLine } from '@/lib/rmh-research/cite';
import { callNumber } from '@/lib/rmh-research/callnumber';
import { FIELDS } from '@/lib/rmh-research/fields';
import { pageWindow, paginate, searchArchive, type ArchiveSearch, type ArchiveSort } from '@/lib/rmh-research/search';
import type { FieldId, Paper, PaperKind } from '@/lib/rmh-research/types';
import { Crumbs, PaperLink, useFieldLabels, useNumber } from './shared';

const route = getRouteApi('/rmh-research/archive');
const PATH = '/rmh-research/archive';
/**
 * The router marks a link active when its search is a SUBSET of the current one,
 * which would light "page 1" and the author chip on every filtered view. Every
 * link here compares the whole search instead.
 */
const EXACT = { exact: true } as const;

/** Drop unset keys, so a link carries only the params that mean something. */
function clean(s: ArchiveSearch): ArchiveSearch {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(s)) if (v !== undefined && v !== '') out[k] = v;
  return out as ArchiveSearch;
}

/** The current search with `patch` applied; any change of filter goes back to page 1. */
function withPatch(s: ArchiveSearch, patch: Partial<Record<keyof ArchiveSearch, unknown>>): ArchiveSearch {
  return clean({ ...s, page: undefined, ...patch } as ArchiveSearch);
}

/** The params a form does not set itself, carried as hidden inputs so a GET form keeps them. */
function Hidden({ search, omit }: { search: ArchiveSearch; omit: readonly (keyof ArchiveSearch)[] }) {
  return (
    <>
      {(Object.entries(search) as [keyof ArchiveSearch, unknown][])
        .filter(([k, v]) => !omit.includes(k) && k !== 'page' && v !== undefined)
        .map(([k, v]) => (
          <input key={k} type="hidden" name={k} value={String(v)} />
        ))}
    </>
  );
}

function Opt({ on, to, count, children }: { on: boolean; to: ArchiveSearch; count?: number; children: ReactNode }) {
  const n = useNumber();
  return (
    <li>
      <Link className={`ar-opt${on ? ' is-on' : ''}`} to={PATH} activeOptions={EXACT} search={to} aria-current={on ? 'true' : undefined}>
        <span className="ar-opt-k">{children}</span>
        {count !== undefined ? <span className="ar-opt-n num">{n(count)}</span> : null}
      </Link>
    </li>
  );
}

function Group({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <div className="ar-group" role="group" aria-labelledby={id}>
      <h3 className="ar-group-h" id={id}>
        {title}
      </h3>
      {children}
    </div>
  );
}

/** One result: a typed catalogue card. */
function Card({ paper }: { paper: Paper }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const res = resonanceOf(paper.id);
  return (
    <li className="ar-card">
      <p className="ar-card-top">
        {authorLine(paper, authorsOf(paper))} <span className="num">{paper.year}</span>.
      </p>
      <h2 className="ar-card-title">
        <PaperLink paper={paper}>{paper.title}</PaperLink>
      </h2>
      <p className="ar-card-abs">{paper.abstract}</p>
      <p className="ar-card-meta">
        <span>{labels.name(paper.field)}</span>
        {paper.kind === 'report' ? <b className="ar-flag">{t('kind-report', { defaultValue: 'Report' })}</b> : null}
        <span>{paper.venue}</span>
        <Link to="/rmh-research/paper/$paperId" params={{ paperId: paper.id }} hash="cited-by">
          {t('cited-by-count', { defaultValue: 'Cited by {{count}}', count: res.raw, formatted: n(res.raw) })}
        </Link>
        <span>
          {t('resonance-label', { defaultValue: 'Resonance' })} <b className="num">{n(res.score)}</b>
        </span>
      </p>
      <p className="ar-card-call num">{callNumber(paper)}</p>
    </li>
  );
}

export default function ArchivePage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const search = route.useSearch();
  const navigate = useNavigate();
  const [railOpen, setRailOpen] = useState(false);

  const query = useMemo(
    () => ({ q: search.q, field: search.field, author: search.author, from: search.from, to: search.to, kind: search.kind, sort: search.sort }),
    [search.q, search.field, search.author, search.from, search.to, search.kind, search.sort],
  );
  const results = useMemo(() => searchArchive(query), [query]);
  // Counts for the current query with that one filter lifted, the way a scholar index shows them.
  const fieldCounts = useMemo(() => {
    const counts = new Map<FieldId, number>();
    for (const p of searchArchive({ ...query, field: undefined })) counts.set(p.field, (counts.get(p.field) ?? 0) + 1);
    return counts;
  }, [query]);
  const kindCounts = useMemo(() => {
    const all = searchArchive({ ...query, kind: undefined });
    const reports = all.filter((p) => p.kind === 'report').length;
    return { all: all.length, paper: all.length - reports, report: reports };
  }, [query]);
  const anyField = useMemo(() => [...fieldCounts.values()].reduce((a, b) => a + b, 0), [fieldCounts]);
  // The year ruler: papers per year for this query with the year range lifted.
  const ruler = useMemo(() => papersPerYear(searchArchive({ ...query, from: undefined, to: undefined })), [query]);
  const rulerMax = Math.max(1, ...ruler.map((r) => r.count));

  const { page, pages, start, end } = paginate(results.length, search.page ?? 1);
  const shown = results.slice(start, end);

  const sort: ArchiveSort = search.sort ?? (search.q ? 'relevance' : 'resonance');
  const defaultSort: ArchiveSort = search.q ? 'relevance' : 'resonance';
  const sortTo = (s: ArchiveSort) => withPatch(search, { sort: s === defaultSort ? undefined : s });

  const horizon = ARCHIVE_STATS.to;
  const presets = [...new Set([horizon, horizon - 1, horizon - 4])].filter((y) => y >= ARCHIVE_STATS.from);
  const presetOn = search.to === undefined && search.from !== undefined && presets.includes(search.from);
  const customOn = (search.from !== undefined || search.to !== undefined) && !presetOn;

  const author = search.author ? getAuthor(search.author) : undefined;
  const authorName = author?.name ?? search.author;
  const filtered = Boolean(search.field || search.author || search.from || search.to || search.kind);

  const submitQuery = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const q = String(new FormData(e.currentTarget).get('q') ?? '').trim();
    void navigate({ to: PATH, search: withPatch(search, { q: q || undefined }) });
  };
  const submitRange = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const data = new FormData(e.currentTarget);
    const year = (v: FormDataEntryValue | null) => {
      const y = Number(v);
      return v && Number.isInteger(y) && y >= 1900 && y <= 2100 ? y : undefined;
    };
    let from = year(data.get('from'));
    let to = year(data.get('to'));
    if (from !== undefined && to !== undefined && from > to) [from, to] = [to, from];
    void navigate({ to: PATH, search: withPatch(search, { from, to }) });
  };

  const sorts: { id: ArchiveSort; label: string }[] = [
    ...(search.q ? [{ id: 'relevance' as const, label: t('arc-sort-relevance', { defaultValue: 'Relevance' }) }] : []),
    { id: 'resonance', label: t('arc-sort-resonance', { defaultValue: 'Resonance' }) },
    { id: 'cited', label: t('arc-sort-cited', { defaultValue: 'Cited by' }) },
    { id: 'newest', label: t('arc-sort-newest', { defaultValue: 'Newest' }) },
    { id: 'oldest', label: t('arc-sort-oldest', { defaultValue: 'Oldest' }) },
  ];
  const kinds: { id: PaperKind | undefined; label: string; count: number }[] = [
    { id: undefined, label: t('arc-type-all', { defaultValue: 'All types' }), count: kindCounts.all },
    { id: 'paper', label: t('arc-type-papers', { defaultValue: 'Papers' }), count: kindCounts.paper },
    { id: 'report', label: t('arc-type-reports', { defaultValue: 'Reports' }), count: kindCounts.report },
  ];
  const inRange = (y: number) => (search.from === undefined || y >= search.from) && (search.to === undefined || y <= search.to);
  const barW = 16;

  return (
    <div className="ar">
      <header className="ar-head">
        <Crumbs items={[{ label: t('nav-archive', { defaultValue: 'Archive' }) }]} />
        <p className="kicker ar-kicker">{t('ar-kicker', { defaultValue: 'The card catalogue' })}</p>
        <h1 className="ar-title settle-title">{t('ar-title', { defaultValue: 'Search the archive' })}</h1>
        <span className="folio-rule" aria-hidden="true" />
        <p className="ar-lede">
          {t('arc-lede', {
            defaultValue: '{{papers}} papers in twelve fields, {{from}} to {{to}}. Search titles, authors, keywords and abstracts.',
            papers: n(ARCHIVE_STATS.papers),
            from: ARCHIVE_STATS.from,
            to: ARCHIVE_STATS.to,
          })}
        </p>
      </header>

      <div className="ar-layout">
        <aside className="ar-rail" aria-label={t('arc-filters-title', { defaultValue: 'Filters' })}>
          <form className="ar-search" role="search" action={PATH} method="get" onSubmit={submitQuery}>
            <label className="ar-label" htmlFor="ar-q">
              {t('arc-search-label', { defaultValue: 'Search the archive' })}
            </label>
            <div className="ar-search-row">
              <input
                key={search.q ?? ''}
                id="ar-q"
                className="ar-input"
                type="search"
                name="q"
                defaultValue={search.q ?? ''}
                placeholder={t('arc-search-placeholder', { defaultValue: 'Title, author, keyword or venue' })}
                autoComplete="off"
                enterKeyHint="search"
                maxLength={200}
              />
              <Hidden search={search} omit={['q', 'sort']} />
              <button className="ar-btn" type="submit">
                {t('arc-search-submit', { defaultValue: 'Search' })}
              </button>
            </div>
          </form>

          <button type="button" className="ar-toggle" aria-expanded={railOpen} aria-controls="ar-rail-body" onClick={() => setRailOpen((o) => !o)}>
            {t('ar-filter-drawer', { defaultValue: 'Filter the drawer' })}
            <span aria-hidden="true">{railOpen ? '–' : '+'}</span>
          </button>

          <div className="ar-rail-body" id="ar-rail-body" data-open={railOpen ? 'true' : 'false'}>
            {filtered ? (
              <Link className="ar-clear" to={PATH} activeOptions={EXACT} search={clean({ q: search.q, sort: search.sort })}>
                {t('arc-clear-filters', { defaultValue: 'Clear filters' })}
              </Link>
            ) : null}

            <Group id="ar-g-years" title={t('ar-group-years', { defaultValue: 'Papers per year' })}>
              <svg className="ar-ruler" viewBox={`0 0 ${ruler.length * barW} 64`} role="group" aria-label={t('ar-ruler-label', { defaultValue: 'Papers per year. Each bar sets that year.' })}>
                {ruler.map((r, i) => {
                  const h = r.count === 0 ? 0 : Math.max(3, (r.count / rulerMax) * 44);
                  const on = inRange(r.year) && (search.from !== undefined || search.to !== undefined);
                  return (
                    <Link
                      key={r.year}
                      to={PATH}
                      activeOptions={EXACT}
                      search={withPatch(search, { from: r.year, to: r.year })}
                      className={`ar-bar-link${on ? ' is-on' : ''}`}
                      aria-label={t('ar-ruler-bar', { defaultValue: '{{year}}: {{count}} papers', year: r.year, count: r.count })}
                    >
                      <rect className="ar-hit" x={i * barW} y={0} width={barW} height={64} />
                      <rect className="ar-bar" x={i * barW + 2.5} y={46 - h} width={barW - 5} height={h} />
                      {i % 5 === 0 || i === ruler.length - 1 ? (
                        <text className="ar-tick" x={i * barW + barW / 2} y={60} textAnchor="middle">
                          {String(r.year).slice(2)}
                        </text>
                      ) : null}
                    </Link>
                  );
                })}
                <line className="ar-ruler-base" x1="0" x2={ruler.length * barW} y1="47" y2="47" />
              </svg>
            </Group>

            <Group id="ar-g-time" title={t('arc-group-time', { defaultValue: 'Time' })}>
              <ul className="ar-opts">
                <Opt on={search.from === undefined && search.to === undefined} to={withPatch(search, { from: undefined, to: undefined })}>
                  {t('arc-time-any', { defaultValue: 'Any time' })}
                </Opt>
                {presets.map((y) => (
                  <Opt key={y} on={presetOn && search.from === y} to={withPatch(search, { from: y, to: undefined })}>
                    {t('arc-time-since', { defaultValue: 'Since {{year}}', year: y })}
                  </Opt>
                ))}
              </ul>
              <details className="ar-custom" open={customOn}>
                <summary className={`ar-opt${customOn ? ' is-on' : ''}`}>
                  <span className="ar-opt-k">
                    {customOn
                      ? t('arc-time-custom-on', { defaultValue: '{{from}} to {{to}}', from: search.from ?? ARCHIVE_STATS.from, to: search.to ?? horizon })
                      : t('arc-time-custom', { defaultValue: 'Custom range' })}
                  </span>
                </summary>
                <form className="ar-range" action={PATH} method="get" onSubmit={submitRange}>
                  <Hidden search={search} omit={['from', 'to']} />
                  <label className="ar-range-f">
                    <span>{t('arc-time-from', { defaultValue: 'From' })}</span>
                    <input className="ar-input num" type="number" name="from" inputMode="numeric" min={1900} max={2100} placeholder={String(ARCHIVE_STATS.from)} defaultValue={search.from ?? ''} key={`f${search.from ?? ''}`} />
                  </label>
                  <label className="ar-range-f">
                    <span>{t('arc-time-to', { defaultValue: 'To' })}</span>
                    <input className="ar-input num" type="number" name="to" inputMode="numeric" min={1900} max={2100} placeholder={String(horizon)} defaultValue={search.to ?? ''} key={`t${search.to ?? ''}`} />
                  </label>
                  <button className="ar-btn ar-btn--quiet" type="submit">
                    {t('arc-time-apply', { defaultValue: 'Apply' })}
                  </button>
                </form>
              </details>
            </Group>

            <Group id="ar-g-sort" title={t('arc-group-sort', { defaultValue: 'Sort by' })}>
              <ul className="ar-opts">
                {sorts.map((s) => (
                  <Opt key={s.id} on={sort === s.id} to={sortTo(s.id)}>
                    {s.label}
                  </Opt>
                ))}
              </ul>
            </Group>

            <Group id="ar-g-type" title={t('arc-group-type', { defaultValue: 'Type' })}>
              <ul className="ar-opts">
                {kinds.map((k) => (
                  <Opt key={k.id ?? 'all'} on={search.kind === k.id} to={withPatch(search, { kind: k.id })} count={k.count}>
                    {k.label}
                  </Opt>
                ))}
              </ul>
            </Group>
          </div>
        </aside>

        <section className="ar-drawer" aria-labelledby="ar-results-h">
          <h2 className="vh" id="ar-results-h">
            {t('arc-results-title', { defaultValue: 'Results' })}
          </h2>
          <nav className="ar-tabs-wrap" aria-label={t('ar-tabs-label', { defaultValue: 'Guide cards: filter by field' })}>
            <ul className="ar-tabs">
              <li>
                <Link className={`ar-tab${!search.field ? ' is-on' : ''}`} to={PATH} activeOptions={EXACT} search={withPatch(search, { field: undefined })} aria-current={!search.field ? 'true' : undefined}>
                  <span className="ar-tab-k">{t('ar-tab-all', { defaultValue: 'ALL' })}</span>
                  <span className="ar-tab-n num">{n(anyField)}</span>
                </Link>
              </li>
              {FIELDS.map((f) => (
                <li key={f.id}>
                  <Link
                    className={`ar-tab${search.field === f.id ? ' is-on' : ''}${(fieldCounts.get(f.id) ?? 0) === 0 ? ' is-empty' : ''}`}
                    to={PATH}
                    activeOptions={EXACT}
                    search={withPatch(search, { field: f.id })}
                    aria-current={search.field === f.id ? 'true' : undefined}
                    aria-label={`${labels.name(f.id)}, ${n(fieldCounts.get(f.id) ?? 0)}`}
                    title={labels.name(f.id)}
                  >
                    <span className="ar-tab-k">{f.code}</span>
                    <span className="ar-tab-n num">{n(fieldCounts.get(f.id) ?? 0)}</span>
                  </Link>
                </li>
              ))}
            </ul>
          </nav>

          <div className="ar-drawer-body">
            <div className="ar-bar-row">
              <p className="ar-count" aria-live="polite">
                {t('arc-results-count', { count: results.length, formatted: n(results.length), defaultValue_one: '{{formatted}} result', defaultValue: '{{formatted}} results' })}
                {pages > 1 ? ` · ${t('arc-results-range', { defaultValue: '{{from}}–{{to}} shown', from: n(start + 1), to: n(end) })}` : null}
              </p>
              {search.author ? (
                <Link
                  className="ar-author"
                  to={PATH}
                  activeOptions={EXACT}
                  search={withPatch(search, { author: undefined })}
                  aria-label={t('arc-author-remove', { defaultValue: 'Remove the author filter, {{name}}', name: authorName })}
                >
                  <span className="ar-author-k">{t('arc-author-chip', { defaultValue: 'Author' })}</span>
                  <span>{authorName}</span>
                  <svg className="ar-author-x" viewBox="0 0 12 12" aria-hidden="true">
                    <path d="M2 2 10 10M10 2 2 10" />
                  </svg>
                </Link>
              ) : null}
            </div>

            {shown.length > 0 ? (
              <ol className="ar-cards" start={start + 1}>
                {shown.map((p) => (
                  <Card key={p.id} paper={p} />
                ))}
              </ol>
            ) : (
              <div className="ar-empty">
                <h3 className="ar-empty-h">{t('ar-empty-title', { defaultValue: 'No cards match. Try fewer words.' })}</h3>
                <ul className="ar-empty-tips">
                  {search.q ? <li>{t('arc-empty-tip-spelling', { defaultValue: 'Check the spelling, or use fewer words.' })}</li> : null}
                  <li>{t('arc-empty-tip-prefix', { defaultValue: 'A word matches the start of a word: “reson” finds “resonance”.' })}</li>
                  {filtered ? <li>{t('arc-empty-tip-filters', { defaultValue: 'Filters narrow every search. Lift one, or clear them all.' })}</li> : null}
                </ul>
                <div className="ar-empty-actions">
                  {filtered ? (
                    <Link className="ar-btn ar-btn--quiet" to={PATH} activeOptions={EXACT} search={clean({ q: search.q })}>
                      {t('arc-clear-filters', { defaultValue: 'Clear filters' })}
                    </Link>
                  ) : null}
                  {search.q || filtered ? (
                    <Link className="ar-link" to={PATH} activeOptions={EXACT} search={{}}>
                      {t('arc-empty-all', { defaultValue: 'Browse the whole archive' })}
                    </Link>
                  ) : null}
                </div>
              </div>
            )}

            {pages > 1 ? (
              <nav className="ar-pager" aria-label={t('arc-pager-label', { defaultValue: 'Result pages' })}>
                <p className="ar-pager-of">{t('ar-pager-of', { defaultValue: 'Drawer {{page}} of {{pages}}', page: n(page), pages: n(pages) })}</p>
                <div className="ar-pager-row">
                  {page > 1 ? (
                    <Link className="ar-pg-step" to={PATH} activeOptions={EXACT} search={clean({ ...search, page: page - 1 > 1 ? page - 1 : undefined })} rel="prev">
                      <span aria-hidden="true" className="ar-pg-arw">←</span>
                      {t('arc-pager-prev', { defaultValue: 'Previous' })}
                    </Link>
                  ) : (
                    <span className="ar-pg-step is-off" aria-hidden="true">
                      <span className="ar-pg-arw">←</span>
                      {t('arc-pager-prev', { defaultValue: 'Previous' })}
                    </span>
                  )}
                  <ol className="ar-pages">
                    {pageWindow(page, pages).map((p, i) =>
                      p === null ? (
                        <li key={`gap${i}`} className="ar-pg-gap" aria-hidden="true">
                          …
                        </li>
                      ) : (
                        <li key={p}>
                          <Link
                            className="ar-pg num"
                            to={PATH}
                            activeOptions={EXACT}
                            search={clean({ ...search, page: p > 1 ? p : undefined })}
                            aria-current={p === page ? 'page' : undefined}
                            aria-label={t('arc-pager-page', { defaultValue: 'Page {{page}}', page: p })}
                          >
                            {n(p)}
                          </Link>
                        </li>
                      ),
                    )}
                  </ol>
                  {page < pages ? (
                    <Link className="ar-pg-step" to={PATH} activeOptions={EXACT} search={clean({ ...search, page: page + 1 })} rel="next">
                      {t('arc-pager-next', { defaultValue: 'Next' })}
                      <span aria-hidden="true" className="ar-pg-arw">→</span>
                    </Link>
                  ) : (
                    <span className="ar-pg-step is-off" aria-hidden="true">
                      {t('arc-pager-next', { defaultValue: 'Next' })}
                      <span className="ar-pg-arw">→</span>
                    </span>
                  )}
                </div>
              </nav>
            ) : null}
          </div>
        </section>
      </div>
    </div>
  );
}
