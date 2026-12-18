/**
 * Lists, tables, figures, records and states on paper (paper.css, LISTS and FIGURES). Rows are separated by a hair;
 * a table is a real table; the one figure is `Bars`, in solid ink on one linear scale with its numbers in the typed
 * hand, and always with its table beside it in the DOM. Nothing shimmers or pulses.
 */
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Act, Copy, Stamp, type ActTarget } from './controls';

const NS = 'c-rmh-research';
const cx = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(' ');

/** A link target without a function: what a title or a bar can be. */
export type LinkTarget = Extract<ActTarget, { to: string }> | { href: string };

function TargetLink({ target, className, children }: { target: LinkTarget; className?: string; children: ReactNode }) {
  return 'to' in target ? (
    <Link
      className={className}
      to={target.to as never}
      params={target.params as never}
      search={target.search as never}
      hash={target.hash}
      replace={target.replace}
      resetScroll={target.resetScroll}
    >
      {children}
    </Link>
  ) : (
    <a className={className} href={target.href}>
      {children}
    </a>
  );
}

// ── Rows ─────────────────────────────────────────────────────────────────

/** `ol` or `ul`, rows separated by a hair. `numbered` puts each row's `n` in the margin column from 861px (a wide part). */
export function Rows({ children, ordered, numbered, className, label }: { children: ReactNode; ordered?: boolean; numbered?: boolean; className?: string; label?: string }) {
  const Tag = ordered ? 'ol' : 'ul';
  return (
    <Tag className={cx('pp-rows', numbered && 'pp-rows--numbered', className)} aria-label={label}>
      {children}
    </Tag>
  );
}

/** One row of `Rows` with its number or year in the typed hand (margin column from 861px on a wide part). */
export function Row({ n, children }: { n?: ReactNode; children: ReactNode }) {
  return (
    <li>
      {n != null ? <span className="pp-row-n">{n}</span> : null}
      <div>{children}</div>
    </li>
  );
}

export interface PaperRowProps {
  /** The row's number in the list, in the typed hand. */
  n?: ReactNode;
  title: string;
  link: LinkTarget;
  /** Author names; at most three are shown, then "et al.". */
  authors?: readonly string[];
  /** The source has more authors than it lists. */
  moreAuthors?: boolean;
  /** The typed line: "2024 · Nature · cited by 1,204 · open access". */
  line?: ReactNode;
  /** "Read here", when the site may serve a free copy. */
  read?: LinkTarget | null;
  /** The page's own Keep control (`Check`), at the row's end. */
  keep?: ReactNode;
  /** Another act at the row's end. */
  extra?: ReactNode;
  /** The row arrived after the sheet was held: it fades in once. */
  arrived?: boolean;
}

/** A paper as a row: title, authors, a typed line, and at the end "Read here" and Keep. No bars, no weights by citation. */
export function PaperRow({ n, title, link, authors, moreAuthors, line, read, keep, extra, arrived }: PaperRowProps) {
  const { t } = useTranslation(NS);
  const names = (authors ?? []).filter(Boolean);
  const shown = names.slice(0, 3);
  const etAl = moreAuthors || names.length > 3;
  return (
    <li className={cx(arrived && 'pp-row-in')}>
      {n != null ? <span className="pp-row-n">{n}</span> : null}
      <div className="pp-paper-row">
        <p className="pp-paper-title">
          <TargetLink target={link}>
            <bdi dir="auto">{title}</bdi>
          </TargetLink>
        </p>
        {shown.length ? (
          <p className="pp-paper-authors">
            {shown.map((a, i) => (
              <span key={`${a}-${i}`}>
                {i ? ', ' : ''}
                <bdi dir="auto">{a}</bdi>
              </span>
            ))}
            {etAl ? ` ${t('rr-et-al', { defaultValue: 'et al.' })}` : ''}
          </p>
        ) : null}
        {line ? <p className="pp-row-typed">{line}</p> : null}
        {read || keep || extra ? (
          <div className="pp-row-end">
            {read ? (
              <Act {...read}>{t('rr-xrow-read', { defaultValue: 'Read here' })}</Act>
            ) : null}
            {keep}
            {extra}
          </div>
        ) : null}
      </div>
    </li>
  );
}

