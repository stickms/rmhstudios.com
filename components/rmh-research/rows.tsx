/**
 * The extension's pieces: a row per paper and per researcher (a branch weighted by citations, the actions as words),
 * the field chip, the open-access mark, the year ruler (still read by the paper and researcher pages) and the pager.
 * Every list on the site is built from these, so a paper looks the same wherever it appears.
 */
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { summaryToCiteRecord } from '@/lib/rmh-research/cite-record';
import { fieldById } from '@/lib/rmh-research/scholar/fields';
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import { SOURCES } from '@/lib/rmh-research/scholar/sources';
import type { FieldRef, ResearcherSummary, WorkSummary, WorkVersion, YearCount } from '@/lib/rmh-research/scholar/types';
import { CitePanel } from './CitePanel';
import { CiteIcon, PdfIcon, ReadIcon, UnlockIcon } from './icons';
import { domainKey, useFieldNames } from './labels';
import { citationWeight, formatFigure } from './notation';
import { paperLink } from './paper-link';
import { KeepButton } from './SaveControl';
import { useCompact, useListFormat, useNumber } from './shared';

/**
 * A link to a paper, wherever its address leads (`paperLink`): its page on the site, the DOI splat route, or the
 * index's own page when the site has no safe address for it. Text with no link when there is nowhere to go.
 */
export function PaperA({
  id,
  landing,
  className,
  children,
}: {
  id: string;
  landing?: string | null;
  className?: string;
  children: ReactNode;
}) {
  const link = paperLink(id, landing);
  if (!link) return <span className={className}>{children}</span>;
  if (link.kind === 'external') {
    return (
      <a href={link.href} className={className} target="_blank" rel="noopener">
        {children}
      </a>
    );
  }
  if (link.to === '/rmh-research/paper/doi/$') {
    return (
      <Link to={link.to} params={link.params} className={className}>
        {children}
      </Link>
    );
  }
  return (
    <Link to={link.to} params={link.params} className={className}>
      {children}
    </Link>
  );
}

/** The other version a row points to: the published article of a preprint, or the preprint of an article. */
function versionToShow(work: WorkSummary): WorkVersion | null {
  const versions = work.versions ?? [];
  if (work.kind === 'preprint') return versions.find((v) => v.kind === 'published') ?? null;
  return versions.find((v) => v.kind === 'preprint') ?? null;
}

/** Whether a row's citation count is known: OpenAlex counts every row it holds; other indexes say when they count. */
function citationsKnown(work: WorkSummary): boolean {
  return work.source === 'openalex' || work.citedBySource != null;
}

export function FieldChip({ field, link = false }: { field: FieldRef | null; link?: boolean }) {
  const names = useFieldNames();
  const f = field ? fieldById(field.id) : null;
  if (!field) return null;
  const body = (
    <>
      <b>{f?.code ?? '····'}</b>
      <span>{names.field(field)}</span>
    </>
  );
  if (link && f) {
    return (
      <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: f.slug }} className="rr-field-chip" data-domain={domainKey(f.domain)}>
        {body}
      </Link>
    );
  }
  return (
    <span className="rr-field-chip" data-domain={domainKey(f?.domain)}>
      {body}
    </span>
  );
}

export function OaMark({ pdf }: { pdf: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <span className="rr-oa">
      {pdf ? <PdfIcon /> : <UnlockIcon />}
      {pdf ? t('rr-oa-pdf', { defaultValue: 'Open PDF' }) : t('rr-oa', { defaultValue: 'Open access' })}
    </span>
  );
}

/** A count with a bar whose length is its share of `max` (the largest count in the list). */
export function Meter({ value, max, unit }: { value: number; max: number; unit: string }) {
  const compact = useCompact();
  const share = max > 0 ? Math.max(0.02, Math.min(1, value / max)) : 0;
  return (
    <div className="rr-meter">
      <span className="rr-meter-n">
        {compact(value)}
        <small>{unit}</small>
      </span>
      <span className="rr-meter-track" aria-hidden="true">
        <span className="rr-meter-fill" style={{ ['--v' as string]: share }} />
      </span>
    </div>
  );
}

