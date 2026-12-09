/**
 * Open problems: what nobody has solved, the co-scientist included, and what it can contribute to each. Eight cards, one
 * material (a vellum face under a lapis field that holds its foil numeral), two to a row from 1000px and one column
 * below, none of them sticky. "Unsolved" is stamped once on the title band and written on every card.
 */
import { useTranslation } from 'react-i18next';
import type { CitationId } from '../data/citations';
import { Cite, DlLink } from '../shared';
import { TitleBand } from '../pieces';
import { plateNumeral } from '../palette';

interface Problem {
  id: string;
  title: string;
  why: string;
  co: string;
  cites: CitationId[];
}

function useProblems(): Problem[] {
  const { t } = useTranslation('c-deeplink');
  return [
    {
      id: 'stability',
      title: t('open.stability.title', { defaultValue: 'Decoders that stay calibrated for months' }),
      why: t('open.stability.why', {
        defaultValue:
          'Recorded units change from day to day. Aligning latent spaces and recalibrating during use help, but how long a decoder can run without supervision, and how to know when it has drifted too far, are open.',
      }),
      co: t('open.stability.co', { defaultValue: 'Simulates drift models fitted to a lab’s own data and compares recalibration schedules before anyone uses them.' }),
      cites: ['chestek2011', 'sussillo2016', 'gallego2020', 'degenhart2020'],
    },
    {
      id: 'offline-online',
      title: t('open.offline-online.title', { defaultValue: 'Predicting online performance from offline data' }),
      why: t('open.offline-online.why', {
        defaultValue: 'Offline metrics rank decoders poorly for closed-loop use, because the user adapts. There is no agreed offline proxy.',
      }),
      co: t('open.offline-online.co', { defaultValue: 'Runs simulated-user evaluations alongside offline ones and reports where they disagree.' }),
      cites: ['cunningham2011', 'shenoy2014'],
    },
    {
      id: 'metrics',
      title: t('open.metrics.title', { defaultValue: 'Metrics that compare across studies' }),
      why: t('open.metrics.why', {
        defaultValue:
          'Information transfer rates depend on assumptions that rarely hold and on what time is counted. Studies report different metrics on different tasks, so comparisons across them are fragile.',
      }),
      co: t('open.metrics.co', { defaultValue: 'Reports several metrics with their assumptions, and recomputes published ones where the paper gives enough to do so.' }),
      cites: ['thompson2014', 'yuan2013'],
    },
    {
      id: 'benchmarks',
      title: t('open.benchmarks.title', { defaultValue: 'Benchmarks that predict use' }),
      why: t('open.benchmarks.why', {
        defaultValue: 'Public benchmarks for neural latent models exist; whether a better score means a better interface is not established.',
      }),
      co: t('open.benchmarks.co', { defaultValue: 'Treats benchmark results as one input to a decoder choice, never the decision.' }),
      cites: ['pei2021', 'glaser2020'],
    },
    {
      id: 'small-data',
      title: t('open.small-data.title', { defaultValue: 'Learning from very few sessions' }),
      why: t('open.small-data.why', {
        defaultValue: 'Each participant contributes limited data, and large models need a great deal. Transfer across sessions and people is promising and unsettled.',
      }),
      co: t('open.small-data.co', { defaultValue: 'Recommends the simplest model the data support and estimates, by simulation, how much data a larger one would need.' }),
      cites: ['varoquaux2018', 'pandarinath2018'],
    },
    {
      id: 'sorting',
      title: t('open.sorting.title', { defaultValue: 'Ground truth for spike sorting' }),
      why: t('open.sorting.why', {
        defaultValue: 'Sorters disagree, and real recordings rarely come with known spike times. Validation leans on simulations and on rare paired recordings.',
      }),
      co: t('open.sorting.co', { defaultValue: 'Checks whether a result depends on the sorter by repeating it with another sorter and with unsorted threshold crossings.' }),
      cites: ['buccino2020', 'rey2015'],
    },
    {
      id: 'privacy',
      title: t('open.privacy.title', { defaultValue: 'Privacy for neural data' }),
      why: t('open.privacy.why', {
        defaultValue: 'What neural recordings can reveal beyond their task is not fully known, so it is hard to say what releasing them risks.',
      }),
      co: t('open.privacy.co', { defaultValue: 'Works on the minimum derived data a question needs, and proposes privacy-preserving aggregates where they suffice.' }),
      cites: ['ienca2017', 'dwork2014'],
    },
    {
      id: 'self-check',
      title: t('open.self-check.title', { defaultValue: 'Auditing the co-scientist itself' }),
      why: t('open.self-check.why', {
        defaultValue:
          'An AI that writes analyses can also write plausible mistakes. How to verify its work efficiently, and how much to trust its literature summaries, are open questions for any AI research assistant.',
      }),
      co: t('open.self-check.co', { defaultValue: 'Emits code, seeds and logs for every number, so a human can rerun any result, and links every citation for checking.' }),
      cites: ['gebru2021', 'mitchell2019'],
    },
  ];
}

