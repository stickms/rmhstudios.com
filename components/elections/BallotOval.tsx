/**
 * The optical-scan ballot's contests for /elections/ballot: each answer is an oval that fills from the bottom in
 * proportion to the vote, with the pass threshold drawn as a tick, the way a scanned ballot shows a marked answer.
 * Text carries everything the oval shows (the count and the share are printed beside it); the SVG is decoration.
 *
 * Motion: an oval that starts below the fold fills once, 600ms ease-out, when it first scrolls in. One that is already
 * on screen at load, and every oval under reduced motion, is drawn filled and never animates.
 */
import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { BallotMeasure } from '@/lib/elections/measures';
import type { OtherRace } from '@/lib/elections/downballot';
import { fmtInt } from './hooks';
import { motionStill } from '@/lib/appearance/prefs';

type Phase = 'still' | 'armed' | 'in';

/** `still` until mount; `armed` (drawn empty) only if the element is below the fold and motion is allowed; then `in`. */
function useFillOnView<T extends HTMLElement>() {
  const ref = useRef<T | null>(null);
  const [phase, setPhase] = useState<Phase>('still');
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const calm =
      motionStill() ||
      document.documentElement.dataset.jellyMotion === 'still';
    if (calm || el.getBoundingClientRect().top < window.innerHeight) return;
    setPhase('armed');
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setPhase('in');
          io.disconnect();
        }
      },
      { rootMargin: '0px 0px -12% 0px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return [ref, phase] as const;
}

/** One answer oval, 56 x 30. `pct` is the share of the vote (0..100); `threshold` draws the pass tick (50 = simple majority). */
export function Oval({
  pct,
  threshold,
  phase = 'still',
}: {
  pct: number;
  threshold?: number;
  phase?: Phase;
}) {
  const id = useId().replace(/:/g, '');
  const f = phase === 'armed' ? 0 : Math.max(0, Math.min(100, pct)) / 100;
  const tickY = 28 - 26 * ((threshold ?? 50) / 100);
  return (
    <svg className="bo-oval" viewBox="0 0 56 30" width="56" height="30" aria-hidden focusable="false">
      <defs>
        <clipPath id={`bo-${id}`}>
          <ellipse cx="32" cy="15" rx="22" ry="13" />
        </clipPath>
      </defs>
      <g clipPath={`url(#bo-${id})`}>
        <rect className="bo-oval__fill" x="8" y="0" width="48" height="30" style={{ transform: `scaleY(${f})` }} />
      </g>
      <ellipse className="bo-oval__ring" cx="32" cy="15" rx="22" ry="13" />
      <line className="bo-oval__tick" x1="0" x2="7" y1={tickY} y2={tickY} />
    </svg>
  );
}

