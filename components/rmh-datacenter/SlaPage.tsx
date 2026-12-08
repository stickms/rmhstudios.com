/**
 * /rmh-datacenter/sla — what we sign, set out as the form it is: a three-part carbonless schedule, four numbered parts,
 * and at the foot a perforated stub that prices a bad month.
 *
 * The schedule, the allowances and the calculator all run on `lib/datacenter/sla.ts`, so the table a customer reads and
 * the credit the calculator gives cannot drift apart. The calculator is client-only arithmetic: nothing is sent. The
 * month is drawn as one dot per minute (43,200 in a 30-day month, 240 to a row); the downtime blots minutes from the
 * top left, so the 26 seconds the commitment allows is visibly less than half of one dot. Drawn once per input change,
 * no loop, so there is nothing to pause under reduced motion.
 */
import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import {
  CREDIT_TIERS,
  POWER_COOLING_SLA,
  RESPONSE_MINUTES,
  allowance,
  availability,
  creditFor,
} from '@/lib/datacenter/sla';
import { DcLink, PanelHead } from './chrome';

/** Availability as a percentage with enough places to tell 99.999 from 99.998. */
function pct(a: number): string {
  return `${(a * 100).toFixed(4).replace(/0+$/, '').replace(/\.$/, '')}%`;
}

/** Minutes to a row of the month grid. */
const COLS = 240;
/** The loupe shows the first 24 x 6 = 144 minutes of the month, re-wrapped so each is large enough to see. */
const LOUPE_COLS = 24;
const LOUPE_ROWS = 6;

/** How much of minute `i` (0-based) the downtime blots, 0 to 1. */
function blot(downMinutes: number, i: number): number {
  return Math.min(1, Math.max(0, downMinutes - i));
}

function MonthGrid({ downSeconds, days, label }: { downSeconds: number; days: number; label: string }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const fmt = useLocaleFormat();
  const main = useRef<HTMLCanvasElement>(null);
  const loupe = useRef<HTMLCanvasElement>(null);
  const rows = (days * 1440) / COLS;
  const down = downSeconds / 60;

  useEffect(() => {
    const cv = main.current;
    const ctx = cv?.getContext('2d');
    if (!cv || !ctx) return;
    const css = getComputedStyle(cv);
    const ink = css.getPropertyValue('--sl-ink').trim() || '#eef1f3';
    const red = css.getPropertyValue('--sl-red').trim() || '#ffb347';
    // Two canvas pixels to a minute: the dot is the top-left pixel of its cell, the blot fills the cell.
    ctx.clearRect(0, 0, cv.width, cv.height);
    ctx.globalAlpha = 0.34;
    ctx.fillStyle = ink;
    for (let r = 0; r < rows; r++) for (let c = 0; c < COLS; c++) ctx.fillRect(c * 2, r * 2, 1, 1);
    ctx.fillStyle = red;
    const whole = Math.floor(down);
    ctx.globalAlpha = 1;
    for (let i = 0; i < whole; i++) ctx.fillRect((i % COLS) * 2, Math.floor(i / COLS) * 2, 2, 2);
    const part = blot(down, whole);
    if (part > 0 && whole < COLS * rows) {
      ctx.globalAlpha = part;
      ctx.fillRect((whole % COLS) * 2, Math.floor(whole / COLS) * 2, 2, 2);
    }
    ctx.globalAlpha = 1;
  }, [down, rows]);

  useEffect(() => {
    const cv = loupe.current;
    const ctx = cv?.getContext('2d');
    if (!cv || !ctx) return;
    const css = getComputedStyle(cv);
    const ink = css.getPropertyValue('--sl-ink').trim() || '#eef1f3';
    const red = css.getPropertyValue('--sl-red').trim() || '#ffb347';
    const cell = 12;
    ctx.clearRect(0, 0, cv.width, cv.height);
    for (let r = 0; r < LOUPE_ROWS; r++) {
      for (let c = 0; c < LOUPE_COLS; c++) {
        const i = r * LOUPE_COLS + c;
        ctx.globalAlpha = 0.3;
        ctx.fillStyle = ink;
        ctx.fillRect(c * cell + 1, r * cell + 1, cell - 3, cell - 3);
        const b = blot(down, i);
        if (b > 0) {
          ctx.globalAlpha = b;
          ctx.fillStyle = red;
          ctx.fillRect(c * cell + 1, r * cell + 1, cell - 3, cell - 3);
        }
      }
    }
    ctx.globalAlpha = 1;
  }, [down]);

  return (
    <div className="sl-grid">
      <figure className="sl-month">
        <canvas ref={main} width={COLS * 2} height={rows * 2} role="img" aria-label={label} />
        <figcaption className="sl-mono">
          {t('sla-minutes-count', { defaultValue: '{{n}} minutes', n: fmt.number(days * 1440) })}
        </figcaption>
      </figure>
      <figure className="sl-loupe">
        <canvas ref={loupe} width={LOUPE_COLS * 12} height={LOUPE_ROWS * 12} aria-hidden="true" />
      </figure>
    </div>
  );
}

