/**
 * RMH Research — one author, set as a researcher's card. Sheet: ./pages/author.css (`at-`).
 *
 * The nameplate at the inline start is the card: the author's colour (one of
 * twelve, from a hash of the id), the given name over the family name outlined,
 * role, lab, and a footer line of the numbers in the manner of a 1950s baseball
 * card. It stays put while the dossier scrolls at the inline end. The figure of
 * the dossier is the r-core, drawn in tiles: a column for each paper, a tile for
 * each unit of resonance (a citation carried in from another field is a double
 * tile), a square r by r from the baseline marking the core, and beside it the
 * same for raw citations and h. The papers of the core are also listed, which is
 * the figure in words.
 */
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { Link, getRouteApi } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { authorMetrics, coauthorsOf, getAuthor, papersByAuthor, papersInField, rCore, resonanceOf } from '@/lib/rmh-research/catalog';
import { getField } from '@/lib/rmh-research/fields';
import { CARD_COLOURS, CARD_INK, cardStep } from '@/lib/rmh-research/palette';
import { citationWaffle, papersToRaise, resonanceWaffle, type Waffle } from '@/lib/rmh-research/waffle';
import type { FieldId, Paper } from '@/lib/rmh-research/types';
import { Arrow, Crumbs, cssVars, FieldChip, PaperRow, useFieldLabels, useNumber } from './shared';

const route = getRouteApi('/rmh-research/authors/$authorId');

export default function AuthorPage() {
  const { authorId } = route.useParams();
  const author = getAuthor(authorId);
  const m = authorMetrics(authorId);
  if (!author || !m) return null;
  return <AuthorBody key={authorId} authorId={authorId} />;
}

/** Given name(s) and family name: the family name is the last word. */
function splitName(name: string): { given: string; family: string } {
  const parts = name.trim().split(/\s+/);
  if (parts.length < 2) return { given: '', family: name };
  return { given: parts.slice(0, -1).join(' '), family: parts[parts.length - 1] as string };
}

/** The r-core in miniature on the card: an r by r square of cells, the cut itself. */
function CoreStamp({ r, label }: { r: number; label: string }) {
  const side = Math.max(r, 1);
  const cell = 52 / side;
  return (
    <svg className="at-stamp" viewBox="0 0 56 56" role="img" aria-label={label}>
      <rect x="2" y="2" width="52" height="52" className="at-stamp-box" />
      {Array.from({ length: r * r }, (_, i) => (
        <rect key={i} x={2 + (i % r) * cell + 0.8} y={2 + Math.floor(i / r) * cell + 0.8} width={cell - 1.6} height={cell - 1.6} className="at-stamp-cell" />
      ))}
    </svg>
  );
}

