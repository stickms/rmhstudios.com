/**
 * RMH Research — the r-index, explained by scrolling.
 *
 * The page head; the problem (what an h-index cannot tell apart); the sifting
 * scene (one paper's citing papers, removed rule by rule until its resonance is
 * left); the cut scene (one author's papers as bars, cut by citations and then
 * by resonance); the definition; h against r across the whole archive; and the
 * questions people ask.
 *
 * The example paper and the example author are chosen from the catalogue when
 * the module loads, never by id: the archive is curated and grows, and the page
 * must explain whatever it holds. Every number comes from `catalog.ts` and every
 * rule from `r-index.ts` (`classifyCitation`, `GRACE_YEARS`, `CARRIED_WEIGHT`).
 *
 * No script drives the motion: the scenes are CSS on scroll timelines
 * (`pages/r-index.css`), and in flow mode every figure renders in its end state.
 */
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ANALYSIS, AUTHOR_RANKING, citedBy, papersByAuthor, PAPERS, resonanceOf, type AuthorMetrics } from '@/lib/rmh-research/catalog';
import { getField } from '@/lib/rmh-research/fields';
import { CARRIED_WEIGHT, classifyCitation, GRACE_YEARS, indexCut, type CitationKind } from '@/lib/rmh-research/r-index';
import type { Paper } from '@/lib/rmh-research/types';
import { isLowEndCapability } from '@/lib/low-end';
import { Arrow, AuthorNames, Crumbs, cssVars, PaperLink, SecHead, useFieldLabels, useNumber } from './shared';

/* ── the examples, chosen from the catalogue ─────────────────────────────── */

/** The most citing papers the sifting figure draws as tiles. */
const MAX_TILES = 40;
/** The most papers the cut figure draws as bars (the cut only reads the top). */
const MAX_BARS = 24;

interface SiftExample {
  paper: Paper;
  cites: { paper: Paper; kind: CitationKind }[];
}

/**
 * The paper that shows the most of the rules (self, dead, live, carried), and
 * among those the one whose citations the sifting removes the most of
 * (raw − resonance), then the more cited; picked among papers with at least six
 * citations that fit the figure, then among any with six, then any cited paper.
 */
const SIFT: SiftExample | null = (() => {
  const rows = PAPERS.map((p) => {
    const res = resonanceOf(p.id);
    const cites = citedBy(p.id)
      .map((q) => ({ paper: q, kind: classifyCitation(q, p, ANALYSIS) }))
      .sort((a, b) => a.paper.year - b.paper.year || a.paper.id.localeCompare(b.paper.id));
    return { paper: p, res, cites, kinds: new Set(cites.map((c) => c.kind)).size };
  }).filter((x) => x.res.raw > 0);
  const pool = [rows.filter((x) => x.res.raw >= 6 && x.res.raw <= MAX_TILES), rows.filter((x) => x.res.raw >= 6), rows].find((p) => p.length > 0);
  if (!pool) return null;
  const best = [...pool].sort(
    (a, b) =>
      b.kinds - a.kinds || b.res.raw - b.res.score - (a.res.raw - a.res.score) || b.res.raw - a.res.raw || a.paper.id.localeCompare(b.paper.id),
  )[0];
  return best ? { paper: best.paper, cites: best.cites } : null;
})();

/** The sifting example for a paper id (the picker's choice). */
function siftFor(paperId: string): SiftExample | null {
  const p = PAPERS.find((x) => x.id === paperId);
  if (!p) return null;
  const cites = citedBy(p.id)
    .map((q) => ({ paper: q, kind: classifyCitation(q, p, ANALYSIS) }))
    .sort((a, b) => a.paper.year - b.paper.year || a.paper.id.localeCompare(b.paper.id));
  return { paper: p, cites };
}

interface CutExample {
  m: AuthorMetrics;
  raw: number[];
  res: number[];
  /** Citations from the author's own papers or co-authors (rule 1). */
  self: number;
  /** Independent citations from dead ends (rule 2). */
  dead: number;
  /** Live citations from another field (rule 3). */
  carried: number;
  citations: number;
}

/**
 * The author whose r differs most from their h, among authors with at least
 * four papers and both indices above zero (so both cuts have a square to draw);
 * then without that; then anyone with r ≠ h; then the author with most papers.
 */
function cutOf(m: AuthorMetrics): CutExample {
  const rs = papersByAuthor(m.author.id).map((p) => resonanceOf(p.id));
  const desc = (a: number, b: number) => b - a;
  return {
    m,
    raw: rs.map((r) => r.raw).sort(desc),
    res: rs.map((r) => r.score).sort(desc),
    self: rs.reduce((n, r) => n + r.raw - r.independent, 0),
    dead: rs.reduce((n, r) => n + r.independent - r.live, 0),
    carried: rs.reduce((n, r) => n + r.carried, 0),
    citations: m.citations,
  };
}

/** The cut example for an author id (the picker's choice). */
function cutFor(authorId: string): CutExample | null {
  const m = AUTHOR_RANKING.find((x) => x.author.id === authorId);
  return m ? cutOf(m) : null;
}

const CUT: CutExample | null = (() => {
  const diff = (m: AuthorMetrics) => Math.abs(m.h - m.r);
  const pool = [
    AUTHOR_RANKING.filter((m) => m.papers >= 4 && m.h !== m.r && m.r > 0 && m.h > 0),
    AUTHOR_RANKING.filter((m) => m.papers >= 4 && m.h !== m.r),
    AUTHOR_RANKING.filter((m) => m.h !== m.r),
    AUTHOR_RANKING.filter((m) => m.papers > 0),
  ].find((p) => p.length > 0);
  if (!pool) return null;
  const m = [...pool].sort((a, b) => diff(b) - diff(a) || b.papers - a.papers || a.author.name.localeCompare(b.author.name))[0];
  return m ? cutOf(m) : null;
})();;

