/**
 * n(ξ), the year condition: the works a search found, per year, as measured strokes on one linear scale, from the
 * `years` facet the search already returned (no extra call). The selected range is a 4px bar with bold years and the
 * reader's pencil; the open year (this one) ends dashed; a year dated in the future is shown as found, dotted, with
 * its count in words. Two native range inputs (the transit handles) ride under the strokes with a readout in the
 * worked-out hand ("∴ 2020 to 2026, 87,615 works"); the From and To fields and Apply years say the same in numbers, and
 * "Years as a table" is the table twin. Applying changes the address (`onApply`), so Back undoes it.
 */
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { YearCount } from '@/lib/rmh-research/scholar/types';
import { formatFigure, Legend, Measure, Therefore } from './notation';

const SHOWN = 16;
const MAX_SHOWN = 40;

export interface YearConditionProps {
  years: readonly YearCount[];
  from?: number | undefined;
  to?: number | undefined;
  /** 'results': the years of the rows gathered, not the index's own count. */
  scope?: 'index' | 'results';
  /** What is counted, in words: "crispr". */
  what: string;
  /** Every other search parameter, kept in the form so it works before hydration. */
  hidden: Record<string, string>;
  onApply: (from: number | undefined, to: number | undefined) => void;
}

function asYear(v: string): number | undefined {
  const t = v.trim();
  const n = Number(t);
  return /^\d{4}$/.test(t) && n >= 1500 && n <= 2100 ? n : undefined;
}

