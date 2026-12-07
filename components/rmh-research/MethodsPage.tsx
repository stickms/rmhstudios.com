/**
 * /rmh-research/methods — how a paper enters the archive and how it is measured.
 *
 * A routing slip: the sheet a manuscript carries from desk to desk. Five boxes, one per stage, each with its rubber
 * stamp; the two referees sign it (signatures drawn on); the admission box takes the wax seal; the rules the archive
 * keeps are a checklist and the measure is a small table. As each box scrolls into view its stamp presses once; "Press
 * the stamps again" replays all five. Under reduced motion, on low-end devices and before the script runs, every stamp
 * is already pressed. The stages, the checks and the measure are the academy's own copy and exactly what the code does.
 */
import { Link } from '@tanstack/react-router';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { isLowEndCapability } from '@/lib/low-end';
import { ARCHIVE_STATS } from '@/lib/rmh-research/catalog';
import { CARRIED_WEIGHT, GRACE_YEARS } from '@/lib/rmh-research/r-index';
import { Arrow, Crumbs, useNumber } from './shared';

function Stamp({ word, no, tilt }: { word: string; no: string; tilt: number }) {
  return (
    <svg className="mt-stamp" viewBox="0 0 160 160" role="img" aria-label={word} style={{ ['--tilt' as string]: `${tilt}deg` }}>
      <circle cx="80" cy="80" r="74" className="mt-stamp-ring" />
      <circle cx="80" cy="80" r="66" className="mt-stamp-ring mt-stamp-ring--thin" />
      <text x="80" y="62" textAnchor="middle" className="mt-stamp-no">
        {no}
      </text>
      <text x="80" y="92" textAnchor="middle" className="mt-stamp-word" textLength={word.length > 6 ? 100 : undefined} lengthAdjust="spacingAndGlyphs">
        {word}
      </text>
      <text x="80" y="118" textAnchor="middle" className="mt-stamp-sub">
        RMH · ARCHIVE
      </text>
    </svg>
  );
}

/** A hand's signature, drawn by stroke-dashoffset (the path is fixed; nothing here is a person's real signature). */
function Signature({ d, className }: { d: string; className?: string }) {
  return (
    <svg className={`mt-sig ${className ?? ''}`} viewBox="0 0 220 60" aria-hidden="true" focusable="false">
      <path d={d} pathLength={1} />
    </svg>
  );
}

const SIG_A = 'M6 38 C 18 8, 30 8, 28 34 C 27 50, 40 14, 52 30 C 60 42, 66 22, 78 28 C 92 36, 96 18, 110 30 C 126 44, 140 20, 160 28 C 176 34, 190 40, 214 22';
const SIG_B = 'M8 30 C 14 14, 30 14, 30 30 C 30 46, 14 46, 18 30 C 24 12, 46 20, 52 34 C 58 46, 72 16, 88 26 C 100 34, 112 42, 132 24 C 150 8, 170 40, 212 30';