/** Authors by r − h: the five r rates most above h, and the five most below. */
const MOVERS = (() => {
  const d = (m: AuthorMetrics) => m.r - m.h;
  const tie = (a: AuthorMetrics, b: AuthorMetrics) => b.r - a.r || a.author.name.localeCompare(b.author.name);
  return {
    above: AUTHOR_RANKING.filter((m) => d(m) > 0).sort((a, b) => d(b) - d(a) || tie(a, b)).slice(0, 5),
    below: AUTHOR_RANKING.filter((m) => d(m) < 0).sort((a, b) => d(a) - d(b) || tie(a, b)).slice(0, 5),
  };
})();

/** The worked example in the definition: the doc comment's own list. */
const WORKED = [9, 7, 3, 3, 1];

/* ── page ────────────────────────────────────────────────────────────────── */

/** The twelve most cited papers and the twelve authors with the most papers: the picker's short lists. */
const TOP_PAPERS: Paper[] = [...PAPERS].sort((a, b) => resonanceOf(b.id).raw - resonanceOf(a.id).raw || a.id.localeCompare(b.id)).slice(0, 12);
const TOP_AUTHORS: AuthorMetrics[] = [...AUTHOR_RANKING].filter((m) => m.papers > 0).sort((a, b) => b.papers - a.papers || b.r - a.r || a.author.name.localeCompare(b.author.name)).slice(0, 12);
const BY_TITLE = [...PAPERS].sort((a, b) => a.title.localeCompare(b.title));
const BY_NAME = [...AUTHOR_RANKING].filter((m) => m.papers > 0).sort((a, b) => a.author.name.localeCompare(b.author.name));

/** The beats of the scroll: which one is in the reading band sets the stage. */
const FINAL_SIEVE_STEP = 4;

export default function RIndexPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const above = AUTHOR_RANKING.filter((m) => m.r > m.h).length;
  const below = AUTHOR_RANKING.filter((m) => m.r < m.h).length;
  const [paperId, setPaperId] = useState<string | null>(SIFT?.paper.id ?? null);
  const [authorId, setAuthorId] = useState<string | null>(CUT?.m.author.id ?? null);
  const sift = useMemo(() => (paperId ? siftFor(paperId) : null), [paperId]);
  const cut = useMemo(() => (authorId ? cutFor(authorId) : null), [authorId]);
  // Server and no-script: the end state (every gate shut). The client follows the scroll once the motion is allowed.
  const [step, setStep] = useState(FINAL_SIEVE_STEP);
  const [live, setLive] = useState(false);
  const beats = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = beats.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches || isLowEndCapability()) return;
    // On a phone the figures are not pinned: the sieve stays in its finished state with a key under it, and the cut sits in its beat.
    if (window.matchMedia('(max-width: 599px)').matches) return;
    setLive(true);
    setStep(0);
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) setStep(Number((e.target as HTMLElement).dataset.step));
      },
      { rootMargin: '-52% 0px -38% 0px' },
    );
    el.querySelectorAll('[data-step]').forEach((b) => io.observe(b));
    return () => io.disconnect();
  }, []);

  const stage = step >= 5 ? 'cut' : 'sieve';
  return (
    <div className="rx" data-step={step} data-live={live ? '' : undefined}>
      <header className="rx-head">
        <Crumbs items={[{ label: t('nav-r-index', { defaultValue: 'The r-index' }) }]} />
        <p className="kicker rx-kicker">{t('rx-kicker', { defaultValue: 'A measure, worked by hand' })}</p>
        <h1 className="rx-h1 settle-title">{t('rix-title', { defaultValue: 'The r-index' })}</h1>
        <span className="folio-rule" aria-hidden="true" />
        <p className="rx-lede">
          {t('rix-lede', {
            defaultValue:
              'How much of an author’s work other people built on: the h-index cut, applied only to citations that are independent, live, and worth double when they cross into another field.',
          })}
        </p>
        <dl className="rx-nums">
          <div>
            <dt>{t('rix-stat-authors', { defaultValue: 'Authors measured' })}</dt>
            <dd className="num">{n(AUTHOR_RANKING.length)}</dd>
          </div>
          <div>
            <dt>{t('rix-stat-above', { defaultValue: 'Rated higher by r than by h' })}</dt>
            <dd className="num">{n(above)}</dd>
          </div>
          <div>
            <dt>{t('rix-stat-below', { defaultValue: 'Rated lower by r than by h' })}</dt>
            <dd className="num">{n(below)}</dd>
          </div>
        </dl>
        <figure className="rx-print folio-print">
          <span className="folio-mat">
            <img src="/images/rmh-research/rindex-fern.webp" alt="" width={720} height={1013} decoding="async" fetchPriority="high" suppressHydrationWarning />
          </span>
          <figcaption className="folio-cap">
            <b>{t('fig-no', { defaultValue: 'Fig. {{no}}', no: 'I' })}</b>
            {t('rx-print-cap-v2', { defaultValue: 'Hart’s-tongue fern, a cyanotype of 1852 to 1854, printed here in ink and vellum.' })}
          </figcaption>
          <p className="folio-src">{t('rx-print-src', { defaultValue: 'Anna Atkins · Cleveland Museum of Art, 1995.26 · CC0' })}</p>
        </figure>
      </header>

      <div className="rx-band walnut">
      <div className="rx-body">
        <aside className="rx-stage" aria-label={t('rx-stage-label', { defaultValue: 'The figure for the step you are reading' })}>
          {stage === 'sieve' && sift ? (
            <Sieve ex={sift} step={Math.min(step, FINAL_SIEVE_STEP)} />
          ) : cut ? (
            <CutStage ex={cut} step={step} />
          ) : null}
          <div className="rx-pick">
            {stage === 'sieve' ? (
              <label>
                <span className="rx-pick-l">{t('rx-pick-paper', { defaultValue: 'Example paper' })}</span>
                <select value={paperId ?? ''} onChange={(e) => setPaperId(e.target.value)}>
                  <optgroup label={t('rx-pick-top', { defaultValue: 'Most cited' })}>
                    {TOP_PAPERS.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.title}
                      </option>
                    ))}
                  </optgroup>
                  <optgroup label={t('rx-pick-all', { defaultValue: 'All, A to Z' })}>
                    {BY_TITLE.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.title}
                      </option>
                    ))}
                  </optgroup>
                </select>
              </label>
            ) : (
              <label>
                <span className="rx-pick-l">{t('rx-pick-author', { defaultValue: 'Example author' })}</span>
                <select value={authorId ?? ''} onChange={(e) => setAuthorId(e.target.value)}>
                  <optgroup label={t('rx-pick-most-papers', { defaultValue: 'Most papers' })}>
                    {TOP_AUTHORS.map((m) => (
                      <option key={m.author.id} value={m.author.id}>
                        {m.author.name}
                      </option>
                    ))}
                  </optgroup>
                  <optgroup label={t('rx-pick-all', { defaultValue: 'All, A to Z' })}>
                    {BY_NAME.map((m) => (
                      <option key={m.author.id} value={m.author.id}>
                        {m.author.name}
                      </option>
                    ))}
                  </optgroup>
                </select>
              </label>
            )}
          </div>
        </aside>

        <div className="rx-beats" ref={beats}>
          <Problem />
          {sift ? <SiftBeats ex={sift} /> : null}
          {cut ? <CutBeats ex={cut} /> : null}
          <Definition />
        </div>
      </div>
      </div>

      <Archive />
      <Questions />

      <section className="rx-out">
        <p className="rx-out-lede">{t('rix-out-lede', { defaultValue: 'Every author in the archive is ranked by r, with h beside it.' })}</p>
        <div className="rx-out-links">
          <Link className="btn" to="/rmh-research/authors">
            {t('rix-out-authors', { defaultValue: 'See the ranking' })}
            <Arrow />
          </Link>
          <Link className="btn-quiet" to="/rmh-research/archive">
            {t('rix-out-archive', { defaultValue: 'Search the archive' })}
          </Link>
        </div>
      </section>
    </div>
  );
}