/** One waffle: a column per paper, a link to the paper, the cut drawn over it. */
function WaffleFigure({
  wf,
  papers,
  symbol,
  title,
  note,
  unit,
  open,
}: {
  wf: Waffle;
  papers: readonly Paper[];
  symbol: string;
  title: string;
  note: string;
  unit: string;
  open: (id: string | null) => void;
}) {
  const { t } = useTranslation('c-rmh-research');
  const u = Math.min(26, Math.floor(480 / Math.max(wf.cols, 7)));
  const padL = 34;
  const padB = 26;
  const width = padL + Math.max(wf.cols, 7) * u + 8;
  const height = Math.max(wf.rows, wf.cut, 3) * u + padB + 4;
  const base = height - padB;
  const cut = wf.cut;
  return (
    <figure className="at-fig">
      <figcaption className="at-figcap">
        <span className="at-figcap-t">{title}</span>
        <span className="at-figcap-s num">
          {symbol} = {cut}
        </span>
      </figcaption>
      <svg className="at-svg" viewBox={`0 0 ${width} ${height}`} style={{ maxWidth: `${width * 1.5}px` }} role="group" aria-label={note}>
        <line x1={padL} x2={padL} y1="6" y2={base} className="at-axis" />
        <line x1={padL} x2={width - 4} y1={base} y2={base} className="at-axis" />
        {Array.from({ length: Math.max(wf.rows, cut) + 1 }, (_, v) =>
          v > 0 && v % (wf.rows > 8 ? 4 : 2) === 0 ? (
            <text key={v} x={padL - 8} y={base - v * u + 4} textAnchor="end" className="at-tick num">
              {v}
            </text>
          ) : null,
        )}
        {papers.slice(0, wf.cols).map((p, col) => (
          <Link
            key={p.id}
            to="/rmh-research/paper/$paperId"
            params={{ paperId: p.id }}
            preload={false}
            className={`at-col${col < cut ? ' is-core' : ''}`}
            style={cssVars({ '--c': col })}
            aria-label={`${p.title}, ${t('resonance-label', { defaultValue: 'Resonance' })} ${resonanceOf(p.id).score}, ${t('aut-col-cites', { defaultValue: '{{count}} citations', count: resonanceOf(p.id).raw })}`}
            onFocus={() => open(p.id)}
            onBlur={() => open(null)}
            onPointerEnter={() => open(p.id)}
            onPointerLeave={() => open(null)}
          >
            <rect className="at-colhit" x={padL + col * u} y="0" width={u} height={height - padB + 4} />
            {wf.tiles
              .filter((tl) => tl.col === col)
              .map((tl) => (
                <g key={`${tl.y}-${tl.h}`} className={`at-tile${tl.inside ? ' is-in' : ''}${tl.carried ? ' is-carried' : ''}`}>
                  <rect x={padL + col * u + 1.5} y={base - (tl.y + tl.h) * u + 1.5} width={u - 3} height={tl.h * u - 3} />
                  {tl.carried ? <path d={`M${padL + col * u + 1.5} ${base - tl.y * u - 1.5}L${padL + col * u + u - 1.5} ${base - (tl.y + 2) * u + 1.5}`} className="at-diag" /> : null}
                </g>
              ))}
          </Link>
        ))}
        {cut > 0 ? (
          <g className="at-cut" aria-hidden="true">
            <rect x={padL} y={base - cut * u} width={cut * u} height={cut * u} />
            <text x={padL + cut * u + 8} y={base - cut * u + 12} className="at-cut-t num">
              {symbol}
            </text>
          </g>
        ) : null}
      </svg>
      <p className="at-unit">{unit}</p>
    </figure>
  );
}


/** Median of a list of numbers (0 for none). */
function median(xs: readonly number[]): number {
  if (xs.length === 0) return 0;
  const a = [...xs].sort((x, y) => x - y);
  const mid = a.length >> 1;
  return a.length % 2 ? (a[mid] as number) : ((a[mid - 1] as number) + (a[mid] as number)) / 2;
}

/**
 * The low state: with fewer than two papers there is no ranking to draw, so the figure is
 * one sentence and the one paper laid as two bars against the median paper of its field.
 */
