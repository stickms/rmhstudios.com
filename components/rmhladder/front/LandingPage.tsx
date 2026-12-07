/**
 * RMH Ladder's front page (`/rmhladder`): the Carceri hero climbing the six rungs of the method, the live ledger,
 * the three figures the ladder stands on (in the dark vault), the desk's tools as numbered plates, and the close.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CarceriHero } from './CarceriHero';
import { Ledger, useLastRunLine, type LedgerData } from './Ledger';
import { Closing, SectionHead } from './shared';
import { Engrave } from '../motion/Engrave';
import { Plate, Rosette, roman } from '../site/ornament';
import { StairwellTunnel, StoneBand, SurveyBand } from './LandingFx';

function useHeroRungs() {
  const { t } = useTranslation('c-rmhladder');
  return [
    {
      name: t('landing.rung1.name', { defaultValue: 'Read the source' }),
      line: t('landing.rung1.line', {
        defaultValue: 'Greenhouse, Lever, Ashby, SmartRecruiters and Workday boards, read through their own job feeds.',
      }),
    },
    {
      name: t('landing.rung2.name', { defaultValue: 'Keep the early-career' }),
      line: t('landing.rung2.line', {
        defaultValue:
          'Internships, summer analyst classes, new-grad and rotational programmes. Director titles fall out.',
      }),
    },
    {
      name: t('landing.rung3.name', { defaultValue: 'Verify against the live page' }),
      line: t('landing.rung3.line', {
        defaultValue: 'A posting earns up to 100 points of evidence. Below 60 it goes to a person, not to you.',
      }),
    },
    {
      name: t('landing.rung4.name', { defaultValue: 'Rank for you' }),
      line: t('landing.rung4.line', {
        defaultValue: 'Programme, industry, freshness and deadline, then your watchlist, cities and keywords.',
      }),
    },
    {
      name: t('landing.rung5.name', { defaultValue: 'Climb your pipeline' }),
      line: t('landing.rung5.line', {
        defaultValue: 'Seven rungs from not applied to offer, with prep sheets, packets and referrals on the way.',
      }),
    },
    {
      name: t('landing.rung6.name', { defaultValue: 'Decide on evidence' }),
      line: t('landing.rung6.line', {
        defaultValue: 'Offers compared on annualised pay; your own funnel, response times and quiet applications.',
      }),
    },
  ];
}

function useFigures() {
  const { t } = useTranslation('c-rmhladder');
  return [
    {
      figure: t('landing.fig1.figure', { defaultValue: '2×' }),
      label: t('landing.fig1.label', { defaultValue: 'runs a day' }),
      line: t('landing.fig1.line', {
        defaultValue: 'At 11:00 and 23:00 UTC every source is read again, every listed posting rechecked.',
      }),
    },
    {
      figure: t('landing.fig2.figure', { defaultValue: '85' }),
      label: t('landing.fig2.label', { defaultValue: 'points to be called verified' }),
      line: t('landing.fig2.line', {
        defaultValue:
          'Out of 100: the official feed returned it, the title and company match, the US location, the apply button and the requisition ID are all there.',
      }),
    },
    {
      figure: t('landing.fig3.figure', { defaultValue: '30' }),
      label: t('landing.fig3.label', { defaultValue: 'days unseen, then retired' }),
      line: t('landing.fig3.line', {
        defaultValue:
          'A posting no board has shown for thirty days leaves the ladder, even if nobody took the page down.',
      }),
    },
  ];
}

function useTools() {
  const { t } = useTranslation('c-rmhladder');
  return [
    {
      to: '/rmhladder/jobs',
      name: t('landing.tool.jobs.name', { defaultValue: 'The job board' }),
      line: t('landing.tool.jobs.line', {
        defaultValue:
          'Filter by programme, city and pay floor; sort by relevance, posting date, deadline or pay; save a search to come back to.',
      }),
    },
    {
      to: '/rmhladder/pipeline',
      name: t('landing.tool.pipeline.name', { defaultValue: 'The pipeline ladder' }),
      line: t('landing.tool.pipeline.line', {
        defaultValue:
          'Every application on its rung, with notes, dates, the resume version you sent and a prep sheet per interview.',
      }),
    },
    {
      to: '/rmhladder/resume',
      name: t('landing.tool.resume.name', { defaultValue: 'Resume review' }),
      line: t('landing.tool.resume.line', {
        defaultValue:
          'Contact details are redacted before any model reads it; files are encrypted; matching waits for your confirmation.',
      }),
    },
    {
      to: '/rmhladder/referrals',
      name: t('landing.tool.referrals.name', { defaultValue: 'The referral board' }),
      line: t('landing.tool.referrals.line', {
        defaultValue:
          'Members who work somewhere offer to refer; members applying there ask. Interview reports sit beside them.',
      }),
    },
    {
      to: '/rmhladder/offers',
      name: t('landing.tool.offers.name', { defaultValue: 'Offer comparison' }),
      line: t('landing.tool.offers.line', {
        defaultValue:
          'Base, bonus, sign-on, equity and paid time off side by side, every figure annualised so a stipend and a salary compare.',
      }),
    },
    {
      to: '/rmhladder/insights',
      name: t('landing.tool.insights.name', { defaultValue: 'Insights' }),
      line: t('landing.tool.insights.line', {
        defaultValue:
          'Your funnel, weeks to a first response, what works by programme and source, and which applications went quiet.',
      }),
    },
  ] as const;
}

export function LandingPage({ data }: { data: LedgerData | null }) {
  const { t } = useTranslation('c-rmhladder');
  const rungs = useHeroRungs();
  const figures = useFigures();
  const tools = useTools();
  const lastRun = useLastRunLine(data?.overview.lastRun ?? null);

  return (
    <div className="lx-front">
      <CarceriHero
        kicker={t('landing.kicker', { defaultValue: 'Tav. I — The verified ladder' })}
        title={t('landing.title', { defaultValue: 'Every rung, verified.' })}
        lede={t('landing.lede', {
          defaultValue:
            'RMH Ladder reads internship, new-grad and early-career postings straight from company hiring systems twice a day, checks each one against its live page, and ranks what survives for you. No reposts, no expired ghosts, no senior roles dressed as entry level.',
        })}
        actions={
          <>
            <Link to="/rmhladder/jobs" className="lx-btn" data-variant="primary">
              {t('cta.browse', { defaultValue: 'Browse verified jobs' })}
            </Link>
            <Link to="/rmhladder/$page" params={{ page: 'how-it-works' }} className="lx-btn">
              {t('cta.how', { defaultValue: 'How the ladder is built' })}
            </Link>
          </>
        }
        status={data ? lastRun : undefined}
        rungsLabel={t('landing.rungsLabel', { defaultValue: 'The six rungs of the method' })}
        rungs={rungs}
      />

      <Engrave as="section" className="lx-band" aria-labelledby="lx-ledger-title">
        <SectionHead
          numeral="II"
          id="lx-ledger-title"
          title={t('landing.ledger.title', { defaultValue: 'The ledger, today' })}
          line={t('landing.ledger.line', {
            defaultValue: 'Counted from the verified catalogue at the moment this page was printed.',
          })}
        />
        <Plate numeral="Tav. II">
          {data ? (
            <Ledger data={data} />
          ) : (
            <p className="lx-ledger__run">
              {t('landing.ledger.unavailable', {
                defaultValue: 'The ledger could not be read just now. The jobs list will have it as soon as it can.',
              })}
            </p>
          )}
        </Plate>
      </Engrave>

      <SurveyBand />

      <Engrave as="section" className="lx-band lx-vault" aria-labelledby="lx-figures-title">
        <SectionHead
          numeral="III"
          id="lx-figures-title"
          title={t('landing.figures.title', { defaultValue: 'Three numbers hold it up' })}
        />
        <ul className="lx-figures">
          {figures.map((f) => (
            <li key={f.label} className="lx-figure" data-rise>
              <Rosette className="lx-figure__rosette" />
              <p className="lx-figure__num">{f.figure}</p>
              <p className="lx-figure__label">{f.label}</p>
              <p className="lx-figure__line">{f.line}</p>
            </li>
          ))}
        </ul>
        <StoneBand />
        <p className="lx-vault__more" data-rise>
          <Link to="/rmhladder/$page" params={{ page: 'how-it-works' }} className="lx-link">
            {t('landing.figures.more', { defaultValue: 'Read every rule the pipeline applies' })}
          </Link>
        </p>
      </Engrave>

      <Engrave as="section" className="lx-band" aria-labelledby="lx-tools-title">
        <SectionHead
          numeral="IV"
          id="lx-tools-title"
          title={t('landing.tools.title', { defaultValue: 'What you climb with' })}
          line={t('landing.tools.line', {
            defaultValue: 'The board is public. The desk is yours once you sign in, and only you can see it.',
          })}
        />
        <ol className="lx-tools">
          {tools.map((tool, i) => (
            <li key={tool.to} data-rise>
              <Link to={tool.to} className="lx-tool">
                <span className="lx-tool__num" aria-hidden>
                  {roman(i + 1)}
                </span>
                <span className="lx-tool__name">{tool.name}</span>
                <span className="lx-tool__line">{tool.line}</span>
              </Link>
            </li>
          ))}
        </ol>
      </Engrave>

      <StairwellTunnel>
        <Closing
          title={t('landing.close.title', { defaultValue: 'Begin the ascent' })}
          line={t('landing.close.line', {
            defaultValue:
              'The board is open to everyone. Sign in to keep a pipeline, a resume, alerts and offers of your own.',
          })}
        />
      </StairwellTunnel>
    </div>
  );
}