/* ── the beats ───────────────────────────────────────────────────────────── */

function Beat({ step, id, label, title, children }: { step: number; id?: string; label?: string; title: string; children: ReactNode }) {
  return (
    <section className="rx-beat" data-step={step} aria-labelledby={id}>
      {label ? <p className="kicker rx-label">{label}</p> : null}
      <h2 className="rx-h2" id={id}>
        {title}
      </h2>
      {children}
    </section>
  );
}

function Problem() {
  const { t } = useTranslation('c-rmh-research');
  const items = [
    {
      k: 'rix-problem-1',
      title: t('rix-problem-1-title', { defaultValue: 'Citing yourself' }),
      body: t('rix-problem-1-body', {
        defaultValue: 'A group that cites its own papers, or two groups that cite each other, raise every count involved without anyone outside reading the work.',
      }),
    },
    {
      k: 'rix-problem-2',
      title: t('rix-problem-2-title', { defaultValue: 'Citations nobody built on' }),
      body: t('rix-problem-2-body', {
        defaultValue: 'A citation from a paper that was itself never cited is where the idea stopped. The count treats it the same as one that started a line of work.',
      }),
    },
    {
      k: 'rix-problem-3',
      title: t('rix-problem-3-title', { defaultValue: 'Reach beyond the field' }),
      body: t('rix-problem-3-body', {
        defaultValue: 'A result used only inside its own subfield and one taken up by three other fields can have exactly the same count.',
      }),
    },
  ];
  return (
    <Beat step={0} id="rix-problem" label={t('rix-problem-label', { defaultValue: 'The problem' })} title={t('rix-problem-title', { defaultValue: 'A citation count cannot tell three things apart' })}>
      <p className="rx-p">
        {t('rix-problem-lede', {
          defaultValue:
            'An author has h-index h when h of their papers have at least h citations each. Every citation counts the same, wherever it came from and whatever happened after it.',
        })}
      </p>
      <ol className="rx-three">
        {items.map((x, i) => (
          <li key={x.k}>
            <span className="rx-three-n num" aria-hidden="true">
              {i + 1}
            </span>
            <h3 className="rx-h3">{x.title}</h3>
            <p className="rx-p">{x.body}</p>
          </li>
        ))}
      </ol>
    </Beat>
  );
}

function Trail({ trail, upto }: { trail: { v: string; k: string }[]; upto: number }) {
  return (
    <ol className="rx-trail" aria-hidden="true">
      {trail.map((x, i) => (
        <li key={x.k} className={i === upto ? 'is-now' : i > upto ? 'is-later' : undefined}>
          <span className="num">{x.v}</span> {x.k}
        </li>
      ))}
    </ol>
  );
}

