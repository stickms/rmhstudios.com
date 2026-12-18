/**
 * The sheet's body: the placard at its head, then parts set against labels in a margin (paper.css, THE PLACARD AND
 * PARTS). Every page is `<SheetBody><SheetRecord …/><Part label="…">…</Part></SheetBody>`.
 *
 * The placard repeats the wall face of the sheet (kind in small capitals over a rule, title, meta), so turning the
 * paper over shows the same record written out in full.
 */
import type { ReactNode } from 'react';
import { ActLine } from './controls';
import { FirstAct } from './FirstAct';

export { FirstAct } from './FirstAct';

const cx = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(' ');

/** The two-column grid every sheet's content sits in: the margin column (176px) and the text column, from 861px. */
export function SheetBody({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cx('pp-body', className)}>{children}</div>;
}

export interface SheetRecordProps {
  /** One word: what the thing is. Small capitals over a rule. */
  kind: string;
  /** The sheet's one `h1`. */
  title: ReactNode;
  /** Up to two lines in the book face (names, a sentence), before the typed line. */
  lines?: readonly ReactNode[];
  /** The typed line: identifiers, counts, dates ("Article · Nature · 12 March 2024"). */
  typed?: ReactNode;
  /** Stamps: `Stamp`s, or the sentence beside them. */
  stamps?: ReactNode;
  /** The first act: drawn first in the action line and repeated in the sheet's foot. */
  first?: ReactNode;
  /** The other acts, in order. Acts, not an `ActLine`: the placard draws the line. */
  actions?: ReactNode;
  /** Set the title in place of the plain heading (the search sheet's own field). */
  titleSlot?: ReactNode;
}

/** The placard: kind, title, up to three lines, stamps, then the action line. */
export function SheetRecord({ kind, title, lines, typed, stamps, first, actions, titleSlot }: SheetRecordProps) {
  // An index sheet is called what it is ("Fields"): the kind is not printed again over a title that says the same.
  const same = typeof title === 'string' && title.trim().toLowerCase() === kind.trim().toLowerCase();
  return (
    <header className="pp-record">
      {same ? null : <p className="pp-kind">{kind}</p>}
      {titleSlot ?? <h1 className="pp-title">{title}</h1>}
      {(lines ?? []).slice(0, 2).map((line, i) => (
        <p key={i} className="pp-line">
          {line}
        </p>
      ))}
      {typed ? <p className="pp-line pp-line--typed">{typed}</p> : null}
      {stamps ? <div className="pp-stamps">{stamps}</div> : null}
      {first || actions ? (
        <ActLine>
          {first}
          {actions}
        </ActLine>
      ) : null}
      {first ? <FirstAct>{first}</FirstAct> : null}
    </header>
  );
}

export interface PartProps {
  /** The part's name, in the margin column (an `h2`). */
  label: string;
  id?: string;
  /** The content spans both columns under its label (tables, figures, result rows). */
  wide?: boolean;
  children: ReactNode;
  className?: string;
}

/** One grid row: its label in the margin column, top-aligned to the first baseline of its content. */
export function Part({ label, id, wide, children, className }: PartProps) {
  return (
    <section className={cx('pp-part', wide && 'pp-part--wide', className)} id={id} aria-labelledby={id ? `${id}-h` : undefined}>
      <h2 className="pp-part-label" id={id ? `${id}-h` : undefined}>
        {label}
      </h2>
      <div className="pp-part-body">{children}</div>
    </section>
  );
}