export interface PersonRowProps {
  n?: ReactNode;
  name: string;
  link: LinkTarget;
  institution?: string | null;
  /** The typed line: "r 42 · h 60 · 214 works". */
  line?: ReactNode;
  extra?: ReactNode;
}

/** A researcher as a row: name (a link), institution, a typed line. */
export function PersonRow({ n, name, link, institution, line, extra }: PersonRowProps) {
  return (
    <li>
      {n != null ? <span className="pp-row-n">{n}</span> : null}
      <div className="pp-person-row">
        <p className="pp-paper-title">
          <TargetLink target={link}>
            <bdi dir="auto">{name}</bdi>
          </TargetLink>
        </p>
        {institution ? (
          <p className="pp-person-inst">
            <bdi dir="auto">{institution}</bdi>
          </p>
        ) : null}
        {line ? <p className="pp-row-typed">{line}</p> : null}
        {extra}
      </div>
    </li>
  );
}

/** "Previous", "Page 2 of 50", "Next" as words. A neighbour that is not there is left out. */
export function Pager({ page, pages, previous, next }: { page: number; pages?: number | null; previous?: ActTarget | null; next?: ActTarget | null }) {
  const { t } = useTranslation(NS);
  return (
    <nav className="pp-pager" aria-label={t('pp-pager', { defaultValue: 'Pages' })}>
      {previous ? <Act {...previous}>{t('pp-previous', { defaultValue: 'Previous' })}</Act> : null}
      <span className="pp-pager-place">
        {pages
          ? t('pp-page-of', { defaultValue: 'Page {{page}} of {{pages}}', page, pages })
          : t('pp-page', { defaultValue: 'Page {{page}}', page })}
      </span>
      {next ? <Act {...next}>{t('pp-next', { defaultValue: 'Next' })}</Act> : null}
    </nav>
  );
}

// ── Record ───────────────────────────────────────────────────────────────

export interface RecordRow {
  label: string;
  value: ReactNode;
  /** The value is an identifier: the typed hand, with Copy on it. */
  copy?: string;
  /** The value is data (a count, a date): the typed hand. */
  typed?: boolean;
}

/** A `dl` of label and value rows. The label is in the typed hand, in the margin column on a wide part. */
export function Record({ rows, className }: { rows: readonly RecordRow[]; className?: string }) {
  return (
    <dl className={cx('pp-dl', className)}>
      {rows.map((r) => (
        <div key={r.label} className="pp-dl-row">
          <dt>{r.label}</dt>
          <dd data-typed={r.copy != null || r.typed ? '' : undefined}>
            {r.copy != null ? (
              <span className="pp-dl-value">
                <span>{r.value}</span>
                <Copy text={r.copy} what={r.label} />
              </span>
            ) : (
              r.value
            )}
          </dd>
        </div>
      ))}
    </dl>
  );
}

// ── Table ────────────────────────────────────────────────────────────────

export interface TableColumn {
  key: string;
  label: string;
  /** A number: the typed hand, tabular, end-aligned. */
  numeric?: boolean;
}

export interface TableProps {
  /** What the table is, as its caption (below the table). */
  caption: string;
  columns: readonly TableColumn[];
  rows: readonly Record<string, ReactNode>[];
  /** The first column is each row's name: a row header. */
  rowHeader?: boolean;
  className?: string;
}

