/**
 * RMH Research — /authors: a poster that asks who matters, and a slopegraph that answers.
 *
 * Every author is one line from their h-index (left) to their r-index (right):
 * solid when r beats h, dashed when it trails, dotted when equal. Field and sort
 * live in the URL (`validateSearch` on the route), as buttons with `aria-pressed`.
 * The roll under the figure is the accessible list of the same people, and at
 * phone width it replaces the figure, each row carrying its own small slope.
 * Pointing at a line or a row lights the other (a class on the drawn element:
 * the figure is never redrawn).
 */
import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { Link, getRouteApi, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AUTHOR_RANKING, AUTHOR_SORTS, sortAuthors, type AuthorMetrics, type AuthorSort } from '@/lib/rmh-research/catalog';
import { FIELDS } from '@/lib/rmh-research/fields';
import { fanStarts, nudgeLabels, slopeStyle } from '@/lib/rmh-research/slope';
import type { FieldId } from '@/lib/rmh-research/types';
import { Crumbs, useFieldLabels, useNumber } from './shared';

const route = getRouteApi('/rmh-research/authors/');

const W = 1000;
const X_H = 130;
const X_R = 640;
const TOP = 74;
const GAP = 17;
const MAX = Math.max(1, ...AUTHOR_RANKING.map((m) => Math.max(m.h, m.r)));
const H = TOP + AUTHOR_RANKING.length * GAP + 36;
const yOf = (v: number) => TOP + 10 + ((MAX - v) / MAX) * (H - TOP - 60);

/** The geometry of every author's line: pure, computed once. */
const LINES = (() => {
  const ys = fanStarts(AUTHOR_RANKING.map((m) => m.h), yOf, 7);
  const labels = nudgeLabels(AUTHOR_RANKING.map((m) => yOf(m.r)), GAP, TOP + 4, H - 26);
  return AUTHOR_RANKING.map((m, i) => ({ m, y1: ys[i] as number, y2: labels[i] as number, style: slopeStyle(m.h, m.r) }));
})();

const Slope = memo(function Slope({ field, onOpen }: { field?: FieldId; onOpen: (id: string) => void }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const ticks = Array.from({ length: MAX + 1 }, (_, v) => v);
  return (
    <svg className="au-svg" viewBox={`0 0 ${W} ${H}`} aria-hidden="true" role="presentation">
      <text x={X_H} y="34" textAnchor="middle" className="au-axis-t">
        {t('aut-ax-h', { defaultValue: 'h-index' })}
      </text>
      <text x={X_R} y="34" textAnchor="middle" className="au-axis-t">
        {t('aut-ax-r', { defaultValue: 'r-index' })}
      </text>
      {ticks.map((v) => (
        <g key={v} className="au-tick">
          <line x1={X_H} x2={X_R} y1={yOf(v)} y2={yOf(v)} />
          <text x={X_H - 14} y={yOf(v) + 5} textAnchor="end">
            {n(v)}
          </text>
          <text x={X_R + 14} y={yOf(v) + 5} textAnchor="start" className="au-tick-r">
            {n(v)}
          </text>
        </g>
      ))}
      <line x1={X_H} x2={X_H} y1="50" y2={H - 30} className="au-axis" />
      <line x1={X_R} x2={X_R} y1="50" y2={H - 30} className="au-axis" />
      {LINES.map(({ m, y1, y2, style }) => (
        <g
          key={m.author.id}
          data-id={m.author.id}
          className={`au-ln is-${style}${field && m.author.field !== field ? ' is-dim' : ''}`}
          onClick={() => onOpen(m.author.id)}
        >
          <path d={`M${X_H} ${y1}C${X_H + 200} ${y1} ${X_R - 200} ${y2} ${X_R} ${y2}`} className="au-path" />
          <path d={`M${X_H} ${y1}C${X_H + 200} ${y1} ${X_R - 200} ${y2} ${X_R} ${y2}`} className="au-hit" />
          <text x={X_R + 44} y={y2 + 4.5} className="au-name">
            {m.author.name}
          </text>
        </g>
      ))}
    </svg>
  );
});

/** A 24 by 16 slope for the phone's roll: h on the left, r on the right, on the same scale as the figure. */
function Glyph({ m }: { m: AuthorMetrics }) {
  const y = (v: number) => 14 - (v / MAX) * 12;
  return (
    <svg className={`au-glyph is-${slopeStyle(m.h, m.r)}`} viewBox="0 0 24 16" width="24" height="16" aria-hidden="true">
      <line x1="2" y1={y(m.h)} x2="22" y2={y(m.r)} />
    </svg>
  );
}