function SiftBeats({ ex }: { ex: SiftExample }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const res = resonanceOf(ex.paper.id);
  const count = (k: CitationKind) => ex.cites.filter((c) => c.kind === k).length;
  const graceFrom = ANALYSIS.horizon - GRACE_YEARS + 1;
  const trail = [
    { v: n(res.raw), k: t('rix-trail-cited', { defaultValue: 'cited' }) },
    { v: n(res.independent), k: t('rix-trail-independent', { defaultValue: 'independent' }) },
    { v: n(res.live), k: t('rix-trail-live', { defaultValue: 'live' }) },
    { v: n(res.score), k: t('rix-trail-resonance', { defaultValue: 'resonance' }) },
  ];
  return (
    <>
      <Beat step={0} label={t('rix-sift-label', { defaultValue: 'One paper, sifted' })} title={t('rix-sift-title', { defaultValue: 'From citations to resonance' })}>
        <p className="rx-paper">
          <PaperLink paper={ex.paper} className="rx-paper-title">
            {ex.paper.title}
          </PaperLink>
          <span className="rx-paper-meta">
            <AuthorNames paper={ex.paper} link={false} /> · {labels.name(ex.paper.field)} · <span className="num">{ex.paper.year}</span>
          </span>
        </p>
        <p className="rx-count num">{n(res.raw)}</p>
        <Trail trail={trail} upto={0} />
        <h3 className="rx-h3">{t('rix-sift-0-title', { defaultValue: 'Every citation, counted once' })}</h3>
        <p className="rx-p">
          {t('rix-sift-0-body', {
            defaultValue: 'This is what an h-index counts: every paper in the archive that cites this one, whoever wrote it and whatever became of it.',
          })}
        </p>
      </Beat>
      <Beat step={1} title={t('rix-sift-1-title', { defaultValue: 'Remove the authors’ own' })}>
        <p className="rx-count num">{n(res.independent)}</p>
        <Trail trail={trail} upto={1} />
        <p className="rx-p">
          {t('rix-sift-1-body', {
            defaultValue:
              'A citing paper that shares any author with this one is the authors or their co-authors citing themselves. It says nothing about whether anyone else used the result. Removed here: {{n}}.',
            n: n(count('self')),
          })}
        </p>
      </Beat>
      <Beat step={2} title={t('rix-sift-2-title', { defaultValue: 'Remove the dead ends' })}>
        <p className="rx-count num">{n(res.live)}</p>
        <Trail trail={trail} upto={2} />
        <p className="rx-p">
          {t('rix-sift-2-body', {
            count: Number(n(GRACE_YEARS)),
            defaultValue_one:
              'A citing paper that no one else has ever cited is where the idea stopped. Papers from the last {{years}} year of the archive ({{from}} on) have not had time to be built on, so they stay. Removed here: {{n}}.',
            defaultValue:
              'A citing paper that no one else has ever cited is where the idea stopped. Papers from the last {{years}} years of the archive ({{from}} on) have not had time to be built on, so they stay. Removed here: {{n}}.',
            years: n(GRACE_YEARS),
            from: graceFrom,
            n: n(count('dead')),
          })}
        </p>
      </Beat>
      <Beat step={3} title={t('rix-sift-3-title', { defaultValue: 'Count the carried ones twice' })}>
        <p className="rx-count num">{n(res.score)}</p>
        <Trail trail={trail} upto={3} />
        <p className="rx-p">
          {t('rix-sift-3-body', {
            defaultValue:
              'A live citation from another field counts {{w}} times. People with no stake in the result checked it and found it useful. Carried here: {{n}}.',
            w: n(CARRIED_WEIGHT),
            n: n(count('carried')),
          })}
        </p>
      </Beat>
      <Beat step={4} title={t('rix-sift-4-title', { defaultValue: 'What is left is resonance' })}>
        <p className="rx-p">
          {t('rix-sift-4-body', {
            defaultValue: 'Cited by {{raw}}, resonance {{score}}. Every paper in the archive is sifted the same way, and the r-index is cut on these numbers.',
            raw: n(res.raw),
            score: n(res.score),
          })}
        </p>
      </Beat>
    </>
  );
}

function CutBeats({ ex }: { ex: CutExample }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const { m } = ex;
  let why: string;
  if (m.r < m.h) {
    why =
      ex.self >= ex.dead
        ? t('rix-cut-why-self', { defaultValue: 'Most of what h counts here is the group citing its own work.' })
        : t('rix-cut-why-dead', { defaultValue: 'Most of what h counts here comes from papers nobody went on to cite.' });
  } else if (m.r > m.h) {
    why = t('rix-cut-why-carried', { defaultValue: 'The work was taken up outside its field, and those citations count twice.' });
  } else {
    why = t('rix-cut-why-same', { defaultValue: 'What the rules remove and what they double cancel out at the cut.' });
  }
  return (
    <>
      <Beat step={5} id="rix-cut-title" label={t('rix-cut-label', { defaultValue: 'One author, cut two ways' })} title={t('rix-cut-title', { defaultValue: 'The same cut, on different numbers' })}>
        <p className="rx-paper">
          <Link className="rx-paper-title" to="/rmh-research/authors/$authorId" params={{ authorId: m.author.id }}>
            {m.author.name}
          </Link>
          <span className="rx-paper-meta">
            {m.author.lab} · {labels.name(m.author.field)} ·{' '}
            {t('rix-cut-papers', { count: Number(n(m.papers)), defaultValue_one: '{{n}} paper', defaultValue: '{{n}} papers', n: n(m.papers) })}
          </span>
        </p>
        <p className="rx-count num">
          <span className="rx-count-k">h</span>
          {n(m.h)}
        </p>
        <div className="rx-fig-static">
          <CutStage ex={ex} step={0} />
        </div>
        <h3 className="rx-h3">{t('rix-cut-0-title', { defaultValue: 'Cut on citations' })}</h3>
        <p className="rx-p">
          {t('rix-cut-0-body', {
            defaultValue:
              'Each bar is one paper, tallest first. Walk along until the next bar is shorter than its place in the line: {{h}} papers have at least {{h}} citations each. The square marks it.',
            h: n(m.h),
          })}
        </p>
      </Beat>
      <Beat step={6} title={t('rix-cut-1-title', { defaultValue: 'Cut on resonance' })}>
        <p className="rx-count num">
          <span className="rx-count-k">r</span>
          {n(m.r)}
        </p>
        <p className="rx-p">
          {t('rix-cut-1-body', {
            defaultValue: 'The same papers, sifted and sorted again. {{r}} of them have a resonance of at least {{r}} each.',
            r: n(m.r),
          })}
        </p>
      </Beat>
      <Beat step={7} title={t('rix-cut-2-title', { defaultValue: 'Why the two differ' })}>
        <p className="rx-count num">
          <span className="rx-count-k">h</span>
          {n(m.h)}
          <span className="rx-count-k rx-count-k--gap">r</span>
          {n(m.r)}
        </p>
        <p className="rx-p">
          {t('rix-cut-2-body', {
            defaultValue:
              'Of {{citations}} citations, {{self}} come from the author’s own papers or co-authors, {{dead}} from papers nobody built on, and {{carried}} crossed into another field.',
            citations: n(ex.citations),
            self: n(ex.self),
            dead: n(ex.dead),
            carried: n(ex.carried),
          })}
        </p>
        <p className="rx-p rx-why">{why}</p>
      </Beat>
    </>
  );
}

