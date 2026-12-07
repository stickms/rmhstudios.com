/**
 * /rmh-research — the archive as a night sky. Sheet: ./pages/index.css (`ix-`).
 *
 * Every paper is a star, every citation a line from the citing paper inward to
 * the one it cites, the twelve fields twelve sectors, the year the distance
 * from the core (lib/rmh-research/sky.ts, computed from the catalogue). The
 * sky is server-rendered SVG: complete without script, complete under reduced
 * motion. Script only adds the reading of it: a star (by pointer, tap or
 * arrow key) lights its references inward and its citers outward and writes a
 * caption into a live region; a search box dims what does not match.
 * Under the figure, a short essay in the same record: the five papers that
 * travelled furthest, the r-index in one sentence, the fellows, and a
 * leader-dot contents of the whole institution.
 */
import { memo, useEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ARCHIVE_STATS, AUTHOR_RANKING, authorsOf, fieldStats, getPaper, PAPERS, resonanceOf, topPapers } from '@/lib/rmh-research/catalog';
import { FIELDS } from '@/lib/rmh-research/fields';
import { searchArchive } from '@/lib/rmh-research/search';
import { buildSky, nearestStar, SKY_CENTRE, SKY_R_MAX, SKY_R_MIN, SKY_SIZE, type Sky, type SkyStar } from '@/lib/rmh-research/sky';
import { Seal } from './ornament';
import { Arrow, SectionLink, useFieldLabels, useNumber } from './shared';

const FIELD_ORDER = FIELDS.map((f) => f.id);
const SKY: Sky = buildSky(PAPERS, FIELD_ORDER, (id) => resonanceOf(id).score);
const STAR_BY_ID = new Map(SKY.stars.map((s) => [s.id, s]));

/** Per sector, the star the Tab key lands on: the most resonant, then the oldest. Arrow keys walk the rest. */
const SECTOR_ENTRY = (() => {
  const best = new Map<number, SkyStar>();
  for (const s of SKY.stars) {
    const cur = best.get(s.sector);
    if (!cur || s.resonance > cur.resonance || (s.resonance === cur.resonance && s.year < cur.year)) best.set(s.sector, s);
  }
  return new Set([...best.values()].map((s) => s.id));
})();
/** The stars of each sector in walking order: year, then id. */
const SECTOR_WALK = (() => {
  const out = new Map<number, string[]>();
  for (const s of [...SKY.stars].sort((a, b) => a.year - b.year || a.id.localeCompare(b.id))) out.set(s.sector, [...(out.get(s.sector) ?? []), s.id]);
  return out;
})();