function LowFigure({ author, paper }: { author: { name: string; field: FieldId }; paper: Paper | undefined }) {
  const { t } = useTranslation('c-rmh-research');
  const labels = useFieldLabels();
  const peers = papersInField(author.field).filter((p) => p.id !== paper?.id);
  const medRes = median(peers.map((p) => resonanceOf(p.id).score));
  const medRaw = median(peers.map((p) => resonanceOf(p.id).raw));
  const mine = paper ? resonanceOf(paper.id) : null;
  const top = Math.max(mine?.score ?? 0, mine?.raw ?? 0, medRes, medRaw, 1);
  const rows: { key: string; label: string; v: number; med: number }[] = [
    { key: 'res', label: t('aut-fig-r', { defaultValue: 'Resonance' }), v: mine?.score ?? 0, med: medRes },
    { key: 'raw', label: t('aut-fig-h', { defaultValue: 'Raw citations' }), v: mine?.raw ?? 0, med: medRaw },
  ];
  const fmt = (v: number) => (Number.isInteger(v) ? String(v) : v.toFixed(1));
  return (
    <figure className="at-fig at-low">
      <figcaption className="at-figcap">
        <span className="at-figcap-t">{t('aut-low-title', { defaultValue: 'The one paper, against its field' })}</span>
      </figcaption>
      <p className="at-low-sentence">
        {paper
          ? t('aut-low-one', {
              defaultValue:
                '{{name}} has one paper in the archive: {{title}}. It has been cited {{raw}} times, for a resonance of {{score}}. The median paper in {{field}} has {{medRaw}} citations and a resonance of {{medRes}}. The index starts at the first citation that counts.',
              name: author.name,
              title: paper.title,
              raw: mine?.raw ?? 0,
              score: mine?.score ?? 0,
              field: labels.name(author.field),
              medRaw: fmt(medRaw),
              medRes: fmt(medRes),
            })
          : t('aut-low-none', { defaultValue: '{{name}} has no paper in the archive yet, so there is nothing to index.', name: author.name })}
      </p>
      {paper ? (
        <div className="at-low-bars" role="img" aria-label={t('aut-low-label', { defaultValue: 'Two bars: the paper’s resonance and citations, each against the field median.' })}>
          {rows.map((row) => (
            <div key={row.key} className="at-low-row" aria-hidden="true">
              <span className="at-unit">{row.label}</span>
              <span className="at-low-track" style={{ ['--v' as string]: `${(row.v / top) * 100}%`, ['--m' as string]: `${(row.med / top) * 100}%` }}>
                <span className="at-low-bar" />
                <span className="at-low-med" />
              </span>
              <span className="at-tick num">{fmt(row.v)}</span>
            </div>
          ))}
        </div>
      ) : null}
      {paper ? (
        <p className="at-unit">
          <span className="at-low-key" aria-hidden="true" /> {t('aut-low-key', { defaultValue: 'The vertical stroke is the median paper of the field.' })}
        </p>
      ) : null}
    </figure>
  );
}