/* ── the sieve ───────────────────────────────────────────────────────────── */

const VB_W = 440;
const VB_H = 640;
const SP = 22;
const GATES = [190, 330, 470] as const;
const SLIT = [190, 250] as const;

interface Dot {
  key: string;
  kind: CitationKind;
  code: string;
  x: number;
  y: number;
  /** Which of the three states the dot is drawn in at this step. */
  look: 'pending' | 'out' | 'pass';
  twin: boolean;
}

/** Where each of the citing papers is at this step: a cloud at the top, then past each gate or on its shelf. */
function layoutDots(cites: SiftExample['cites'], step: number): Dot[] {
  const tiles = cites.slice(0, MAX_TILES);
  const idx = { shelf1: 0, shelf2: 0, z1: 0, z2: 0, bin: 0 };
  const pos = (cols: number, x0: number, y0: number, j: number, flip = 1): [number, number] => [x0 + ((j % cols) - (cols - 1) / 2) * SP, y0 + flip * Math.floor(j / cols) * SP];
  const shelf = (gate: number, j: number): [number, number] => [34 + (j % 6) * SP, gate - 16 - Math.floor(j / 6) * SP];
  return tiles.map(({ paper, kind }, i) => {
    let x = 52 + (i % 10) * SP * 1.5;
    let y = 40 + Math.floor(i / 10) * SP;
    let look: Dot['look'] = 'pending';
    if (kind === 'self' && step >= 1) {
      [x, y] = shelf(GATES[0], idx.shelf1++);
      look = 'out';
    } else if (kind === 'dead' && step >= 2) {
      [x, y] = shelf(GATES[1], idx.shelf2++);
      look = 'out';
    } else if (step >= 1) {
      // a survivor: the rows below the last gate it has cleared
      if (step >= 3) {
        [x, y] = pos(8, 262, GATES[2] + 20, idx.bin++);
        look = 'pass';
      } else if (step === 2) {
        [x, y] = pos(8, 262, GATES[1] + 20, idx.z2++);
      } else {
        [x, y] = pos(8, 262, GATES[0] + 20, idx.z1++);
      }
    }
    return { key: paper.id, kind, code: getField(paper.field).code, x, y, look, twin: kind === 'carried' && step >= 3 };
  });
}

function Sieve({ ex, step }: { ex: SiftExample; step: number }) {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const res = resonanceOf(ex.paper.id);
  const count = (k: CitationKind) => ex.cites.filter((c) => c.kind === k).length;
  const dots = layoutDots(ex.cites, step);
  const removed = [count('self'), count('dead')] as const;
  const gateNames = [
    t('rx-gate-1', { defaultValue: 'Gate 1 · shares an author' }),
    t('rx-gate-2', { defaultValue: 'Gate 2 · dead end' }),
    t('rx-gate-3', { defaultValue: 'Gate 3 · from another field, counts {{w}}', w: n(CARRIED_WEIGHT) }),
  ];
  return (
    <figure className="rx-sieve">
      <svg
        viewBox={`0 0 ${VB_W} ${VB_H}`}
        role="img"
        aria-label={t('rix-sift-fig-aria', {
          defaultValue:
            'The {{raw}} papers that cite it: {{self}} share an author with it, {{dead}} are dead ends, {{live}} count once and {{carried}} come from another field and count twice.',
          raw: n(res.raw),
          self: n(count('self')),
          dead: n(count('dead')),
          live: n(count('live')),
          carried: n(count('carried')),
        })}
      >
        {GATES.map((g, i) => (
          <g key={g} className={`rx-gate${step > i ? ' is-on' : ''}`} aria-hidden="true">
            <path d={`M20 ${g} H${SLIT[0]} M${SLIT[1]} ${g} H420`} className="rx-bar" />
            {Array.from({ length: 8 }, (_, k) => (
              <circle key={k} cx={SLIT[0] - 6 - k * 22} cy={g} r="2.6" className="rx-peg" />
            ))}
            {Array.from({ length: 8 }, (_, k) => (
              <circle key={`r${k}`} cx={SLIT[1] + 6 + k * 22} cy={g} r="2.6" className="rx-peg" />
            ))}
            <text x="420" y={g - 9} textAnchor="end" className="rx-gate-t rx-gate-long">
              {gateNames[i]}
              {i < 2 ? ` · −${n(removed[i] as number)}` : ''}
            </text>
            <text x="420" y={g - 9} textAnchor="end" className="rx-gate-n">
              {n(i + 1)}
            </text>
          </g>
        ))}
        <text x="20" y="22" className="rx-gate-t rx-gate-long" aria-hidden="true">
          {t('rx-cloud', { defaultValue: 'Cited by {{n}}', n: n(res.raw) })}
        </text>
        <text x="20" y={VB_H - 14} className="rx-gate-t rx-res-t rx-gate-long" aria-hidden="true">
          {t('rx-bin', { defaultValue: 'Resonance {{n}}', n: n(res.score) })}
        </text>
        <g aria-hidden="true">
          {dots.map((d, i) => (
            <g key={d.key} className={`rx-dot is-${d.look}`} style={{ transform: `translate(${d.x.toFixed(1)}px, ${d.y.toFixed(1)}px)`, transitionDelay: `${i * 12}ms` }}>
              <circle r="7.4" />
              {d.look === 'out' ? <path d="M-3.4 -3.4L3.4 3.4M3.4 -3.4L-3.4 3.4" /> : null}
              {d.twin ? (
                <g className="rx-twin">
                  <circle cx="11" cy="0" r="7.4" />
                  <path d="M11 -3V3M8 0H14" />
                </g>
              ) : null}
            </g>
          ))}
        </g>
      </svg>
      <ol className="rx-gate-key" aria-hidden="true">
        <li>{t('rx-cloud', { defaultValue: 'Cited by {{n}}', n: n(res.raw) })}</li>
        {gateNames.map((g, i) => (
          <li key={g}>
            <b>{n(i + 1)}</b>
            {g}
            {i < 2 ? ` · −${n(removed[i] as number)}` : ''}
          </li>
        ))}
        <li className="rx-gate-key-res">{t('rx-bin', { defaultValue: 'Resonance {{n}}', n: n(res.score) })}</li>
      </ol>
      <figcaption className="rx-legend">
        {ex.cites.length > MAX_TILES ? <span>{t('rix-sift-showing', { defaultValue: 'Showing {{shown}} of {{all}}', shown: n(MAX_TILES), all: n(ex.cites.length) })}</span> : null}
        <span>
          <i className="rx-key is-out" aria-hidden="true" />
          {t('rx-key-out', { defaultValue: 'Removed (cross)' })}
        </span>
        <span>
          <i className="rx-key is-pass" aria-hidden="true" />
          {t('rix-key-live', { defaultValue: 'Counts once' })}
        </span>
        <span>
          <i className="rx-key is-twin" aria-hidden="true" />
          {t('rix-key-carried', { defaultValue: 'Another field, counts {{w}}', w: n(CARRIED_WEIGHT) })}
        </span>
      </figcaption>
    </figure>
  );
}

