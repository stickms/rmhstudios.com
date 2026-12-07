/** Open problems: what nobody has solved, the co-scientist included, and what it can contribute to each. */
import { useTranslation } from 'react-i18next';
import type { CitationId } from '../data/citations';
import { usePageMotion } from '../motion/usePageMotion';
import { PlateFrame, roman } from '../ornament';
import { Cite, NextPlates, PageHero, SectionHead } from '../shared';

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
  const { t } = useTranslation('c-deeplink');
  const problems = useProblems();
  const scope = usePageMotion<HTMLDivElement>();
  return (
    <div ref={scope} className="dl-page dl-open">
      <PageHero
        plate={t('open.plate', { defaultValue: 'Plate IX' })}
        label={t('open.label', { defaultValue: 'Terra incognita' })}
        title={t('open.title', { defaultValue: 'Open problems' })}
        lede={t('open.lede', {
          defaultValue: 'The edges of the map. None of these is solved, by the co-scientist or anyone else; each says what it can usefully do in the meantime.',
        })}
      />
      <section className="dl-section dl-wrap" aria-labelledby="dl-open-list">
        <SectionHead id="dl-open-list" label={t('open.list-label', { defaultValue: 'Eight problems' })} title={t('open.list-title', { defaultValue: 'Unsolved' })} />
        <ol className="dl-problems">
          {problems.map((p, i) => (
            <PlateFrame key={p.id} as="li" className="dl-problem dl-rise">
              <p className="dl-sc dl-cap-num">{roman(i + 1)}</p>
              <h3 className="dl-cap-name">{p.title}</h3>
              <p>{p.why}</p>
              <p className="dl-problem-co">
                <span className="dl-sc">{t('open.co-label', { defaultValue: 'What the co-scientist does' })}</span> {p.co}
              </p>
              <p className="dl-method-cites">
                {p.cites.map((c, k) => (
                  <span key={c}>
                    {k ? ' · ' : ''}
                    <Cite id={c} />
                  </span>
                ))}
              </p>
            </PlateFrame>
          ))}
        </ol>
      </section>
      <NextPlates
        links={[
          {
            to: '/deeplink/ethics',
            label: t('open.next-ethics', { defaultValue: 'Ethics and neuro-rights' }),
            line: t('open.next-ethics-line', { defaultValue: 'The problems that are not technical.' }),
          },
          {
            to: '/deeplink/charter',
            label: t('open.next-charter', { defaultValue: 'Charter' }),
            line: t('open.next-charter-line', { defaultValue: 'What RMH Deeplink commits to.' }),
          },
        ]}
      />
    </div>
  );
}
