/**
 * The notation RMH Research is drawn in (Concept-script, FINAL.md sections 3, 9 and 11), after Frege's
 * Begriffsschrift (1879): ⊢ the judgement bar and its content stroke, branches for conditions, a tick for "not",
 * measured strokes whose length is a count on one linear scale, and the signs of the apparatus (≡ same, ≠ differs,
 * ∴ therefore, sigla for witnesses, decimal addresses). Styles are in ./notation.css; every class is `rr-`.
 *
 * Two rules hold here for every page:
 *  - A sign never carries meaning alone. Each one has words for a screen reader through `t()`, and the states that
 *    matter (not, not yet counted, still open, outside its time, differs) have words a sighted reader sees too.
 *  - A length is never drawn for a number nobody has read. `Measure` takes `number | null`; null draws the short
 *    stub with its words, and no `--v`, so no length can be invented for it.
 *
 * Numbers use Western digits on Arabic pages (`ar-u-nu-latn`, owner, 2026-12-13), so years, DOIs, page ranges and
 * counts share one digit system.
 */
import type { CSSProperties, ElementType, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { DiffersIcon, ThereforeIcon } from './icons';

const NS = 'c-rmh-research';

function cx(...names: (string | false | null | undefined)[]): string {
  return names.filter(Boolean).join(' ');
}

// ── figures ──────────────────────────────────────────────────────────────

/** The locale figures are written in: the reader's language, with Western digits on Arabic pages. */
export function figureLocale(language: string): string {
  const lang = language || 'en';
  return /^ar(?:-|$)/i.test(lang) && !/-u-/i.test(lang) ? `${lang}-u-nu-latn` : lang;
}

const NUMBER_FORMATS = new Map<string, Intl.NumberFormat>();

/** A count in the reader's language: 104,257 in English, 104.257 in German, 104,257 (Western digits) in Arabic. */
export function formatFigure(n: number, language: string): string {
  const locale = figureLocale(language);
  let fmt = NUMBER_FORMATS.get(locale);
  if (!fmt) {
    fmt = new Intl.NumberFormat(locale);
    NUMBER_FORMATS.set(locale, fmt);
  }
  return fmt.format(n);
}

/**
 * When something was read, always in UTC and saying so, so the server and the browser write the same words (a local
 * time would differ between them and break hydration). Null for a time that does not parse.
 */
export function formatReadTime(iso: string, language: string): string | null {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return null;
  return new Intl.DateTimeFormat(figureLocale(language), {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
    timeZone: 'UTC',
    timeZoneName: 'short',
  }).format(at);
}

// ── ⊢ the tee, the stroke, the tick ──────────────────────────────────────

interface SignBase {
  className?: string;
}

/**
 * ⊢ the judgement bar and its content stroke: an assertion begins. Decorative by default (the text it introduces
 * carries the meaning); give `label` where nothing beside it says what it asserts.
 */
export function Tee({ size = 'md', label, className }: SignBase & { size?: 'sm' | 'md'; label?: string }) {
  return (
    <>
      <span className={cx('rr-tee', size === 'sm' && 'rr-tee--sm', className)} aria-hidden="true" />
      {label ? <span className="rr-vh">{label}</span> : null}
    </>
  );
}

export type StrokeWeight = 1 | 2 | 3 | 4;

/**
 * A content stroke. Alone, with no bar, it is the hand of what RMH works out. `weight` is the citation class
 * (`citationWeight`), `pattern` dashed for still open and dotted for dated outside its time.
 */
export function Stroke({
  weight,
  pattern = 'solid',
  label,
  className,
}: SignBase & { weight?: StrokeWeight; pattern?: 'solid' | 'dashed' | 'dotted'; label?: string }) {
  return (
    <>
      <span
        className={cx('rr-stroke', pattern === 'dashed' && 'rr-stroke--dashed', pattern === 'dotted' && 'rr-stroke--dotted', className)}
        data-w={weight}
        aria-hidden="true"
      />
      {label ? <span className="rr-vh">{label}</span> : null}
    </>
  );
}

/** "Not": a stroke with its tick. Read as "not" unless `label` says more ("not counted"). */
export function Tick({ label, className }: SignBase & { label?: string }) {
  const { t } = useTranslation(NS);
  return (
    <>
      <span className={cx('rr-tick', className)} aria-hidden="true" />
      <span className="rr-vh">{label ?? t('rr-nt-not', { defaultValue: 'not' })}</span>
    </>
  );
}

// ── trees ────────────────────────────────────────────────────────────────

/** Citation class to branch weight: 1 to 9 is 1px, 10 to 99 is 2px, 100 to 999 is 3px, 1,000 or more is 4px. */
export function citationWeight(citedBy: number): StrokeWeight {
  if (citedBy >= 1000) return 4;
  if (citedBy >= 100) return 3;
  if (citedBy >= 10) return 2;
  return 1;
}

interface TreeProps extends SignBase {
  /** `ol` where order is meaning (ranked rows), `ul` otherwise. */
  as?: 'ul' | 'ol';
  /** The first trunk reaches up to the stroke above it (a tree hanging from a composer or a tee). */
  lead?: boolean;
  /** Draw the strokes in once on arrival. Never under Still or reduced motion (notation.css). */
  draw?: boolean;
  'aria-label'?: string;
  'aria-labelledby'?: string;
  children: ReactNode;
}

/** A tree of conditions: a real list, its trunk and branches drawn by notation.css. */
export function Tree({ as = 'ul', lead, draw, className, children, ...aria }: TreeProps) {
  const List = as;
  return (
    <List className={cx('rr-tree', lead && 'rr-tree--lead', draw && 'rr-draw', className)} {...aria}>
      {children}
    </List>
  );
}

interface BranchProps extends SignBase {
  /** A negated condition: the tick under the branch, and the word "not" before the term. */
  not?: boolean;
  /** The branch's weight: a citation class (`citationWeight`). The trunk keeps the 2px stroke. */
  weight?: StrokeWeight;
  /** A branch not yet drawn for certain (a condition being added): dashed. */
  pending?: boolean;
  /** Its place in the draw-in stagger. */
  order?: number;
  children: ReactNode;
}

/** One condition hanging from the trunk. Put it inside a `Tree`. */
export function Branch({ not, weight, pending, order, className, children }: BranchProps) {
  const { t } = useTranslation(NS);
  const style = order === undefined ? undefined : ({ '--i': String(order) } as CSSProperties);
  return (
    <li
      className={cx('rr-branch', className)}
      data-w={weight}
      data-not={not ? '' : undefined}
      data-pending={pending ? '' : undefined}
      style={style}
    >
      {not ? (
        <>
          <span className="rr-tick" aria-hidden="true" />
          <span className="rr-branch__not">{t('rr-nt-branch-not', { defaultValue: 'not' })}</span>
        </>
      ) : null}
      {children}
    </li>
  );
}

// ── measured strokes ─────────────────────────────────────────────────────

export type MeasureState = 'counted' | 'open' | 'outside';

/**
 * A measured stroke's length as a fraction of its track: value ÷ base, held to 0..1 and rounded to four places (a
 * tenth of a pixel on a 1000px track). One division is the whole scale, so every stroke drawn against one base is
 * on one linear scale.
 */
export function measureRatio(value: number, base: number): number {
  if (!Number.isFinite(value) || value <= 0) return 0;
  if (!Number.isFinite(base) || base <= 0) return 1;
  return Math.min(1, Math.round((value / base) * 10_000) / 10_000);
}

export interface MeasureProps extends SignBase {
  /** The count. `null` is not yet counted: the stub and its words are drawn, never a length. */
  value: number | null;
  /** The value that fills the whole track. Every Measure in one figure passes the same base. */
  base: number;
  /** `open` still open (the current year: the last quarter dashed); `outside` dated outside its time (dotted). */
  state?: MeasureState;
  /** What is counted, read before the number by a screen reader: "in Medicine", "2023". */
  label: string;
  /** The words beside the stub when the count is not known. Default "not yet counted". */
  uncounted?: string;
  /**
   * Print the count beside its stroke (the default). Set false where the row prints the count in its own column:
   * the counted stroke is then decorative, and only the stub's words are read.
   */
  showValue?: boolean;
  /** Its place in the draw-in stagger. */
  order?: number;
}

/** A count drawn as a length on one linear scale, and written as text beside it. */
export function Measure({ value, base, state = 'counted', label, uncounted, showValue = true, order, className }: MeasureProps) {
  const { t, i18n } = useTranslation(NS);
  if (value === null || !Number.isFinite(value)) {
    const words = uncounted ?? t('rr-nt-uncounted', { defaultValue: 'not yet counted' });
    return (
      <span className={cx('rr-measure', className)} data-state="uncounted">
        <span className="rr-stub" aria-hidden="true" />
        <span className="rr-measure__words" aria-hidden="true">
          {words}
        </span>
        <span className="rr-vh">{t('rr-nt-measure-uncounted', { defaultValue: '{{label}}, {{words}}', label, words })}</span>
      </span>
    );
  }
  const n = formatFigure(value, i18n.language);
  const style = { '--v': String(measureRatio(value, base)), ...(order === undefined ? {} : { '--i': String(order) }) } as CSSProperties;
  const read =
    state === 'open'
      ? t('rr-nt-measure-open', { defaultValue: '{{label}}, {{n}}, still open', label, n })
      : state === 'outside'
        ? t('rr-nt-measure-outside', { defaultValue: '{{label}}, {{n}}, dated outside its time', label, n })
        : t('rr-nt-measure', { defaultValue: '{{label}}, {{n}}', label, n });
  return (
    <span className={cx('rr-measure', className)} data-state={state} style={style} aria-hidden={showValue ? undefined : true}>
      <span className="rr-measure__track" aria-hidden="true">
        <span className="rr-measure__v" data-nonzero={value > 0 ? '' : undefined} />
      </span>
      {showValue ? (
        <>
          <span className="rr-measure__n" aria-hidden="true">
            {n}
          </span>
          <span className="rr-vh">{read}</span>
        </>
      ) : null}
    </span>
  );
}

// ── kinds ────────────────────────────────────────────────────────────────

export type Kind = 'object' | 'concept' | 'function';

/** The kind marks, set in the Formula face. Notation, not words: they are the same in every language. */
const KIND_MARK: Record<Kind, string> = { object: 'a', concept: 'F(ξ)', function: 'f(ξ)' };

function useKindWords(): Record<Kind, string> {
  const { t } = useTranslation(NS);
  return {
    object: t('rr-nt-kind-object', { defaultValue: 'An object' }),
    concept: t('rr-nt-kind-concept', { defaultValue: 'A concept' }),
    function: t('rr-nt-kind-function', { defaultValue: 'A function' }),
  };
}

/**
 * What kind of thing a page shows: *a* an object (a paper, a researcher), *F(ξ)* a concept (a search, a field, the
 * register, a library), *f(ξ)* a function (the r-index, a count by year). The mark is decorative; the words beside it
 * ("An object") carry the meaning. `detail` follows them: "conference paper · 2017".
 */
export function KindMark({ kind, detail, as = 'p', className }: SignBase & { kind: Kind; detail?: ReactNode; as?: 'p' | 'span' | 'div' }) {
  const words = useKindWords();
  const Tag: ElementType = as;
  return (
    <Tag className={cx('rr-kind', className)} data-kind={kind}>
      <span className="rr-kind__mark" aria-hidden="true" dir="ltr">
        {KIND_MARK[kind]}
      </span>
      <span className="rr-kind__words">
        {words[kind]}
        {detail ? <> · {detail}</> : null}
      </span>
    </Tag>
  );
}

// ── signs: ≡ same, ≠ differs, ∴ therefore ────────────────────────────────

export type SameOf = 'work' | 'researcher' | 'thing';

/**
 * ≡ between two names of one thing (Begriffsschrift §8): `W2626778328 ≡ 10.48550/arXiv.1706.03762`. It takes both
 * names, so it can never stand alone, where it read as a menu button. Read as "names the same work as".
 */
export function Same({ left, right, of = 'work', className }: SignBase & { left: ReactNode; right: ReactNode; of?: SameOf }) {
  const { t } = useTranslation(NS);
  const relation: Record<SameOf, string> = {
    work: t('rr-nt-same-work', { defaultValue: 'names the same work as' }),
    researcher: t('rr-nt-same-researcher', { defaultValue: 'names the same researcher as' }),
    thing: t('rr-nt-same-thing', { defaultValue: 'names the same thing as' }),
  };
  return (
    <span className={cx('rr-same', className)}>
      {/* a no-break space before the sign: a line breaks only after ≡, never leaving it to start a line alone */}
      <bdi dir="auto">{left}</bdi>
      {' '}
      <span className="rr-same__sign" aria-hidden="true">
        ≡
      </span>
      <span className="rr-vh">{relation[of]}</span> <bdi dir="auto">{right}</bdi>
    </span>
  );
}

/** ≠ two counts that should agree and do not. Read as "differs from", or "differs from A" with `from`. */
export function Differs({ from, className }: SignBase & { from?: string }) {
  const { t } = useTranslation(NS);
  return (
    <span className={cx('rr-differs', className)}>
      <DiffersIcon />
      <span className="rr-vh">
        {from ? t('rr-nt-differs-from', { defaultValue: 'differs from {{from}}', from }) : t('rr-nt-differs', { defaultValue: 'differs from' })}
      </span>
    </span>
  );
}

/**
 * ∴ therefore: RMH worked this out. Read as "therefore"; set `silent` beside a heading that already says so
 * ("Worked out by RMH"), where the sign is decorative.
 */
export function Therefore({ silent, className }: SignBase & { silent?: boolean }) {
  const { t } = useTranslation(NS);
  return (
    <span className={cx('rr-therefore', className)}>
      <ThereforeIcon />
      {silent ? null : <span className="rr-vh">{t('rr-nt-therefore', { defaultValue: 'therefore' })}</span>}
    </span>
  );
}

// ── decimal addresses ────────────────────────────────────────────────────

export type AddressNumber = string | readonly number[];

function addressText(n: AddressNumber): string {
  return typeof n === 'string' ? n : n.join('.');
}

/** The id of the section an address names: `1.2` is `rr-s-1-2`. Give it to the section the address points at. */
export function sectionId(n: AddressNumber): string {
  return `rr-s-${addressText(n).replace(/[^0-9]+/g, '-')}`;
}

/**
 * A decimal address in the start margin (after the Tractatus): the section's place, and a link to it that is its
 * permalink (following it puts the address in the URL). Named "Link to section 1.2, How many works cite it".
 */
export function Address({ n, title, target, className }: SignBase & { n: AddressNumber; title: string; target?: string }) {
  const { t } = useTranslation(NS);
  const text = addressText(n);
  return (
    <a
      className={cx('rr-address', className)}
      href={`#${target ?? sectionId(n)}`}
      aria-label={t('rr-nt-address', { defaultValue: 'Link to section {{n}}, {{title}}', n: text, title })}
    >
      <bdi dir="ltr">{text}</bdi>
    </a>
  );
}

// ── witnesses ────────────────────────────────────────────────────────────

export interface Witness {
  /** A, B, C: the witness's siglum, cited by the figures that use it (`Siglum`). */
  siglum: string;
  /** Its reading. `null` when it could not be read: shown in words, never compared. */
  value: number | null;
  /** Where the reading comes from, in words: "on its OpenAlex record". */
  source: string;
  /** When it was read (ISO time). */
  readAt?: string | null;
  /** Where the siglum links: the record the reading was taken from. */
  href?: string;
}

/** The id of a witness's row, so a figure's caption can cite it. */
export function witnessId(siglum: string, idPrefix = 'rr-wit'): string {
  return `${idPrefix}-${siglum}`;
}

/** Which witnesses differ from the first one that was read, the reference reading. */
export function witnessDisagreement(witnesses: readonly Witness[]): { reference: Witness | undefined; differs: boolean[] } {
  const reference = witnesses.find((w) => w.value !== null);
  const differs = witnesses.map((w) => reference !== undefined && w !== reference && w.value !== null && w.value !== reference.value);
  return { reference, differs };
}

/** A siglum cited in a figure's caption: "B", a link to its witness, read as "witness B". */
export function Siglum({ s, idPrefix, className }: SignBase & { s: string; idPrefix?: string }) {
  const { t } = useTranslation(NS);
  return (
    <a className={cx('rr-siglum', className)} href={`#${witnessId(s, idPrefix)}`}>
      <span aria-hidden="true">{s}</span>
      <span className="rr-vh">{t('rr-nt-siglum', { defaultValue: 'witness {{s}}', s })}</span>
    </a>
  );
}

export interface WitnessesProps extends SignBase {
  witnesses: readonly Witness[];
  /** Prefix of each row's id (`rr-wit-A`); change it when two witness lists share a page. */
  idPrefix?: string;
  /** The closing sentence when they differ. Default "The source does not say why they differ." */
  reason?: string;
  'aria-labelledby'?: string;
}

/**
 * Counts that should agree, shown as the witnesses of a critical edition: every reading with its siglum, its source
 * and when it was read. A reading that differs from the first is marked ≠ with the words "differs from A", never by
 * colour, and the closing sentence says the source gives no reason. None is picked silently.
 */
export function Witnesses({ witnesses, idPrefix = 'rr-wit', reason, className, ...aria }: WitnessesProps) {
  const { t, i18n } = useTranslation(NS);
  const { reference, differs } = witnessDisagreement(witnesses);
  const anyDiffers = differs.some(Boolean);
  const times = witnesses.map((w) => (w.readAt ? formatReadTime(w.readAt, i18n.language) : null));
  const oneTime = times.length > 0 && times[0] !== null && times.every((x) => x === times[0]) ? times[0] : null;
  const read = witnesses.filter((w) => w.value !== null).length;
  const note = anyDiffers
    ? (reason ?? t('rr-nt-wit-why', { defaultValue: 'The source does not say why they differ.' }))
    : read > 1
      ? t('rr-nt-wit-agree', { defaultValue: 'They agree.' })
      : null;
  return (
    <div className={cx('rr-witnesses', className)} data-differs={anyDiffers ? '' : undefined}>
      <dl className="rr-witnesses__list" {...aria}>
        {witnesses.map((w, i) => {
          const time = times[i];
          const siglum = (
            <>
              <span aria-hidden="true">{w.siglum}</span>
              <span className="rr-vh">{t('rr-nt-siglum', { defaultValue: 'witness {{s}}', s: w.siglum })}</span>
            </>
          );
          return (
            <div key={w.siglum} className="rr-witness" id={witnessId(w.siglum, idPrefix)} data-differs={differs[i] ? '' : undefined}>
              <dt className="rr-witness__who">
                {w.href ? (
                  <a className="rr-siglum" href={w.href}>
                    {siglum}
                  </a>
                ) : (
                  <span className="rr-siglum">{siglum}</span>
                )}
                <span className="rr-witness__src">{w.source}</span>
                {time && !oneTime ? (
                  <>
                    {' · '}
                    <time className="rr-witness__time" dateTime={w.readAt ?? undefined}>
                      {t('rr-nt-wit-read', { defaultValue: 'read {{time}}', time })}
                    </time>
                  </>
                ) : null}
              </dt>
              <dd className="rr-witness__reading">
                <span className="rr-witness__sign">{differs[i] && reference ? <Differs from={reference.siglum} /> : null}</span>
                {w.value === null ? (
                  <span className="rr-witness__none">{t('rr-nt-wit-none', { defaultValue: 'not read' })}</span>
                ) : (
                  <span className="rr-witness__v">{formatFigure(w.value, i18n.language)}</span>
                )}
              </dd>
            </div>
          );
        })}
      </dl>
      {oneTime || note ? (
        <p className="rr-witnesses__note">
          {oneTime ? (
            <time dateTime={witnesses[0]?.readAt ?? undefined}>{t('rr-nt-wit-read-all', { defaultValue: 'Read {{time}}.', time: oneTime })}</time>
          ) : null}
          {oneTime && note ? ' ' : null}
          {note}
        </p>
      ) : null}
    </div>
  );
}

// ── the key beside a figure ──────────────────────────────────────────────

export type LegendMark = 'counted' | 'open' | 'outside' | 'uncounted' | 'not';

/** The key to the strokes a figure uses, each drawn beside its words. */
export function Legend({ marks, className }: SignBase & { marks: readonly LegendMark[] }) {
  const { t } = useTranslation(NS);
  const words: Record<LegendMark, string> = {
    counted: t('rr-nt-key-counted', { defaultValue: 'length is the count, on one linear scale' }),
    open: t('rr-nt-key-open', { defaultValue: 'a dashed end is still open' }),
    outside: t('rr-nt-key-outside', { defaultValue: 'dotted is dated outside its time' }),
    uncounted: t('rr-nt-key-uncounted', { defaultValue: 'a short stub is not yet counted' }),
    not: t('rr-nt-key-not', { defaultValue: 'a tick means not' }),
  };
  const sample: Record<LegendMark, string> = {
    counted: 'rr-stroke rr-stroke--key',
    open: 'rr-open',
    outside: 'rr-dot',
    uncounted: 'rr-stub',
    not: 'rr-tick',
  };
  return (
    <ul className={cx('rr-legend', className)}>
      {marks.map((m) => (
        <li key={m}>
          <span className={sample[m]} aria-hidden="true" />
          {words[m]}
        </li>
      ))}
    </ul>
  );
}