/* ── the cut ─────────────────────────────────────────────────────────────── */

function CutChart({ values, k, max, symbol, title, dim }: { values: number[]; k: number; max: number; symbol: string; title: string; dim: boolean }) {
  const n = useNumber();
  const shown = values.slice(0, MAX_BARS);
  const H = 170;
  const W = 380;
  const unit = Math.min(H / max, W / Math.max(shown.length, 1));
  const base = H + 6;
  return (
    <figure className={`rx-chart${dim ? ' is-dim' : ''}`}>
      <figcaption className="rx-chart-cap">
        <span>{title}</span>
        <b className="num">
          {symbol} = {n(k)}
        </b>
      </figcaption>
      <svg viewBox={`0 0 ${W + 40} ${H + 26}`} role="img" aria-label={`${title}: ${shown.map(n).join(', ')}. ${symbol} = ${n(k)}.`}>
        <path d={`M20 ${base} H${W + 20}`} className="rx-axis" />
        {shown.map((v, i) => (
          <rect key={i} x={20 + i * unit + 1} y={base - v * unit} width={Math.max(unit - 2, 1)} height={Math.max(v * unit, 0)} className={i < k ? 'rx-b is-in' : 'rx-b'} />
        ))}
        {k > 0 ? <rect x={20} y={base - k * unit} width={k * unit} height={k * unit} className="rx-sq" /> : null}
        {k > 0 ? (
          <text x={20 + k * unit + 6} y={base - k * unit + 12} className="rx-gate-t">
            {symbol}
          </text>
        ) : null}
      </svg>
    </figure>
  );
}

function CutStage({ ex, step }: { ex: CutExample; step: number }) {
  const { t } = useTranslation('c-rmh-research');
  const max = Math.max(1, ...ex.raw, ...ex.res);
  return (
    <div className="rx-cut">
      <CutChart
        values={ex.raw}
        k={ex.m.h}
        max={max}
        symbol="h"
        dim={step === 6}
        title={t('rix-cut-fig-raw', { defaultValue: 'Citations per paper, most cited first' })}
      />
      <CutChart
        values={ex.res}
        k={ex.m.r}
        max={max}
        symbol="r"
        dim={step === 5}
        title={t('rix-cut-fig-res', { defaultValue: 'Resonance per paper, most resonant first' })}
      />
    </div>
  );
}

/* ── 5. the definition ───────────────────────────────────────────────────── */

