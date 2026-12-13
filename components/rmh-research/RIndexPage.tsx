/**
 * /rmh-research/r-index: what the r-index counts, shown on a worked example the rules compute in the browser
 * (`lib/rmh-research/r-index.ts`, the same rules the live measurement applies), how the live version reads
 * OpenAlex, and a search to measure anyone.
 */
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { analyseCitations, CARRIED_WEIGHT, classifyCitation, GRACE_YEARS, type CitationKind } from '@/lib/rmh-research/r-index';
import type { Paper } from '@/lib/rmh-research/types';
import { Trail } from './chrome';
import { ArrowIcon } from './icons';
import { SearchBox } from './SearchBox';

const p = (id: string, year: number, authors: string[], field: string, refs: string[] = []): Paper => ({ id, year, authors, field, refs });

/**
 * One paper, P0, and the seven papers that cite it, with the papers that cite those. Labels only: the example is
 * about the rules, not about anyone.
 */
const EXAMPLE: Paper[] = [
  p('P0', 2016, ['a', 'b'], 'biology'),
  p('C1', 2018, ['b'], 'biology', ['P0']),
  p('C2', 2018, ['c'], 'biology', ['P0']),
  p('C3', 2017, ['d'], 'biology', ['P0']),
  p('C4', 2019, ['f'], 'physics', ['P0']),
  p('C5', 2026, ['h'], 'biology', ['P0']),
  p('C6', 2019, ['i'], 'economics', ['P0']),
  p('C7', 2020, ['a', 'k'], 'biology', ['P0']),
  p('D1', 2020, ['e'], 'biology', ['C2']),
  p('D2', 2021, ['g'], 'physics', ['C4']),
  p('D3', 2022, ['i'], 'economics', ['C6']),
];

function useExample() {
  const analysis = analyseCitations(EXAMPLE);
  const root = EXAMPLE[0] as Paper;
  const citing = (analysis.citedBy.get('P0') ?? []).slice().sort((x, y) => x.id.localeCompare(y.id));
  const rows = citing.map((c) => ({ paper: c, kind: classifyCitation(c, root, analysis) }));
  const res = analysis.resonance.get('P0') ?? { raw: 0, independent: 0, live: 0, carried: 0, score: 0 };
  return { rows, res };
}

