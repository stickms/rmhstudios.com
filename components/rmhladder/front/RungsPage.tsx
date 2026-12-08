/**
 * The rungs (`/rmhladder/rungs`): the method from the climber's side, as a climbing-guidebook topo. The seven rungs
 * of the pipeline run from "Not applied" to "Offer" (CLIMB_STAGES in components/rmhladder/pipeline/Rack.tsx; the
 * tests hold this list to it): what to do on each and the tool the desk gives you there, then the two ways off the
 * ladder. The drawing (RouteDrawing.tsx) stays beside the notes and its marker follows the pitch being read.
 */
import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { RouteDrawing, RouteStrip } from './RouteDrawing';

/** The seven rungs, foot first. Kept equal to CLIMB_STAGES by a test, not by an import (that file is the app's). */
export const RUNG_ORDER = [
  'not_applied',
  'planning',
  'applied',
  'networking',
  'interviewing',
  'final_round',
  'offer',
] as const;
type Rung = (typeof RUNG_ORDER)[number];

function usePitches() {
  const { t } = useTranslation('c-rmhladder');
  const bodies: Record<Rung, { title: string; text: string; tool: string; to: string; stage: string; station: string }> = {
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
      stage: t('fx.cyl.notApplied', { defaultValue: 'Not applied' }),
      station: t('rungs.station.notApplied', { defaultValue: 'Job board' }),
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
      stage: t('fx.cyl.planning', { defaultValue: 'Planning' }),
      station: t('rungs.station.planning', { defaultValue: 'Answer bank and packet' }),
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
      stage: t('fx.cyl.applied', { defaultValue: 'Applied' }),
      station: t('rungs.station.applied', { defaultValue: 'Pipeline editor' }),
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
      stage: t('fx.cyl.networking', { defaultValue: 'Networking' }),
      station: t('rungs.station.networking', { defaultValue: 'Referral board' }),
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
      stage: t('fx.cyl.interviewing', { defaultValue: 'Interviewing' }),
      station: t('rungs.station.interviewing', { defaultValue: 'Prep sheets' }),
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
      stage: t('fx.cyl.finalRound', { defaultValue: 'Final round' }),
      station: t('rungs.station.finalRound', { defaultValue: 'Notes and dates' }),
    },
    offer: {
      title: t('rungs.offer.title', { defaultValue: 'Offer — the light at the top' }),
      text: t('rungs.offer.text', {
        defaultValue:
          'Write every number down before you answer: base, bonus, sign-on, equity and its vesting, paid time off. Then compare them annualised.',
      }),
      tool: t('rungs.offer.tool', { defaultValue: 'Offer comparison, with the deadline to answer each one.' }),
      to: '/rmhladder/offers',
      stage: t('fx.cyl.offer', { defaultValue: 'Offer' }),
      station: t('rungs.station.offer', { defaultValue: 'Offer comparison' }),
    },
  };
  return RUNG_ORDER.map((r) => ({ id: r.replace('_', '-'), ...bodies[r] }));
}

