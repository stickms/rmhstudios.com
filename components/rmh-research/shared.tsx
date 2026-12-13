/**
 * Pieces kept for the pages that still wear the old folio sheet (`legacy.css`): the Psychology section and the two
 * reports (`components/covid/CovidPage.tsx`, `components/optimization/`). Their markup classes (`.crumbs`, `.arw`)
 * are styled by that sheet. New pages use `chrome.tsx` and `rows.tsx`.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';

export const BASE = '/rmh-research';

export function Arrow() {
  return (
    <svg className="arw" viewBox="0 0 24 12" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" aria-hidden="true">
      <path d="M1 6 H21 M16 1.5 C17.5 4 19.5 5.4 22.5 6 C19.5 6.6 17.5 8 16 10.5" />
      <path d="M4 3.5 C3 4.5 3 7.5 4 8.5" strokeWidth="0.8" />
    </svg>
  );
}

export interface Crumb {
  label: string;
  to?: string;
}

export function Crumbs({ items }: { items: readonly Crumb[] }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <nav className="crumbs" aria-label={t('breadcrumb-label', { defaultValue: 'Breadcrumb' })}>
      <Link to="/rmh-research" activeOptions={{ exact: true }}>
        RMH Research
      </Link>
      {items.map((c) => (
        <span key={c.label} className="crumbs-item">
          <span aria-hidden="true" className="crumbs-sep">
            /
          </span>
          {c.to ? <a href={c.to}>{c.label}</a> : <span aria-current="page">{c.label}</span>}
        </span>
      ))}
    </nav>
  );
}

/** Numbers in the reader's language: 12,480 in English, 12 480 in French, Arabic-Indic digits in Arabic. */
export function useNumber() {
  const { i18n } = useTranslation();
  const fmt = new Intl.NumberFormat(i18n.language);
  return (n: number) => fmt.format(n);
}

/** A compact count: 1.2K, 3.4M, in the reader's language. */
export function useCompact() {
  const { i18n } = useTranslation();
  const fmt = new Intl.NumberFormat(i18n.language, { notation: 'compact', maximumFractionDigits: 1 });
  return (n: number) => fmt.format(n);
}