/** A statewide or local measure as a ballot contest with a YES oval and a NO oval and a stamp once it is called. */
export function OvalMeasure({ m }: { m: BallotMeasure }) {
  const { t } = useTranslation('c-elections');
  const [ref, phase] = useFillOnView<HTMLElement>();
  const started = m.totalVotes > 0;
  const needs = t('measures.needs', { defaultValue: 'Needs {{n}}% to pass', n: m.threshold });
  const status =
    m.status === 'counting'
      ? m.passing
        ? t('measures.passing', { defaultValue: 'Passing' })
        : t('measures.failing', { defaultValue: 'Failing' })
      : t('measures.awaiting', { defaultValue: 'Awaiting polls' });
  const answers: Array<{ key: 'yes' | 'no'; word: string; v: BallotMeasure['yes'] }> = [
    { key: 'yes', word: t('measures.yes', { defaultValue: 'Yes' }), v: m.yes },
    { key: 'no', word: t('measures.no', { defaultValue: 'No' }), v: m.no },
  ];
  return (
    <article ref={ref} className="bo-contest" aria-label={m.title} data-called={m.status === 'called' || undefined}>
      <header className="bo-contest__bar">
        <span>{m.scope === 'local' ? `${m.place}, ${m.state}` : m.stateName}</span>
        <span>
          {m.scope === 'local' ? t('measures.local', { defaultValue: 'Local' }) : t('measures.statewide', { defaultValue: 'Statewide' })}
          {' · '}
          {m.kind}
        </span>
      </header>
      <div className="bo-contest__body">
        <h3>{m.title}</h3>
        {m.summary ? <p className="bo-contest__sum">{m.summary}</p> : null}
        <ul className="bo-answers">
          {answers.map((a) => (
            <li key={a.key} data-answer={a.key}>
              <Oval pct={started ? a.v.pct : 0} threshold={m.threshold} phase={phase} />
              <b>{a.word}</b>
              <span className="bo-num">{started ? `${a.v.pct}%` : '—'}</span>
              <span className="bo-votes">{started ? fmtInt(a.v.votes) : ''}</span>
            </li>
          ))}
        </ul>
        <p className="bo-contest__foot">
          <span>{m.status === 'called' ? null : status}</span>
          <span>
            {m.threshold > 50 ? `${needs} · ` : ''}
            {m.pctReporting != null
              ? t('measures.reporting', { defaultValue: '{{pct}}% in', pct: Math.round(m.pctReporting) })
              : null}
          </span>
        </p>
      </div>
      {m.status === 'called' ? (
        <p className="bo-stamp" data-won={m.outcome === 'yes' || undefined}>
          {m.outcome === 'yes' ? t('ballot.passed', { defaultValue: 'Passed' }) : t('ballot.failed', { defaultValue: 'Failed' })}
        </p>
      ) : null}
    </article>
  );
}

const PARTY_LETTER = { DEM: 'D', GOP: 'R', OTH: 'I' } as const;

/** A down-ballot office: the same oval beside each candidate, the share printed next to it. */
export function OvalRace({ r }: { r: OtherRace }) {
  const { t } = useTranslation('c-elections');
  const [ref, phase] = useFillOnView<HTMLElement>();
  const started = r.totalVotes > 0;
  return (
    <article ref={ref} className="bo-contest" aria-label={r.title} data-called={r.status === 'called' || undefined}>
      <header className="bo-contest__bar">
        <span>{r.stateName}</span>
        <span>
          {r.scope === 'local' ? t('measures.local', { defaultValue: 'Local' }) : t('measures.statewide', { defaultValue: 'Statewide' })}
          {' · '}
          {r.office}
        </span>
      </header>
      <div className="bo-contest__body">
        <h3>{r.title}</h3>
        <ul className="bo-answers">
          {r.candidates.slice(0, 3).map((c) => (
            <li key={c.id} data-won={c.won || undefined}>
              <Oval pct={started ? c.pct : 0} threshold={50} phase={phase} />
              <b>
                {c.name} <span className="bo-party">({PARTY_LETTER[c.party]})</span>
                {c.incumbent ? <small> {t('card.incumbent', { defaultValue: 'incumbent' })}</small> : null}
              </b>
              <span className="bo-num">{started ? `${c.pct}%` : '—'}</span>
              <span className="bo-votes">{started && c.won ? t('ballot.elected', { defaultValue: 'Elected' }) : ''}</span>
            </li>
          ))}
        </ul>
        <p className="bo-contest__foot">
          <span>
            {r.status === 'called'
              ? null
              : r.status === 'counting'
                ? t('office.counting', { defaultValue: 'Counting' })
                : t('measures.awaiting', { defaultValue: 'Awaiting polls' })}
            {r.flipped ? ` · ${t('card.flip', { defaultValue: 'Flip' })}` : ''}
          </span>
          <span>
            {r.pctReporting != null
              ? t('measures.reporting', { defaultValue: '{{pct}}% in', pct: Math.round(r.pctReporting) })
              : null}
            {started ? ` · ${fmtInt(r.totalVotes)}` : ''}
          </span>
        </p>
      </div>
      {r.status === 'called' ? (
        <p className="bo-stamp bo-stamp--call" data-won>
          {t('office.called', { defaultValue: 'Called' })}
        </p>
      ) : null}
    </article>
  );
}