/** "Doudna J, Charpentier E, et al." with each resolved author linked to their page, every name isolated for bidi. */
export function Byline({ work, limit = 6 }: { work: Pick<WorkSummary, 'authors' | 'moreAuthors'>; limit?: number }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const shown = work.authors.slice(0, limit);
  const more = work.moreAuthors || work.authors.length > limit;
  // The Arabic comma between names on an Arabic page.
  const sep = /^ar(?:-|$)/i.test(i18n.language) ? '\u060c ' : ', ';
  return (
    <span className="rr-row-authors rr-src">
      {shown.map((a, i) => (
        <span key={`${a.id ?? a.name}-${i}`}>
          {i > 0 ? sep : ''}
          {a.id ? (
            <Link to="/rmh-research/authors/$authorId" params={{ authorId: a.id }}>
              <bdi dir="auto">{a.name}</bdi>
            </Link>
          ) : (
            <bdi dir="auto">{a.name}</bdi>
          )}
        </span>
      ))}
      {more ? ` ${t('rr-et-al', { defaultValue: 'et al.' })}` : ''}
    </span>
  );
}

/**
 * A paper in a list, as a row of the extension: a branch from the trunk whose weight is its citation class (1 to 9
 * is 1px, 10 to 99 is 2, 100 to 999 is 3, 1,000 or more is 4), the title (a link, clamped at three lines; its full
 * text is the accessible name), the byline, the venue, year and type, the access in words, "cited by" as text, and the
 * three actions as words with drawn signs, always visible: Read here (where the paper may be read here), Cite (a
 * compact CitePanel under the row) and Keep. A row the index gave thinly shows only the fields it has. On the joined
 * search it names the indexes that found it, and a merged preprint or published version is one link away.
 */
export function WorkRow({ work, n, i = 0 }: { work: WorkSummary; n?: number; max?: number; i?: number }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const list = useListFormat();
  const pdf = !!work.locations.pdfUrl;
  const version = versionToShow(work);
  const found = [...new Set((work.found ?? []).map((f) => SOURCES[f.source].name))];
  const [citeOpen, setCiteOpen] = useState(false);
  const citeBtn = useRef<HTMLButtonElement>(null);
  const citeId = useId();
  const weight = citationWeight(work.citedBy);
  const readHere = work.locations.readable && work.id !== '' && isWorkAddress(work.id);
  const type = work.type ? work.type.replace(/[-_]/g, ' ') : null;
  const rec = citeOpen ? summaryToCiteRecord(work) : null;

  // Escape closes the panel and gives focus back to Cite.
  useEffect(() => {
    if (!citeOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setCiteOpen(false);
        citeBtn.current?.focus();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [citeOpen]);

  return (
    <li className="rr-xrow" id={n != null ? `rr-r-${n}` : undefined} data-rr-in data-w={weight} style={{ ['--i' as string]: i }}>
      <div className="rr-xrow-main">
        <h3 className="rr-xrow-title rr-src">
          <PaperA id={work.id} landing={work.locations.landingUrl}>
            {work.title || t('rr-untitled', { defaultValue: 'Untitled' })}
          </PaperA>
        </h3>
        {work.authors.length ? (
          <p className="rr-xrow-by">
            <Byline work={work} />
          </p>
        ) : null}
        <p className="rr-xrow-meta">
          {n != null ? (
            <span className="rr-xrow-n rr-num" aria-hidden="true">
              {formatFigure(n, i18n.language)}
            </span>
          ) : null}
          {work.retracted ? (
            <span className="rr-xrow-flag">
              <span className="rr-tick" aria-hidden="true" />
              {t('rr-row-retracted', { defaultValue: 'Retracted' })}
            </span>
          ) : null}
          {work.venue ? (
            <bdi dir="auto" className="rr-src">
              {work.venue}
            </bdi>
          ) : null}
          {work.year ? <span className="rr-num">{work.year}</span> : null}
          {type ? <span>{type}</span> : null}
          {work.field ? <FieldChip field={work.field} /> : null}
        </p>
        <p className="rr-xrow-access">
          {work.locations.isOpenAccess ? (
            <span className="rr-xrow-oa">
              <i className="rr-xrow-sq" aria-hidden="true" />
              {pdf ? t('rr-xrow-free-pdf', { defaultValue: 'free to read, as a PDF' }) : t('rr-xrow-free', { defaultValue: 'free to read' })}
            </span>
          ) : (
            <span>{t('rr-xrow-publisher', { defaultValue: 'at the publisher' })}</span>
          )}
          {version ? (
            <PaperA id={version.id} landing={version.url ?? (version.doi ? `https://doi.org/${version.doi}` : null)} className="rr-row-version">
              {version.kind === 'preprint'
                ? t('rr-row-preprint', { defaultValue: 'Preprint' })
                : version.venue
                  ? t('rr-row-published', { defaultValue: 'Published in {{venue}}', venue: version.venue })
                  : t('rr-row-published-plain', { defaultValue: 'Published version' })}
            </PaperA>
          ) : null}
          {found.length ? <span className="rr-row-found">{t('rr-row-found', { defaultValue: 'Found in {{list}}', list: list(found) })}</span> : null}
        </p>
        <div className="rr-xrow-acts">
          {readHere ? (
            <Link to="/rmh-research/read/$paperId" params={{ paperId: work.id }} className="rr-xword">
              <ReadIcon />
              {t('rr-xrow-read', { defaultValue: 'Read here' })}
            </Link>
          ) : null}
          <button
            ref={citeBtn}
            type="button"
            className="rr-xword"
            aria-expanded={citeOpen}
            aria-controls={citeOpen ? citeId : undefined}
            onClick={() => setCiteOpen((v) => !v)}
          >
            <CiteIcon />
            {t('rr-wk-cite', { defaultValue: 'Cite' })}
          </button>
          {work.id ? <KeepButton workId={work.id} rec={summaryToCiteRecord(work)} className="rr-xword rr-xword--keep" /> : null}
        </div>
        {rec ? (
          <div id={citeId} className="rr-xrow-cite">
            <CitePanel rec={rec} headingLevel={3} />
          </div>
        ) : null}
      </div>
      {citationsKnown(work) ? (
        <p className="rr-xrow-cited rr-num">
          {t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: formatFigure(work.citedBy, i18n.language) })}
        </p>
      ) : null}
    </li>
  );
}