function AuthorBody({ authorId }: { authorId: string }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const author = getAuthor(authorId)!;
  const m = authorMetrics(authorId)!;
  const papers = papersByAuthor(authorId);
  const co = coauthorsOf(authorId);
  const core = rCore(authorId);
  const coreIds = new Set(core.map((p) => p.id));
  const byScore = [...papers].sort((a, b) => resonanceOf(b.id).score - resonanceOf(a.id).score || b.year - a.year);
  const byRaw = [...papers].sort((a, b) => resonanceOf(b.id).raw - resonanceOf(a.id).raw || b.year - a.year);
  const resWaffle = resonanceWaffle(byScore.map((p) => ({ live: resonanceOf(p.id).live, carried: resonanceOf(p.id).carried })), m.r);
  const rawWaffle = citationWaffle(byRaw.map((p) => resonanceOf(p.id).raw), m.h);
  const { given, family } = splitName(author.name);
  const len = Math.max(given.split(' ').reduce((a, w) => Math.max(a, w.length), 0), family.length, 5);
  const step = cardStep(author.id);
  const initials = author.name
    .split(/\s+/)
    .map((w) => w[0])
    .join('')
    .slice(0, 2)
    .toUpperCase();
  const raise = papersToRaise(papers.map((p) => resonanceOf(p.id).score), m.r);

  // The caption under each figure names the column in focus; it is a live region.
  const [focus, setFocus] = useState<string | null>(null);
  const focused = focus ? papers.find((p) => p.id === focus) : undefined;

  // Tiles settle once, when the figure first scrolls into view.
  const figs = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = figs.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          el.setAttribute('data-in', '');
          io.disconnect();
        }
      },
      { threshold: 0.2 },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);

  // The card leans toward the pointer by up to three degrees, with a fine pointer and motion allowed.
  const card = useRef<HTMLElement>(null);
  const lean = (e: ReactPointerEvent<HTMLElement>) => {
    const el = card.current;
    if (!el || e.pointerType !== 'mouse' || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const b = el.getBoundingClientRect();
    el.style.setProperty('--rx', `${(-((e.clientY - b.top) / b.height - 0.5) * 6).toFixed(2)}deg`);
    el.style.setProperty('--ry', `${(((e.clientX - b.left) / b.width - 0.5) * 6).toFixed(2)}deg`);
  };
  const rest = () => {
    card.current?.style.setProperty('--rx', '0deg');
    card.current?.style.setProperty('--ry', '0deg');
  };

  const verdict =
    m.r === m.h
      ? { key: 'level', glyph: '=', text: t('aut-mark-level', { defaultValue: 'r equals h' }) }
      : m.r > m.h
        ? { key: 'up', glyph: '▲', text: t('aut-mark-up', { defaultValue: 'Gains under r' }) }
        : { key: 'down', glyph: '▼', text: t('aut-mark-down', { defaultValue: 'Loses under r' }) };

  const why =
    m.r === m.h
      ? t('aut-why-same', { defaultValue: 'Here r and h match: the papers cited most are the papers that resonate most, so discounting self-citation, dead ends and reach changes nothing.' })
      : m.r < m.h
        ? t('aut-why-lower', { defaultValue: 'Here r is below h: part of the citations behind h come from co-authors or from papers nobody built on, and the r-index does not count them.' })
        : t('aut-why-higher', { defaultValue: 'Here r is above h: citations from other fields count double in resonance, and this work travelled outside its own field.' });

  const field = getField(author.field);

  return (
    <div className={`at${m.r < 3 ? ' is-narrow' : ''}`} style={cssVars({ '--card': CARD_COLOURS[step] as string, '--card-ink': CARD_INK, '--len': len })}>
      <span className="at-mono" aria-hidden="true">
        {initials}
      </span>
      <div className="at-grid">
        <div className="at-side">
        <header className="at-card" ref={card} onPointerMove={lean} onPointerLeave={rest}>
          <p className="at-card-top">
            <span className="at-no num">
              {t('aut-card-rank', { defaultValue: 'No. {{rank}} by r-index', rank: m.rank })}
            </span>
            <span className="at-code">{field.code}</span>
          </p>
          <h1 className="at-name" aria-label={author.name}>
            {given ? <span className="at-given">{given}</span> : null}
            <span className="at-family">{family}</span>
          </h1>
          <p className="at-role">{author.role}</p>
          <p className="at-lab">{author.lab}</p>
          <p className="at-since">
            {labels.name(author.field)} · {t('aut-since', { defaultValue: 'With RMH Research since {{year}}', year: author.since })}
          </p>
          <div className="at-marks">
            <CoreStamp r={m.r} label={t('aut-stamp', { defaultValue: 'A square of {{r}} by {{r}} tiles: the r-core', r: m.r })} />
            <ul className="at-flags">
              <li className={`at-flag is-${verdict.key}`}>
                <span aria-hidden="true">{verdict.glyph}</span> {verdict.text}
              </li>
              {m.r >= 5 ? (
                <li className="at-flag is-core">
                  <span aria-hidden="true">◆</span> {t('aut-in-core', { defaultValue: 'In the r-core' })}
                </li>
              ) : null}
            </ul>
          </div>
          <dl className="at-foot">
            <div className="at-foot-big">
              <dt>{t('aut-stat-r', { defaultValue: 'r-index' })}</dt>
              <dd className="num at-foot-r">{n(m.r)}</dd>
            </div>
            <div className="at-foot-big">
              <dt>{t('aut-stat-h', { defaultValue: 'h-index' })}</dt>
              <dd className="num">{n(m.h)}</dd>
            </div>
            <div>
              <dt>{t('aut-stat-papers', { defaultValue: 'Papers' })}</dt>
              <dd className="num">{n(m.papers)}</dd>
            </div>
            <div>
              <dt>{t('aut-stat-citations', { defaultValue: 'Citations' })}</dt>
              <dd className="num">{n(m.citations)}</dd>
            </div>
            <div>
              <dt>{t('aut-stat-resonance', { defaultValue: 'Resonance' })}</dt>
              <dd className="num">{n(m.resonance)}</dd>
            </div>
          </dl>
        </header>
        {papers.length > 0 ? (
          <div className="at-how">
          <ul className="at-key" aria-label={t('aut-key-label', { defaultValue: 'How to read the tiles' })}>
            <li>
              <svg viewBox="0 0 20 20" aria-hidden="true">
                <rect x="2" y="2" width="16" height="16" className="at-key-in" />
              </svg>
              {t('aut-key-in', { defaultValue: 'Inside the square: the core' })}
            </li>
            <li>
              <svg viewBox="0 0 20 20" aria-hidden="true">
                <rect x="2" y="2" width="16" height="16" className="at-key-out" />
              </svg>
              {t('aut-key-out', { defaultValue: 'Outside it: resonance the cut does not use' })}
            </li>
            <li>
              <svg viewBox="0 0 20 40" aria-hidden="true">
                <rect x="3" y="2" width="14" height="36" className="at-key-out" />
                <path d="M3 38L17 2" className="at-key-diag" />
              </svg>
              {t('aut-key-carried', { defaultValue: 'Double tile with a stroke: a citation carried in from another field, worth two' })}
            </li>
          </ul>
          <p className="at-why">{why}</p>
          {m.r < 3 ? (
            <p className="at-raise">
              {t('aut-raise', {
                count: raise.need,
                need: raise.need,
                next: raise.next,
                defaultValue_one: 'To reach r = {{next}}, {{need}} more paper would need a resonance of at least {{next}}.',
                defaultValue: 'To reach r = {{next}}, {{need}} more papers would need a resonance of at least {{next}}.',
              })}
            </p>
          ) : null}

          </div>
        ) : null}
        </div>

        <div className="at-doc">
          <Crumbs items={[{ label: t('nav-authors', { defaultValue: 'Authors' }), to: '/rmh-research/authors' }, { label: author.name }]} />

          {papers.length > 0 ? (
            <section className="at-sec" aria-labelledby="at-core-h">
              <p className="at-label">{t('aut-core-label', { defaultValue: 'The r-core' })}</p>
              <h2 className="at-h2" id="at-core-h">
                {t('aut-core-title', { defaultValue: 'Which papers carry the index' })}
              </h2>
              {papers.length >= 2 ? (
              <p className="at-lede">
                {t('aut-cap-1', { defaultValue: 'Every paper is a bar, longest first. On the left a bar is a paper’s resonance; on the right, its raw citations.' })}{' '}
                {t('aut-cap-2', { defaultValue: 'The index is the largest number r for which r papers each reach r. The square marks that cut.' })}
              </p>
              ) : null}
              {papers.length < 2 ? (
                <div className="at-figs">
                  <LowFigure author={author} paper={papers[0]} />
                </div>
              ) : (
              <div className="at-figs" ref={figs}>
                <WaffleFigure
                  wf={resWaffle}
                  papers={byScore}
                  symbol="r"
                  title={t('aut-fig-r', { defaultValue: 'Resonance' })}
                  note={t('aut-chart-label', { defaultValue: '{{title}}: {{papers}} papers ranked, with {{symbol}} equal to {{cut}}.', title: t('aut-fig-r', { defaultValue: 'Resonance' }), papers: papers.length, symbol: 'r', cut: m.r })}
                  unit={t('aut-axis-r', { defaultValue: 'Papers by resonance, highest' })}
                  open={setFocus}
                />
                <WaffleFigure
                  wf={rawWaffle}
                  papers={byRaw}
                  symbol="h"
                  title={t('aut-fig-h', { defaultValue: 'Raw citations' })}
                  note={t('aut-chart-label', { defaultValue: '{{title}}: {{papers}} papers ranked, with {{symbol}} equal to {{cut}}.', title: t('aut-fig-h', { defaultValue: 'Raw citations' }), papers: papers.length, symbol: 'h', cut: m.h })}
                  unit={t('aut-axis-h', { defaultValue: 'Papers by citations, highest' })}
                  open={setFocus}
                />
              </div>
              )}
              {papers.length >= 2 ? (
              <p className="at-live" role="status" aria-live="polite">
                {focused ? (
                  <>
                    <b>{focused.title}</b> · {t('resonance-label', { defaultValue: 'Resonance' })} <span className="num">{resonanceOf(focused.id).score}</span> · {t('aut-col-cites', { defaultValue: '{{count}} citations', count: resonanceOf(focused.id).raw })}
                  </>
                ) : m.r > 0 ? (
                  t('aut-sq-caption', {
                    count: m.r,
                    defaultValue_one: 'r = {{r}}: one paper with a resonance of at least {{r}}.',
                    defaultValue: 'r = {{r}}: {{count}} papers with a resonance of at least {{r}}.',
                    r: m.r,
                  })
                ) : (
                  t('aut-sq-none', { defaultValue: 'r = 0: no paper has a resonance of 1 yet.' })
                )}
              </p>
              ) : null}
              {core.length > 0 ? (
                <ol className="at-corelist" aria-label={t('aut-corelist', { defaultValue: 'The papers of the r-core' })}>
                  {core.map((p) => (
                    <li key={p.id}>
                      <Link to="/rmh-research/paper/$paperId" params={{ paperId: p.id }}>
                        {p.title}
                      </Link>
                      <span className="num at-corelist-n">{resonanceOf(p.id).score}</span>
                    </li>
                  ))}
                </ol>
              ) : null}
            </section>
          ) : (
            <section className="at-sec">
              <p className="at-lede">{t('aut-no-papers', { defaultValue: 'No papers in the archive yet.' })}</p>
            </section>
          )}

          <section className="at-sec" aria-labelledby="aut-papers">
            <p className="at-label">{t('aut-papers-label', { defaultValue: 'Papers' })}</p>
            <h2 className="at-h2" id="aut-papers">
              {t('aut-papers-title', { defaultValue: 'Newest first' })}
            </h2>
            <ul className="rows at-rows">
              {papers.map((p) => (
                <PaperRow key={p.id} paper={p} />
              ))}
            </ul>
            <p className="at-more">
              <Link className="btn-text" to="/rmh-research/archive" search={{ author: author.id }}>
                {t('aut-open-archive', { defaultValue: 'Search {{name}} in the archive', name: author.name })}
                <Arrow />
              </Link>
            </p>
            {core.length > 0 ? (
              <p className="at-coremark">
                <span aria-hidden="true">◆</span> {t('aut-core-note', { defaultValue: '{{count}} of these are in the r-core: {{titles}}', count: coreIds.size, titles: core.map((p) => p.title).join('; ') })}
              </p>
            ) : null}
          </section>

          <section className="at-sec" aria-labelledby="aut-co">
            <p className="at-label">{t('aut-co-label', { defaultValue: 'Co-authors' })}</p>
            <h2 className="at-h2" id="aut-co">
              {t('aut-co-title', { defaultValue: 'Who they publish with' })}
            </h2>
            {co.length > 0 ? (
              <ul className="rows at-rows">
                {co.map(({ author: a, papers: shared }) => (
                  <li key={a.id}>
                    <Link className="row at-co" to="/rmh-research/authors/$authorId" params={{ authorId: a.id }}>
                      <span className="at-co-who">
                        <span className="at-co-name">{a.name}</span>
                        <span className="meta">
                          {a.role} · {a.lab}
                        </span>
                      </span>
                      <FieldChip field={a.field} plain />
                      <span className="meta">
                        {t('aut-co-shared', { defaultValue: 'Shared papers' })} <b className="num">{n(shared)}</b>
                      </span>
                    </Link>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="at-lede">{t('aut-co-none', { defaultValue: 'No co-authors in the archive.' })}</p>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