function Definition() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const r = indexCut(WORKED);
  const sorted = [...WORKED].sort((a, b) => b - a);
  const at = sorted[r - 1] ?? 0;
  const next = sorted[r] ?? 0;
  return (
    <section className="sec sec--rule" aria-labelledby="rix-def">
      <div className="wrap split">
        <div className="split-aside">
          <SecHead
            label={t('rix-def-label', { defaultValue: 'Definition' })}
            title={<span id="rix-def">{t('rix-def-title', { defaultValue: 'The r-index, precisely' })}</span>}
          />
        </div>
        <div className="split-main stack-l">
          <div className="prose body">
            <p>
              {t('rix-def-p1', {
                count: Number(n(GRACE_YEARS)), defaultValue_one: 'Take every citation a paper receives from inside the archive. It is independent when the citing paper shares no author with the cited one. It is live when the citing paper has itself been independently cited at least once, or was published in the last {{years}} year of the archive. It is carried when it is live and the citing paper belongs to another field.', defaultValue:
                  'Take every citation a paper receives from inside the archive. It is independent when the citing paper shares no author with the cited one. It is live when the citing paper has itself been independently cited at least once, or was published in the last {{years}} years of the archive. It is carried when it is live and the citing paper belongs to another field.',
                years: n(GRACE_YEARS),
              })}
            </p>
            <p>
              {t('rix-def-p2', {
                defaultValue:
                  'A paper’s resonance is the number of its live citations, with each carried one counted {{w}} times. An author has r-index r when r of their papers each have a resonance of at least r.',
                w: n(CARRIED_WEIGHT),
              })}
            </p>
          </div>

          <dl className="kv">
            <div>
              <dt>GRACE_YEARS</dt>
              <dd>
                {t('rix-kv-grace', {
                  defaultValue: '{{n}}. Citing papers this recent count as live without being cited themselves.',
                  n: n(GRACE_YEARS),
                })}
              </dd>
            </div>
            <div>
              <dt>CARRIED_WEIGHT</dt>
              <dd>
                {t('rix-kv-weight', {
                  defaultValue: '{{n}}. What a live citation from another field is worth.',
                  n: n(CARRIED_WEIGHT),
                })}
              </dd>
            </div>
            <div>
              <dt>horizon</dt>
              <dd>
                {t('rix-kv-horizon', {
                  defaultValue: '{{year}}. The latest publication year in the archive; the grace window counts back from it.',
                  year: ANALYSIS.horizon,
                })}
              </dd>
            </div>
            <div>
              <dt>cut</dt>
              <dd>{t('rix-kv-cut', { defaultValue: 'The h-index cut: the largest k such that k values are at least k.' })}</dd>
            </div>
          </dl>

          <pre className="rix-formula" dir="ltr">
            <code>
              {t('rix-formula-1', { defaultValue: 'w(c) = 0      if c shares an author with p' })}
              {'\n'}
              {t('rix-formula-2', { defaultValue: 'w(c) = 0      if c is a dead end' })}
              {'\n'}
              {t('rix-formula-3', { defaultValue: 'w(c) = {{w}}      if field(c) ≠ field(p)', w: CARRIED_WEIGHT })}
              {'\n'}
              {t('rix-formula-4', { defaultValue: 'w(c) = 1      otherwise' })}
              {'\n\n'}
              {t('rix-formula-5', { defaultValue: 'resonance(p) = Σ w(c), over every c citing p' })}
              {'\n'}
              {t('rix-formula-6', { defaultValue: 'r = max k : k papers have resonance ≥ k' })}
            </code>
          </pre>

          <div className="stack-s">
            <h3 className="h3">{t('rix-worked-title', { defaultValue: 'A worked cut' })}</h3>
            <p className="body mute prose">
              {t('rix-worked-body', {
                defaultValue:
                  'Five papers with resonance {{list}}. Paper {{r}} in that order has {{at}}, at least {{r}}; paper {{next}} has {{nextV}}, less than {{next}}. So r = {{r}}.',
                list: sorted.map(n).join(', '),
                r: n(r),
                at: n(at),
                next: n(r + 1),
                nextV: n(next),
              })}
            </p>
          </div>
        </div>
      </div>
    </section>
  );
}

/* ── 6. h against r across the archive ───────────────────────────────────── */

function Scatter() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const max = Math.max(1, ...AUTHOR_RANKING.map((m) => Math.max(m.h, m.r)));
  const cells = new Map<string, { h: number; r: number; count: number }>();
  for (const m of AUTHOR_RANKING) {
    const key = `${m.h}:${m.r}`;
    const c = cells.get(key);
    if (c) c.count++;
    else cells.set(key, { h: m.h, r: m.r, count: 1 });
  }
  const pos = (v: number) => 6 + (v / max) * 88;
  const tickStep = max <= 10 ? 1 : Math.ceil(max / 5);
  const ticks = Array.from({ length: Math.floor(max / tickStep) + 1 }, (_, i) => i * tickStep);
  const on = AUTHOR_RANKING.filter((m) => m.r === m.h).length;
  const above = AUTHOR_RANKING.filter((m) => m.r > m.h).length;
  const below = AUTHOR_RANKING.length - on - above;

  return (
    <figure className="rix-scatter">
      <div className="rix-scatter-frame" dir="ltr">
        <span className="rix-axis-y meta">{t('rix-scatter-y', { defaultValue: 'r-index' })}</span>
        <div className="rix-scatter-plot">
          <svg
            viewBox="0 0 100 100"
            role="img"
            aria-label={t('rix-scatter-aria', {
              count: Number(n(AUTHOR_RANKING.length)), defaultValue_one: 'Scatter plot of {{n}} author, h-index across and r-index up. {{above}} sit above the diagonal, where r is higher than h; {{on}} sit on it; {{below}} sit below it.', defaultValue:
                'Scatter plot of {{n}} authors, h-index across and r-index up. {{above}} sit above the diagonal, where r is higher than h; {{on}} sit on it; {{below}} sit below it.',
              n: n(AUTHOR_RANKING.length),
              above: n(above),
              on: n(on),
              below: n(below),
            })}
          >
            {ticks.map((v) => (
              <g key={v}>
                <line className="rix-grid" x1={pos(v)} y1={6} x2={pos(v)} y2={94} />
                <line className="rix-grid" x1={6} y1={100 - pos(v)} x2={94} y2={100 - pos(v)} />
              </g>
            ))}
            <line className="rix-diag" x1={6} y1={94} x2={94} y2={6} />
            {[...cells.values()].map((c) => (
              <circle key={`${c.h}:${c.r}`} className="rix-dot" cx={pos(c.h)} cy={100 - pos(c.r)} r={1.1 + 0.55 * Math.sqrt(c.count)} />
            ))}
          </svg>
          <span className="rix-zone rix-zone--above meta">{t('rix-scatter-above', { defaultValue: 'r above h' })}</span>
          <span className="rix-zone rix-zone--below meta">{t('rix-scatter-below', { defaultValue: 'r below h' })}</span>
          <div className="rix-ticks-x meta num" aria-hidden="true">
            {ticks.map((v) => (
              <span key={v} style={cssVars({ '--x': pos(v) })}>
                {n(v)}
              </span>
            ))}
          </div>
          <div className="rix-ticks-y meta num" aria-hidden="true">
            {ticks.map((v) => (
              <span key={v} style={cssVars({ '--y': 100 - pos(v) })}>
                {n(v)}
              </span>
            ))}
          </div>
        </div>
        <span className="rix-axis-x meta">{t('rix-scatter-x', { defaultValue: 'h-index' })}</span>
      </div>
      <figcaption className="meta rix-scatter-cap">
        {t('rix-scatter-cap', {
          defaultValue: 'One dot per h and r pair; a larger dot holds more authors. On the line, the two agree.',
        })}
      </figcaption>
    </figure>
  );
}