/** Wrap each figure in `figs` found in `text` in a bold: the numbers sit inside translated sentences. */
function Figured({ text, figs }: { text: string; figs: readonly string[] }): ReactNode {
  const escaped = figs.filter(Boolean).map((f) => f.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  if (escaped.length === 0) return text;
  const parts = text.split(new RegExp(`(${escaped.join('|')})`, 'g'));
  return parts.map((part, i) => (figs.includes(part) ? <b key={i}>{part}</b> : part));
}

/* ── the sky ─────────────────────────────────────────────────────────────── */

interface StarLabel {
  title: string;
  by: string;
  year: number;
  field: string;
  resonance: number;
  id: string;
}

/** The figure itself. Memoised: hover and caption work on the DOM and never re-render 600 elements. */
const SkySvg = memo(function SkySvg() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const years = useMemo(() => Array.from({ length: SKY.to - SKY.from + 1 }, (_, i) => i), []);
  const labelOf = (s: SkyStar) => {
    const title = getPaper(s.id)?.title ?? s.id;
    return t('ix-star-label', { defaultValue: '{{title}}, {{year}}, {{field}}, resonance {{resonance}}', title, year: s.year, field: labels.name(s.field), resonance: n(s.resonance) });
  };
  return (
    <>
      <g className="ix-rings" aria-hidden="true">
        {SKY.sectors.map((s) => {
          const a = ((s.angle - 15) * Math.PI) / 180;
          const at = (r: number, f: (x: number) => number) => Math.round((SKY_CENTRE + r * f(a)) * 10) / 10;
          return <line key={s.field} x1={at(SKY_R_MIN - 26, Math.cos)} y1={at(SKY_R_MIN - 26, Math.sin)} x2={at(SKY_R_MAX + 18, Math.cos)} y2={at(SKY_R_MAX + 18, Math.sin)} className="ix-spoke" />;
        })}
        {SKY.years.map((y) => (
          <g key={y.year}>
            <circle cx={SKY_CENTRE} cy={SKY_CENTRE} r={y.r} className="ix-ring" />
            <text x={SKY_CENTRE} y={SKY_CENTRE - y.r - 5} textAnchor="middle" className="ix-year">
              {y.year}
            </text>
          </g>
        ))}
        {SKY.sectors.map((s) => (
          <text key={s.field} x={s.x} y={s.y} textAnchor={s.anchor} dominantBaseline="middle" className="ix-code">
            {FIELDS[s.index]?.code}
          </text>
        ))}
      </g>
      <g className="ix-edges" aria-hidden="true">
        {years.map((o) => (
          <g key={o} style={{ '--o': o } as CSSProperties}>
            {SKY.edges
              .filter((e) => e.order === o)
              .map((e) => (
                <path key={`${e.from}>${e.to}`} d={e.d} data-a={e.from} data-b={e.to} className="ix-edge" />
              ))}
          </g>
        ))}
      </g>
      <g className="ix-stars">
        {years.map((o) => (
          <g key={o} style={{ '--o': o } as CSSProperties}>
            {SKY.stars
              .filter((s) => s.order === o)
              .map((s) => (
                <Link
                  key={s.id}
                  to="/rmh-research/paper/$paperId"
                  params={{ paperId: s.id }}
                  preload={false}
                  className={`ix-star${s.resonance > 0 ? '' : ' is-hollow'}`}
                  data-id={s.id}
                  data-sector={s.sector}
                  tabIndex={SECTOR_ENTRY.has(s.id) ? 0 : -1}
                  aria-label={labelOf(s)}
                >
                  <circle className="ix-focus" cx={s.x} cy={s.y} r={s.r + 6} />
                  <circle className="ix-dot" cx={s.x} cy={s.y} r={s.r} />
                  {s.report ? <path className="ix-cross" d={`M${s.x - s.r - 3} ${s.y}H${s.x + s.r + 3}M${s.x} ${s.y - s.r - 3}V${s.y + s.r + 3}`} /> : null}
                </Link>
              ))}
          </g>
        ))}
      </g>
    </>
  );
});

function Find({ query, setQuery, count }: { query: string; setQuery: (q: string) => void; count: number | null }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  return (
    <>
      <form className="ix-find" role="search" action="/rmh-research/archive" method="get">
        <label className="ix-find-label" htmlFor="ix-q">
          {t('home-search-label', { defaultValue: 'Search the archive' })}
        </label>
        <div className="ix-find-row">
          <input
            id="ix-q"
            className="ix-input"
            type="search"
            name="q"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t('home-search-placeholder', { defaultValue: 'A topic, a title or an author' })}
            autoComplete="off"
            enterKeyHint="search"
            maxLength={200}
          />
          <button className="ix-go" type="submit">
            {t('home-search-submit', { defaultValue: 'Search' })}
          </button>
        </div>
      </form>
      <p className="ix-read-find" role="status">
        {count !== null ? t('ix-find-count', { count, formatted: n(count), defaultValue_one: '{{formatted}} star matches.', defaultValue: '{{formatted}} stars match.' }) : ''}
      </p>
    </>
  );
}

