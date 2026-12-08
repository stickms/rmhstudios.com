/**
 * RMH Ladder's front page (`/rmhladder`): the board in the hall. The first screen is today's verified postings as a
 * departure board that re-reads itself when a run lands; below it, on the same dark ground, the six steps a row takes
 * to get there, the three numbers the pipeline stands on, and the desk's six tools as a plain index.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Board, BigCount, NextRun } from './Board';
import { useLastRunLine, type LedgerData } from './ledger-data';

function useMethod() {
  const { t } = useTranslation('c-rmhladder');
  return [
    {
      id: 'sources',
      name: t('landing.rung1.name', { defaultValue: 'Read the source' }),
      line: t('landing.rung1.line', {
        defaultValue: 'Greenhouse, Lever, Ashby, SmartRecruiters and Workday boards, read through their own job feeds.',
      }),
    },
    {
      id: 'early-career',
      name: t('landing.rung2.name', { defaultValue: 'Keep the early-career' }),
      line: t('landing.rung2.line', {
        defaultValue:
          'Internships, summer analyst classes, new-grad and rotational programmes. Director titles fall out.',
      }),
    },
    {
      id: 'verify',
      name: t('landing.rung3.name', { defaultValue: 'Verify against the live page' }),
      line: t('landing.rung3.line', {
        defaultValue: 'A posting earns up to 100 points of evidence. Below 60 it goes to a person, not to you.',
      }),
    },
    {
      id: 'rank',
      name: t('landing.rung4.name', { defaultValue: 'Rank for you' }),
      line: t('landing.rung4.line', {
        defaultValue: 'Programme, industry, freshness and deadline, then your watchlist, cities and keywords.',
      }),
    },
    {
      id: null,
      name: t('landing.rung5.name', { defaultValue: 'Climb your pipeline' }),
      line: t('landing.rung5.line', {
        defaultValue: 'Seven rungs from not applied to offer, with prep sheets, packets and referrals on the way.',
      }),
    },
    {
      id: null,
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

const pad2 = (n: number) => String(n).padStart(2, '0');

export function LandingPage({ data }: { data: LedgerData | null }) {
  const { t } = useTranslation('c-rmhladder');
  const { t: ts } = useTranslation('site');
  const method = useMethod();
  const figures = useFigures();
  const tools = useTools();
  const lastRun = useLastRunLine(data?.overview.lastRun ?? null);
  const o = data?.overview;

  const counts: { label: string; value: number; to?: string }[] = [
    { label: ts('ladder-stat-new', { defaultValue: 'New this week' }), value: o?.newThisWeek ?? 0 },
    { label: ts('ladder-stat-verified', { defaultValue: 'Verified active' }), value: o?.verifiedActive ?? 0 },
    { label: ts('ladder-stat-expiring', { defaultValue: 'Expiring soon' }), value: o?.expiringSoon ?? 0 },
  ];
  if (data?.isAdmin) {
    counts.push({
      label: ts('ladder-stat-review', { defaultValue: 'Open review' }),
      value: o?.openReviewTasks ?? 0,
      to: '/rmhladder/review',
    });
  } else if (data?.isAuthenticated) {
    counts.push({ label: ts('ladder-stat-saved', { defaultValue: 'Saved jobs' }), value: o?.savedCount ?? 0 });
  }

  return (
    <div className="lxp-board">
      <div className="lxb-hall" data-ground="board">
        <section className="lxb-head" aria-labelledby="lxb-title">
          <div className="lxb-head__copy">
            <p className="lxb-label">
              {t('board.kicker', { defaultValue: 'Verified early-career roles · United States' })}
            </p>
            <h1 id="lxb-title" className="lxb-title">
              {t('landing.title', { defaultValue: 'Every rung, verified.' })}
            </h1>
            <p className="lxb-lede">
              {t('landing.lede', {
                defaultValue:
                  'RMH Ladder reads internship, new-grad and early-career postings straight from company hiring systems twice a day, checks each one against its live page, and ranks what survives for you. No reposts, no expired ghosts, no senior roles dressed as entry level.',
              })}
            </p>
            <div className="lxb-actions">
              <Link to="/rmhladder/jobs" className="lxb-btn" data-primary>
                {t('cta.browse', { defaultValue: 'Browse verified jobs' })}
              </Link>
              <Link to="/rmhladder/$page" params={{ page: 'how-it-works' }} className="lxb-btn">
                {t('cta.how', { defaultValue: 'How the ladder is built' })}
              </Link>
            </div>
          </div>
          <aside
            className="lxb-head__run"
            aria-label={t('board.runLabel', { defaultValue: 'The next run and today’s counts' })}
          >
            <p className="lxb-label">{t('board.next.label', { defaultValue: 'Next run in · hours : minutes' })}</p>
            <NextRun />
            <p className="lxb-fine">{t('board.next.at', { defaultValue: 'Runs at 11:00 and 23:00 UTC' })}</p>
            <dl className="lxb-counts">
              {counts.map((c) => (
                <div key={c.label} className="lxb-counts__item">
                  <dt>
                    {c.to ? (
                      <Link to={c.to} className="lxb-link-inline">
                        {c.label}
                      </Link>
                    ) : (
                      c.label
                    )}
                  </dt>
                  <dd>
                    <BigCount value={c.value} />
                    <span className="sr-only">{c.value}</span>
                  </dd>
                </div>
              ))}
            </dl>
            <p className="lxb-fine lxb-fine--run">
              {data
                ? lastRun
                : t('board.unavailable.short', { defaultValue: 'The last run could not be read just now' })}
            </p>
          </aside>
        </section>

        <section className="lxb-boardwrap" aria-label={t('board.label', { defaultValue: 'The board' })}>
          <Board data={data} />
        </section>
      </div>

      <div className="lxb-paper" data-ground="paper">
        <section className="lxb-band lxb-method" aria-labelledby="lxb-method-title">
          <h2 id="lxb-method-title" className="lxb-label lxb-band__label">
            {t('board.method.title', { defaultValue: 'How a row gets on the board' })}
          </h2>
          <ol className="lxb-steps">
            {method.map((m, i) => (
              <li key={m.name} className="lxb-step">
                {m.id ? (
                  <Link to="/rmhladder/$page" params={{ page: 'how-it-works' }} hash={m.id} className="lxb-step__link">
                    <StepBody n={pad2(i + 1)} name={m.name} line={m.line} />
                  </Link>
                ) : (
                  <Link to="/rmhladder/$page" params={{ page: 'rungs' }} className="lxb-step__link">
                    <StepBody n={pad2(i + 1)} name={m.name} line={m.line} />
                  </Link>
                )}
              </li>
            ))}
          </ol>
        </section>

        <section className="lxb-band lxb-figures" aria-labelledby="lxb-figures-title">
          <h2 id="lxb-figures-title" className="lxb-label lxb-band__label">
            {t('landing.figures.title', { defaultValue: 'Three numbers hold it up' })}
          </h2>
          <ul className="lxb-fig">
            {figures.map((f) => (
              <li key={f.label}>
                <p className="lxb-fig__num">{f.figure}</p>
                <p className="lxb-fig__label">{f.label}</p>
                <p className="lxb-fig__line">{f.line}</p>
              </li>
            ))}
          </ul>
          <p className="lxb-more">
            <Link to="/rmhladder/$page" params={{ page: 'how-it-works' }} className="lxb-link-inline">
              {t('landing.figures.more', { defaultValue: 'Read every rule the pipeline applies' })}
            </Link>
          </p>
        </section>

        <section className="lxb-band lxb-desk" aria-labelledby="lxb-desk-title">
          <h2 id="lxb-desk-title" className="lxb-label lxb-band__label">
            {t('landing.tools.title', { defaultValue: 'What you climb with' })}
          </h2>
          <p className="lxb-desk__lede">
            {t('landing.tools.line', {
              defaultValue: 'The board is public. The desk is yours once you sign in, and only you can see it.',
            })}
          </p>
          <ol className="lxb-tools">
            {tools.map((tool, i) => (
              <li key={tool.to}>
                <Link to={tool.to} className="lxb-tool">
                  <span className="lxb-tool__n" aria-hidden>
                    {pad2(i + 1)}
                  </span>
                  <span className="lxb-tool__name">{tool.name}</span>
                  <span className="lxb-tool__line">{tool.line}</span>
                  <span className="lxb-tool__go" aria-hidden>
                    →
                  </span>
                </Link>
              </li>
            ))}
          </ol>
        </section>
      </div>
    </div>
  );
}

function StepBody({ n, name, line }: { n: string; name: string; line: string }) {
  return (
    <>
      <span className="lxb-step__n" aria-hidden>
        {n}
      </span>
      <span className="lxb-step__name">{name}</span>
      <span className="lxb-step__line">{line}</span>
    </>
  );
}
