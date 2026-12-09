/**
 * /rmh-research/paper/$paperId — one archive entry, set as a journal article.
 *
 * A running head (venue, year, folio), the title, the byline and the abstract as
 * a standfirst, with the keywords as margin notes that each open an archive
 * search. Then the page's figure: the citation river, one ribbon per citing
 * paper, sifted through the r-index's three gates down to the resonance bar
 * (`lib/rmh-research/river.ts`). The real table of citing papers sits under it
 * and is what a keyboard or a screen reader uses; hovering or focusing a row
 * lights its ribbon. All of it is server-rendered: no script is needed to read
 * it, and the only client work is the highlight and the copy buttons.
 */
import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { getRouteApi, Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ANALYSIS, authorsOf, citedBy, getPaper, referencesOf, resonanceOf } from '@/lib/rmh-research/catalog';
import { folioOf } from '@/lib/rmh-research/callnumber';
import { bibtex, formatReference } from '@/lib/rmh-research/cite';
import { FIELD_DEEP } from '@/lib/rmh-research/palette';
import { classifyCitation, type CitationKind } from '@/lib/rmh-research/r-index';
import { buildRiver, type River } from '@/lib/rmh-research/river';
import { relatedPapers } from '@/lib/rmh-research/search';
import type { Paper } from '@/lib/rmh-research/types';
import { Arrow, AuthorNames, cssVars, PaperLink, useFieldLabels, useNumber } from './shared';

const route = getRouteApi('/rmh-research/paper/$paperId');
const SITE = 'https://rmhstudios.com';

/**
 * Copy to the clipboard and say so in an inline live region beside the
 * buttons (the academy draws its own status line; no site toaster).
 */
function useCopy() {
  const { t } = useTranslation('c-rmh-research');
  const [status, setStatus] = useState<{ text: string; ok: boolean } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
  }, []);
  const say = (text: string, ok: boolean) => {
    setStatus({ text, ok });
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => setStatus(null), 4000);
  };
  const copy = (text: string, done: string) => {
    const failed = t('pap-copy-failed', { defaultValue: 'Could not copy. Select the text and copy it instead.' });
    if (typeof navigator === 'undefined' || !navigator.clipboard) {
      say(failed, false);
      return;
    }
    navigator.clipboard.writeText(text).then(
      () => say(done, true),
      () => say(failed, false),
    );
  };
  return { copy, status };
}

interface Verdict {
  paper: Paper;
  kind: CitationKind;
}

/** One ribbon's class: the accent for the paper's own field, ink for another, hatching for a cut one. */
function ribbonClass(kind: CitationKind, sameField: boolean): string {
  if (kind === 'self' || kind === 'dead') return 'pp-rb is-cut';
  if (kind === 'carried') return 'pp-rb is-carried';
  return sameField ? 'pp-rb is-same' : 'pp-rb is-other';
}