/** A real table. Below 640px one of more than three columns is drawn as stacked records, by CSS, from `data-label`. */
export function Table({ caption, columns, rows, rowHeader, className }: TableProps) {
  const stack = columns.length > 3;
  return (
    <div className={cx('pp-table-wrap', className)}>
      <table className="pp-table" data-stack={stack ? '' : undefined}>
        <caption>{caption}</caption>
        <thead>
          <tr>
            {columns.map((c) => (
              <th key={c.key} scope="col" data-num={c.numeric ? '' : undefined} style={c.numeric ? { textAlign: 'end' } : undefined}>
                {c.label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, i) => (
            <tr key={i}>
              {columns.map((c, j) =>
                rowHeader && j === 0 ? (
                  <th key={c.key} scope="row">
                    {row[c.key]}
                  </th>
                ) : (
                  <td key={c.key} data-label={c.label} data-num={c.numeric ? '' : undefined}>
                    {row[c.key]}
                  </td>
                ),
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

// ── Bars ─────────────────────────────────────────────────────────────────

/** The widest a tick label (a year in the typed hand at 11px) runs, with the air it needs either side. */
const TICK_PX = 40;

/**
 * The columns that get a tick label: counted back from the last one so the newest is always named, every `step`th, and
 * the first when it keeps clear of the next. `width` 0 (not measured yet) takes the old rule. Pure.
 */
export function tickSet(count: number, width: number): Set<number> {
  const last = count - 1;
  const out = new Set<number>();
  if (count <= 0) return out;
  if (width <= 0) {
    for (let i = 0; i < count; i += 1) if (i === 0 || i === last || (count > 12 && i % Math.ceil(count / 6) === 0)) out.add(i);
    return out;
  }
  const step = Math.max(1, Math.ceil((count * TICK_PX) / width));
  for (let i = last; i >= 0; i -= step) out.add(i);
  const first = last % step;
  if (first !== 0 && first >= Math.ceil(step * 0.75)) out.add(0);
  return out;
}

export interface BarValue {
  label: string;
  value: number;
  /** A bar that is a link (a year in the search's filters). */
  link?: LinkTarget;
}
export interface BarSeries {
  name: string;
  values: readonly BarValue[];
}
export interface BarsProps {
  series: readonly BarSeries[];
  /** What the numbers count, said in the table's head ("Papers"). */
  unit: string;
  /** Source and scale. */
  caption: string;
  layout: 'across' | 'up';
  /** `shared`: one linear scale for every series. `each`: each series on its own scale, which the caption must say. */
  scale?: 'shared' | 'each';
  /** One column's label marked with a 2px ink line and a word ("published"). */
  mark?: { label: string; text: string };
  /** Formats a value for the typed hand and the table (the reader's digits). */
  format?: (n: number) => string;
  /** The table twin's first column heading. */
  labelHeading?: string;
}

/**
 * The one figure. Solid ink on one linear scale, each bar with its number; a second series is hatched and named in a
 * legend of words, so two series never differ by colour alone. Under it "As a table" shows the same numbers; the table
 * is in the DOM and visually hidden until asked, so a screen reader always has it.
 */
export function Bars({ series, unit, caption, layout, scale = 'shared', mark, format, labelHeading }: BarsProps) {
  const { t } = useTranslation(NS);
  const [open, setOpen] = useState(false);
  const tableId = useId();
  const fmt = format ?? ((n: number) => String(n));
  const labels = Array.from(new Set(series.flatMap((s) => s.values.map((v) => v.label))));
  const max = (s?: BarSeries) => Math.max(0, ...(s ? s.values : series.flatMap((x) => x.values)).map((v) => v.value));
  const shared = max();
  const valueOf = (s: BarSeries, label: string) => s.values.find((v) => v.label === label);
  const ratio = (s: BarSeries, v: number) => {
    const top = scale === 'each' ? max(s) : shared;
    return top > 0 ? Math.max(0, v / top) : 0;
  };
  const dense = layout === 'up' && labels.length > 12;
  const ticksRef = useRef<HTMLDivElement>(null);
  const [wide, setWide] = useState(0);
  useEffect(() => {
    const el = ticksRef.current;
    if (!el) return undefined;
    const read = () => setWide(el.getBoundingClientRect().width);
    read();
    if (typeof ResizeObserver === 'undefined') return undefined;
    const watch = new ResizeObserver(read);
    watch.observe(el);
    return () => watch.disconnect();
  }, [layout]);
  const ticks = tickSet(labels.length, wide);
  const tick = (i: number) => ticks.has(i);
  const legend =
    series.length > 1 ? (
      <ul className="pp-bars-legend">
        {series.map((s, i) => (
          <li key={s.name}>
            <span className="pp-swatch" data-s={i % 2} aria-hidden="true" />
            {s.name}
          </li>
        ))}
      </ul>
    ) : null;
  const figure =
    layout === 'across' ? (
      <ul className="pp-bars-across">
        {labels.map((label) => (
          <li key={label}>
            <span className="pp-bars-label">
              {series.map((s) => valueOf(s, label)?.link).find(Boolean) ? (
                <TargetLink target={series.map((s) => valueOf(s, label)?.link).find(Boolean)!}>{label}</TargetLink>
              ) : (
                label
              )}
            </span>
            <span className="pp-bars-track">
              {series.map((s, i) => {
                const v = valueOf(s, label);
                if (!v) return null;
                return (
                  <span key={s.name} className="pp-bars-line">
                    <span className="pp-bar" data-s={i % 2} style={{ ['--v' as string]: ratio(s, v.value) }} />
                    <span className="pp-bars-n">{fmt(v.value)}</span>
                  </span>
                );
              })}
            </span>
          </li>
        ))}
      </ul>
    ) : (
      <div className={cx('pp-bars-dense-wrap', dense && 'pp-bars-dense')}>
        <div className="pp-bars-up">
          {labels.map((label) => {
            const link = series.map((s) => valueOf(s, label)?.link).find(Boolean);
            return (
              <div key={label} className="pp-bars-col" data-mark={mark?.label === label ? '' : undefined}>
                <div className="pp-bars-stack">
                  {series.map((s, i) => {
                    const v = valueOf(s, label);
                    if (!v) return null;
                    return (
                      <span key={s.name} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'flex-end', blockSize: '100%', flex: '1 1 0', minInlineSize: 0 }}>
                        <span className="pp-bars-col-n">{fmt(v.value)}</span>
                        <span className="pp-bar" data-s={i % 2} style={{ ['--v' as string]: ratio(s, v.value), inlineSize: '100%', maxInlineSize: 22 }} />
                      </span>
                    );
                  })}
                </div>
                {link ? (
                  <TargetLink target={link}>
                    <span className="pp-vh">{label}</span>
                  </TargetLink>
                ) : null}
              </div>
            );
          })}
        </div>
        <div ref={ticksRef} className="pp-bars-ticks" aria-hidden="true">
          {labels.map((label, i) => (
            <span key={label} data-tick={tick(i) ? '' : undefined}>
              <bdi>{label}</bdi>
            </span>
          ))}
        </div>
        {mark ? <p className="pp-bars-mark">{mark.text}</p> : null}
      </div>
    );
  const columns: TableColumn[] = [{ key: 'label', label: labelHeading ?? unit }, ...series.map((s, i) => ({ key: `s${i}`, label: s.name, numeric: true }))];
  const rows = labels.map((label) => ({
    label,
    ...Object.fromEntries(series.map((s, i) => [`s${i}`, valueOf(s, label) ? fmt(valueOf(s, label)!.value) : ''])),
  }));
  return (
    <figure className="pp-bars">
      {legend}
      {figure}
      <figcaption className="pp-bars-caption">{caption}</figcaption>
      <div>
        <Act onClick={() => setOpen((o) => !o)} aria-expanded={open} aria-controls={tableId}>
          {open ? t('pp-as-figure', { defaultValue: 'As a figure' }) : t('pp-as-table', { defaultValue: 'As a table' })}
        </Act>
      </div>
      <div id={tableId} className={open ? undefined : 'pp-vh'}>
        <Table caption={unit} columns={columns} rows={rows} rowHeader />
      </div>
    </figure>
  );
}

// ── States ───────────────────────────────────────────────────────────────

/** Three to six hair lines where the text will be, and the word "Loading" in the typed hand. */
export function Loading({ lines = 4, label }: { lines?: number; label?: string }) {
  const { t } = useTranslation(NS);
  return (
    <div className="pp-loading" aria-busy="true" role="status">
      <span className="pp-loading-word">{label ?? t('pp-loading', { defaultValue: 'Loading' })}</span>
      {Array.from({ length: Math.min(6, Math.max(3, lines)) }, (_, i) => (
        <span key={i} className="pp-loading-line" aria-hidden="true" />
      ))}
    </div>
  );
}

/** One sentence in italic and at most one act. */
export function Empty({ children, act }: { children: ReactNode; act?: ReactNode }) {
  return (
    <div className="pp-empty">
      <p>{children}</p>
      {act}
    </div>
  );
}

/** "Not loaded", one sentence saying what did not answer, and "Try again". */
export function Failed({ children, onRetry }: { children: ReactNode; onRetry?: () => void }) {
  const { t } = useTranslation(NS);
  return (
    <div className="pp-failed" role="alert">
      <Stamp tone="alert">{t('pp-not-loaded', { defaultValue: 'Not loaded' })}</Stamp>
      <p>{children}</p>
      {onRetry ? <Act onClick={onRetry}>{t('rr-retry', { defaultValue: 'Try again' })}</Act> : null}
    </div>
  );
}