/**
 * A researcher in a list: an object row in the same hand as a paper, with the function line r( name ) = value when
 * the site has measured them, else the papers and h-index as found.
 */
export function ResearcherRow({ person, n, i = 0 }: { person: ResearcherSummary; n?: number; max?: number; i?: number }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const fig = (v: number) => formatFigure(v, i18n.language);
  const weight = citationWeight(person.citations);
  return (
    <li className="rr-xrow" id={n != null ? `rr-r-${n}` : undefined} data-rr-in data-w={weight} style={{ ['--i' as string]: i }}>
      <div className="rr-xrow-main">
        <h3 className="rr-xrow-title rr-src">
          <Link to="/rmh-research/authors/$authorId" params={{ authorId: person.id }}>
            <bdi dir="auto">{person.name}</bdi>
          </Link>
        </h3>
        {person.institution ? (
          <p className="rr-xrow-by">
            <bdi dir="auto" className="rr-src">
              {person.institution.name}
            </bdi>
          </p>
        ) : null}
        <p className="rr-xrow-meta">
          {n != null ? (
            <span className="rr-xrow-n rr-num" aria-hidden="true">
              {fig(n)}
            </span>
          ) : null}
          <span>{t('rr-works-n', { defaultValue: '{{n}} papers', n: fig(person.works) })}</span>
          {person.h != null ? <span>{t('rr-h-n', { defaultValue: 'h-index {{n}}', n: person.h })}</span> : null}
          {person.fields.slice(0, 2).map((f) => (
            <FieldChip key={f.id} field={f} />
          ))}
        </p>
        {person.r != null ? (
          <p className="rr-xrow-fn" dir="ltr">
            <span className="rr-formula" aria-hidden="true">
              r(
            </span>
            <span className="rr-vh">{t('rr-rg-line-of', { defaultValue: 'r-index of' })} </span>
            <bdi dir="auto">{person.name}</bdi>
            <span className="rr-formula" aria-hidden="true">
              ) =
            </span>
            <span className="rr-vh"> {t('rr-rg-line-is', { defaultValue: 'is' })} </span>
            <b className="rr-num">{fig(person.r)}</b>
          </p>
        ) : null}
        <div className="rr-xrow-acts">
          <Link to="/rmh-research/authors/$authorId" params={{ authorId: person.id }} className="rr-xword">
            <ReadIcon />
            {t('rr-xrow-open', { defaultValue: 'Open' })}
          </Link>
        </div>
      </div>
      <p className="rr-xrow-cited rr-num">{t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(person.citations) })}</p>
    </li>
  );
}

/**
 * A loading ledger: the rows' own strokes and fixed-height blank lines, so nothing jumps when they arrive. No
 * spinner and no shimmer: the ink strokes are drawn at rest, the lines are plain blocks.
 */
