/**
 * RMH Research — the frontispiece (`/rmh-research`). Sheet: ./pages/home.css (`home-`).
 *
 * Vellum and walnut alternate, the way a folio alternates text and plates:
 *   1. frontispiece  pinned (phones too): the armillary sphere engraved in and
 *                    turning under the scroll, the name and motto in their
 *                    cartouche, the two lines and the lede arriving in turn
 *   2. the figures   the archive's numbers in medallions
 *   3. fields        pinned on walnut: one step per division, its fields linked
 *   4. the archive   a search form and the most resonant papers
 *   5. the r-index   pinned on walnut: the most resonant paper's citations
 *                    sifted step by step (all → independent → live → carried)
 *   6. fellows       the top of the r-index ranking
 *   7. the academy   its section pages, the reports, and the seal
 *
 * Every scene is written in flow mode first (rmh-research.css): an ordinary
 * section with every step shown and every figure drawn.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ANALYSIS, ARCHIVE_STATS, AUTHOR_RANKING, citedBy, fieldStats, resonanceOf, topPapers } from '@/lib/rmh-research/catalog';
import { DIVISIONS, fieldsInDivision } from '@/lib/rmh-research/fields';
import { GRACE_YEARS, isIndependent } from '@/lib/rmh-research/r-index';
import type { Paper } from '@/lib/rmh-research/types';
import { Assembly, CloseTunnel, PlateReveal } from './fx';
import { Armillary, Cartouche, roman, Seal } from './ornament';
import {
  AcanthusRule,
  Arrow,
  AuthorNames,
  cssVars,
  FieldChip,
  PaperLink,
  PaperRow,
  Scene,
  SceneDots,
  SecHead,
  SectionLink,
  Stat,
  Step,
  useFieldLabels,
  useNumber,
} from './shared';

export default function HomePage() {
  return (
    <div className="home">
      <Frontispiece />
      <Figures />
      <Fields />
      <Archive />
      <Resonance />
      <Leaders />
      <Plate />
      <Sections />
    </div>
  );
}

/* ── 1. the frontispiece ─────────────────────────────────────────────────── */

function Frontispiece() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <Scene len={2.6} className="home-front" pinClassName="home-front-pin" pinSmall aria-labelledby="home-title">
      <div className="wrap home-front-wrap">
        <div className="home-sphere sc-draw" style={cssVars({ '--a': 0, '--b': 55 })}>
          <Armillary />
        </div>
        <Cartouche className="home-front-frame" crest>
          <p className="kicker home-kicker">{t('home-hero-kicker', { defaultValue: 'The research institute of RMH Studios' })}</p>
          <h1 className="display home-title" id="home-title">
            RMH <em>Research</em>
          </h1>
          <p className="home-motto">
            <span className="home-motto-ribbon">{t('footer-motto', { defaultValue: 'Quo longius, eo verius.' })}</span>
          </p>
          <p className="home-line sc-in" style={cssVars({ '--a': 18, '--b': 36 })}>
            {t('home-hero-line-1', { defaultValue: 'Every field. One archive.' })}
          </p>
          <p className="home-line home-line--mute sc-in" style={cssVars({ '--a': 32, '--b': 50 })}>
            {t('home-hero-line-2', { defaultValue: 'One number for how far a result travelled.' })}
          </p>
          <p className="lede home-lede sc-in" style={cssVars({ '--a': 46, '--b': 66 })}>
            {t('home-hero-lede', {
              defaultValue:
                'RMH Research works across every major scientific field, publishes all of it in one open archive, and measures it with the r-index: a count of the citations that came from someone else, led somewhere, and crossed a field.',
            })}
          </p>
        </Cartouche>
        <div className="scene-rail home-front-rail" />
      </div>
    </Scene>
  );
}

/* ── 2. the figures ──────────────────────────────────────────────────────── */

