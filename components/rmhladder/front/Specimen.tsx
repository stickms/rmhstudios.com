/**
 * The specimen record: one invented posting, examined as the reader scrolls the seven observations. Its gauge is the
 * 100 evidence points drawn in proportion (components/rmhladder/front/how-data.ts is the single source for the
 * numbers, held to verification.ts and scoring.ts by tests). Which pane shows follows the observation nearest the
 * middle of the screen; with no script every pane state is the finished one (step 3: the gauge at 100).
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { EVIDENCE_POINTS, RELEVANCE_POINTS } from './how-data';
import { calm } from './calm';

const P = EVIDENCE_POINTS;

/** Evidence the live page can earn, in the order the gauge fills (the feed path: 40 for the feed, not 20). */
const EVIDENCE = [
  { key: 'feed', points: P.officialFeed, first: true },
  { key: 'title', points: P.title },
  { key: 'company', points: P.company },
  { key: 'us', points: P.us },
  { key: 'apply', points: P.apply },
  { key: 'requisition', points: P.requisition },
  { key: 'open', points: P.noClosedLanguage },
] as const;
const R = RELEVANCE_POINTS;
const WEIGHTS = [
  { key: 'us', points: R.us },
  { key: 'program', points: R.summerAnalyst },
  { key: 'target', points: R.targetCompany },
  { key: 'recent', points: R.recent },
  { key: 'deadline', points: R.deadline },
  { key: 'watch', points: R.watchlist },
  { key: 'city', points: R.city },
] as const;

/** The score each step has reached, as the gauge shows it. */
function scoreAt(step: number): number {
  if (step <= 0) return 0;
  if (step <= 2) return P.officialFeed;
  return 100;
}

