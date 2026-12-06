/**
 * How it works (`/rmhladder/how-it-works`): the pipeline in seven steps beside the pinned Scala Regia figure. The
 * figures quoted here are the pipeline's own constants (lib/rmhladder/verification.ts, scoring.ts,
 * classifiers/early-career.ts, pipeline/expire-stale.ts, scheduler.ts); the tests in
 * `components/rmhladder/__tests__/front-pages.test.tsx` hold the two tables to those files.
 */
import { useTranslation } from 'react-i18next';
import { PageHead, Closing } from './shared';
import { PinnedStair, type StairStep } from './PinnedStair';
import { CrewBand, EvidenceScale, VerdictChapters } from './HowFx';

/** Evidence points a posting can earn (lib/rmhladder/verification.ts, computeVerification). */
export const EVIDENCE_POINTS = {
  officialFeed: 40,
  pageOnly: 20,
  title: 15,
  company: 10,
  us: 15,
  apply: 10,
  requisition: 5,
  noClosedLanguage: 5,
} as const;

/** Base relevance weights (lib/rmhladder/scoring.ts, DEFAULT_RELEVANCE_RULES and computeUserBoost). */
export const RELEVANCE_POINTS = {
  us: 20,
  remoteUs: 15,
  summerAnalyst: 30,
  internship: 25,
  targetCompany: 20,
  recent: 15,
  deadline: 10,
  watchlist: 20,
  city: 10,
} as const;