function Figures() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const s = ARCHIVE_STATS;
  const years = s.to - s.from + 1;
  const stats = [
    { k: 'papers', v: n(s.papers), l: t('home-stat-papers', { defaultValue: 'Papers and reports' }) },
    { k: 'authors', v: n(s.authors), l: t('home-stat-authors', { defaultValue: 'Authors' }) },
    { k: 'fields', v: n(s.fields), l: t('home-stat-fields', { defaultValue: 'Fields' }) },
    { k: 'citations', v: n(s.citations), l: t('home-stat-citations', { defaultValue: 'Citations inside the archive' }) },
    { k: 'years', v: n(years), l: t('home-stat-years', { defaultValue: 'Years, {{from}} to {{to}}', from: String(s.from), to: String(s.to) }) },
  ];
  return (
    <section className="sec sec--tight home-figs" aria-labelledby="home-figs-h">
      <div className="wrap">
        <header className="home-figs-head">
          <span className="label">{t('home-figs-label', { defaultValue: 'The archive today' })}</span>
          <h2 className="h2" id="home-figs-h">
            {t('home-figs-title', { defaultValue: 'Twelve fields, one record.' })}
          </h2>
        </header>
        <div className="stats home-stats" style={cssVars({ '--stats': stats.length })} data-rv="stagger">
          {stats.map((x) => (
            <Stat key={x.k} value={x.v} label={x.l} />
          ))}
        </div>
        <AcanthusRule />
      </div>
    </section>
  );
}

/* ── 3. the twelve fields ────────────────────────────────────────────────── */

function Fields() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const count = DIVISIONS.length;

  return (
    <Scene len={count + 1} steps={count} className="sec--walnut home-fields" pinClassName="home-fields-pin" aria-labelledby="home-fields-h">
      <div className="wrap home-fields-wrap">
        <header className="home-fields-head">
          <span className="label">{t('home-fields-label', { defaultValue: 'Twelve fields' })}</span>
          <div className="sechead-row">
            <h2 className="h2" id="home-fields-h">
              {t('home-fields-title', { defaultValue: 'Every major field, in four divisions.' })}
            </h2>
            <Link className="btn-text" to="/rmh-research/fields">
              {t('home-fields-all', { defaultValue: 'All fields' })} <Arrow />
            </Link>
          </div>
        </header>

        <div className="home-fields-body">
          <ol className="home-div-index" aria-hidden="true">
            {DIVISIONS.map((d, i) => (
              <li key={d} data-dot={i}>
                <span className="home-div-roman">{roman(i + 1)}</span>
                <span>{labels.division(d)}</span>
              </li>
            ))}
          </ol>

          <div className="sc-stack home-div-stack">
            {DIVISIONS.map((d, i) => (
              <Step key={d} index={i} count={count} className="home-div">
                <div className="home-div-head">
                  <span className="meta num">
                    {t('home-div-of', { defaultValue: 'Division {{index}} of {{total}}', index: roman(i + 1), total: roman(count) })}
                  </span>
                  <h3 className="home-div-name">{labels.division(d)}</h3>
                </div>
                <ul className="home-fld-list">
                  {fieldsInDivision(d).map((f) => {
                    const papers = fieldStats(f.id)?.papers ?? 0;
                    return (
                      <li key={f.id}>
                        <Link className="home-fld" to="/rmh-research/fields/$fieldId" params={{ fieldId: f.id }}>
                          <span className="chip home-fld-code">{f.code}</span>
                          <span className="home-fld-text">
                            <span className="home-fld-name">{labels.name(f.id)}</span>
                            <span className="home-fld-blurb">{labels.blurb(f.id)}</span>
                          </span>
                          <span className="meta num home-fld-count">
                            {t('home-field-papers', {
                              count: papers,
                              formatted: n(papers),
                              defaultValue_one: '{{formatted}} paper',
                              defaultValue: '{{formatted}} papers',
                            })}
                          </span>
                        </Link>
                      </li>
                    );
                  })}
                </ul>
              </Step>
            ))}
          </div>
        </div>

        <div className="home-scene-foot">
          <SceneDots count={count} />
          <div className="scene-rail" />
        </div>
      </div>
    </Scene>
  );
}

/* ── 4. the archive ──────────────────────────────────────────────────────── */

function Archive() {
  const { t } = useTranslation('c-rmh-research');
  const top = topPapers(5);

  return (
    <section className="sec home-arc">
      <div className="wrap">
        <SecHead
          label={t('home-arc-label', { defaultValue: 'The archive' })}
          title={t('home-arc-title', { defaultValue: 'Search every paper.' })}
          lede={t('home-arc-lede', {
            defaultValue: 'Titles, abstracts, authors, venues and keywords, across all twelve fields. Every result shows who cited it, and how far it travelled.',
          })}
        />
        <form className="home-search" action="/rmh-research/archive" method="get" role="search" data-rv="rise">
          <label className="label" htmlFor="home-q">
            {t('home-search-label', { defaultValue: 'Search the archive' })}
          </label>
          <div className="home-search-row">
            <input
              id="home-q"
              className="field field--lg"
              type="search"
              name="q"
              autoComplete="off"
              placeholder={t('home-search-placeholder', { defaultValue: 'A topic, a title or an author' })}
            />
            <button className="btn btn--lg" type="submit">
              {t('home-search-submit', { defaultValue: 'Search' })}
            </button>
          </div>
        </form>

        {top.length > 0 ? (
          <div className="home-top">
            <div className="home-top-head">
              <p className="label">{t('home-top-label', { defaultValue: 'Most resonant papers' })}</p>
              <Link className="btn-text" to="/rmh-research/archive">
                {t('home-top-all', { defaultValue: 'Open the archive' })} <Arrow />
              </Link>
            </div>
            <ol className="rows">
              {top.map((p) => (
                <PaperRow key={p.id} paper={p} />
              ))}
            </ol>
          </div>
        ) : null}
      </div>
    </section>
  );
}