function Sky({ query, onMatches }: { query: string; onMatches: (n: number | null) => void }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const svg = useRef<SVGSVGElement>(null);
  const active = useRef<string | null>(null);
  const lastPointer = useRef<string>('mouse');
  const [caption, setCaption] = useState<StarLabel | null>(null);

  const labelFor = (s: SkyStar): StarLabel => {
    const paper = getPaper(s.id);
    const by = paper ? (authorsOf(paper).map((a) => a.name).join(', ') || paper.byline || 'RMH Research') : '';
    return { id: s.id, title: paper?.title ?? s.id, by, year: s.year, field: labels.name(s.field), resonance: s.resonance };
  };

  const setActive = (id: string | null) => {
    const root = svg.current;
    if (!root || active.current === id) return;
    root.querySelectorAll('.is-out, .is-in, .is-on, .is-rel').forEach((el) => el.classList.remove('is-out', 'is-in', 'is-on', 'is-rel'));
    active.current = id;
    if (!id) {
      delete root.dataset.active;
      return;
    }
    root.dataset.active = 'true';
    root.querySelectorAll(`path[data-a="${id}"]`).forEach((el) => {
      el.classList.add('is-out');
      root.querySelector(`.ix-star[data-id="${el.getAttribute('data-b')}"]`)?.classList.add('is-rel');
    });
    root.querySelectorAll(`path[data-b="${id}"]`).forEach((el) => {
      el.classList.add('is-in');
      root.querySelector(`.ix-star[data-id="${el.getAttribute('data-a')}"]`)?.classList.add('is-rel');
    });
    root.querySelector(`.ix-star[data-id="${id}"]`)?.classList.add('is-on');
    const star = STAR_BY_ID.get(id);
    if (star) setCaption(labelFor(star));
  };

  const pointToStar = (e: ReactPointerEvent<SVGSVGElement>) => {
    const root = svg.current;
    if (!root) return null;
    const rect = root.getBoundingClientRect();
    const unit = SKY_SIZE / rect.width;
    const reach = Math.max(10, 22 * unit);
    return nearestStar(SKY.stars, (e.clientX - rect.left) * unit, (e.clientY - rect.top) * unit, reach);
  };

  const onKeyDown = (e: KeyboardEvent<SVGSVGElement>) => {
    const star = (e.target as Element).closest?.('.ix-star');
    const id = star?.getAttribute('data-id');
    const sector = Number(star?.getAttribute('data-sector'));
    if (!id || Number.isNaN(sector)) return;
    const walk = SECTOR_WALK.get(sector) ?? [];
    const at = walk.indexOf(id);
    const next =
      e.key === 'ArrowRight' || e.key === 'ArrowDown' ? walk[Math.min(walk.length - 1, at + 1)] : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? walk[Math.max(0, at - 1)] : e.key === 'Home' ? walk[0] : e.key === 'End' ? walk[walk.length - 1] : undefined;
    if (!next || next === id) return;
    e.preventDefault();
    const root = svg.current;
    root?.querySelector(`.ix-star[data-id="${id}"]`)?.setAttribute('tabindex', SECTOR_ENTRY.has(id) ? '0' : '-1');
    const target = root?.querySelector<SVGAElement>(`.ix-star[data-id="${next}"]`);
    target?.setAttribute('tabindex', '0');
    target?.focus();
  };

  // The find box dims every star that does not match, the way the archive search would rank it.
  useEffect(() => {
    const root = svg.current;
    if (!root) return;
    const q = query.trim();
    const hits = q.length >= 2 ? new Set(searchArchive({ q }).map((p) => p.id)) : null;
    root.querySelectorAll<SVGElement>('.ix-star').forEach((el) => el.classList.toggle('is-dim', hits !== null && !hits.has(el.getAttribute('data-id') ?? '')));
    root.dataset.find = hits ? 'true' : 'false';
    onMatches(hits ? hits.size : null);
  }, [query, onMatches]);

  return (
    <>
      <figure className="ix-figure">
        <svg
          ref={svg}
          className="ix-svg"
          viewBox={`0 0 ${SKY_SIZE} ${SKY_SIZE}`}
          role="group"
          aria-label={t('ix-sky-label', { defaultValue: 'The citation sky: one star per paper, one line per citation' })}
          onPointerMove={(e) => {
            lastPointer.current = e.pointerType;
            if (e.pointerType !== 'mouse') return;
            const star = pointToStar(e);
            setActive(star ? star.id : null);
          }}
          onPointerLeave={(e) => {
            if (e.pointerType === 'mouse' && !svg.current?.contains(document.activeElement)) setActive(null);
          }}
          onPointerDown={(e) => {
            lastPointer.current = e.pointerType;
            if (e.pointerType === 'mouse') return;
            const star = pointToStar(e);
            if (star) setActive(star.id);
          }}
          onClickCapture={(e) => {
            // A tap first selects a star and shows its caption; the caption carries the link (a 44px target).
            if (lastPointer.current === 'mouse') return;
            const id = (e.target as Element).closest?.('.ix-star')?.getAttribute('data-id');
            if (id) e.preventDefault();
          }}
          onFocus={(e) => {
            const id = (e.target as Element).closest?.('.ix-star')?.getAttribute('data-id');
            if (id) setActive(id);
          }}
          onBlur={() => setActive(null)}
          onKeyDown={onKeyDown}
        >
          <SkySvg />
        </svg>
      </figure>
      <div className="ix-read" role="status" aria-live="polite">
        {caption ? (
          <>
            <p className="ix-read-title">{caption.title}</p>
            <p className="ix-read-meta">
              {caption.by} · <span className="num">{caption.year}</span> · {caption.field} · {t('resonance-label', { defaultValue: 'Resonance' })} <b className="num">{n(caption.resonance)}</b>
            </p>
            <Link className="ix-open" to="/rmh-research/paper/$paperId" params={{ paperId: caption.id }} preload={false}>
              {t('ix-open-paper', { defaultValue: 'Open paper' })} <Arrow />
            </Link>
          </>
        ) : (
          <p className="ix-read-hint">{t('ix-read-hint', { defaultValue: 'Point at a star, or Tab into a field and use the arrow keys, to see what it cites and what cites it.' })}</p>
        )}
      </div>
    </>
  );
}