export default function RIndexPage() {
  const { t } = useTranslation('c-rmh-research');
  const { rows, res } = useExample();
  const verdict = (k: CitationKind) => {
    switch (k) {
      case 'self':
        return t('rr-rx-self', { defaultValue: 'Set aside (shared author)' });
      case 'dead':
        return t('rr-rx-dead', { defaultValue: 'Set aside (never built on)' });
      case 'live':
        return t('rr-rx-live', { defaultValue: 'Counts once' });
      case 'carried':
        return t('rr-rx-carried', { defaultValue: 'Counts twice, from another field' });
    }
  };
  const field = (f: string) => {
    switch (f) {
      case 'biology':
        return t('rr-rx-f-bio', { defaultValue: 'Biology' });
      case 'physics':
        return t('rr-rx-f-phys', { defaultValue: 'Physics' });
      default:
        return t('rr-rx-f-econ', { defaultValue: 'Economics' });
    }
  };
  const stages = [
    { k: t('rr-ri-raw', { defaultValue: 'Citations' }), n: res.raw },
    { k: t('rr-rx-independent', { defaultValue: 'Independent' }), n: res.independent },
    { k: t('rr-ri-live', { defaultValue: 'Resonant' }), n: res.live },
    { k: t('rr-ri-score', { defaultValue: 'Score' }), n: res.score },
  ];

  return (
    <div className="rr-wrap rx">
      <header className="rr-pagehead">
        <Trail steps={[{ label: t('rr-nav-r-index', { defaultValue: 'The r‑index' }) }]} />
        <h1 className="rr-display rx-title">
          {t('rr-rx-title', { defaultValue: 'The r‑index' })}
        </h1>
        <p className="rr-lede">
          {t('rr-rx-lede', {
            defaultValue:
              'A researcher has r-index r when r of their papers each have a score of at least r. The score keeps only the citations that resonate.',
          })}
        </p>
        <div className="rx-find">
          <p className="rr-label">{t('rr-rx-find', { defaultValue: 'Measure anyone' })}</p>
          <SearchBox keep={{ kind: 'authors' }} />
        </div>
      </header>

      <section className="rr-section--tight" aria-labelledby="rx-rules">
        <h2 id="rx-rules" className="rr-h2">
          {t('rr-rx-rules', { defaultValue: 'Three rules' })}
        </h2>
        <ol className="rx-rules">
          <li className="rr-panel">
            <span className="rr-label">01</span>
            <h3 className="rr-h3">{t('rr-rx-r1', { defaultValue: 'Independent' })}</h3>
            <p>{t('rr-rx-r1-body', { defaultValue: 'A citation from a paper that shares an author with the cited one is set aside.' })}</p>
          </li>
          <li className="rr-panel">
            <span className="rr-label">02</span>
            <h3 className="rr-h3">{t('rr-rx-r2', { defaultValue: 'Built on' })}</h3>
            <p>
              {t('rr-rx-r2-body', {
                defaultValue:
                  'The citing paper must itself have been cited by someone outside its own authors, or be from the last {{n}} years, too recent to have been.',
                n: GRACE_YEARS,
              })}
            </p>
          </li>
          <li className="rr-panel">
            <span className="rr-label">03</span>
            <h3 className="rr-h3">{t('rr-rx-r3', { defaultValue: 'Carried' })}</h3>
            <p>
              {t('rr-rx-r3-body', {
                defaultValue: 'A resonant citation from another field counts {{n}} times. The work travelled.',
                n: CARRIED_WEIGHT,
              })}
            </p>
          </li>
        </ol>
      </section>

      <section className="rr-section--tight" aria-labelledby="rx-example">
        <header className="rr-sechead">
          <p className="rr-label">{t('rr-rx-example-label', { defaultValue: 'Worked example' })}</p>
          <h2 id="rx-example" className="rr-h2">
            {t('rr-rx-example', { defaultValue: 'One paper, seven citations' })}
          </h2>
        </header>
        <ol className="rx-stages" aria-label={t('rr-rx-stages', { defaultValue: 'From citations to score' })}>
          {stages.map((s, i) => (
            <li key={s.k} className="rx-stage" data-rr-in style={{ ['--i' as string]: i }}>
              <span className="rr-label">{s.k}</span>
              <span className="rr-big-num">{s.n}</span>
            </li>
          ))}
        </ol>
        <div className="rr-table-wrap" role="region" tabIndex={0} aria-label={t('rr-rx-table', { defaultValue: 'The seven papers that cite P0, and what each is worth' })}>
          <table className="rx-table">
            <caption className="rr-vh">{t('rr-rx-table', { defaultValue: 'The seven papers that cite P0, and what each is worth' })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('rr-rx-citing', { defaultValue: 'Citing paper' })}</th>
                <th scope="col">{t('rr-rx-year', { defaultValue: 'Year' })}</th>
                <th scope="col">{t('rr-sr-field', { defaultValue: 'Field' })}</th>
                <th scope="col">{t('rr-rx-verdict', { defaultValue: 'Worth' })}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(({ paper, kind }) => (
                <tr key={paper.id} data-kind={kind}>
                  <th scope="row" className="rr-num">
                    {paper.id}
                  </th>
                  <td className="rr-num">{paper.year}</td>
                  <td>{field(paper.field)}</td>
                  <td>
                    <span className="rx-verdict">
                      <span className="rx-mark" aria-hidden="true">
                        {kind === 'self' || kind === 'dead' ? '×' : kind === 'carried' ? '+2' : '+1'}
                      </span>
                      {verdict(kind)}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="rr-prose rx-note">
          {t('rr-rx-example-note', {
            defaultValue:
              'C6 was cited once, by its own author, so it was never built on. C5 is the newest paper in the example, too recent to have been built on, so it gets the benefit of the doubt. P0 has seven citations and a score of four.',
          })}
        </p>
      </section>

      <section className="rr-section--tight rx-live" aria-labelledby="rx-live">
        <h2 id="rx-live" className="rr-h2">
          {t('rr-rx-live-title', { defaultValue: 'Measured from live data' })}
        </h2>
        <div className="rr-prose">
          <p>
            {t('rr-rx-live-1', {
              defaultValue:
                'For each paper, OpenAlex counts the citing papers that share none of its authors, split by the citing paper’s field. It adds two counts, citing papers that have themselves been cited and recent ones still in their grace years. Papers are read most cited first, and the run stops when no remaining paper could raise r.',
            })}
          </p>
          <p>
            {t('rr-rx-live-2', {
              defaultValue:
                'One rule is looser than in the example. A citing paper counts as built on when anyone has cited it, since OpenAlex cannot cheaply tell whether that later citation was independent too. Results are kept for 30 days.',
            })}
          </p>
        </div>
        <Link to="/rmh-research/authors" className="rr-btn">
          {t('rr-home-r-register', { defaultValue: 'The register' })}
          <ArrowIcon />
        </Link>
      </section>
    </div>
  );
}