function useSteps(): StairStep[] {
  const { t } = useTranslation('c-rmhladder');
  const P = EVIDENCE_POINTS;
  const R = RELEVANCE_POINTS;
  return [
    {
      id: 'sources',
      title: t('how.s1.title', { defaultValue: 'Read the boards at the source' }),
      body: (
        <>
          <p>
            {t('how.s1.p1', {
              defaultValue:
                'Each company on the ladder is tied to the system it hires through. Greenhouse, Lever, Ashby and SmartRecruiters publish job feeds; Workday career sites are read through the same endpoints their own pages call. Anything else gets a careful generic reader.',
            })}
          </p>
          <ul className="lx-ticks">
            <li>{t('how.s1.li1', { defaultValue: 'Runs at 11:00 and 23:00 UTC, every day.' })}</li>
            <li>
              {t('how.s1.li2', {
                defaultValue:
                  'robots.txt is obeyed. A page that refuses readers is kept for a person to check, never scraped.',
              })}
            </li>
            <li>
              {t('how.s1.li3', {
                defaultValue:
                  'Each source is probed first, so a board that moved or broke is flagged for an admin, not silently emptied.',
              })}
            </li>
          </ul>
        </>
      ),
    },
    {
      id: 'early-career',
      title: t('how.s2.title', { defaultValue: 'Keep only the first rungs' }),
      body: (
        <>
          <p>
            {t('how.s2.p1', {
              defaultValue:
                'A classifier reads the title and description for early-career signals — summer analyst, internship, new grad, rotational programme, class of 2027 — and phrases in the title count double. It answers yes, probable, no or unclear, and names the programme type.',
            })}
          </p>
          <p>
            {t('how.s2.p2', {
              defaultValue:
                'Seniority subtracts: a VP title loses 60 points, director and principal 50, senior 25, manager 20. A second classifier confirms the role is in the United States, or remote within it.',
            })}
          </p>
        </>
      ),
    },
    {
      id: 'verify',
      title: t('how.s3.title', { defaultValue: 'Verify against the live page' }),
      body: (
        <>
          <p>
            {t('how.s3.p1', {
              defaultValue:
                'Every posting is fetched again and scored on evidence. The points add up to 100; the total decides what the ladder may say about it.',
            })}
          </p>
          <table className="lx-table">
            <caption>{t('how.s3.caption', { defaultValue: 'Evidence and its points' })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('how.s3.colEvidence', { defaultValue: 'Evidence' })}</th>
                <th scope="col" className="lx-num">
                  {t('how.s3.colPoints', { defaultValue: 'Points' })}
                </th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <th scope="row">
                  {t('how.s3.feed', { defaultValue: 'The official feed returned it (a plain page that loads: 20)' })}
                </th>
                <td className="lx-num">{P.officialFeed}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s3.title2', { defaultValue: 'The title matches' })}</th>
                <td className="lx-num">{P.title}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s3.us', { defaultValue: 'The location is confirmed in the US' })}</th>
                <td className="lx-num">{P.us}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s3.company', { defaultValue: 'The page names the company' })}</th>
                <td className="lx-num">{P.company}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s3.apply', { defaultValue: 'An apply button or form is present' })}</th>
                <td className="lx-num">{P.apply}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s3.req', { defaultValue: 'A requisition ID is present' })}</th>
                <td className="lx-num">{P.requisition}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s3.open', { defaultValue: 'No closed or “no longer accepting” language' })}</th>
                <td className="lx-num">{P.noClosedLanguage}</td>
              </tr>
            </tbody>
          </table>
          <p>
            {t('how.s3.p2', {
              defaultValue:
                '85 or more is verified active; 60 to 84 is verified probable; anything lower goes to the review queue. Closed language marks it expired outright, and a failed fetch marks it a broken link.',
            })}
          </p>
        </>
      ),
    },
    {
      id: 'rank',
      title: t('how.s4.title', { defaultValue: 'Rank what survives' }),
      body: (
        <>
          <p>
            {t('how.s4.p1', {
              defaultValue:
                'Relevance is a score from 0 to 100. The base comes from the job; your boosts come from your settings, and a blocked keyword removes the job from your list entirely.',
            })}
          </p>
          <table className="lx-table">
            <caption>{t('how.s4.caption', { defaultValue: 'Relevance rules' })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('how.s4.colRule', { defaultValue: 'Rule' })}</th>
                <th scope="col" className="lx-num">
                  {t('how.s3.colPoints', { defaultValue: 'Points' })}
                </th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <th scope="row">{t('how.s4.us', { defaultValue: 'A US role (remote within the US: 15)' })}</th>
                <td className="lx-num">{R.us}</td>
              </tr>
              <tr>
                <th scope="row">
                  {t('how.s4.program', {
                    defaultValue: 'Summer analyst (internship, new grad, analyst programme: 25)',
                  })}
                </th>
                <td className="lx-num">{R.summerAnalyst}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s4.target', { defaultValue: 'A target company' })}</th>
                <td className="lx-num">{R.targetCompany}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s4.recent', { defaultValue: 'Posted within 7 days' })}</th>
                <td className="lx-num">{R.recent}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s4.deadline', { defaultValue: 'Deadline within 14 days' })}</th>
                <td className="lx-num">{R.deadline}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s4.watch', { defaultValue: 'On your watchlist' })}</th>
                <td className="lx-num">{R.watchlist}</td>
              </tr>
              <tr>
                <th scope="row">{t('how.s4.city', { defaultValue: 'In one of your cities' })}</th>
                <td className="lx-num">{R.city}</td>
              </tr>
            </tbody>
          </table>
        </>
      ),
    },
    {
      id: 'recheck',
      title: t('how.s5.title', { defaultValue: 'Recheck, and retire' }),
      body: (
        <>
          <p>
            {t('how.s5.p1', {
              defaultValue:
                'Listed postings are rechecked on every run. When a board stops showing one, or its page closes, it leaves the board; a posting that no board has shown for 30 days is retired even if its page lingers.',
            })}
          </p>
          <ul className="lx-ticks">
            <li>{t('how.s5.li1', { defaultValue: 'Expired: the page says it is closed.' })}</li>
            <li>{t('how.s5.li2', { defaultValue: 'Broken link: the page no longer loads.' })}</li>
            <li>{t('how.s5.li3', { defaultValue: 'Duplicate: the same role listed twice.' })}</li>
            <li>{t('how.s5.li4', { defaultValue: 'Not in the US: confirmed elsewhere.' })}</li>
            <li>{t('how.s5.li5', { defaultValue: 'Needs a person: the evidence was too thin to say.' })}</li>
          </ul>
        </>
      ),
    },
    {
      id: 'alerts',
      title: t('how.s6.title', { defaultValue: 'Tell you, sparingly' }),
      body: (
        <p>
          {t('how.s6.p1', {
            defaultValue:
              'An alert goes out only when a job is verified with at least 75 points, in the US, early-career (yes or probable), above your relevance threshold, free of your blocked keywords, and new to you. Quiet hours hold it until morning.',
          })}
        </p>
      ),
    },
    {
      id: 'review',
      title: t('how.s7.title', { defaultValue: 'A person reads the rest' }),
      body: (
        <p>
          {t('how.s7.p1', {
            defaultValue:
              'Everything the evidence could not settle — a search page instead of a posting, a blocked board, a thin match — opens a review task. An admin resolves it, and the health page shows every source that has gone silent.',
          })}
        </p>
      ),
    },
  ];
}

export function HowItWorksPage() {
  const { t } = useTranslation('c-rmhladder');
  const steps = useSteps();
  return (
    <div className="lx-front">
      <PageHead
        numeral="Tav. II"
        kicker={t('how.kicker', { defaultValue: 'How it works' })}
        title={t('how.title', { defaultValue: 'The stair is built twice a day.' })}
        lede={t('how.lede', {
          defaultValue:
            'Seven steps between a company’s hiring system and your list. Each one is a rule you can read, with the numbers it uses.',
        })}
      />
      <PinnedStair steps={steps} label={t('how.stepsLabel', { defaultValue: 'The seven steps of the pipeline' })} />
      <EvidenceScale />
      <CrewBand />
      <VerdictChapters />
      <Closing
        title={t('how.close.title', { defaultValue: 'See what survived today' })}
        line={t('how.close.line', {
          defaultValue: 'Every posting on the board has passed all seven steps on its last run.',
        })}
      />
    </div>
  );
}
