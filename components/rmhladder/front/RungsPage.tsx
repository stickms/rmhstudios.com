/**
 * The rungs (`/rmhladder/rungs`): the method from the climber's side — the seven rungs of the pipeline from "Not
 * applied" to "Offer" (components/rmhladder/PipelineLadder.tsx, CLIMB_STAGES), what to do on each and the tool the
 * desk gives you there, then the two ways off the ladder.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CLIMB_STAGES } from '../PipelineLadder';
import { Engrave } from '../motion/Engrave';
import { Plate } from '../site/ornament';
import { Closing, PageHead, SectionHead } from './shared';
import { PinnedStair, type StairStep } from './PinnedStair';

function useRungSteps(): StairStep[] {
  const { t } = useTranslation('c-rmhladder');
  const bodies: Record<(typeof CLIMB_STAGES)[number], { title: string; text: string; tool: string; to: string }> = {
    not_applied: {
      title: t('rungs.notApplied.title', { defaultValue: 'Not applied — the foot of the stair' }),
      text: t('rungs.notApplied.text', {
        defaultValue:
          'Save anything worth a second look. A saved job sits here with its deadline, so nothing closes while you were deciding.',
      }),
      tool: t('rungs.notApplied.tool', {
        defaultValue: 'The job board, and Add a job for roles found elsewhere (up to 300).',
      }),
      to: '/rmhladder/jobs',
    },
    planning: {
      title: t('rungs.planning.title', { defaultValue: 'Planning — measure the flight' }),
      text: t('rungs.planning.text', {
        defaultValue:
          'Decide which resume version goes, gather the answers the form will ask for, and find out who you know there.',
      }),
      tool: t('rungs.planning.tool', {
        defaultValue: 'The answer bank and the application packet, in each hiring system’s field order.',
      }),
      to: '/rmhladder/settings',
    },
    applied: {
      title: t('rungs.applied.title', { defaultValue: 'Applied — the first landing' }),
      text: t('rungs.applied.text', {
        defaultValue:
          'Record the date and the version you sent. From here the clock on a first response starts, and Insights counts it.',
      }),
      tool: t('rungs.applied.tool', {
        defaultValue: 'The pipeline editor: status, dates, notes and the resume version.',
      }),
      to: '/rmhladder/pipeline',
    },
    networking: {
      title: t('rungs.networking.title', { defaultValue: 'Networking — the side stair' }),
      text: t('rungs.networking.text', {
        defaultValue:
          'A referral moves an application more than another cover letter. Ask a member who works there, or offer one where you do.',
      }),
      tool: t('rungs.networking.tool', {
        defaultValue: 'The referral board, and interview reports from members who sat the same loop.',
      }),
      to: '/rmhladder/referrals',
    },
    interviewing: {
      title: t('rungs.interviewing.title', { defaultValue: 'Interviewing — the long flight' }),
      text: t('rungs.interviewing.text', {
        defaultValue:
          'Each interview gets a prep sheet built from the posting: the questions it is likely to bring, sorted by kind, and why each one comes up.',
      }),
      tool: t('rungs.interviewing.tool', {
        defaultValue: 'Prep sheets on the application, and interview dates on your calendar feed.',
      }),
      to: '/rmhladder/pipeline',
    },
    final_round: {
      title: t('rungs.finalRound.title', { defaultValue: 'Final round — the gallery' }),
      text: t('rungs.finalRound.text', {
        defaultValue:
          'Usually the hardest day and the shortest wait. Note who you met and what was promised about timing.',
      }),
      tool: t('rungs.finalRound.tool', {
        defaultValue: 'Notes and dates on the application; Insights shows how long similar rounds took you.',
      }),
      to: '/rmhladder/insights',
    },
    offer: {
      title: t('rungs.offer.title', { defaultValue: 'Offer — the light at the top' }),
      text: t('rungs.offer.text', {
        defaultValue:
          'Write every number down before you answer: base, bonus, sign-on, equity and its vesting, paid time off. Then compare them annualised.',
      }),
      tool: t('rungs.offer.tool', { defaultValue: 'Offer comparison, with the deadline to answer each one.' }),
      to: '/rmhladder/offers',
    },
  };
  return CLIMB_STAGES.map((stage) => {
    const b = bodies[stage];
    return {
      id: stage.replace('_', '-'),
      title: b.title,
      body: (
        <>
          <p>{b.text}</p>
          <p className="lx-stair__tool">
            <Link to={b.to} className="lx-link">
              {b.tool}
            </Link>
          </p>
        </>
      ),
    };
  });
}

export function RungsPage() {
  const { t } = useTranslation('c-rmhladder');
  const steps = useRungSteps();
  return (
    <div className="lx-front">
      <PageHead
        numeral="Tav. III"
        kicker={t('rungs.kicker', { defaultValue: 'The rungs' })}
        title={t('rungs.title', { defaultValue: 'Seven rungs, climbed one at a time.' })}
        lede={t('rungs.lede', {
          defaultValue:
            'Your pipeline is a ladder, not a list. Every application stands on one rung, moves up one at a time, and can step off. This is what each rung asks of you, and what the desk gives you there.',
        })}
      />
      <PinnedStair steps={steps} label={t('rungs.stepsLabel', { defaultValue: 'The seven rungs of the pipeline' })} />
      <Engrave as="section" className="lx-band" aria-labelledby="lx-off-title">
        <SectionHead
          numeral="VIII"
          id="lx-off-title"
          title={t('rungs.off.title', { defaultValue: 'Off the ladder' })}
          line={t('rungs.off.line', {
            defaultValue: 'Two ways off, both worth recording: they are what Insights learns from.',
          })}
        />
        <div className="lx-pair">
          <Plate numeral="Tav. VIII a">
            <h3 className="lx-heading" data-rise>
              {t('rungs.off.rejected', { defaultValue: 'Rejected' })}
            </h3>
            <p data-rise>
              {t('rungs.off.rejectedText', {
                defaultValue:
                  'Mark it, with the rung it fell from. A rejection after a final round says something different from silence after applying.',
              })}
            </p>
          </Plate>
          <Plate numeral="Tav. VIII b">
            <h3 className="lx-heading" data-rise>
              {t('rungs.off.withdrawn', { defaultValue: 'Withdrawn' })}
            </h3>
            <p data-rise>
              {t('rungs.off.withdrawnText', {
                defaultValue:
                  'You stepped off on purpose: another offer, a better fit, a bad loop. Your outcomes count withdrawals apart from rejections.',
              })}
            </p>
          </Plate>
        </div>
      </Engrave>
      <Closing
        title={t('rungs.close.title', { defaultValue: 'Put your first foot on the stair' })}
        line={t('rungs.close.line', { defaultValue: 'Save a job from the board and it lands on the first rung.' })}
      />
    </div>
  );
}
