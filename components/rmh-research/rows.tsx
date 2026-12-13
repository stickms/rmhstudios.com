/**
 * The ledger's pieces: a row per paper and per researcher, the field chip, the count meter with its inline bar, the
 * open-access mark, the year ruler and the pager. Every list on the site is built from these, so a paper looks the
 * same wherever it appears.
 */
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { fieldById } from '@/lib/rmh-research/scholar/fields';
import type { FieldRef, ResearcherSummary, WorkSummary, YearCount } from '@/lib/rmh-research/scholar/types';
import { AlertIcon, PdfIcon, UnlockIcon } from './icons';
import { domainKey, useFieldNames } from './labels';
import { useCompact, useNumber } from './shared';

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

/** "Doudna J, Charpentier E, et al." with each resolved author linked to their page. */
export function Byline({ work, limit = 6 }: { work: Pick<WorkSummary, 'authors' | 'moreAuthors'>; limit?: number }) {
  const { t } = useTranslation('c-rmh-research');
  const shown = work.authors.slice(0, limit);
  const more = work.moreAuthors || work.authors.length > limit;
  return (
    <span className="rr-row-authors rr-src">
      {shown.map((a, i) => (
        <span key={`${a.id ?? a.name}-${i}`}>
          {i > 0 ? ', ' : ''}
          {a.id ? (
            <Link to="/rmh-research/authors/$authorId" params={{ authorId: a.id }}>
              {a.name}
            </Link>
          ) : (
            a.name
          )}
        </span>
      ))}
      {more ? ` ${t('rr-et-al', { defaultValue: 'et al.' })}` : ''}
    </span>
  );
}

export function WorkRow({ work, n, max, i = 0 }: { work: WorkSummary; n?: number; max: number; i?: number }) {
  const { t } = useTranslation('c-rmh-research');
  const pdf = !!work.locations.pdfUrl;
  return (
    <li className="rr-row" data-rr-in style={{ ['--i' as string]: i }}>
      <span className="rr-row-n">{n != null ? String(n).padStart(2, '0') : ''}</span>
      <div className="rr-row-main">
        <h3 className="rr-row-title rr-src">
          <Link to="/rmh-research/paper/$paperId" params={{ paperId: work.id }}>
            {work.title || t('rr-untitled', { defaultValue: 'Untitled' })}
          </Link>
        </h3>
        <Byline work={work} />
        <div className="rr-row-meta">
          {work.year ? <span className="rr-num">{work.year}</span> : null}
          {work.venue ? <span className="rr-src">{work.venue}</span> : null}
          <FieldChip field={work.field} />
          {work.locations.isOpenAccess ? <OaMark pdf={pdf} /> : null}
        </div>
      </div>
      <div className="rr-row-side">
        <Meter value={work.citedBy} max={max} unit={t('rr-unit-cited', { defaultValue: 'cited' })} />
      </div>
    </li>
  );
}

export function ResearcherRow({ person, n, max, i = 0 }: { person: ResearcherSummary; n?: number; max: number; i?: number }) {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  return (
    <li className="rr-row" data-rr-in style={{ ['--i' as string]: i }}>
      <span className="rr-row-n">{n != null ? String(n).padStart(2, '0') : ''}</span>
      <div className="rr-row-main">
        <h3 className="rr-row-title rr-src">
          <Link to="/rmh-research/authors/$authorId" params={{ authorId: person.id }}>
            {person.name}
          </Link>
        </h3>
        {person.institution ? <span className="rr-row-authors rr-src">{person.institution.name}</span> : null}
        <div className="rr-row-meta">
          <span>{t('rr-works-n', { defaultValue: '{{n}} papers', n: num(person.works) })}</span>
          {person.h != null ? <span>{t('rr-h-n', { defaultValue: 'h-index {{n}}', n: person.h })}</span> : null}
          {person.fields.slice(0, 2).map((f) => (
            <FieldChip key={f.id} field={f} />
          ))}
        </div>
      </div>
      <div className="rr-row-side">
        <Meter value={person.citations} max={max} unit={t('rr-unit-citations', { defaultValue: 'citations' })} />
      </div>
    </li>
  );
}

/** A loading ledger: grey rows the shape of real ones. */
export function LedgerSkeleton({ rows = 6 }: { rows?: number }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <ol className="rr-ledger" aria-busy="true" aria-label={t('rr-loading', { defaultValue: 'Loading' })}>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="rr-row">
          <span className="rr-row-n" />
          <div className="rr-row-main">
            <span className="rr-skel" style={{ width: `${70 - (i % 3) * 12}%`, height: 20 }} />
            <span className="rr-skel" style={{ width: '40%', marginTop: 8 }} />
          </div>
          <div className="rr-row-side">
            <span className="rr-skel" style={{ width: 90 }} />
          </div>
        </li>
      ))}
    </ol>
  );
}

export function SourceError({ onRetry, children }: { onRetry?: () => void; children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <div className="rr-notice rr-notice--danger" role="alert">
      <AlertIcon />
      <div>
        <p>
          {children ??
            t('rr-source-error', { defaultValue: 'The index did not answer. It is usually back within a minute.' })}
        </p>
        {onRetry ? (
          <button type="button" className="rr-btn rr-btn--sm" onClick={onRetry} style={{ marginTop: 10 }}>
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
}: {
  years: readonly YearCount[];
  from?: number | undefined;
  to?: number | undefined;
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