function Stub() {
  const { t, i18n } = useTranslation('c-rmh-datacenter');
  const minutesId = useId();
  const daysId = useId();
  const rangeId = useId();
  const [minutes, setMinutes] = useState('3');
  const [days, setDays] = useState(30);
  const downMinutes = Math.max(0, Number(minutes) || 0);
  const down = downMinutes * 60;
  const avail = availability(down, days);
  const credit = creditFor(avail);
  const allow = allowance(POWER_COOLING_SLA, days);
  const dots = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 2 });
  return (
    <section className="sl-stub" aria-labelledby="sl-stub-h">
      <div className="sl-perf" aria-hidden="true">
        <span>{t('sla-stub-tear', { defaultValue: 'Tear here: the stub is yours to keep' })}</span>
      </div>
      <p className="sl-part-no sl-mono">{t('sla-calc-kicker', { defaultValue: 'Credit calculator' })}</p>
      <h2 id="sl-stub-h" className="sl-part-title">
        {t('sla-calc-heading', { defaultValue: 'A bad month, priced' })}
      </h2>
      <p className="sl-note">
        {t('sla-calc-note', {
          defaultValue:
            'A month is one dot a minute. Type the minutes both feeds were down and the downtime is blotted out from the top left. Nothing you type leaves this page.',
        })}
      </p>

      <div className="sl-fields">
        <label className="sl-field" htmlFor={minutesId}>
          <span className="sl-label sl-mono">
            {t('sla-calc-minutes', { defaultValue: 'Minutes both feeds were down' })}
          </span>
          <input
            id={minutesId}
            className="sl-input sl-mono"
            type="number"
            inputMode="decimal"
            min={0}
            step="any"
            value={minutes}
            onChange={(e) => setMinutes(e.target.value)}
          />
        </label>
        <label className="sl-field" htmlFor={daysId}>
          <span className="sl-label sl-mono">{t('sla-calc-days', { defaultValue: 'Days in the month' })}</span>
          <select
            id={daysId}
            className="sl-input sl-mono"
            value={days}
            onChange={(e) => setDays(Number(e.target.value))}
          >
            {[28, 29, 30, 31].map((d) => (
              <option key={d} value={d}>
                {d}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="sl-slide">
        <label className="sl-label sl-mono" htmlFor={rangeId}>
          {t('sla-calc-slider', { defaultValue: 'Slide it: 0 to 240 minutes' })}
        </label>
        <input
          id={rangeId}
          className="sl-range"
          type="range"
          min={0}
          max={240}
          step={0.5}
          value={Math.min(240, downMinutes)}
          onChange={(e) => setMinutes(e.target.value)}
        />
      </div>

      <MonthGrid
        downSeconds={Math.min(down, days * 86400)}
        days={days}
        label={t('sla-grid-alt', {
          defaultValue: 'The month as {{n}} dots, one a minute, with the downtime blotted out',
          n: dots.format(days * 1440),
        })}
      />
      <p className="sl-loupe-note sl-mono">
        {t('sla-loupe', {
          defaultValue: 'Loupe, top left: the first {{n}} minutes. The commitment allows {{s}} s a month.',
          n: LOUPE_COLS * LOUPE_ROWS,
          s: Math.round(allow),
        })}
      </p>

      <dl className="sl-out" aria-live="polite">
        <div>
          <dt className="sl-label sl-mono">{t('sla-calc-availability', { defaultValue: 'Availability' })}</dt>
          <dd className="sl-typed sl-mono">{pct(avail)}</dd>
        </div>
        <div>
          <dt className="sl-label sl-mono">
            {t('sla-calc-credit', { defaultValue: 'Credit on the affected charge' })}
          </dt>
          <dd className="sl-typed sl-mono" data-credit={credit > 0 ? 'true' : undefined}>
            {Math.round(credit * 100)}%
          </dd>
        </div>
        <div>
          <dt className="sl-label sl-mono">{t('sla-calc-dots', { defaultValue: 'Of the month, blotted' })}</dt>
          <dd className="sl-typed sl-mono">
            {t('sla-calc-dots-v', {
              defaultValue: '{{n}} of {{total}} dots',
              n: dots.format(Math.min(down / 60, days * 1440)),
              total: dots.format(days * 1440),
            })}
          </dd>
        </div>
      </dl>
    </section>
  );
}

export default function SlaPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const allowanceSeconds = allowance(POWER_COOLING_SLA, 30);
  const secs = (s: number) =>
    s < 120
      ? t('sla-seconds', { defaultValue: '{{n}} s', n: Math.round(s) })
      : t('sla-minutes', { defaultValue: '{{n}} min', n: Math.round(s / 60) });

  const commitments = [
    {
      k: 'p',
      label: t('sla-stat-power', { defaultValue: 'Power and cooling' }),
      figure: pct(POWER_COOLING_SLA),
      note: t('sla-stat-power-desc', {
        defaultValue: 'About {{s}} seconds a 30-day month',
        s: Math.round(allowanceSeconds),
      }),
    },
    {
      k: 'n',
      label: t('sla-stat-network', { defaultValue: 'Blended transit' }),
      figure: '100%',
      note: t('sla-stat-network-desc', { defaultValue: 'On diverse ports, both sides up' }),
    },
    {
      k: '1',
      label: t('sla-stat-p1', { defaultValue: 'P1 remote hands' }),
      figure: `${RESPONSE_MINUTES.p1} min`,
      note: t('sla-stat-p1-desc', { defaultValue: 'From ticket to an engineer at the cabinet' }),
    },
    {
      k: 'o',
      label: t('sla-stat-noc', { defaultValue: 'NOC acknowledgement' }),
      figure: `${RESPONSE_MINUTES.noc} min`,
      note: t('sla-stat-noc-desc', { defaultValue: 'At any hour, by a named person' }),
    },
  ];

  const response = [
    [
      t('sla-p1', { defaultValue: 'P1 · service down' }),
      t('sla-p1-desc', {
        defaultValue: 'An engineer at the cabinet within {{n}} minutes, at every campus, at any hour.',
        n: RESPONSE_MINUTES.p1,
      }),
    ],
    [
      t('sla-p2', { defaultValue: 'P2 · degraded' }),
      t('sla-p2-desc', {
        defaultValue: 'Working on it within {{n}} minutes, with an update every hour until it is closed.',
        n: RESPONSE_MINUTES.p2,
      }),
    ],
    [
      t('sla-p3', { defaultValue: 'P3 · request' }),
      t('sla-p3-desc', {
        defaultValue: 'Scheduled by the next business day; anything over an hour of hands is quoted first.',
      }),
    ],
    [
      t('sla-maint', { defaultValue: 'Maintenance' }),
      t('sla-maint-desc', {
        defaultValue:
          'Planned windows published a quarter ahead. Emergency work announced within {{n}} minutes of the decision, never after it, and never counted against you.',
        n: RESPONSE_MINUTES.emergencyNotice,
      }),
    ],
  ];

  const exclusions = [
    t('sla-excl-1', { defaultValue: 'A single-corded device that lost its one feed. Buy the second cord.' }),
    t('sla-excl-2', {
      defaultValue: 'Load above the contracted kilowatts on a cabinet, once we have told you in writing.',
    }),
    t('sla-excl-3', { defaultValue: 'Work you asked for in a window you approved.' }),
    t('sla-excl-4', {
      defaultValue:
        'Nothing else. Weather, the utility and our suppliers are our problem, which is why there are two of each.',
    }),
  ];

  return (
    <div className="sl-page">
      <div className="sl-form">
        <header className="sl-head">
          <PanelHead id="sla" />
          <p className="dc-label sl-formno sl-mono">
            {t('sla-form-no', { defaultValue: 'Schedule C · Service levels · In three parts' })}
          </p>
          <h1 className="sl-h1">
            <span>{t('sla-title-a', { defaultValue: 'What we sign' })}</span>{' '}
            <em>{t('sla-title-b', { defaultValue: 'and what it costs us when we miss.' })}</em>
          </h1>
          <p className="sl-lede">
            {t('sla-lede', {
              defaultValue:
                'An availability figure without a credit schedule is a slogan. These are the commitments in the master services agreement, the arithmetic behind the credits, and the things that do not count as an outage, stated before you need them.',
            })}
          </p>
          <ul className="sl-copies sl-mono" aria-label={t('sla-copies', { defaultValue: 'Copies' })}>
            <li data-copy="1">{t('sla-copy-1', { defaultValue: 'Customer' })}</li>
            <li data-copy="2">{t('sla-copy-2', { defaultValue: 'Network operations' })}</li>
            <li data-copy="3">{t('sla-copy-3', { defaultValue: 'Finance' })}</li>
          </ul>
        </header>

        <section className="sl-part" aria-labelledby="sl-p1">
          <p className="sl-part-no sl-mono">{t('sla-part-1', { defaultValue: 'Part 1' })}</p>
          <h2 id="sl-p1" className="sl-part-title">
            {t('sla-part-1-title', { defaultValue: 'Commitments' })}
          </h2>
          <ol className="sl-rows">
            {commitments.map((c, i) => (
              <li key={c.k} className="sl-row">
                <span className="sl-rn sl-mono">1.{i + 1}</span>
                <span className="sl-rt">
                  <b>{c.label}</b>
                  <span>{c.note}</span>
                </span>
                <span className="sl-fig sl-mono">{c.figure}</span>
              </li>
            ))}
          </ol>
        </section>

        <section className="sl-part" aria-labelledby="sl-p2">
          <p className="sl-part-no sl-mono">{t('sla-part-2', { defaultValue: 'Part 2' })}</p>
          <h2 id="sl-p2" className="sl-part-title">
            {t('sla-credits-heading', { defaultValue: 'The schedule, from the first missed minute' })}
          </h2>
          <p className="sl-note">
            {t('sla-credits-lede', {
              defaultValue:
                'Measured per calendar month, per cabinet feed, from our own metering. A minute is down when both the A and the B feed are out of tolerance at once, or when inlet air leaves the contracted envelope. Losing one side of a 2N pair is not an outage: the cabinet kept running, which is what you bought two sides for.',
            })}
          </p>
          <table className="sl-table">
            <caption>
              {t('sla-table-caption', { defaultValue: 'Monthly availability and the credit it earns' })}
            </caption>
            <thead>
              <tr>
                <th scope="col">{t('sla-th-below', { defaultValue: 'Availability below' })}</th>
                <th scope="col" className="is-num">
                  {t('sla-th-down', { defaultValue: 'Downtime past, 30 days' })}
                </th>
                <th scope="col" className="is-num">
                  {t('sla-th-credit', { defaultValue: 'Credit' })}
                </th>
              </tr>
            </thead>
            <tbody>
              {CREDIT_TIERS.map((tier) => (
                <tr key={tier.below}>
                  <th scope="row" className="sl-mono">
                    {pct(tier.below)}
                  </th>
                  <td className="is-num sl-mono">{secs(allowance(tier.below, 30))}</td>
                  <td className="is-num sl-mono sl-credit">{Math.round(tier.credit * 100)}%</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>

        <section className="sl-part" aria-labelledby="sl-p3">
          <p className="sl-part-no sl-mono">{t('sla-part-3', { defaultValue: 'Part 3' })}</p>
          <h2 id="sl-p3" className="sl-part-title">
            {t('sla-resp-heading', { defaultValue: 'Who answers, and how fast' })}
          </h2>
          <dl className="sl-rows sl-dl">
            {response.map(([term, body], i) => (
              <div key={i} className="sl-row">
                <dt className="sl-rn sl-mono">3.{i + 1}</dt>
                <dd className="sl-rt">
                  <b>{term}</b>
                  <span>{body}</span>
                </dd>
              </div>
            ))}
          </dl>
        </section>

        <section className="sl-part" aria-labelledby="sl-p4">
          <p className="sl-part-no sl-mono">{t('sla-part-4', { defaultValue: 'Part 4' })}</p>
          <h2 id="sl-p4" className="sl-part-title">
            {t('sla-excl-heading', { defaultValue: 'What does not count, said plainly' })}
          </h2>
          <ol className="sl-rows">
            {exclusions.map((x, i) => (
              <li key={i} className="sl-row">
                <span className="sl-rn sl-mono">4.{i + 1}</span>
                <span className="sl-rt">
                  <span>{x}</span>
                </span>
              </li>
            ))}
          </ol>
        </section>

        <Stub />
      </div>

      <footer className="sl-sign">
        <p className="sl-sign-h">
          {t('sla-cta-heading', { defaultValue: 'Read the master services agreement first' })}
        </p>
        <p className="sl-note">
          {t('sla-cta-body', {
            defaultValue:
              'We send the whole agreement, credits and exclusions included, before the quote rather than after it.',
          })}
        </p>
        <div className="sl-sign-row">
          <DcLink to="/rmh-datacenter/contact" className="sl-btn">
            <span aria-hidden="true">✕</span> {t('sla-cta-button', { defaultValue: 'Ask for the agreement' })}
          </DcLink>
          <DcLink to="/rmh-datacenter/platform" className="sl-link">
            {t('see-the-platform', { defaultValue: 'See the platform' })}
          </DcLink>
        </div>
      </footer>
    </div>
  );
}