function MoverRows({ rows, empty }: { rows: AuthorMetrics[]; empty: string }) {
  const n = useNumber();
  const labels = useFieldLabels();
  if (rows.length === 0) return <p className="body mute rix-empty">{empty}</p>;
  return (
    <ul className="rows">
      {rows.map((m) => {
        const d = m.r - m.h;
        return (
          <li key={m.author.id}>
            <Link className="row rix-mover" to="/rmh-research/authors/$authorId" params={{ authorId: m.author.id }}>
              <span className="rix-mover-name">
                <span className="ink">{m.author.name}</span>
                <span className="meta">{labels.name(m.author.field)}</span>
              </span>
              <span className="rix-mover-nums meta num">
                <span>h {n(m.h)}</span>
                <span>r {n(m.r)}</span>
                <b className="ink">{d > 0 ? `+${n(d)}` : `−${n(-d)}`}</b>
              </span>
            </Link>
          </li>
        );
      })}
    </ul>
  );
}

function Archive() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <section className="sec sec--rule" aria-labelledby="rix-arc">
      <div className="wrap">
        <SecHead
          label={t('rix-arc-label', { defaultValue: 'Across the archive' })}
          title={<span id="rix-arc">{t('rix-arc-title', { defaultValue: 'h against r, for every author' })}</span>}
          lede={t('rix-arc-lede', {
            defaultValue: 'Authors above the line did more for other people’s work than their citation count says. Authors below it did less.',
          })}
        />
        <div className="rix-arc-grid">
          <Scatter />
          <div className="stack-l">
            <div className="stack-s">
              <h3 className="h3">{t('rix-arc-above-title', { defaultValue: 'Rated most above h' })}</h3>
              <MoverRows rows={MOVERS.above} empty={t('rix-arc-above-empty', { defaultValue: 'No author has an r above their h yet.' })} />
            </div>
            <div className="stack-s">
              <h3 className="h3">{t('rix-arc-below-title', { defaultValue: 'Rated most below h' })}</h3>
              <MoverRows rows={MOVERS.below} empty={t('rix-arc-below-empty', { defaultValue: 'No author has an r below their h yet.' })} />
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

/* ── 7. questions ────────────────────────────────────────────────────────── */

function Questions() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const qs = [
    {
      q: t('rix-q1', { defaultValue: 'Why not just exclude self-citations?' }),
      a: t('rix-a1', {
        defaultValue:
          'That is rule one, and on its own it is not enough. Two groups can cite each other, and a paper can be cited by many papers that nobody read. Excluding self-citations fixes the first problem and leaves the other two.',
      }),
    },
    {
      q: t('rix-q2', { defaultValue: 'Why does a citation from an unread paper not count?' }),
      a: t('rix-a2', {
        defaultValue:
          'A citation is evidence that an idea was used. If the citing paper was never itself cited by anyone independent, the line of work ended there, and the citation is not evidence that the idea went anywhere.',
      }),
    },
    {
      q: t('rix-q3', { defaultValue: 'Why does crossing fields count double?' }),
      a: t('rix-a3', {
        defaultValue:
          'A result that another field picks up has been checked by people with no stake in it and no shared habits. That is harder to earn than a citation from next door, and reaching across fields is what this institute exists for. The weight is {{w}}, not more, so breadth helps without swamping depth.',
        w: n(CARRIED_WEIGHT),
      }),
    },
    {
      q: t('rix-q4', { defaultValue: 'What is the grace window for?' }),
      a: t('rix-a4', {
        count: Number(n(GRACE_YEARS)), defaultValue_one: 'A paper from last year has not had time to be cited. Without the window, every citation from recent work would be a dead end, and new results would count for nothing. Citing papers from the last {{years}} year of the archive are treated as live.', defaultValue:
          'A paper from last year has not had time to be cited. Without the window, every citation from recent work would be a dead end, and new results would count for nothing. Citing papers from the last {{years}} years of the archive are treated as live.',
        years: n(GRACE_YEARS),
      }),
    },
    {
      q: t('rix-q5', { defaultValue: 'Can it be gamed?' }),
      a: t('rix-a5', {
        defaultValue:
          'Less cheaply than h. Citing yourself adds nothing. A ring of groups that cite each other has to keep citing the citing papers too, and each of those citations must come from someone outside the cited paper’s byline. Recent citations are trusted for a short window only. No single number is ungameable, which is why the archive publishes h beside r.',
      }),
    },
  ];
  return (
    <section className="sec sec--rule" aria-labelledby="rix-qs">
      <div className="wrap split">
        <div className="split-aside">
          <SecHead
            label={t('rix-qs-label', { defaultValue: 'Questions' })}
            title={<span id="rix-qs">{t('rix-qs-title', { defaultValue: 'What people ask about it' })}</span>}
          />
        </div>
        <div className="split-main rows">
          {qs.map((x) => (
            <details key={x.q} className="row rix-q">
              <summary className="rix-q-sum">
                <span className="h3">{x.q}</span>
                <span className="rix-q-mark" aria-hidden="true" />
              </summary>
              <p className="body mute prose rix-q-a">{x.a}</p>
            </details>
          ))}
        </div>
      </div>
    </section>
  );
}