/** The river: server-rendered SVG, memoised so a highlight never redraws the paths. */
const RiverSvg = memo(function RiverSvg({
  river,
  verdicts,
  field,
  labels,
  resonance,
}: {
  river: River;
  verdicts: ReadonlyMap<string, Verdict>;
  field: string;
  labels: { independent: string; live: string; carried: string; resonance: string };
  resonance: string;
}) {
  const words = [labels.independent, labels.live, labels.carried];
  return (
    <svg className="pp-river-svg" viewBox={`0 0 ${river.width} ${river.height}`} role="presentation" aria-hidden="true">
      <defs>
        <pattern id="pp-hatch" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <line x1="0" y1="0" x2="0" y2="5" className="pp-hatch-line" />
        </pattern>
      </defs>
      <g className="pp-river-flow">
        {river.ribbons.map((r) => {
          const v = verdicts.get(r.id);
          return (
            <g key={r.id} data-id={r.id} className={ribbonClass(r.kind, v?.paper.field === field)}>
              <path d={r.d} className="pp-rb-fill" />
              {r.cut ? <path d={r.d} fill="url(#pp-hatch)" /> : null}
            </g>
          );
        })}
      </g>
      {river.gates.map((g, i) => (
        <g key={g.key} className="pp-gate">
          <line x1={g.x} x2={g.x} y1="34" y2={river.height - 14} />
          <circle cx={g.x} cy="22" r="11" />
          <text x={g.x} y="26.5" textAnchor="middle" className="pp-gate-n">
            {i + 1}
          </text>
          <text x={g.x + 17} y="26" className="pp-gate-w">
            {words[i]}
          </text>
        </g>
      ))}
      <rect x={river.bar.x} y={river.bar.y} width={river.bar.w} height={Math.max(river.bar.h, 2)} className="pp-bar" />
      <text x={river.bar.x + 16} y={river.bar.y + 22} className="pp-bar-n">
        {resonance}
      </text>
      <text x={river.bar.x + 16} y={river.bar.y + 40} className="pp-bar-l">
        {labels.resonance}
      </text>
    </svg>
  );
});