export function RungsPage() {
  const { t } = useTranslation('c-rmhladder');
  const pitches = usePitches();
  const [active, setActive] = useState(0);
  const list = useRef<HTMLOListElement>(null);

  // The pitch crossing the middle of the screen is the one the marker stands on. No scroll listener.
  useEffect(() => {
    const root = list.current;
    if (!root || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting) setActive(Number((e.target as HTMLElement).dataset.pitch));
        }
      },
      { rootMargin: '-45% 0px -45% 0px' },
    );
    root.querySelectorAll<HTMLElement>('[data-pitch]').forEach((el) => io.observe(el));
    return () => io.disconnect();
  }, []);

  // Arrow keys step between the pitches' tool links; the marker follows the focus.
  const step = (e: KeyboardEvent<HTMLOListElement>) => {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    const links = Array.from(list.current?.querySelectorAll<HTMLElement>('[data-tool]') ?? []);
    const at = links.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    const next = links[at + (e.key === 'ArrowDown' ? 1 : -1)];
    if (!next) return;
    e.preventDefault();
    next.focus();
  };

  const names = pitches.map((p) => p.stage);
  const stations = pitches.map((p) => p.station);

  return (
    <div className="lxp-topo" data-ground="paper">
      <aside className="lxr-panel" aria-label={t('rungs.panelLabel', { defaultValue: 'Route drawing' })}>
        <hr className="lxs-rule" aria-hidden />
        <RouteDrawing active={active} names={names} tools={stations} />
        <RouteStrip active={active} names={names} />
        <p className="lxr-credit">
          {t('rungs.credit', { defaultValue: 'Rock face: Rock051, Lennart Demes, ambientCG, CC0' })}
        </p>
      </aside>
      <div className="lxr-notes">
        <header className="lxr-head">
          <p className="lxr-kicker">{t('rungs.kicker', { defaultValue: 'The rungs' })}</p>
          <h1 className="lxr-title">{t('rungs.title', { defaultValue: 'Seven rungs, climbed one at a time.' })}</h1>
          <p className="lxr-lede">
            {t('rungs.lede', {
              defaultValue:
                'Your pipeline is a ladder, not a list. Every application stands on one rung, moves up one at a time, and can step off. This is what each rung asks of you, and what the desk gives you there.',
            })}
          </p>
          <hr className="lxs-rule" aria-hidden />
        </header>
        <ol
          ref={list}
          className="lxr-pitches"
          aria-label={t('rungs.stepsLabel', { defaultValue: 'The seven rungs of the pipeline' })}
          onKeyDown={step}
        >
          {pitches.map((p, i) => (
            <li key={p.id} id={p.id} data-pitch={i} className="lxr-pitch" data-active={i === active ? '' : undefined}>
              <span className="lxr-pitch__n" aria-hidden>
                {i + 1}
                <span className="lxr-pitch__here">{t('rungs.here', { defaultValue: 'You are here' })}</span>
              </span>
              <div className="lxr-pitch__body">
                <h2 className="lxr-pitch__title">{p.title}</h2>
                <p className="lxr-pitch__text">{p.text}</p>
                <p className="lxr-pitch__tool">
                  <span className="lxr-pitch__carry">{t('rungs.carry', { defaultValue: 'You carry' })}</span>
                  <Link to={p.to} className="lxr-link" data-tool>
                    {p.tool}
                  </Link>
                </p>
              </div>
            </li>
          ))}
        </ol>
        <aside className="lxr-aside">
          <h2 className="lxr-aside__title">
            {t('fx.note.title', { defaultValue: 'One rung at a time, and back down if you must' })}
          </h2>
          <p>
            {t('fx.note.text', {
              defaultValue:
                'You can move an application down as well as up: a mis-click, a role reopened, a second round after a final. The ladder keeps the dates of every move.',
            })}
          </p>
        </aside>
        <section className="lxr-off" aria-labelledby="lxr-off-title">
          <h2 id="lxr-off-title" className="lxr-off__title">
            {t('rungs.off.title', { defaultValue: 'Off the ladder' })}
          </h2>
          <p className="lxr-off__line">
            {t('rungs.off.line', {
              defaultValue: 'Two ways off, both worth recording: they are what Insights learns from.',
            })}
          </p>
          <dl className="lxr-off__list">
            <div>
              <dt>{t('rungs.off.rejected', { defaultValue: 'Rejected' })}</dt>
              <dd>
                {t('rungs.off.rejectedText', {
                  defaultValue:
                    'Mark it, with the rung it fell from. A rejection after a final round says something different from silence after applying.',
                })}
                <span className="lxr-off__learns">
                  {t('fx.flip.rejectedBack', {
                    defaultValue:
                      'Insights learns: which rung most of your applications fall from, by programme and source.',
                  })}
                </span>
              </dd>
            </div>
            <div>
              <dt>{t('rungs.off.withdrawn', { defaultValue: 'Withdrawn' })}</dt>
              <dd>
                {t('rungs.off.withdrawnText', {
                  defaultValue:
                    'You stepped off on purpose: another offer, a better fit, a bad loop. Your outcomes count withdrawals apart from rejections.',
                })}
                <span className="lxr-off__learns">
                  {t('fx.flip.withdrawnBack', {
                    defaultValue:
                      'Insights learns: that this one was your choice, so it never counts against your response rate.',
                  })}
                </span>
              </dd>
            </div>
          </dl>
        </section>
        <footer className="lxr-close">
          <h2 className="lxr-close__title">{t('rungs.close.title', { defaultValue: 'Put your first foot on the stair' })}</h2>
          <p>{t('rungs.close.line', { defaultValue: 'Save a job from the board and it lands on the first rung.' })}</p>
          <div className="lxr-close__actions">
            <Link to="/rmhladder/jobs" className="lxr-btn" data-primary>
              {t('cta.browse', { defaultValue: 'Browse verified jobs' })}
            </Link>
            <Link to="/rmhladder/pipeline" className="lxr-btn">
              {t('cta.pipeline', { defaultValue: 'Open your pipeline' })}
            </Link>
          </div>
        </footer>
      </div>
    </div>
  );
}