/* ── 5. the r-index, on one paper ────────────────────────────────────────── */

type CiteState = 'is-own' | 'is-dead' | 'is-live' | 'is-carried';

/** Where each citation of `paper` falls out of the r-index sift, in the order `citedBy` lists them. */
function siftCitations(paper: Paper): { id: string; state: CiteState }[] {
  return citedBy(paper.id).map((q) => {
    if (!isIndependent(q, paper)) return { id: q.id, state: 'is-own' };
    const live = citedBy(q.id).some((x) => isIndependent(x, q)) || q.year > ANALYSIS.horizon - GRACE_YEARS;
    if (!live) return { id: q.id, state: 'is-dead' };
    return { id: q.id, state: q.field !== paper.field ? 'is-carried' : 'is-live' };
  });
}

function Resonance() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const lead = topPapers(1)[0];
  const res = lead ? resonanceOf(lead.id) : null;

  const head = (
    <>
      <span className="label">{t('home-rix-label', { defaultValue: 'The r-index' })}</span>
      <h2 className="h2">{t('home-rix-title', { defaultValue: 'Not every citation counts.' })}</h2>
    </>
  );
  const more = (
    <Link className="btn-text" to="/rmh-research/r-index">
      {t('home-rix-more', { defaultValue: 'How the r-index works' })} <Arrow />
    </Link>
  );

  if (!lead || !res || res.raw === 0) {
    return (
      <section className="sec sec--walnut home-rix-empty">
        <div className="wrap stack-m">
          <header className="sechead">{head}</header>
          <p className="lede">
            {t('home-rix-empty', {
              defaultValue:
                'The r-index counts a citation only when it comes from someone else, from work that was itself built on, and twice when it crosses a field. No paper in the archive has been cited yet.',
            })}
          </p>
          {more}
        </div>
      </section>
    );
  }

  const cites = siftCitations(lead);
  const steps = [
    {
      k: 'raw',
      v: res.raw,
      name: t('home-rix-step-raw', { defaultValue: 'Every citation' }),
      body: t('home-rix-step-raw-body', { defaultValue: 'Every paper in the archive that cites it. This is all an h-index counts.' }),
    },
    {
      k: 'independent',
      v: res.independent,
      name: t('home-rix-step-independent', { defaultValue: 'Independent' }),
      body: t('home-rix-step-independent-body', {
        defaultValue: 'Drop the papers that share an author with it. Citing yourself says nothing about whether anyone else used the result.',
      }),
    },
    {
      k: 'live',
      v: res.live,
      name: t('home-rix-step-live', { defaultValue: 'Live' }),
      body: t('home-rix-step-live-body', {
        defaultValue: 'Drop the citations from papers nobody went on to build on. A citation that leads nowhere is where the idea stopped.',
      }),
    },
    {
      k: 'score',
      v: res.score,
      name: t('home-rix-step-score', { defaultValue: 'Resonance' }),
      body: t('home-rix-step-score-body', {
        count: res.carried,
        formatted: n(res.carried),
        defaultValue_one: 'A live citation from another field counts twice. {{formatted}} of these crossed a field.',
        defaultValue: 'A live citation from another field counts twice. {{formatted}} of these crossed a field.',
      }),
    },
  ];
  const count = steps.length;
  const size = cites.length > 48 ? ' home-cites--dense' : cites.length <= 16 ? ' home-cites--few' : '';

  return (
    <Scene len={count + 1} steps={count} className="sec--walnut home-rix" pinClassName="home-rix-pin">
      <div className="wrap home-rix-wrap">
        <header className="home-rix-head">
          {head}
          <p className="home-rix-paper">
            <span className="meta">{t('home-rix-paper-label', { defaultValue: 'The most resonant paper in the archive' })}</span>
            <PaperLink paper={lead} className="home-rix-title">
              {lead.title}
            </PaperLink>
            <span className="home-rix-by">
              <AuthorNames paper={lead} /> · <span className="num">{lead.year}</span>
            </span>
          </p>
        </header>

        <div className="home-rix-body">
          <div className="sc-stack home-rix-stack">
            {steps.map((s, i) => (
              <Step key={s.k} index={i} count={count} className="home-rix-step">
                <span className="meta num">
                  {roman(i + 1)} / {roman(count)}
                </span>
                <h3 className="home-rix-name">{s.name}</h3>
                <p className="home-rix-num num">{n(s.v)}</p>
                <p className="home-rix-text">{s.body}</p>
              </Step>
            ))}
          </div>

          <figure className="home-rix-fig" data-sift="">
            <div
              className={`home-cites${size}`}
              role="img"
              aria-label={t('home-rix-fig-label', {
                defaultValue:
                  '{{raw}} citations: {{independent}} independent, {{live}} of those live, {{carried}} from another field. Resonance {{score}}.',
                raw: n(res.raw),
                independent: n(res.independent),
                live: n(res.live),
                carried: n(res.carried),
                score: n(res.score),
              })}
            >
              {cites.map((c) => (
                <span key={c.id} className={`home-cite ${c.state}`}>
                  <i className="home-cite-dot" />
                  {c.state === 'is-carried' ? <i className="home-cite-dot home-cite-twin" /> : null}
                </span>
              ))}
            </div>
            <figcaption className="home-rix-key meta">
              <span>
                <i className="home-key home-key--on" aria-hidden="true" />
                {t('home-rix-key-counts', { defaultValue: 'Counts' })}
              </span>
              <span>
                <i className="home-key" aria-hidden="true" />
                {t('home-rix-key-dropped', { defaultValue: 'Dropped' })}
              </span>
              <span>
                <i className="home-key home-key--on" aria-hidden="true" />
                <i className="home-key home-key--on" aria-hidden="true" />
                {t('home-rix-key-carried', { defaultValue: 'Carried: counts twice' })}
              </span>
            </figcaption>
          </figure>
        </div>

        <div className="home-scene-foot home-rix-foot">
          <SceneDots count={count} />
          <div className="scene-rail" />
          {more}
        </div>
      </div>
    </Scene>
  );
}