export function LedgerSkeleton({ rows = 6 }: { rows?: number }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <ol className="rr-xrows rr-xrows--wait" aria-busy="true" aria-label={t('rr-loading', { defaultValue: 'Loading' })}>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="rr-xrow" data-w={(i % 3) + 1}>
          <div className="rr-xrow-main">
            <span className="rr-skel rr-xblank" style={{ inlineSize: `${72 - (i % 3) * 12}%`, blockSize: 25 }} />
            <span className="rr-skel rr-xblank" style={{ inlineSize: '46%', blockSize: 18 }} />
            <span className="rr-skel rr-xblank" style={{ inlineSize: '34%', blockSize: 18 }} />
            <span className="rr-xblank" style={{ blockSize: 44 }} />
          </div>
        </li>
      ))}
    </ol>
  );
}

/** The index did not answer: a stroke ending in the tick, one sentence, and Try again. */
export function SourceError({ onRetry, children }: { onRetry?: () => void; children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <div className="rr-fault" role="alert">
      <span className="rr-fault-mark" aria-hidden="true">
        <span className="rr-stroke rr-stroke--key" />
        <span className="rr-tick" />
      </span>
      <div>
        <p>{children ?? t('rr-sx-error', { defaultValue: 'The index did not answer. Nothing is cached for this question.' })}</p>
        {onRetry ? (
          <button type="button" className="rr-btn rr-btn--sm" onClick={onRetry}>
            {t('rr-retry', { defaultValue: 'Try again' })}
          </button>
        ) : null}
      </div>
    </div>
  );
}

/**
 * The year ruler: a tick per year (the last 80), its height that year's count, the busiest year in cobalt. Years
 * outside `from`..`to` are dimmed. A figure, not a control: the range is set in the fields beside it.
 */
export function YearRuler({
  years,
  from,
  to,
  caption,
}: {
  years: readonly YearCount[];
  from?: number | undefined;
  to?: number | undefined;
  /** What the ticks count, when it is not the index's own count (a search's gathered rows). */
  caption?: string;
}) {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  // OpenAlex dates some works ahead of their print issue; a ruler that runs past this year reads as an error.
  const thisYear = new Date().getUTCFullYear();
  const span = years.filter((y) => y.year <= thisYear).slice(-80);
  if (span.length < 2) return null;
  const max = Math.max(...span.map((y) => y.count), 1);
  const peak = span.reduce((a, b) => (b.count > a.count ? b : a));
  const total = span.reduce((n, y) => n + y.count, 0);
  return (
    <figure className="rr-ruler rr-fig">
      {caption ? <p className="rr-label">{caption}</p> : null}
      <div
        className="rr-ruler-ticks"
        role="img"
        aria-label={t('rr-ruler-summary', {
          defaultValue: '{{n}} papers from {{first}} to {{last}}, most in {{peak}}',
          n: num(total),
          first: span[0]?.year,
          last: span[span.length - 1]?.year,
          peak: peak.year,
        })}
      >
        {span.map((y, i) => {
          const out = (from != null && y.year < from) || (to != null && y.year > to);
          return (
            <span
              key={y.year}
              className="rr-ruler-tick"
              style={{ ['--h' as string]: Math.sqrt(y.count / max), ['--i' as string]: i }}
              data-out={out || undefined}
              data-peak={y.year === peak.year || undefined}
              title={`${y.year}: ${num(y.count)}`}
            />
          );
        })}
      </div>
      <figcaption className="rr-ruler-axis">
        <span>{span[0]?.year}</span>
        <span>{t('rr-ruler-peak', { defaultValue: 'Peak {{year}}', year: peak.year })}</span>
        <span>{span[span.length - 1]?.year}</span>
      </figcaption>
    </figure>
  );
}

/** Previous and next, with the page count. Links, so a page of results is an address. */
export function Pager({
  page,
  pages,
  prev,
  next,
}: {
  page: number;
  pages: number;
  prev: ReactNode;
  next: ReactNode;
}) {
  const { t } = useTranslation('c-rmh-research');
  if (pages <= 1) return null;
  return (
    <nav className="rr-pager" aria-label={t('rr-pages', { defaultValue: 'Pages' })}>
      {prev}
      <span className="rr-meta">{t('rr-page-of', { defaultValue: 'Page {{page}} of {{pages}}', page, pages })}</span>
      {next}
    </nav>
  );
}