function useCounter(target: number): number {
  const [shown, setShown] = useState(target);
  const from = useRef(target);
  useEffect(() => {
    if (calm()) {
      from.current = target;
      setShown(target);
      return;
    }
    const start = from.current;
    const t0 = performance.now();
    let raf = 0;
    const frame = (now: number) => {
      const k = Math.min(1, (now - t0) / 700);
      const e = 1 - Math.pow(1 - k, 3);
      const v = Math.round(start + (target - start) * e);
      from.current = v;
      setShown(v);
      if (k < 1 && !document.hidden) raf = requestAnimationFrame(frame);
      else {
        from.current = target;
        setShown(target);
      }
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [target]);
  return shown;
}

export function Specimen({ step, live }: { step: number; live: boolean }) {
  const { t } = useTranslation('c-rmhladder');
  const s = live ? step : 3;
  const score = useCounter(scoreAt(s));

  const evidenceLabel: Record<(typeof EVIDENCE)[number]['key'], string> = {
    feed: t('how.spec.feed', { defaultValue: 'Official feed returned it' }),
    title: t('how.spec.title', { defaultValue: 'Title matches' }),
    company: t('how.spec.company', { defaultValue: 'Page names the company' }),
    us: t('how.spec.us', { defaultValue: 'Location confirmed in the US' }),
    apply: t('how.spec.apply', { defaultValue: 'Apply button present' }),
    requisition: t('how.spec.req', { defaultValue: 'Requisition ID present' }),
    open: t('how.spec.open', { defaultValue: 'No closed language' }),
  };
  const weightLabel: Record<(typeof WEIGHTS)[number]['key'], string> = {
    us: t('how.spec.w.us', { defaultValue: 'US role' }),
    program: t('how.spec.w.program', { defaultValue: 'Summer analyst' }),
    target: t('how.spec.w.target', { defaultValue: 'Target company' }),
    recent: t('how.spec.w.recent', { defaultValue: 'Posted within 7 days' }),
    deadline: t('how.spec.w.deadline', { defaultValue: 'Deadline within 14 days' }),
    watch: t('how.spec.w.watch', { defaultValue: 'On your watchlist' }),
    city: t('how.spec.w.city', { defaultValue: 'One of your cities' }),
  };
  const stepName = [
    t('how.s1.title', { defaultValue: 'Read the boards at the source' }),
    t('how.s2.title', { defaultValue: 'Keep only the first rungs' }),
    t('how.s3.title', { defaultValue: 'Verify against the live page' }),
    t('how.s4.title', { defaultValue: 'Rank what survives' }),
    t('how.s5.title', { defaultValue: 'Recheck, and retire' }),
    t('how.s6.title', { defaultValue: 'Tell you, sparingly' }),
    t('how.s7.title', { defaultValue: 'A person reads the rest' }),
  ];
  const pane = s <= 3 ? 'gauge' : s === 4 ? 'rank' : s === 5 ? 'stamps' : 'alert';

  // 0 empty, 1 hatched (taken from the feed, not yet checked on the page), 2 solid (verified on the live page)
  const mark = (i: number): 0 | 1 | 2 => {
    if (s >= 3) return 2;
    if (s >= 1 && i === 0) return 1;
    return 0;
  };

  const stamps = [
    { id: 'expired', label: t('how.stamp.expired', { defaultValue: 'Expired' }), shape: 'rect' },
    { id: 'broken', label: t('how.stamp.broken', { defaultValue: 'Broken link' }), shape: 'round' },
    { id: 'dup', label: t('how.stamp.duplicate', { defaultValue: 'Duplicate' }), shape: 'oct' },
    { id: 'us', label: t('how.stamp.notUs', { defaultValue: 'Not in the US' }), shape: 'ticket' },
    { id: 'person', label: t('how.stamp.person', { defaultValue: 'Needs a person' }), shape: 'double' },
  ] as const;

  return (
    <div className="lxh-record" data-step={s} data-live={live ? '' : undefined}>
      <div className="lxh-record__card">
        <p className="lxh-record__tag">
          <span>{t('how.spec.tag', { defaultValue: 'Specimen' })}</span>
          <span>{t('how.spec.invented', { defaultValue: 'an invented posting' })}</span>
        </p>
        <h2 className="lxh-record__role">{t('how.spec.role', { defaultValue: 'Data Analyst Intern, Summer 2027' })}</h2>
        <dl className="lxh-fields">
          <div>
            <dt>{t('how.spec.f.company', { defaultValue: 'Company' })}</dt>
            <dd>{t('how.spec.v.company', { defaultValue: 'Northfield Analytics' })}</dd>
          </div>
          <div>
            <dt>{t('how.spec.f.platform', { defaultValue: 'Read from' })}</dt>
            <dd>{t('how.spec.v.platform', { defaultValue: 'Greenhouse feed' })}</dd>
          </div>
          <div>
            <dt>{t('how.spec.f.req', { defaultValue: 'Requisition' })}</dt>
            <dd className="lxh-mono">R-27-0417</dd>
          </div>
          <div>
            <dt>{t('how.spec.f.where', { defaultValue: 'Location' })}</dt>
            <dd>{t('how.spec.v.where', { defaultValue: 'Chicago, IL' })}</dd>
          </div>
        </dl>

        <div className="lxh-gauge-head">
          <p className="lxh-step" aria-live="polite">
            <span className="lxh-step__n">{s > 0 ? s : 1}/7</span>
            <span className="lxh-step__name">{stepName[Math.max(0, s - 1)]}</span>
          </p>
          <p className="lxh-score" aria-hidden={pane !== 'gauge' && pane !== 'rank'}>
            <b>{score}</b>
            <span>/100</span>
          </p>
        </div>

        <div className="lxh-panes" data-pane={pane}>
          <div className="lxh-pane lxh-pane--gauge" aria-hidden={pane !== 'gauge'}>
            <div className="lxh-bar" role="img" aria-label={t('how.spec.gaugeLabel', { defaultValue: '100 points of evidence, drawn in proportion' })}>
              {EVIDENCE.map((e, i) => (
                <span key={e.key} className="lxh-seg" data-mark={mark(i)} style={{ flexGrow: e.points, ['--i' as string]: i }} />
              ))}
              <span className="lxh-tick lxh-tick--60" />
              <span className="lxh-tick lxh-tick--85" />
            </div>
            <div className="lxh-scale" aria-hidden>
              <span className="lxh-scale__60">60</span>
              <span className="lxh-scale__85">85</span>
              <span className="lxh-scale__100">100</span>
            </div>
            <p className="lxh-verdict">
              <span data-on={score >= 85 ? '' : undefined}>
                {t('how.spec.verified', { defaultValue: '85 and over: verified' })}
              </span>
              <span>{t('how.spec.probable', { defaultValue: '60 to 84: probable' })}</span>
              <span>{t('how.spec.person', { defaultValue: 'under 60: to a person' })}</span>
            </p>
            <ul className="lxh-legend">
              {EVIDENCE.map((e, i) => (
                <li key={e.key} data-mark={mark(i)}>
                  <i aria-hidden />
                  <span>{evidenceLabel[e.key]}</span>
                  <b>{e.points}</b>
                </li>
              ))}
            </ul>
          </div>

          <div className="lxh-pane lxh-pane--rank" aria-hidden={pane !== 'rank'}>
            <div className="lxh-bar lxh-bar--weights" role="img" aria-label={t('how.spec.weightsLabel', { defaultValue: 'Relevance weights, drawn in proportion' })}>
              {WEIGHTS.map((w, i) => (
                <span key={w.key} className="lxh-seg" data-mark={2} style={{ flexGrow: w.points, ['--i' as string]: i }} />
              ))}
            </div>
            <ul className="lxh-legend">
              {WEIGHTS.map((w) => (
                <li key={w.key} data-mark={2}>
                  <i aria-hidden />
                  <span>{weightLabel[w.key]}</span>
                  <b>+{w.points}</b>
                </li>
              ))}
            </ul>
          </div>

          <div className="lxh-pane lxh-pane--stamps" aria-hidden={pane !== 'stamps'}>
            <ul className="lxh-stamps">
              {stamps.map((st, i) => (
                <li key={st.id} data-shape={st.shape} style={{ ['--r' as string]: `${[-4, 3, -2, 4, -3][i]}deg` }}>
                  <span>{st.label}</span>
                </li>
              ))}
            </ul>
          </div>

          <div className="lxh-pane lxh-pane--alert" aria-hidden={pane !== 'alert'}>
            {s === 6 ? <AlertSlip /> : <ReviewSlip />}
          </div>
        </div>
      </div>
    </div>
  );
}

function AlertSlip() {
  const { t } = useTranslation('c-rmhladder');
  const rows = [
    t('how.alert.c1', { defaultValue: 'Verified with at least 75 points' }),
    t('how.alert.c2', { defaultValue: 'In the United States' }),
    t('how.alert.c3', { defaultValue: 'Early-career, yes or probable' }),
    t('how.alert.c4', { defaultValue: 'Above your relevance threshold' }),
    t('how.alert.c5', { defaultValue: 'None of your blocked keywords' }),
    t('how.alert.c6', { defaultValue: 'New to you' }),
  ];
  return (
    <div className="lxh-slip">
      <p className="lxh-slip__head">{t('how.alert.head', { defaultValue: 'An alert goes out when all six hold' })}</p>
      <ol>
        {rows.map((r) => (
          <li key={r}>
            <span aria-hidden>✓</span>
            {r}
          </li>
        ))}
      </ol>
      <p className="lxh-slip__foot">{t('how.alert.quiet', { defaultValue: 'Quiet hours hold it until morning.' })}</p>
    </div>
  );
}

function ReviewSlip() {
  const { t } = useTranslation('c-rmhladder');
  return (
    <div className="lxh-slip lxh-slip--review">
      <p className="lxh-slip__head">{t('how.review.head', { defaultValue: 'Review task' })}</p>
      <dl>
        <div>
          <dt>{t('how.review.reason', { defaultValue: 'Reason' })}</dt>
          <dd>{t('how.review.reasonV', { defaultValue: 'A search page, not a posting' })}</dd>
        </div>
        <div>
          <dt>{t('how.review.held', { defaultValue: 'Held back from' })}</dt>
          <dd>{t('how.review.heldV', { defaultValue: 'the public board, and from alerts' })}</dd>
        </div>
        <div>
          <dt>{t('how.review.owner', { defaultValue: 'Resolved by' })}</dt>
          <dd>{t('how.review.ownerV', { defaultValue: 'an admin, who reads it' })}</dd>
        </div>
      </dl>
    </div>
  );
}