/* ── 6. leading fellows ──────────────────────────────────────────────────── */

function Leaders() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const top = AUTHOR_RANKING.slice(0, 5);
  if (top.length === 0) return null;

  return (
    <section className="sec home-auth">
      <div className="wrap split">
        <div className="split-aside">
          <SecHead
            label={t('home-auth-label', { defaultValue: 'Leading authors' })}
            title={t('home-auth-title', { defaultValue: 'Ranked by how far their work travelled.' })}
            lede={t('home-auth-lede', {
              defaultValue: 'The h-index beside each name counts every citation. The r-index counts only the ones that resonated.',
            })}
          />
          <Link className="btn-text" to="/rmh-research/authors">
            {t('home-auth-all', { defaultValue: 'All authors' })} <Arrow />
          </Link>
        </div>
        <div className="split-main">
          <table className="home-auth-table" data-rv="rise">
            <thead>
              <tr>
                <th scope="col" className="home-auth-rank">
                  {t('home-auth-col-rank', { defaultValue: 'Rank' })}
                </th>
                <th scope="col">{t('home-auth-col-author', { defaultValue: 'Author' })}</th>
                <th scope="col" className="home-auth-field">
                  {t('home-auth-col-field', { defaultValue: 'Field' })}
                </th>
                <th scope="col" className="home-auth-n">
                  h
                </th>
                <th scope="col" className="home-auth-n">
                  r
                </th>
              </tr>
            </thead>
            <tbody>
              {top.map((m) => (
                <tr key={m.author.id}>
                  <td className="home-auth-rank">{roman(m.rank)}</td>
                  <td>
                    <Link className="home-auth-name" to="/rmh-research/authors/$authorId" params={{ authorId: m.author.id }}>
                      {m.author.name}
                    </Link>
                    <span className="home-auth-lab">{m.author.lab}</span>
                  </td>
                  <td className="home-auth-field">
                    <FieldChip field={m.author.field} />
                  </td>
                  <td className="home-auth-n num mute">{n(m.h)}</td>
                  <td className="home-auth-n home-auth-r num">{n(m.r)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}

/* ── 7. the academy, sections and reports ────────────────────────────────── */

function Plate() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <section className="sec sec--rule home-plate" aria-labelledby="home-plate-h">
      <div className="wrap home-plate-in">
        <SecHead
          label={t('home-plate-label', { defaultValue: 'The frontispiece' })}
          title={<span id="home-plate-h">{t('home-plate-title', { defaultValue: 'The sphere, engraved' })}</span>}
          lede={t('home-plate-lede', { defaultValue: 'Every plate in the cabinet is cut the same way: rings, meridians and a constant hand.' })}
        />
        <PlateReveal />
      </div>
    </section>
  );
}

function Sections() {
  const { t } = useTranslation('c-rmh-research');
  const academy = [
    {
      section: 'cabinet',
      name: t('nav-cabinet', { defaultValue: 'Cabinet of plates' }),
      desc: t('home-more-cabinet', { defaultValue: 'Twelve engraved plates, one for each field, with the figures they draw and the papers behind them.' }),
    },
    {
      section: 'academy',
      name: t('nav-academy', { defaultValue: 'The Academy' }),
      desc: t('home-more-academy', { defaultValue: 'The institute’s history, counted year by year from the archive itself.' }),
    },
    {
      section: 'methods',
      name: t('nav-methods', { defaultValue: 'Methods & review' }),
      desc: t('home-more-methods', { defaultValue: 'How a manuscript is refereed, admitted and measured, and the five rules every paper keeps.' }),
    },
  ];
  return (
    <section className="sec sec--rule home-more">
      <div className="wrap">
        <SecHead
          label={t('home-more-label', { defaultValue: 'Sections and reports' })}
          title={t('home-more-title', { defaultValue: 'Longer reads.' })}
        />
        <Assembly>
        <ul className="home-more-list">
          {academy.map((a) => (
            <li key={a.section} data-fx-build="">
              <SectionLink section={a.section} className="row home-more-row">
                <span className="home-more-kind meta">{t('home-more-kind-academy', { defaultValue: 'The academy' })}</span>
                <span className="home-more-text">
                  <span className="h3">{a.name}</span>
                  <span className="home-more-desc">{a.desc}</span>
                </span>
                <Arrow />
              </SectionLink>
            </li>
          ))}
          <li data-fx-build="">
            <Link className="row home-more-row" to="/rmh-research/psychology">
              <span className="home-more-kind meta">{t('home-more-kind-section', { defaultValue: 'Section' })}</span>
              <span className="home-more-text">
                <span className="h3">{t('nav-psychology', { defaultValue: 'Psychology' })}</span>
                <span className="home-more-desc">
                  {t('home-more-psychology', {
                    defaultValue: 'The published behavioural research behind how people use products, credited to the people who did it.',
                  })}
                </span>
              </span>
              <Arrow />
            </Link>
          </li>
          <li data-fx-build="">
            <a className="row home-more-row" href="/rmh-research/reports/optimization">
              <span className="home-more-kind meta">{t('home-more-kind-report', { defaultValue: 'Report' })}</span>
              <span className="home-more-text">
                <span className="h3">{t('footer-report-optimization', { defaultValue: 'Speed & Optimization' })}</span>
                <span className="home-more-desc">
                  {t('home-more-optimization', {
                    defaultValue: 'How the platform stays fast, from the first paint to the deploy, with every before and after number.',
                  })}
                </span>
              </span>
              <Arrow />
            </a>
          </li>
          <li data-fx-build="">
            <a className="row home-more-row" href="/rmh-research/reports/feature-leak">
              <span className="home-more-kind meta">{t('home-more-kind-report', { defaultValue: 'Report' })}</span>
              <span className="home-more-text">
                <span className="h3">{t('footer-report-feature-leak', { defaultValue: 'Feature Leak' })}</span>
                <span className="home-more-desc">
                  {t('home-more-feature-leak', {
                    defaultValue: 'A finding from the Office of Platform Integrity on where a competing product came from.',
                  })}
                </span>
              </span>
              <Arrow />
            </a>
          </li>
        </ul>
        </Assembly>
      </div>
      <CloseTunnel>
        <div className="home-close">
          <Seal label={t('seal-ring', { defaultValue: 'RMH RESEARCH · ACADEMIA SCIENTIARUM · QUO LONGIUS EO VERIUS · ' })} className="home-close-seal" />
          <p className="home-close-line">{t('home-close-line', { defaultValue: 'A result is worth what other people build on it.' })}</p>
          <Link className="btn btn--lg" to="/rmh-research/archive">
            {t('home-close-cta', { defaultValue: 'Enter the archive' })}
          </Link>
        </div>
      </CloseTunnel>
    </section>
  );
}