export default function AuthorsPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const search = route.useSearch();
  const navigate = useNavigate({ from: '/rmh-research/authors/' });
  const sort: AuthorSort = search.sort ?? 'r';
  const field = search.field;
  const rows = sortAuthors(sort, field);
  const [hot, setHot] = useState<string | null>(null);
  const fig = useRef<HTMLDivElement>(null);
  const roll = useRef<HTMLOListElement>(null);

  // The highlight is a class on the drawn line and the roll's row: nothing is re-rendered.
  useEffect(() => {
    for (const root of [fig.current, roll.current]) {
      if (!root) continue;
      for (const el of root.querySelectorAll('[data-id]')) el.classList.toggle('is-on', el.getAttribute('data-id') === hot);
    }
  }, [hot, rows]);

  const byId = useMemo(() => new Map(AUTHOR_RANKING.map((m) => [m.author.id, m])), []);
  const current = hot ? byId.get(hot) : undefined;

  const SORT_LABELS: Record<AuthorSort, string> = {
    r: t('aut-sort-r', { defaultValue: 'r-index' }),
    h: t('aut-sort-h', { defaultValue: 'h-index' }),
    citations: t('aut-sort-citations', { defaultValue: 'Citations' }),
    papers: t('aut-sort-papers', { defaultValue: 'Papers' }),
    name: t('aut-sort-name', { defaultValue: 'Name' }),
  };

  const go = (next: { field?: typeof field; sort?: AuthorSort }) =>
    void navigate({ search: { field: next.field, sort: next.sort === 'r' ? undefined : next.sort }, replace: true, resetScroll: false });

  const open = (id: string) => void navigate({ to: '/rmh-research/authors/$authorId', params: { authorId: id } });

  return (
    <div className="au">
      <div className="au-scene walnut">
      <header className="au-head">
        <p className="au-poster" aria-hidden="true">
          {t('aut-poster', { defaultValue: 'WHO MATTERS' })}
        </p>
        <div className="au-head-in">
          <Crumbs items={[{ label: t('nav-authors', { defaultValue: 'Authors' }) }]} />
          <h1 className="au-title settle-title">{t('aut-title', { defaultValue: 'Authors' })}</h1>
          <span className="folio-rule" aria-hidden="true" />
          <p className="au-lede">{t('aut-lede', { defaultValue: 'Everyone who publishes with RMH Research, ranked by the r-index of their body of work.' })}</p>
          <p>
            <Link className="au-link" to="/rmh-research/r-index">
              {t('aut-note-link', { defaultValue: 'How the r-index is counted, and how it differs from h' })}
            </Link>
          </p>
        </div>
      </header>

      <section className="au-band" aria-labelledby="au-fig-h">
        <div className="au-wrap">
          <h2 className="au-h2" id="au-fig-h">
            {t('aut-fig-title', { defaultValue: 'From h to r' })}
          </h2>
          <p className="au-how">
            {t('aut-fig-how', { defaultValue: 'One line per author, from their h-index on the left to their r-index on the right. Solid when r is higher, dashed when it is lower, dotted when they are equal.' })}
          </p>
          <div className="au-key" aria-hidden="true">
            <span>
              <svg viewBox="0 0 40 8" width="40" height="8" className="is-up"><line x1="0" y1="4" x2="40" y2="4" /></svg>
              {t('aut-key-up', { defaultValue: 'r above h' })}
            </span>
            <span>
              <svg viewBox="0 0 40 8" width="40" height="8" className="is-down"><line x1="0" y1="4" x2="40" y2="4" /></svg>
              {t('aut-key-down', { defaultValue: 'r below h' })}
            </span>
            <span>
              <svg viewBox="0 0 40 8" width="40" height="8" className="is-level"><line x1="0" y1="4" x2="40" y2="4" /></svg>
              {t('aut-key-level', { defaultValue: 'equal' })}
            </span>
          </div>
          <div ref={fig} className="au-fig" data-hot={hot ? '' : undefined} onPointerOver={(e) => setHot((e.target as Element).closest?.('[data-id]')?.getAttribute('data-id') ?? null)} onPointerLeave={() => setHot(null)}>
            <Slope field={field} onOpen={open} />
          </div>
          <p className="au-caption" role="status" aria-live="polite">
            {current
              ? t('aut-caption', { defaultValue: '{{name}}: h {{h}}, r {{r}}.', name: current.author.name, h: n(current.h), r: n(current.r) })
              : t('aut-caption-idle', { defaultValue: 'Point at a line to read it. The roll below lists everyone.' })}
          </p>
        </div>
      </section>
      </div>

      <section className="au-roll" aria-label={t('aut-list-label', { defaultValue: 'Author ranking' })}>
        <div className="au-wrap">
          <div className="au-controls">
            <div className="au-group" role="group" aria-label={t('aut-filter-label', { defaultValue: 'Filter by field' })}>
              <span className="au-label">{t('aut-filter-heading', { defaultValue: 'Field' })}</span>
              <div className="au-chips">
                <button type="button" className="au-chip" aria-pressed={!field} onClick={() => go({ sort })}>
                  {t('aut-all-fields', { defaultValue: 'All' })}
                </button>
                {FIELDS.map((f) => (
                  <button
                    key={f.id}
                    type="button"
                    className="au-chip"
                    aria-pressed={field === f.id}
                    aria-label={labels.name(f.id)}
                    title={labels.name(f.id)}
                    onClick={() => go({ field: field === f.id ? undefined : f.id, sort })}
                  >
                    {f.code}
                  </button>
                ))}
              </div>
            </div>
            <div className="au-group" role="group" aria-label={t('aut-sort-label', { defaultValue: 'Sort by' })}>
              <span className="au-label">{t('aut-sort-heading', { defaultValue: 'Sort' })}</span>
              <div className="au-chips">
                {AUTHOR_SORTS.map((s) => (
                  <button key={s} type="button" className="au-chip" aria-pressed={sort === s} onClick={() => go({ field, sort: s })}>
                    {SORT_LABELS[s]}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <p className="au-count" role="status">
            {t('aut-count', { defaultValue: 'Authors shown: {{value}}', value: n(rows.length) })}
            {field ? ` · ${labels.name(field)}` : ''}
          </p>

          {rows.length > 0 ? (
            <>
              <div className="au-rowhead" aria-hidden="true">
                <span>#</span>
                <span>{t('aut-col-name', { defaultValue: 'Name' })}</span>
                <span>{t('aut-col-field', { defaultValue: 'Field' })}</span>
                <span>{t('aut-col-papers', { defaultValue: 'Papers' })}</span>
                <span>{t('aut-col-citations', { defaultValue: 'Citations' })}</span>
                <span>h</span>
                <span>r</span>
              </div>
              <ol ref={roll} className="au-rows">
                {rows.map((m) => (
                  <li
                    key={m.author.id}
                    data-id={m.author.id}
                    className="au-row"
                    onPointerEnter={() => setHot(m.author.id)}
                    onPointerLeave={() => setHot(null)}
                    onFocus={() => setHot(m.author.id)}
                    onBlur={() => setHot(null)}
                  >
                    <span className="au-rank num">{n(m.rank)}</span>
                    <span className="au-who">
                      <Link className="au-name-link" to="/rmh-research/authors/$authorId" params={{ authorId: m.author.id }}>
                        {m.author.name}
                      </Link>
                      <span className="au-role">
                        {m.author.role} · {m.author.lab}
                      </span>
                    </span>
                    <span className="au-field">{labels.name(m.author.field)}</span>
                    <span className="au-cell au-opt">
                      <span className="au-k">{t('aut-col-papers', { defaultValue: 'Papers' })}</span>
                      <span className="num">{n(m.papers)}</span>
                    </span>
                    <span className="au-cell au-opt">
                      <span className="au-k">{t('aut-col-citations', { defaultValue: 'Citations' })}</span>
                      <span className="num">{n(m.citations)}</span>
                    </span>
                    <span className="au-cell">
                      <span className="au-k">h</span>
                      <span className="num">{n(m.h)}</span>
                    </span>
                    <span className="au-cell au-r">
                      <span className="au-k">r</span>
                      <b className="num">{n(m.r)}</b>
                    </span>
                    <Glyph m={m} />
                  </li>
                ))}
              </ol>
            </>
          ) : (
            <p className="au-empty">{t('aut-empty', { defaultValue: 'No authors have this field as a home field yet.' })}</p>
          )}
        </div>
      </section>
    </div>
  );
}