function River({ paper, verdicts }: { paper: Paper; verdicts: Verdict[] }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labelsF = useFieldLabels();
  const [active, setActive] = useState<string | null>(null);
  const fig = useRef<HTMLDivElement>(null);
  const river = useMemo(() => buildRiver(verdicts.map((v) => ({ id: v.paper.id, kind: v.kind }))), [verdicts]);
  const byId = useMemo(() => new Map(verdicts.map((v) => [v.paper.id, v])), [verdicts]);
  const counts = useMemo(() => {
    const c = { self: 0, dead: 0, live: 0, carried: 0 };
    for (const v of verdicts) c[v.kind]++;
    return c;
  }, [verdicts]);

  // The highlight is a class on the drawn ribbon: the paths are never re-rendered.
  useEffect(() => {
    const el = fig.current;
    if (!el) return;
    for (const g of el.querySelectorAll('[data-id]')) g.classList.toggle('is-on', g.getAttribute('data-id') === active);
  }, [active]);

  const verdictText = (k: CitationKind) =>
    k === 'carried'
      ? t('pp-v-carried', { defaultValue: 'Counts twice: live work from another field' })
      : k === 'live'
        ? t('pp-v-live', { defaultValue: 'Counts once' })
        : k === 'dead'
          ? t('pp-v-dead', { defaultValue: 'Removed: the citing paper was never built on' })
          : t('pp-v-self', { defaultValue: 'Removed: shares an author with this paper' });
  const mult = (k: CitationKind) => (k === 'carried' ? '×2' : k === 'live' ? '×1' : '×0');

  const current = active ? byId.get(active) : undefined;
  const note = current
    ? t('pp-river-note-on', {
        defaultValue: '{{title}} ({{year}}). {{verdict}}.',
        title: current.paper.title,
        year: current.paper.year,
        verdict: verdictText(current.kind),
      })
    : t('pp-river-note', { defaultValue: 'Each ribbon is one paper that cites this one. Point at a ribbon or a row to see why it counts.' });

  const pick = (e: React.SyntheticEvent) => {
    const g = (e.target as Element).closest?.('[data-id]');
    setActive(g ? g.getAttribute('data-id') : null);
  };

  return (
    <section className="pp-river" id="river" aria-labelledby="pp-river-h">
      <div className="pp-wide">
        <header className="pp-river-head">
          <p className="pp-label">{t('resonance-label', { defaultValue: 'Resonance' })}</p>
          <h2 id="pp-river-h" className="pp-h2">
            {t('pap-res-title', { defaultValue: 'How far this paper travelled' })}
          </h2>
        </header>
        <div ref={fig} className="pp-river-fig" data-active={active ? '' : undefined} onPointerOver={pick} onPointerLeave={() => setActive(null)}>
          <RiverSvg
            river={river}
            verdicts={byId}
            field={paper.field}
            resonance={n(river.score)}
            labels={{
              independent: t('pap-res-independent', { defaultValue: 'Independent' }),
              live: t('pap-res-live', { defaultValue: 'Live' }),
              carried: t('pap-res-carried', { defaultValue: 'Carried' }),
              resonance: t('resonance-label', { defaultValue: 'Resonance' }),
            }}
          />
        </div>
        <p className="pp-river-live" role="status" aria-live="polite">
          {note}
        </p>
        <ol className="pp-gates">
          <li>
            <b>1 · {t('pap-res-independent', { defaultValue: 'Independent' })}</b>
            <span>{t('pap-res-independent-why', { defaultValue: 'Citing papers that share no author with this one. Self-citation says nothing.' })}</span>
            <i className="num">−{n(counts.self)}</i>
          </li>
          <li>
            <b>2 · {t('pap-res-live', { defaultValue: 'Live' })}</b>
            <span>{t('pap-res-live-why', { defaultValue: 'Independent citations from work that was itself built on, or is too recent to have been.' })}</span>
            <i className="num">−{n(counts.dead)}</i>
          </li>
          <li>
            <b>3 · {t('pap-res-carried', { defaultValue: 'Carried' })}</b>
            <span>{t('pap-res-carried-why', { defaultValue: 'Live citations from another field. Each one counts twice.' })}</span>
            <i className="num">+{n(counts.carried)}</i>
          </li>
        </ol>
        <p className="pp-river-sum">
          {t('pap-res-score-why', { defaultValue: '{{live}} live, plus {{carried}} carried counted once more.', live: n(counts.live + counts.carried), carried: n(counts.carried) })}{' '}
          <Link className="pp-link pp-link--solo" to="/rmh-research/r-index">
            {t('pap-res-link', { defaultValue: 'How the r-index counts' })}
            <Arrow />
          </Link>
        </p>

        <h2 className="pp-h2 pp-h2--sub" id="cited-by">
          {t('pap-cited-by-title', { defaultValue: 'Cited by' })}
        </h2>
        <table className="pp-table">
          <caption className="vh">{t('pp-table-caption', { defaultValue: 'Papers that cite this one, and what each citation is worth' })}</caption>
          <thead>
            <tr>
              <th scope="col">{t('pp-col-paper', { defaultValue: 'Citing paper' })}</th>
              <th scope="col">{t('pp-col-field', { defaultValue: 'Field' })}</th>
              <th scope="col">{t('pp-col-year', { defaultValue: 'Year' })}</th>
              <th scope="col">{t('pp-col-verdict', { defaultValue: 'What it is worth' })}</th>
            </tr>
          </thead>
          <tbody>
            {verdicts.map((v) => (
              <tr
                key={v.paper.id}
                data-id={v.paper.id}
                className={`pp-row is-${v.kind}`}
                onFocus={() => setActive(v.paper.id)}
                onBlur={() => setActive(null)}
                onPointerEnter={() => setActive(v.paper.id)}
              >
                <td className="pp-cell-paper">
                  <PaperLink paper={v.paper} className="pp-link">
                    {v.paper.title}
                  </PaperLink>
                  <span className="pp-cell-by">
                    <AuthorNames paper={v.paper} link={false} />
                  </span>
                </td>
                <td>{labelsF.name(v.paper.field)}</td>
                <td className="num">{v.paper.year}</td>
                <td>
                  <div className="pp-cell-v">
                    <span className="pp-mult num" aria-hidden="true">
                      {mult(v.kind)}
                    </span>
                    <span>{verdictText(v.kind)}</span>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function RefList({ id, title, count, papers, empty, wide = false }: { id: string; title: string; count: string; papers: readonly Paper[]; empty: string; wide?: boolean }) {
  const labels = useFieldLabels();
  return (
    <section className="pp-sec" id={id} aria-labelledby={`${id}-h`}>
      <div className="pp-col">
        <header className="pp-list-head">
          <h2 className="pp-h2 pp-h2--sub" id={`${id}-h`}>
            {title}
          </h2>
          <span className="pp-count">{count}</span>
        </header>
        {papers.length ? (
          <ol className={`pp-refs${wide && papers.length > 12 ? ' is-two' : ''}`}>
            {papers.map((p) => (
              <li key={p.id}>
                <PaperLink paper={p} className="pp-link">
                  {p.title}
                </PaperLink>
                <span className="pp-ref-by">
                  <AuthorNames paper={p} link={false} />, {p.year}. {labels.name(p.field)}.
                </span>
              </li>
            ))}
          </ol>
        ) : (
          <p className="pp-empty">{empty}</p>
        )}
      </div>
    </section>
  );
}

export default function PaperPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const { copy, status } = useCopy();
  const { paperId } = route.useParams();
  const paper = getPaper(paperId);

  const data = useMemo(() => {
    if (!paper) return null;
    const authors = authorsOf(paper);
    const url = `${SITE}/rmh-research/paper/${paper.id}`;
    const order: CitationKind[] = ['carried', 'live', 'dead', 'self'];
    const verdicts: Verdict[] = citedBy(paper.id)
      .map((q) => ({ paper: q, kind: classifyCitation(q, paper, ANALYSIS) }))
      .sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind));
    return {
      authors,
      reference: formatReference(paper, authors),
      bib: bibtex(paper, authors, url),
      verdicts,
      refs: referencesOf(paper),
      related: relatedPapers(paper, 5),
      res: resonanceOf(paper.id),
    };
  }, [paper]);

  // The loader throws notFound() first; this only satisfies the type.
  if (!paper || !data) return null;
  const { authors, reference, bib, verdicts, refs, related, res } = data;
  const papersCount = (count: number) =>
    t('pap-papers-count', { count, formatted: n(count), defaultValue_one: '{{formatted}} paper', defaultValue: '{{formatted}} papers' });

  return (
    <article className="pp" style={cssVars({ '--pp-accent': FIELD_DEEP[paper.field] })}>
      <header className="pp-head">
        <div className="pp-wide">
          <nav className="pp-crumb" aria-label={t('pp-crumb-label', { defaultValue: 'Where this paper sits' })}>
            <Link to="/rmh-research/archive">{t('nav-archive', { defaultValue: 'Archive' })}</Link>
            <span aria-hidden="true">/</span>
            <Link to="/rmh-research/archive" search={{ field: paper.field }}>
              {labels.name(paper.field)}
            </Link>
          </nav>
          <p className="pp-run">
            <span>
              {paper.venue}, <span className="num">{paper.year}</span>
            </span>
            <span className="num">{t('pp-folio', { defaultValue: 'pp. {{n}}', n: folioOf(paper) })}</span>
          </p>
        </div>
        <div className="pp-grid">
          <div className="pp-main">
            <p className="pp-kind">
              <span className="pp-chip">
                {paper.kind === 'report' ? t('kind-report', { defaultValue: 'Report' }) : t('kind-paper', { defaultValue: 'Paper' })}
              </span>
              <span>{labels.name(paper.field)}</span>
            </p>
            <h1 className="pp-title settle-title">{paper.title}</h1>
            <span className="folio-rule pp-rule" aria-hidden="true" />
            <p className="pp-by">
              <AuthorNames paper={paper} authors={authors} />
            </p>
            <p className="pp-stand">{paper.abstract}</p>
            <p className="pp-figs">
              <a href="#cited-by">{t('cited-by-count', { defaultValue: 'Cited by {{count}}', count: res.raw, formatted: n(res.raw) })}</a>
              <a href="#river">
                {t('resonance-label', { defaultValue: 'Resonance' })} <b className="num">{n(res.score)}</b>
              </a>
              <a href="#references">
                {t('pap-refs-count', {
                  count: refs.length,
                  formatted: n(refs.length),
                  defaultValue_one: '{{formatted}} reference',
                  defaultValue: '{{formatted}} references',
                })}
              </a>
            </p>
            {paper.kind === 'report' && paper.href ? (
              <p>
                <a className="pp-btn" href={paper.href}>
                  {t('pap-read-report', { defaultValue: 'Read the full report' })}
                  <Arrow />
                </a>
              </p>
            ) : null}
          </div>
          <aside className="pp-margin" aria-labelledby="pp-kw-h">
            <h2 className="pp-label" id="pp-kw-h">
              {t('pap-keywords', { defaultValue: 'Keywords' })}
            </h2>
            <ul className="pp-notes">
              {paper.keywords.map((k) => (
                <li key={k}>
                  <Link to="/rmh-research/archive" search={{ q: k }}>
                    {k}
                  </Link>
                </li>
              ))}
            </ul>
          </aside>
        </div>
      </header>

      {res.raw > 0 ? (
        <River key={paper.id} paper={paper} verdicts={verdicts} />
      ) : (
        <section className="pp-river" id="river" aria-labelledby="pp-river-h">
          <div className="pp-wide">
            <p className="pp-label">{t('resonance-label', { defaultValue: 'Resonance' })}</p>
            <h2 id="pp-river-h" className="pp-h2">
              {t('pp-river-empty', { defaultValue: 'Nobody has cited this yet' })}
            </h2>
            <p className="pp-empty" id="cited-by">
              {t('pap-res-none', { defaultValue: 'Nothing in the archive cites this paper yet, so it has no resonance to break down.' })}{' '}
              <Link className="pp-link pp-link--solo" to="/rmh-research/r-index">
                {t('pap-res-link', { defaultValue: 'How the r-index counts' })}
              </Link>
            </p>
          </div>
        </section>
      )}

      <RefList
        id="references"
        wide
        title={t('pap-references-title', { defaultValue: 'References' })}
        count={papersCount(refs.length)}
        papers={refs}
        empty={t('pap-references-empty', { defaultValue: 'This paper cites nothing in the archive.' })}
      />
      {related.length ? (
        <RefList
          id="related"
          title={t('pap-related-title', { defaultValue: 'Related' })}
          count={t('pap-related-note', { defaultValue: 'Same field, most shared keywords' })}
          papers={related}
          empty=""
        />
      ) : null}

      <section className="pp-sec pp-cite" aria-labelledby="pap-cite-h">
        <div className="pp-col">
          <h2 className="pp-h2 pp-h2--sub" id="pap-cite-h">
            {t('pap-cite', { defaultValue: 'Cite' })}
          </h2>
          <div className="pp-cite-row">
            <h3 className="pp-label">{t('pap-cite-reference', { defaultValue: 'Reference' })}</h3>
            <button type="button" className="pp-copy" onClick={() => copy(reference, t('pap-copied-reference', { defaultValue: 'Reference copied' }))}>
              {t('pap-copy-reference', { defaultValue: 'Copy reference' })}
            </button>
          </div>
          <p className="pp-citation">{reference}</p>
          <div className="pp-cite-row">
            <h3 className="pp-label">BibTeX</h3>
            <button type="button" className="pp-copy" onClick={() => copy(bib, t('pap-copied-bibtex', { defaultValue: 'BibTeX copied' }))}>
              {t('pap-copy-bibtex', { defaultValue: 'Copy BibTeX' })}
            </button>
          </div>
          <pre className="pp-bib" tabIndex={0} aria-label={t('pap-bibtex-label', { defaultValue: 'BibTeX entry' })}>
            <code>{bib}</code>
          </pre>
          <p className={`pp-status${status && !status.ok ? ' is-error' : ''}`} role="status" aria-live="polite">
            {status?.text ?? ''}
          </p>
        </div>
      </section>
    </article>
  );
}
