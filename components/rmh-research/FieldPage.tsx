/**
 * RMH Research — one field, as a core sample. Sheet: ./pages/field.css (`fs-`).
 *
 * A strip of years you read like a drill core: one column per year, a block
 * for each paper that year with its height from the paper's resonance, filled
 * with the texture of the field's division (graph paper, contours, cells,
 * dots, all drawn here). Arcs join a paper to the papers of its own field it
 * cites; a citation that leaves the field exits through the top of its block
 * under the other field's code. The strip is a native horizontal scroller
 * (focusable, arrow keys, prev and next buttons; the vertical wheel is never
 * taken) with a minimap of the whole core. Under it, in ordinary flow: the
 * papers that travelled furthest, the people ranked by r, the citation
 * exchange and every paper (lib/rmh-research/strata.ts lays it out).
 */
import { useRef, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent } from 'react';
import { Link, getRouteApi } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AUTHOR_RANKING, fieldExchange, fieldStats, getPaper, PAPERS, papersInField, resonanceOf, topPapers } from '@/lib/rmh-research/catalog';
import { getField, isFieldId } from '@/lib/rmh-research/fields';
import { FIELD_DEEP } from '@/lib/rmh-research/palette';
import { blockHeight, buildCore, type Core } from '@/lib/rmh-research/strata';
import type { DivisionId, FieldId } from '@/lib/rmh-research/types';
import { Arrow, Crumbs, cssVars, PaperRow, useFieldLabels, useNumber } from './shared';

const route = getRouteApi('/rmh-research/fields/$fieldId');

const COLW = 176;
const BLOCKW = 148;
const GAP = 6;

export default function FieldPage() {
  const { fieldId } = route.useParams();
  if (!isFieldId(fieldId)) return null;
  return <FieldBody key={fieldId} id={fieldId} />;
}

/** Where each block's top sits, in px from the bottom of the strip's drawing area. */
function layoutTops(core: Core, max: number) {
  const tops = new Map<string, number>();
  for (const c of core.columns) {
    let y = 0;
    for (const b of c.blocks) {
      y += blockHeight(b.score, max);
      tops.set(b.id, y);
      y += GAP;
    }
  }
  return tops;
}

/** The four textures, one per division, drawn as SVG patterns and referenced by the blocks. */
function Textures() {
  return (
    <svg className="fs-defs" width="0" height="0" aria-hidden="true" focusable="false">
      <defs>
        <pattern id="fs-pat-formal" width="24" height="24" patternUnits="userSpaceOnUse">
          <path d="M0 0H24M0 0V24" className="fs-pat-line" />
          <path d="M12 0V24M0 12H24" className="fs-pat-fine" />
        </pattern>
        <pattern id="fs-pat-physical" width="48" height="24" patternUnits="userSpaceOnUse">
          <path d="M0 6Q12 0 24 6T48 6M0 18Q12 12 24 18T48 18" className="fs-pat-line" />
        </pattern>
        <pattern id="fs-pat-life" width="48" height="48" patternUnits="userSpaceOnUse">
          <path d="M0 15L13 8L26 15L24 29L10 31ZM26 15L40 6L48 15M48 15L44 30L24 29M10 31L8 44L24 48L40 46L44 30M0 15V31L10 31M8 44L0 46M24 0V8M13 8L10 0M40 6L38 0" className="fs-pat-line" />
        </pattern>
        <pattern id="fs-pat-human" width="10" height="10" patternUnits="userSpaceOnUse">
          <circle cx="5" cy="5" r="1.5" className="fs-pat-dot" />
        </pattern>
      </defs>
    </svg>
  );
}