export function OpenProblemsPage() {
  const { t, i18n } = useTranslation('c-deeplink');
  const problems = useProblems();
  const total = problems.length;
  return (
    <div className="op">
      <TitleBand
        className="op-head"
        size="xl"
        title={t('open.title', { defaultValue: 'Open problems' })}
        eyebrow={t('open.kicker-cards', { defaultValue: 'Eight cards, none of them closed' })}
        lede={t('open.lede-cards', {
          defaultValue: 'None of these is solved, by the co-scientist or anyone else. Each card says why it is hard and what the co-scientist can usefully do in the meantime.',
        })}
      >
        <p className="op-stamp dl-sc">{t('open.stamp', { defaultValue: 'Unsolved' })}</p>
      </TitleBand>

      <ol className="op-deck">
        {problems.map((p, i) => (
          <li key={p.id} id={`p-${p.id}`} className="op-sheet dl-plate" data-dl-leaf="vellum">
            <a
              className="op-strip"
              href={`#p-${p.id}`}
              aria-label={t('open.back', { defaultValue: 'Back to problem {{n}}: {{title}}', n: i + 1, title: p.title })}
            >
              <span className="op-num dl-foil-text" aria-hidden="true">
                {plateNumeral(i + 1, i18n.language)}
              </span>
              <span className="op-count">{t('open.count', { defaultValue: '{{n}} of {{total}}', n: i + 1, total })}</span>
            </a>
            <div className="op-body">
              <p className="op-unsolved dl-sc">{t('open.stamp', { defaultValue: 'Unsolved' })}</p>
              <div className="op-text">
                <h2 className="op-h2">{p.title}</h2>
                <div className="op-cols">
                  <section>
                    <h3 className="op-h3">{t('open.why-label', { defaultValue: 'Why it is hard' })}</h3>
                    <p>{p.why}</p>
                  </section>
                  <section>
                    <h3 className="op-h3">{t('open.co-label-2', { defaultValue: 'What the co-scientist can do' })}</h3>
                    <p>{p.co}</p>
                  </section>
                </div>
                <div className="op-papers">
                  <span className="op-dots" aria-hidden="true">
                    {p.cites.map((c) => (
                      <i key={c} />
                    ))}
                  </span>
                  <p className="op-papers-label">
                    {t('open.papers', { defaultValue: '{{n}} papers bear on this', n: p.cites.length })}:{' '}
                    {p.cites.map((c, k) => (
                      <span key={c}>
                        {k ? ' · ' : ''}
                        <Cite id={c} />
                      </span>
                    ))}
                  </p>
                </div>
              </div>
            </div>
          </li>
        ))}
      </ol>

      <nav className="op-foot" aria-label={t('next.label', { defaultValue: 'Where to go next' })}>
        <DlLink to="/deeplink/ethics">{t('open.next-ethics', { defaultValue: 'Ethics and neuro-rights' })}</DlLink>
        <DlLink to="/deeplink/charter">{t('open.next-charter', { defaultValue: 'Charter' })}</DlLink>
      </nav>
    </div>
  );
}