export default function MethodsPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();

  const stages = [
    {
      k: 'submit',
      word: t('mt-stamp-1', { defaultValue: 'RECEIVED' }),
      name: t('met-stage-1', { defaultValue: 'Submission' }),
      body: t('met-stage-1-body', {
        defaultValue:
          'A manuscript arrives with a title, an abstract, its keywords, a home field and its reference list. A reference may only name a paper already in the archive, published the same year or earlier. A paper cannot cite the future.',
      }),
    },
    {
      k: 'referees',
      word: t('mt-stamp-2', { defaultValue: 'REFEREED' }),
      name: t('met-stage-2', { defaultValue: 'Two referees, one from elsewhere' }),
      body: t('met-stage-2-body', {
        defaultValue:
          'One referee works in the paper’s field. The second is drawn from another division entirely, because the academy’s measure rewards results that travel, and a result should be legible to someone it might travel to. Neither referee may share an author with the paper or with any paper it cites.',
      }),
    },
    {
      k: 'answer',
      word: t('mt-stamp-3', { defaultValue: 'ANSWERED' }),
      name: t('met-stage-3', { defaultValue: 'The answer to review' }),
      body: t('met-stage-3-body', {
        defaultValue:
          'The authors answer each point in writing. Reports and replies are filed with the paper; a claim the authors cannot support is cut from the abstract, not softened.',
      }),
    },
    {
      k: 'admit',
      word: t('mt-stamp-4', { defaultValue: 'ADMITTED' }),
      name: t('met-stage-4', { defaultValue: 'Admission and the seal' }),
      body: t('met-stage-4-body', {
        defaultValue:
          'An admitted paper takes a permanent kebab-case identifier, which becomes the last part of its address, and a venue: one of the academy’s journals, proceedings or report series. It is never renumbered and never removed.',
      }),
    },
    {
      k: 'measure',
      word: t('mt-stamp-5', { defaultValue: 'MEASURED' }),
      name: t('met-stage-5', { defaultValue: 'The measure' }),
      body: t('met-stage-5-body', {
        defaultValue:
          'From then on its citations are counted by the r-index rules: independent, live, and doubled when they cross a field. Its resonance, and its authors’ r-index, change as later papers cite it.',
      }),
    },
  ];

  const checks = [
    { k: t('met-check-1-k', { defaultValue: 'Identifiers' }), v: t('met-check-1-v', { defaultValue: 'Every paper and author has a unique kebab-case id.' }) },
    { k: t('met-check-2-k', { defaultValue: 'Bylines' }), v: t('met-check-2-v', { defaultValue: 'Every paper has a known field, named authors or an institutional byline, a title and an abstract.' }) },
    { k: t('met-check-3-k', { defaultValue: 'References' }), v: t('met-check-3-v', { defaultValue: 'Every reference resolves to a paper in the archive, is never later than the citing paper, and is never listed twice.' }) },
    { k: t('met-check-4-k', { defaultValue: 'Fellows' }), v: t('met-check-4-v', { defaultValue: 'Every author has a known home field and at least one paper.' }) },
    { k: t('met-check-5-k', { defaultValue: 'Ranking' }), v: t('met-check-5-v', { defaultValue: 'Every author is ranked exactly once, best r-index first.' }) },
  ];

  // armed: the stamps wait to be pressed (set on the client only, when motion is welcome); pressed: which have landed.
  const [armed, setArmed] = useState(false);
  const [pressed, setPressed] = useState<boolean[]>(() => stages.map(() => true));
  const boxes = useRef<(HTMLElement | null)[]>([]);
  const io = useRef<IntersectionObserver | null>(null);
  const timers = useRef<number[]>([]);

  const observe = useCallback(() => {
    io.current?.disconnect();
    if (typeof IntersectionObserver === 'undefined') {
      setPressed((p) => p.map(() => true));
      return;
    }
    io.current = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          const i = boxes.current.indexOf(e.target as HTMLElement);
          if (i >= 0) setPressed((p) => (p[i] ? p : p.map((v, j) => (j === i ? true : v))));
          io.current?.unobserve(e.target);
        }
      },
      { rootMargin: '0px 0px -25% 0px', threshold: 0.15 },
    );
    for (const b of boxes.current) if (b) io.current.observe(b);
  }, []);

  useEffect(() => {
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches || isLowEndCapability()) return;
    setArmed(true);
    setPressed(stages.map(() => false));
    observe();
    return () => {
      io.current?.disconnect();
      for (const id of timers.current) window.clearTimeout(id);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [observe]);

  const replay = () => {
    for (const id of timers.current) window.clearTimeout(id);
    setArmed(true);
    setPressed(stages.map(() => false));
    timers.current = stages.map((_, i) => window.setTimeout(() => setPressed((p) => p.map((v, j) => (j === i ? true : v))), 250 + i * 420));
    io.current?.disconnect();
  };

  return (
    <div className={`mt${armed ? ' mt--armed' : ''}`}>
      <div className="mt-desk">
        <Crumbs items={[{ label: t('nav-methods', { defaultValue: 'Methods & review' }) }]} />
        <article className="mt-slip" aria-labelledby="mt-h1">
          <header className="mt-top">
            <p className="kicker mt-kicker">{t('met-kicker', { defaultValue: 'Statutes of the archive' })}</p>
            <h1 id="mt-h1" className="mt-h1 settle-title">
              {t('mt-title', { defaultValue: 'Routing slip' })}
            </h1>
            <span className="folio-rule mt-head-rule" aria-hidden="true" />
            <p className="mt-lede">
              {t('met-lede', {
                defaultValue: 'How a manuscript becomes a paper in the archive, the rules every paper keeps once it is there, and how its reach is measured.',
              })}
            </p>
            <dl className="mt-fields">
              <div>
                <dt>{t('mt-f-no', { defaultValue: 'Manuscript' })}</dt>
                <dd>{t('mt-f-no-v', { defaultValue: 'any paper, any field' })}</dd>
              </div>
              <div>
                <dt>{t('mt-f-from', { defaultValue: 'From' })}</dt>
                <dd>{t('mt-f-from-v', { defaultValue: 'the authors' })}</dd>
              </div>
              <div>
                <dt>{t('mt-f-to', { defaultValue: 'To' })}</dt>
                <dd>{t('mt-f-to-v', { defaultValue: 'the archive, {{papers}} papers so far', papers: n(ARCHIVE_STATS.papers) })}</dd>
              </div>
            </dl>
            <button type="button" className="mt-replay" onClick={replay}>
              {t('mt-replay', { defaultValue: 'Press the stamps again' })}
            </button>
          </header>

          <ol className="mt-stages">
            {stages.map((s, i) => (
              <li
                key={s.k}
                className={`mt-box${pressed[i] ? ' is-pressed' : ''}`}
                ref={(el) => {
                  boxes.current[i] = el;
                }}
              >
                <div className="mt-box-text">
                  <p className="mt-box-no">{t('met-stage-of', { defaultValue: 'Stage {{index}} of {{total}}', index: n(i + 1), total: n(stages.length) })}</p>
                  <h2 className="mt-box-name">{s.name}</h2>
                  <p className="mt-box-body">{s.body}</p>
                  {s.k === 'referees' ? (
                    <div className="mt-reports">
                      <div className="mt-report">
                        <p className="mt-report-k">{t('fx-flip-a-label', { defaultValue: 'Referee A' })}</p>
                        <p className="mt-report-h">{t('fx-flip-a-title', { defaultValue: 'From inside the field' })}</p>
                        <p className="mt-report-b">{t('fx-flip-a-body', { defaultValue: 'Checks the method against the field’s own standards: the proof, the measurement, the prior work the paper must name.' })}</p>
                        <Signature d={SIG_A} />
                      </div>
                      <div className="mt-report">
                        <p className="mt-report-k">{t('fx-flip-b-label', { defaultValue: 'Referee B' })}</p>
                        <p className="mt-report-h">{t('fx-flip-b-title', { defaultValue: 'From another division' })}</p>
                        <p className="mt-report-b">{t('fx-flip-b-body', { defaultValue: 'Reads it as someone it might travel to would: is the claim legible outside its home field, and does the abstract say only what the paper shows?' })}</p>
                        <Signature d={SIG_B} />
                      </div>
                    </div>
                  ) : null}
                </div>
                <div className="mt-box-mark">
                  {s.k === 'admit' ? <img className="mt-seal" src="/images/rmh-research/seal.webp" alt="" width={360} height={360} loading="lazy" decoding="async" suppressHydrationWarning /> : null}
                  <Stamp word={s.word} no={String(i + 1).padStart(2, '0')} tilt={[-7, 5, -3, 8, -5][i] ?? 0} />
                </div>
              </li>
            ))}
          </ol>

          <section className="mt-sec" aria-labelledby="mt-checks">
            <p className="kicker mt-kicker">{t('met-checks-label', { defaultValue: 'What the archive checks' })}</p>
            <h2 id="mt-checks" className="mt-h2">
              {t('met-checks-title', { defaultValue: 'Five rules, kept by every paper' })}
            </h2>
            <p className="mt-lede mt-lede--sm">
              {t('met-checks-lede', {
                defaultValue: 'These are checked every time the archive is built. A paper that breaks one does not enter: of {{papers}} papers, none do.',
                papers: n(ARCHIVE_STATS.papers),
              })}
            </p>
            <ul className="mt-checks">
              {checks.map((c) => (
                <li key={c.k}>
                  <span className="mt-tick" aria-hidden="true">
                    <svg viewBox="0 0 24 24" focusable="false">
                      <path d="M4 13 L10 19 L21 5" pathLength={1} />
                    </svg>
                  </span>
                  <span className="mt-check-k">{c.k}</span>
                  <span className="mt-check-v">{c.v}</span>
                </li>
              ))}
            </ul>
          </section>

          <section className="mt-sec" aria-labelledby="mt-measure">
            <p className="kicker mt-kicker">{t('met-measure-label', { defaultValue: 'The measure' })}</p>
            <h2 id="mt-measure" className="mt-h2">
              {t('met-measure-title', { defaultValue: 'What one citation is worth' })}
            </h2>
            <ul className="mt-worth">
              <li>
                <span className="mt-worth-v">0</span>
                <span>{t('met-worth-self', { defaultValue: 'From a paper that shares an author with the one it cites.' })}</span>
              </li>
              <li>
                <span className="mt-worth-v">0</span>
                <span>
                  {t('met-worth-dead', {
                    defaultValue: 'From a paper nobody independent went on to cite, unless it is from the last {{years}} years of the archive.',
                    years: n(GRACE_YEARS),
                  })}
                </span>
              </li>
              <li>
                <span className="mt-worth-v">1</span>
                <span>{t('met-worth-live', { defaultValue: 'From an independent paper in the same field that was itself built on.' })}</span>
              </li>
              <li>
                <span className="mt-worth-v">{n(CARRIED_WEIGHT)}</span>
                <span>{t('met-worth-carried', { defaultValue: 'From such a paper in another field.' })}</span>
              </li>
            </ul>
            <Link className="mt-out" to="/rmh-research/r-index">
              {t('met-measure-link', { defaultValue: 'The r-index, explained by scrolling' })} <Arrow />
            </Link>
          </section>
        </article>
      </div>
    </div>
  );
}