function FieldBody({ id }: { id: FieldId }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const name = labels.name(id);
  const field = getField(id);
  const division: DivisionId = field.division;
  const stats = fieldStats(id);
  const papers = papersInField(id);
  const top = topPapers(5, id);
  const people = AUTHOR_RANKING.filter((m) => m.author.field === id);
  const exchange = fieldExchange(id);
  const maxTraffic = Math.max(1, ...exchange.map((e) => e.cites + e.citedBy));
  const core = buildCore(PAPERS, id, getPaper, resonanceOf);
  const maxScore = Math.max(1, ...core.columns.flatMap((c) => c.blocks.map((b) => b.score)));
  const tops = layoutTops(core, maxScore);
  const width = core.columns.length * COLW;
  // The band is as tall as the busiest year's stack plus headroom for its arcs and exit marks: a quiet field gets a short strip.
  const tallest = Math.max(0, ...core.columns.map((c) => c.blocks.reduce((y, b) => y + blockHeight(b.score, maxScore) + GAP, 0)));
  const AREA_H = Math.min(560, Math.max(250, Math.round(tallest + 150)));
  const peakCount = Math.max(0, ...core.columns.map((c) => c.blocks.length));
  const longest = Math.max(...name.replace('&', ' ').split(/\s+/).map((w) => w.length), 6);

  const scroller = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const raf = useRef(0);

  const progress = () => {
    const el = scroller.current;
    if (!el) return;
    const max = Math.max(1, el.scrollWidth - el.clientWidth);
    const win = Math.min(1, el.clientWidth / el.scrollWidth);
    root.current?.style.setProperty('--mw', `${(win * 100).toFixed(2)}%`);
    root.current?.style.setProperty('--mx', `${((Math.abs(el.scrollLeft) / max) * (1 - win) * 100).toFixed(2)}%`);
  };
  const onScroll = () => {
    cancelAnimationFrame(raf.current);
    raf.current = requestAnimationFrame(progress);
  };
  const dirSign = () => (getComputedStyle(scroller.current ?? document.body).direction === 'rtl' ? -1 : 1);
  const slide = (dir: 1 | -1) => {
    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    scroller.current?.scrollBy({ left: dir * dirSign() * COLW * 3, behavior: reduce ? 'auto' : 'smooth' });
  };
  const jump = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = scroller.current;
    if (!el) return;
    const b = e.currentTarget.getBoundingClientRect();
    const rtl = dirSign() === -1;
    const f = Math.min(1, Math.max(0, rtl ? (b.right - e.clientX) / b.width : (e.clientX - b.left) / b.width));
    el.scrollTo({ left: dirSign() * (f * el.scrollWidth - el.clientWidth / 2), behavior: 'auto' });
  };
  const onKey = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget) return;
    if (e.key === 'Home') scroller.current?.scrollTo({ left: 0 });
    if (e.key === 'End') scroller.current?.scrollTo({ left: dirSign() * scroller.current.scrollWidth });
  };

  const sets = (hover: string | null) => {
    const el = scroller.current;
    if (!el) return;
    el.querySelectorAll('.fs-arc').forEach((a) => a.classList.toggle('is-on', hover !== null && (a.getAttribute('data-a') === hover || a.getAttribute('data-b') === hover)));
    el.toggleAttribute('data-hover', hover !== null);
  };

  const deep = FIELD_DEEP[id];

  return (
    <div className="fs" ref={root} style={cssVars({ '--dp': deep, '--len': longest, '--mw': '30%', '--mx': '0%' })}>
      <Textures />
      <div className="fs-region">
        <header className="fs-title">
          <Crumbs items={[{ label: t('nav-fields', { defaultValue: 'Fields' }), to: '/rmh-research/fields' }, { label: name }]} />
          <p className="fs-kicker">{t('fs-kicker', { defaultValue: 'Core sample, {{from}} to {{to}}', from: core.first || '—', to: core.last || '—' })}</p>
          <h1 className="fs-h1 settle-title">{name}</h1>
          <span className="folio-rule" aria-hidden="true" />
          <p className="fs-blurb">{labels.blurb(id)}</p>
          <dl className="fs-nums">
            <div>
              <dt>{t('fld-stat-papers', { defaultValue: 'Papers' })}</dt>
              <dd className="num">{n(stats?.papers ?? 0)}</dd>
            </div>
            <div>
              <dt>{t('fld-stat-authors', { defaultValue: 'Authors' })}</dt>
              <dd className="num">{n(stats?.authors ?? 0)}</dd>
            </div>
            <div>
              <dt>{t('fld-stat-citations', { defaultValue: 'Citations' })}</dt>
              <dd className="num">{n(stats?.citations ?? 0)}</dd>
            </div>
            <div>
              <dt>{t('fld-stat-h', { defaultValue: 'Field h-index' })}</dt>
              <dd className="num">{n(stats?.h ?? 0)}</dd>
            </div>
            <div>
              <dt>{t('fld-stat-r', { defaultValue: 'Field r-index' })}</dt>
              <dd className="num">{n(stats?.r ?? 0)}</dd>
            </div>
          </dl>
          <p className="fs-plate-link">
            <Link className="fs-link" to="/rmh-research/cabinet/$fieldId" params={{ fieldId: id }}>
              {t('fld-plate-link', { defaultValue: 'See its engraved plate in the cabinet' })}
              <Arrow />
            </Link>
          </p>
          <ul className="fs-key" aria-label={t('fs-key-label', { defaultValue: 'How to read the core' })}>
            <li>
              <svg viewBox="0 0 30 22" aria-hidden="true">
                <rect x="1" y="1" width="28" height="20" className={`fs-key-sw is-${division}`} />
                <rect x="1" y="1" width="28" height="20" fill={`url(#fs-pat-${division})`} />
              </svg>
              {t('fs-key-block', { defaultValue: 'A block is a paper; the taller, the more resonance, scaled to this field’s best. The texture is the division’s.' })}
            </li>
            <li>
              <svg viewBox="0 0 30 22" aria-hidden="true">
                <path d="M3 20C3 2 27 2 27 20" className="fs-key-arc" />
              </svg>
              {t('fs-key-arc', { defaultValue: 'An arc: a paper citing an earlier paper of the same field.' })}
            </li>
            <li>
              <svg viewBox="0 0 30 22" aria-hidden="true">
                <path d="M15 21V4M9 10L15 3L21 10" className="fs-key-arc" />
              </svg>
              {t('fs-key-exit', { defaultValue: 'An arrow with a code: citations leaving for another field.' })}
            </li>
          </ul>
          <div className="fs-controls">
            <p className="fs-hint">{t('fs-hint', { defaultValue: 'Scroll along the years' })}</p>
            <div className="fs-btns">
              <button type="button" className="fs-btn" onClick={() => slide(-1)} aria-label={t('fs-prev', { defaultValue: 'Earlier years' })}>
                <Arrow />
              </button>
              <button type="button" className="fs-btn" onClick={() => slide(1)} aria-label={t('fs-next', { defaultValue: 'Later years' })}>
                <Arrow />
              </button>
            </div>
            <div className="fs-mm" onPointerDown={jump} aria-hidden="true">
              {core.columns.map((c) => (
                <span key={c.year} className="fs-mm-col">
                  {c.blocks.map((b) => (
                    <i key={b.id} className={b.id === core.peak ? 'is-peak' : ''} style={{ height: `${3 + b.score * 1.6}px` }} />
                  ))}
                </span>
              ))}
              <span className="fs-mm-win" />
            </div>
          </div>
        </header>

        <div
          className="fs-scroll"
          ref={scroller}
          role="region"
          tabIndex={0}
          aria-label={t('fs-region', { defaultValue: 'Core sample of {{field}}: {{papers}} papers, {{from}} to {{to}}, one column per year. Scroll sideways or use the arrow keys.', field: name, papers: papers.length, from: core.first, to: core.last })}
          onScroll={onScroll}
          onKeyDown={onKey}
        >
          <div className="fs-strip" style={cssVars({ '--cols': core.columns.length, '--colw': `${COLW}px`, '--area': `${AREA_H}px` })}>
            <svg className="fs-arcs" width={width} height={AREA_H} viewBox={`0 0 ${width} ${AREA_H}`} aria-hidden="true">
              {core.arcs.map((a) => {
                const from = getPaper(a.from)!;
                const to = getPaper(a.to)!;
                const x1 = (from.year - core.first) * COLW + COLW / 2;
                const x2 = (to.year - core.first) * COLW + COLW / 2;
                const y1 = AREA_H - (tops.get(a.from) ?? 0);
                const y2 = AREA_H - (tops.get(a.to) ?? 0);
                const rise = 28 + Math.min(Math.abs(x1 - x2) * 0.26, 120);
                const yt = Math.max(8, Math.min(y1, y2) - rise);
                return (
                  <g key={`${a.from}>${a.to}`} className="fs-arc" data-a={a.from} data-b={a.to}>
                    <path d={`M${x1} ${y1}C${x1} ${yt} ${x2} ${yt} ${x2} ${y2}`} />
                    <circle cx={x2} cy={y2} r="3" />
                  </g>
                );
              })}
              {core.exits.map((e) => {
                const from = getPaper(e.from)!;
                const x = (from.year - core.first) * COLW + COLW / 2 + 36;
                const y = AREA_H - (tops.get(e.from) ?? 0);
                return <path key={`${e.from}>${e.field}`} className="fs-exit-line" d={`M${x} ${y}V${y - 26}M${x - 5} ${y - 21}L${x} ${y - 27}L${x + 5} ${y - 21}`} />;
              })}
            </svg>
            <ol className="fs-cols">
              {core.columns.map((c) => (
                <li key={c.year} className="fs-col" style={cssVars({ '--c': c.col })}>
                  {c.blocks.length === 0 ? <span className="fs-quiet">{t('fs-quiet-col', { defaultValue: 'No paper' })}</span> : null}
                  {c.blocks.map((b) => {
                    const p = getPaper(b.id)!;
                    const h = blockHeight(b.score, maxScore);
                    return (
                      <Link
                        key={b.id}
                        className={`fs-block${b.id === core.peak ? ' is-peak' : ''}`}
                        to="/rmh-research/paper/$paperId"
                        params={{ paperId: p.id }}
                        preload={false}
                        style={{ height: h, width: BLOCKW } as CSSProperties}
                        aria-label={`${p.title}, ${b.year}, ${t('resonance-label', { defaultValue: 'Resonance' })} ${b.score}`}
                        onPointerEnter={() => sets(b.id)}
                        onPointerLeave={() => sets(null)}
                        onFocus={() => sets(b.id)}
                        onBlur={() => sets(null)}
                      >
                        <svg className="fs-tex" aria-hidden="true" focusable="false">
                          <rect width="100%" height="100%" fill={`url(#fs-pat-${division})`} />
                        </svg>
                        <span className="fs-chip">
                          <span className="fs-chip-y num">{b.year}</span>
                          {h >= 84 ? <span className="fs-chip-t">{p.title}</span> : null}
                        </span>
                      </Link>
                    );
                  })}
                </li>
              ))}
            </ol>
            <ul className="fs-exits" aria-label={t('fs-exits-label', { defaultValue: 'Citations that leave the field' })}>
              {core.exits.map((e) => {
                const from = getPaper(e.from)!;
                return (
                  <li
                    key={`${e.from}>${e.field}`}
                    style={{ insetInlineStart: (from.year - core.first) * COLW + COLW / 2 + 36 - 22, insetBlockEnd: (tops.get(e.from) ?? 0) + 28 } as CSSProperties}
                  >
                    <span className="fs-exit">
                      {getField(e.field).code}
                      <span className="num"> ×{e.count}</span>
                    </span>
                  </li>
                );
              })}
            </ul>
            <ol className="fs-ruler" aria-hidden="true">
              {core.columns.map((c) => (
                <li key={c.year} className={c.blocks.length === 0 ? 'is-quiet' : ''}>
                  <span className="num">{c.year}</span>
                </li>
              ))}
            </ol>
          </div>
        </div>
      </div>

      <p className="fs-note">
        {t('fld-peak', { defaultValue: 'Papers in the busiest year: {{papers}} ({{year}})', papers: n(peakCount), year: core.columns.find((c) => c.blocks.length === peakCount)?.year ?? '—' })}
        {core.quiet.length > 0 ? <> · {t('fs-quiet', { defaultValue: 'Quiet years, with no paper: {{years}}', years: core.quiet.join(', ') })}</> : null}
      </p>

      <div className="fs-body">
        <Block id="fld-top" label={t('fld-top-label', { defaultValue: 'Most resonant' })} title={t('fld-top-title', { defaultValue: 'The papers that travelled furthest' })}>
          <ul className="rows fs-rows">
            {top.map((p) => (
              <PaperRow key={p.id} paper={p} abstract field={false} />
            ))}
          </ul>
        </Block>

        <Block id="fld-people" label={t('fld-people-label', { defaultValue: 'People' })} title={t('fld-people-title', { defaultValue: 'Ranked by r-index' })}>
          {people.length > 0 ? (
            <ul className="rows fs-rows">
              {people.map((m) => (
                <li key={m.author.id}>
                  <Link className="row fs-person" to="/rmh-research/authors/$authorId" params={{ authorId: m.author.id }}>
                    <span className="fs-person-who">
                      <span className="fs-person-name">{m.author.name}</span>
                      <span className="meta">
                        {m.author.role} · {m.author.lab}
                      </span>
                    </span>
                    <span className="fs-person-n">
                      <span className="fs-k">h</span>
                      <span className="num">{n(m.h)}</span>
                    </span>
                    <span className="fs-person-n">
                      <span className="fs-k">r</span>
                      <b className="num">{n(m.r)}</b>
                    </span>
                  </Link>
                </li>
              ))}
            </ul>
          ) : (
            <p className="fs-empty">{t('fld-people-empty', { defaultValue: 'No one has this field as a home field yet.' })}</p>
          )}
        </Block>

        <Block id="fld-exchange" label={t('fld-exchange-label', { defaultValue: 'Exchange' })} title={t('fld-exchange-title', { defaultValue: 'Fields it trades citations with' })}>
          {exchange.length > 0 ? (
            <ul className="rows fs-rows">
              {exchange.map((e) => (
                <li key={e.field}>
                  <Link className="row fs-ex" to="/rmh-research/fields/$fieldId" params={{ fieldId: e.field }}>
                    <span className="fs-ex-name">
                      <span className="fs-ex-code">{getField(e.field).code}</span>
                      <span className="fs-person-name">{labels.name(e.field)}</span>
                    </span>
                    <span className="fs-ex-bar" aria-hidden="true">
                      <span style={{ width: `${((e.cites + e.citedBy) / maxTraffic) * 100}%` }} />
                    </span>
                    <span className="meta fs-ex-n">
                      <span>{t('fld-ex-cites', { defaultValue: 'Cites {{value}}', value: n(e.cites) })}</span>
                      <span>{t('fld-ex-cited', { defaultValue: 'Cited by {{value}}', value: n(e.citedBy) })}</span>
                    </span>
                  </Link>
                </li>
              ))}
            </ul>
          ) : (
            <p className="fs-empty">{t('fld-exchange-empty', { defaultValue: 'No citations cross this field yet.' })}</p>
          )}
        </Block>

        <Block id="fld-all" label={t('fld-papers-label', { defaultValue: 'Every paper' })} title={t('fld-papers-title', { defaultValue: 'Newest first' })}>
          <ul className="rows fs-rows">
            {papers.map((p) => (
              <PaperRow key={p.id} paper={p} field={false} />
            ))}
          </ul>
          <p className="fs-more">
            <Link className="fs-link" to="/rmh-research/archive" search={{ field: id }}>
              {t('fld-open-archive', { defaultValue: 'Search {{field}} in the archive', field: name })}
              <Arrow />
            </Link>
          </p>
        </Block>
      </div>
    </div>
  );
}

function Block({ label, title, children, id }: { label: string; title: string; children: React.ReactNode; id: string }) {
  return (
    <section className="fs-sec" aria-labelledby={id}>
      <div className="fs-sec-head">
        <p className="fs-label">{label}</p>
        <h2 className="fs-h2" id={id}>
          {title}
        </h2>
      </div>
      <div className="fs-sec-body">{children}</div>
    </section>
  );
}