/* ── the legend: how to read the figure ──────────────────────────────────── */

function Key() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <div className="ix-legend">
      <h2 className="ix-legend-h">{t('ix-legend-h', { defaultValue: 'How to read it' })}</h2>
      <ul className="ix-key">
        <li>
          <svg viewBox="0 0 28 20" aria-hidden="true"><circle cx="14" cy="10" r="6.5" className="ix-k-fill" /></svg>
          <span>{t('ix-key-star', { defaultValue: 'A paper something resonates with. The bigger, the more resonance.' })}</span>
        </li>
        <li>
          <svg viewBox="0 0 28 20" aria-hidden="true"><circle cx="14" cy="10" r="3.4" className="ix-k-hollow" /></svg>
          <span>{t('ix-key-hollow', { defaultValue: 'A hollow ring: nothing resonates with it yet.' })}</span>
        </li>
        <li>
          <svg viewBox="0 0 28 20" aria-hidden="true"><circle cx="14" cy="10" r="3.4" className="ix-k-hollow" /><path d="M7 10H21M14 3V17" className="ix-k-line" /></svg>
          <span>{t('ix-key-report', { defaultValue: 'A cross through it: a long report with its own page.' })}</span>
        </li>
        <li>
          <svg viewBox="0 0 28 20" aria-hidden="true"><path d="M2 17Q10 12 26 3" className="ix-k-line" /></svg>
          <span>{t('ix-key-line', { defaultValue: 'A line is a citation, drawn from the citing paper inward to the paper it cites.' })}</span>
        </li>
      </ul>
      <p className="ix-axes">
        {t('ix-axes', {
          defaultValue: 'Around the circle: the twelve fields. Out from the centre: the year, {{from}} at the core and {{to}} at the rim.',
          from: ARCHIVE_STATS.from,
          to: ARCHIVE_STATS.to,
        })}
      </p>
    </div>
  );
}

/** The twelve sectors as a band under the poster: code, name and paper count, each a way into its field. */
function FieldBand() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  return (
    <nav className="ix-band" aria-labelledby="ix-fields-h">
      <h2 className="ix-legend-h" id="ix-fields-h">
        {t('ix-fields-h', { defaultValue: 'The twelve fields' })}
      </h2>
      <ol className="ix-fields">
        {FIELDS.map((f) => (
          <li key={f.id}>
            <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: f.id }}>
              <span className="ix-fcode">{f.code}</span>
              <span className="ix-fname">{labels.name(f.id)}</span>
              <span className="ix-fn num">{n(fieldStats(f.id)?.papers ?? 0)}</span>
            </Link>
          </li>
        ))}
      </ol>
    </nav>
  );
}

/** The newest paper in the sky: the outermost ring, with how many earlier papers it stands on. */
const NEWEST = (() => {
  const papers = PAPERS.filter((p) => p.kind !== 'report');
  const year = Math.max(...papers.map((p) => p.year));
  return papers.filter((p) => p.year === year).sort((a, b) => b.refs.length - a.refs.length || a.id.localeCompare(b.id))[0];
})();

function Newest() {
  const { t } = useTranslation('c-rmh-research');
  const labels = useFieldLabels();
  if (!NEWEST) return null;
  const by = authorsOf(NEWEST)
    .map((a) => a.name)
    .join(', ');
  return (
    <aside className="ix-new" aria-labelledby="ix-new-h">
      <h2 className="ix-legend-h" id="ix-new-h">
        {t('ix-new-h', { defaultValue: 'Newest in the sky' })}
      </h2>
      <Link className="ix-new-title" to="/rmh-research/paper/$paperId" params={{ paperId: NEWEST.id }}>
        {NEWEST.title}
      </Link>
      <p className="ix-new-by">
        {by} · <span className="num">{NEWEST.year}</span> · {labels.name(NEWEST.field)}
      </p>
      <p className="ix-new-on">
        {t('ix-new-on', {
          count: NEWEST.refs.length,
          defaultValue_one: 'It stands on {{count}} earlier paper: one line, drawn inward from its star at the rim.',
          defaultValue: 'It stands on {{count}} earlier papers: {{count}} lines, drawn inward from its star at the rim.',
        })}
      </p>
    </aside>
  );
}