export function YearCondition({ years, from, to, scope = 'index', what, hidden, onApply }: YearConditionProps) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const id = useId();
  const fig = (n: number) => formatFigure(n, i18n.language);
  const thisYear = new Date().getUTCFullYear();

  const past = years.filter((y) => y.year <= thisYear).sort((a, b) => a.year - b.year);
  const future = years.filter((y) => y.year > thisYear).sort((a, b) => a.year - b.year);
  const futureTotal = future.reduce((n, y) => n + y.count, 0);
  const last = past.at(-1)?.year ?? thisYear;
  // The last sixteen years; the shown opens further back when the selected range starts before it.
  const reach = Math.min(MAX_SHOWN, Math.max(SHOWN, from ? last - from + 1 : 0));
  const shown = past.slice(-reach);
  const first = shown[0]?.year ?? last;
  const byYear = new Map(shown.map((y) => [y.year, y.count]));
  const base = Math.max(1, ...shown.map((y) => y.count));
  const peak = shown.reduce((a, b) => (b.count > a.count ? b : a), shown[0] ?? { year: last, count: 0 });

  const [lo, setLo] = useState<number>(from ?? first);
  const [hi, setHi] = useState<number>(to ?? last);
  const [a, setA] = useState(from ? String(from) : '');
  const [b, setB] = useState(to ? String(to) : '');

  const inRange = (year: number) => (from == null || year >= from) && (to == null || year <= to);
  const selected = from != null || to != null;
  const lowest = Math.min(lo, hi);
  const highest = Math.max(lo, hi);
  const readout = shown.filter((y) => y.year >= lowest && y.year <= highest).reduce((n, y) => n + y.count, 0);
  const plain = (n: number) => String(n);

  const commitRange = (l: number, h: number) => onApply(Math.min(l, h), Math.max(l, h));
  const apply = () => {
    const f = asYear(a);
    const e = asYear(b);
    if (f != null && e != null && f > e) onApply(e, f);
    else onApply(f, e);
  };

  const valueText = (year: number) => {
    const n = byYear.get(year);
    return n == null ? String(year) : t('rr-yc-valuetext', { defaultValue: '{{year}}, {{n}} works', year: plain(year), n: fig(n) });
  };

  if (shown.length < 2) return null;

  return (
    <figure className="sr-yc" aria-labelledby={`${id}-h`}>
      <h2 id={`${id}-h`} className="sr-yc-h">
        {t('rr-yc-title', { defaultValue: 'The year condition' })}
      </h2>
      <p className="sr-yc-def">
        <span className="rr-formula" dir="ltr">
          n(ξ)
        </span>{' '}
        {t('rr-yc-def', { defaultValue: '= works about {{what}}, dated ξ', what })}
      </p>
      <p className="sr-yc-scope">
        {scope === 'results'
          ? t('rr-yc-scope-results', { defaultValue: 'The years of these results. One linear scale.' })
          : t('rr-yc-scope', { defaultValue: 'Since {{year}}. One linear scale.', year: plain(first) })}
      </p>
      <ol className="sr-yc-rows">
        {shown.map((y, i) => {
          const sel = selected && inRange(y.year);
          return (
            <li key={y.year} className="sr-yc-row" data-in={sel ? '' : undefined}>
              <span className="sr-yc-y rr-num">{plain(y.year)}</span>
              <Measure
                value={y.count}
                base={base}
                state={y.year === thisYear ? 'open' : 'counted'}
                label={plain(y.year)}
                showValue={false}
                order={i}
                className="sr-yc-m"
              />
              <span className="sr-yc-n rr-num">{fig(y.count)}</span>
            </li>
          );
        })}
        {future.map((y) => (
          <li key={y.year} className="sr-yc-row sr-yc-row--future">
            <span className="sr-yc-y rr-num">{plain(y.year)}</span>
            <Measure value={y.count} base={base} state="outside" label={plain(y.year)} showValue={false} className="sr-yc-m" />
            <span className="sr-yc-n rr-num">{fig(y.count)}</span>
          </li>
        ))}
      </ol>
      {futureTotal > 0 ? (
        <p className="sr-yc-future">
          {t('rr-yc-future', {
            defaultValue: '{{n}} works carry the year {{year}}',
            n: fig(futureTotal),
            year: plain(future.at(-1)?.year ?? thisYear + 1),
          })}
        </p>
      ) : null}
      <figcaption className="rr-vh">
        {t('rr-yc-summary', {
          defaultValue: '{{first}} to {{last}}, peak {{peak}} with {{n}}',
          first: plain(first),
          last: plain(last),
          peak: plain(peak.year),
          n: fig(peak.count),
        })}
      </figcaption>
      <Legend marks={['counted', 'open', 'outside']} />

      <div className="sr-yc-ranges">
        <div className="sr-yc-range">
          <label htmlFor={`${id}-lo`}>{t('rr-sr-from', { defaultValue: 'From' })}</label>
          <input
            id={`${id}-lo`}
            type="range"
            min={first}
            max={last}
            step={1}
            value={Math.min(Math.max(lo, first), last)}
            aria-valuetext={valueText(lo)}
            onChange={(e) => {
              setLo(Number(e.target.value));
              setA(e.target.value);
            }}
            onPointerUp={() => commitRange(lo, hi)}
            onKeyUp={(e) => {
              if (e.key.startsWith('Arrow') || e.key === 'Home' || e.key === 'End' || e.key.startsWith('Page')) commitRange(lo, hi);
            }}
          />
        </div>
        <div className="sr-yc-range">
          <label htmlFor={`${id}-hi`}>{t('rr-sr-to', { defaultValue: 'To' })}</label>
          <input
            id={`${id}-hi`}
            type="range"
            min={first}
            max={last}
            step={1}
            value={Math.min(Math.max(hi, first), last)}
            aria-valuetext={valueText(hi)}
            onChange={(e) => {
              setHi(Number(e.target.value));
              setB(e.target.value);
            }}
            onPointerUp={() => commitRange(lo, hi)}
            onKeyUp={(e) => {
              if (e.key.startsWith('Arrow') || e.key === 'Home' || e.key === 'End' || e.key.startsWith('Page')) commitRange(lo, hi);
            }}
          />
        </div>
      </div>
      <p className="sr-yc-read rr-hand-worked" aria-live="polite">
        <Therefore silent />
        {t('rr-yc-read', { defaultValue: '{{from}} to {{to}}, {{n}} works', from: plain(lowest), to: plain(highest), n: fig(readout) })}
      </p>

      <form
        className="sr-yc-form"
        action="/rmh-research/search"
        method="get"
        onSubmit={(e) => {
          e.preventDefault();
          apply();
        }}
      >
        {Object.entries(hidden).map(([k, v]) => (
          <input key={k} type="hidden" name={k} value={v} />
        ))}
        <div className="sr-yc-fields">
          <label className="rr-field">
            <span className="rr-field-label">{t('rr-sr-from', { defaultValue: 'From' })}</span>
            <input className="rr-input" name="from" inputMode="numeric" pattern="[0-9]{4}" maxLength={4} value={a} placeholder="1990" onChange={(e) => setA(e.target.value)} />
          </label>
          <label className="rr-field">
            <span className="rr-field-label">{t('rr-sr-to', { defaultValue: 'To' })}</span>
            <input className="rr-input" name="to" inputMode="numeric" pattern="[0-9]{4}" maxLength={4} value={b} placeholder="2026" onChange={(e) => setB(e.target.value)} />
          </label>
        </div>
        <button type="submit" className="rr-btn rr-btn--sm">
          {t('rr-cp-apply-years', { defaultValue: 'Apply years' })}
        </button>
      </form>

      <details className="sr-yc-table">
        <summary>{t('rr-yc-table', { defaultValue: 'Years as a table' })}</summary>
        <table>
          <caption className="rr-vh">{t('rr-yc-table-caption', { defaultValue: 'Works per year' })}</caption>
          <thead>
            <tr>
              <th scope="col">{t('rr-yc-col-year', { defaultValue: 'Year' })}</th>
              <th scope="col">{t('rr-yc-col-works', { defaultValue: 'Works' })}</th>
            </tr>
          </thead>
          <tbody>
            {[...shown, ...future].map((y) => (
              <tr key={y.year}>
                <th scope="row">{plain(y.year)}</th>
                <td className="rr-num">{fig(y.count)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}