/* ── the essay ───────────────────────────────────────────────────────────── */

function Spark({ value, max, label }: { value: number; max: number; label: string }) {
  const w = Math.max(2, (value / Math.max(max, 1)) * 112);
  return (
    <svg className="ix-spark" viewBox="0 0 120 12" role="img" aria-label={label}>
      <line x1="0" y1="6" x2="120" y2="6" className="ix-spark-base" />
      <rect x="0" y="2" width={w} height="8" className="ix-spark-bar" />
    </svg>
  );
}

function Essay() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const s = ARCHIVE_STATS;
  const top = topPapers(5);
  const max = Math.max(...top.map((p) => resonanceOf(p.id).score), 1);
  const fellows = AUTHOR_RANKING.slice(0, 6);
  const figs = [n(s.papers), n(s.authors), n(s.fields), n(s.citations), String(s.from), String(s.to)];

  const contents: { key: string; node: (c: ReactNode) => ReactNode; label: string; desc: string; tail?: string }[] = [
    {
      key: 'archive',
      label: t('nav-archive', { defaultValue: 'Archive' }),
      desc: t('ix-toc-archive', { defaultValue: 'Every paper, searchable by title, author, keyword, field and year.' }),
      tail: n(s.papers),
      node: (c) => (
        <Link to="/rmh-research/archive" className="ix-toc-row">
          {c}
        </Link>
      ),
    },
    {
      key: 'fields',
      label: t('nav-fields', { defaultValue: 'Fields' }),
      desc: t('ix-toc-fields', { defaultValue: 'The twelve fields and what the institute does in each.' }),
      tail: n(s.fields),
      node: (c) => (
        <Link to="/rmh-research/fields" className="ix-toc-row">
          {c}
        </Link>
      ),
    },
    {
      key: 'authors',
      label: t('nav-authors', { defaultValue: 'Authors' }),
      desc: t('ix-toc-authors', { defaultValue: 'Everyone who publishes here, ranked by how far their work travelled.' }),
      tail: n(s.authors),
      node: (c) => (
        <Link to="/rmh-research/authors" className="ix-toc-row">
          {c}
        </Link>
      ),
    },
    {
      key: 'rindex',
      label: t('nav-r-index', { defaultValue: 'The r-index' }),
      desc: t('ix-toc-rindex', { defaultValue: 'The count behind the stars, and how it differs from h.' }),
      node: (c) => (
        <Link to="/rmh-research/r-index" className="ix-toc-row">
          {c}
        </Link>
      ),
    },
    {
      key: 'cabinet',
      label: t('nav-cabinet', { defaultValue: 'Cabinet of plates' }),
      desc: t('home-more-cabinet', { defaultValue: 'Twelve engraved plates, one for each field, with the figures they draw and the papers behind them.' }),
      node: (c) => (
        <SectionLink section="cabinet" className="ix-toc-row">
          {c}
        </SectionLink>
      ),
    },
    {
      key: 'academy',
      label: t('nav-academy', { defaultValue: 'The Academy' }),
      desc: t('home-more-academy', { defaultValue: 'The institute’s history, counted year by year from the archive itself.' }),
      node: (c) => (
        <SectionLink section="academy" className="ix-toc-row">
          {c}
        </SectionLink>
      ),
    },
    {
      key: 'methods',
      label: t('nav-methods', { defaultValue: 'Methods & review' }),
      desc: t('home-more-methods', { defaultValue: 'How a manuscript is refereed, admitted and measured, and the five rules every paper keeps.' }),
      node: (c) => (
        <SectionLink section="methods" className="ix-toc-row">
          {c}
        </SectionLink>
      ),
    },
    {
      key: 'colophon',
      label: t('nav-colophon', { defaultValue: 'Colophon' }),
      desc: t('ix-toc-colophon', { defaultValue: 'The type, the colours and the credits behind the pages.' }),
      node: (c) => (
        <SectionLink section="colophon" className="ix-toc-row">
          {c}
        </SectionLink>
      ),
    },
    {
      key: 'psychology',
      label: t('nav-psychology', { defaultValue: 'Psychology' }),
      desc: t('ix-more-psychology', {
        defaultValue: 'The one section of real research: the published work and the people behind it, credited by name.',
      }),
      node: (c) => (
        <Link to="/rmh-research/psychology" className="ix-toc-row">
          {c}
        </Link>
      ),
    },
    {
      key: 'optimization',
      label: t('footer-report-optimization', { defaultValue: 'Speed & Optimization' }),
      desc: t('ix-more-optimization', { defaultValue: 'A long report on what makes a page fast, with the measurements.' }),
      tail: t('home-more-kind-report', { defaultValue: 'Report' }),
      node: (c) => (
        <a href="/rmh-research/reports/optimization" className="ix-toc-row">
          {c}
        </a>
      ),
    },
    {
      key: 'feature-leak',
      label: t('footer-report-feature-leak', { defaultValue: 'Feature Leak' }),
      desc: t('ix-more-feature-leak', { defaultValue: 'A report on a leaked feature, the nine engineers who knew of it, and how it got out.' }),
      tail: t('home-more-kind-report', { defaultValue: 'Report' }),
      node: (c) => (
        <a href="/rmh-research/reports/feature-leak" className="ix-toc-row">
          {c}
        </a>
      ),
    },
  ];

  return (
    <div className="ix-essay">
      <section className="ix-sec" aria-labelledby="ix-record-h">
        <h2 className="ix-label" id="ix-record-h">
          {t('ix-record-label', { defaultValue: 'The record' })}
        </h2>
        <p className="ix-sentence">
          <Figured
            figs={figs}
            text={t('ix-record', {
              defaultValue: '{{papers}} papers by {{authors}} authors in {{fields}} fields, {{from}} to {{to}}. They cite one another {{citations}} times. Every one of those is a line above.',
              papers: n(s.papers),
              authors: n(s.authors),
              fields: n(s.fields),
              from: String(s.from),
              to: String(s.to),
              citations: n(s.citations),
            })}
          />
        </p>
      </section>

      <section className="ix-sec" aria-labelledby="ix-far-h">
        <h2 className="ix-label" id="ix-far-h">
          {t('home-top-label', { defaultValue: 'Most resonant papers' })}
        </h2>
        <p className="ix-sentence ix-sentence--sm">{t('ix-far', { defaultValue: 'These five went furthest. The bar is the number the r-index counts.' })}</p>
        <ol className="ix-top">
          {top.map((p, i) => {
            const r = resonanceOf(p.id);
            const by = authorsOf(p)
              .map((a) => a.name)
              .join(', ');
            return (
              <li key={p.id} className="ix-top-row">
                <span className="ix-top-n num" aria-hidden="true">
                  {i + 1}
                </span>
                <div className="ix-top-body">
                  {p.kind === 'report' && p.href ? (
                    <a className="ix-top-title" href={p.href}>
                      {p.title}
                    </a>
                  ) : (
                    <Link className="ix-top-title" to="/rmh-research/paper/$paperId" params={{ paperId: p.id }}>
                      {p.title}
                    </Link>
                  )}
                  <p className="ix-top-by">
                    {by || p.byline} · <span className="num">{p.year}</span> · {labels.name(p.field)}
                  </p>
                </div>
                <div className="ix-top-fig">
                  <Spark value={r.score} max={max} label={t('ix-spark-label', { defaultValue: 'Resonance {{value}}', value: n(r.score) })} />
                  <span className="ix-top-v num">{n(r.score)}</span>
                </div>
              </li>
            );
          })}
        </ol>
        <Link className="ix-more" to="/rmh-research/archive">
          {t('home-top-all', { defaultValue: 'Open the archive' })} <Arrow />
        </Link>
      </section>

      <section className="ix-sec" aria-labelledby="ix-count-h">
        <h2 className="ix-label" id="ix-count-h">
          {t('home-rix-label', { defaultValue: 'The r-index' })}
        </h2>
        <p className="ix-sentence">
          {t('ix-count', {
            defaultValue: 'A citation counts when it comes from someone else, from work that was itself built on, and it counts twice when it crosses a field.',
          })}
        </p>
        <p className="ix-aside">
          {t('ix-count-aside', {
            defaultValue: 'Citing yourself says nothing. Being cited by work nobody read says little. Being used by people in another field is the strongest evidence a result travelled.',
          })}
        </p>
        <Link className="ix-more" to="/rmh-research/r-index">
          {t('home-rix-more', { defaultValue: 'How the r-index works' })} <Arrow />
        </Link>
      </section>

      <section className="ix-sec" aria-labelledby="ix-fellows-h">
        <h2 className="ix-label" id="ix-fellows-h">
          {t('home-auth-label', { defaultValue: 'Leading authors' })}
        </h2>
        <p className="ix-sentence ix-sentence--sm">{t('home-auth-title', { defaultValue: 'Ranked by how far their work travelled.' })}</p>
        <table className="ix-fellows">
          <thead>
            <tr>
              <th scope="col">{t('home-auth-col-rank', { defaultValue: 'Rank' })}</th>
              <th scope="col">{t('home-auth-col-author', { defaultValue: 'Author' })}</th>
              <th scope="col">{t('home-auth-col-field', { defaultValue: 'Field' })}</th>
              <th scope="col">r</th>
              <th scope="col">h</th>
            </tr>
          </thead>
          <tbody>
            {fellows.map((m) => (
              <tr key={m.author.id}>
                <td className="num">{n(m.rank)}</td>
                <th scope="row">
                  <Link to="/rmh-research/authors/$authorId" params={{ authorId: m.author.id }}>
                    {m.author.name}
                  </Link>
                </th>
                <td>{labels.name(m.author.field)}</td>
                <td className="num">
                  <b>{n(m.r)}</b>
                </td>
                <td className="num">{n(m.h)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <Link className="ix-more" to="/rmh-research/authors">
          {t('home-auth-all', { defaultValue: 'All authors' })} <Arrow />
        </Link>
      </section>

      <section className="ix-sec" aria-labelledby="ix-toc-h">
        <h2 className="ix-label" id="ix-toc-h">
          {t('ix-toc-label', { defaultValue: 'Contents' })}
        </h2>
        <ol className="ix-toc">
          {contents.map((row) => (
            <li key={row.key}>
              {row.node(
                <>
                  <span className="ix-toc-name">{row.label}</span>
                  <span className="ix-toc-lead" aria-hidden="true" />
                  <span className="ix-toc-tail num">{row.tail ?? ''}</span>
                  <span className="ix-toc-desc">{row.desc}</span>
                </>,
              )}
            </li>
          ))}
        </ol>
      </section>

      <section className="ix-close" aria-label={t('ix-close-label', { defaultValue: 'Closing' })}>
        <Seal label={t('seal-ring', { defaultValue: 'RMH RESEARCH · ACADEMIA SCIENTIARUM · QUO LONGIUS EO VERIUS · ' })} className="ix-seal" rv={false} />
        <p className="ix-close-line">{t('home-close-line', { defaultValue: 'A result is worth what other people build on it.' })}</p>
        <Link className="ix-go ix-go--lg" to="/rmh-research/archive">
          {t('home-close-cta', { defaultValue: 'Enter the archive' })} <Arrow />
        </Link>
      </section>
    </div>
  );
}

export default function IndexPage() {
  const { t } = useTranslation('c-rmh-research');
  const [query, setQuery] = useState('');
  const [count, setCount] = useState<number | null>(null);
  return (
    <div className="ix">
      <div className="ix-sky-band">
      <section className="ix-poster" aria-labelledby="ix-title">
        <div className="ix-head">
          <p className="ix-kicker">{t('home-hero-kicker', { defaultValue: 'The research institute of RMH Studios' })}</p>
          <h1 className="ix-title settle-title" id="ix-title">
            <span>{t('ix-title-a', { defaultValue: 'a chart of who relied' })}</span> <em>{t('ix-title-b', { defaultValue: 'on whom' })}</em>
          </h1>
          <span className="folio-rule" aria-hidden="true" />
          <p className="ix-lede">
            {t('ix-lede', {
              defaultValue: 'RMH Research publishes in every major field and measures its work by the r-index. This is the whole archive at once, each paper placed by its field and its year, each citation a line toward the work it stood on.',
            })}
          </p>
          <Find query={query} setQuery={setQuery} count={count} />
          <Newest />
        </div>
        <div className="ix-sky">
          <Sky query={query} onMatches={setCount} />
          <Key />
        </div>
        <FieldBand />
      </section>
      </div>
      <Essay />
    </div>
  );
}
