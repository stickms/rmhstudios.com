/**
 * What x is on each page, as the rail and the menu print it: a plain name. Where x is a real quantity, the quantity
 * and its unit ("US dollars, log scale", "Year", "Longitude", "Date published", "Stage of a company"); otherwise the
 * page's or chapter's own name ("The firm", "Strategy"). Never a slogan or a paraphrase. A page passes its own entry
 * to `<Tape axis>`, so the menu row and the page's rail always agree. A business page's axis is the business's name.
 */
import { useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useTapeState } from '../tape/store';
import { isCurrent } from '../ui/CapLink';
import type { CapStaticTo } from '../ui/CapLink';

export type CapPage =
  | 'home'
  | 'firm'
  | 'strategy'
  | 'history'
  | 'governance'
  | 'businesses'
  | 'deals'
  | 'insights'
  | 'careers'
  | 'contact'
  | 'deal'
  | 'article'
  | 'status';

export function useAxes(): Record<CapPage, string> {
  const { t } = useTranslation('c-rmh-capital');
  return {
    // Where x is a quantity, its name and unit; elsewhere the plain name of the page or chapter the axis runs through.
    home: t('ax-chrome-axis-home-name', { defaultValue: 'RMH Capital' }),
    firm: t('ax-chrome-axis-firm-name', { defaultValue: 'The firm' }),
    strategy: t('ax-chrome-axis-strategy-name', { defaultValue: 'Strategy' }),
    history: t('ax-chrome-axis-history-name', { defaultValue: 'Year' }),
    governance: t('ax-chrome-axis-governance-name', { defaultValue: 'Governance' }),
    businesses: t('ax-chrome-axis-businesses-name', { defaultValue: 'Stage of a company' }),
    deals: t('ax-chrome-axis-deals', { defaultValue: 'US dollars, log scale' }),
    insights: t('ax-chrome-axis-insights-name', { defaultValue: 'Date published' }),
    careers: t('ax-chrome-axis-careers-name', { defaultValue: 'Careers' }),
    contact: t('ax-chrome-axis-contact-name', { defaultValue: 'Longitude' }),
    deal: t('ax-chrome-axis-deal-name', { defaultValue: 'Transaction' }),
    article: t('ax-chrome-axis-article-name', { defaultValue: 'Page' }),
    status: t('ax-chrome-axis-status-name', { defaultValue: 'Page not found' }),
  };
}

/**
 * The pages whose x is a real quantity with a unit (a stage, dollars, a date, a year, a longitude). The menu prints
 * only these beside a page's name: on the others the axis is the page's own name, and the row would say it twice.
 */
const QUANTITY: ReadonlySet<CapPage> = new Set<CapPage>(['businesses', 'deals', 'insights', 'history', 'contact']);

export function axisIsQuantity(page: CapPage): boolean {
  return QUANTITY.has(page);
}

export interface CapPageLink {
  page: CapPage;
  to: CapStaticTo;
  label: string;
}

/** The primary links in the top bar, in order. */
export function usePrimaryLinks(): CapPageLink[] {
  const { t } = useTranslation('c-rmh-capital');
  return [
    { page: 'firm', to: '/rmh-capital/firm', label: t('nav-our-firm', { defaultValue: 'Our Firm' }) },
    { page: 'businesses', to: '/rmh-capital/businesses', label: t('nav-businesses', { defaultValue: 'Businesses' }) },
    { page: 'deals', to: '/rmh-capital/deals', label: t('nav-deals', { defaultValue: 'Deals' }) },
    { page: 'insights', to: '/rmh-capital/insights', label: t('nav-insights', { defaultValue: 'Insights' }) },
    { page: 'careers', to: '/rmh-capital/careers', label: t('nav-careers', { defaultValue: 'Careers' }) },
    { page: 'contact', to: '/rmh-capital/contact', label: t('nav-contact', { defaultValue: 'Contact' }) },
  ];
}

/** Every page, in the menu's order. */
export function useAllPages(): CapPageLink[] {
  const { t } = useTranslation('c-rmh-capital');
  return [
    { page: 'home', to: '/rmh-capital', label: t('ax-chrome-menu-home', { defaultValue: 'Home' }) },
    { page: 'firm', to: '/rmh-capital/firm', label: t('nav-our-firm', { defaultValue: 'Our Firm' }) },
    { page: 'businesses', to: '/rmh-capital/businesses', label: t('nav-businesses', { defaultValue: 'Businesses' }) },
    { page: 'deals', to: '/rmh-capital/deals', label: t('nav-deals', { defaultValue: 'Deals' }) },
    { page: 'insights', to: '/rmh-capital/insights', label: t('nav-insights', { defaultValue: 'Insights' }) },
    { page: 'strategy', to: '/rmh-capital/strategy', label: t('nav-strategy', { defaultValue: 'Strategy' }) },
    { page: 'history', to: '/rmh-capital/history', label: t('nav-history', { defaultValue: 'History' }) },
    { page: 'governance', to: '/rmh-capital/governance', label: t('nav-governance', { defaultValue: 'Governance' }) },
    { page: 'careers', to: '/rmh-capital/careers', label: t('nav-careers', { defaultValue: 'Careers' }) },
    { page: 'contact', to: '/rmh-capital/contact', label: t('nav-contact', { defaultValue: 'Contact' }) },
  ];
}

/**
 * The `aria-current` for a link in the top bar or the menu. While the journey is mounted, the chapter under its
 * marker is the page (it leads the address by the address's short settle), and no other link is current; elsewhere
 * it is `isCurrent` of the address. The server and the first client render use the address alone.
 */
export function useCurrentLink(): (to: string) => 'page' | 'true' | undefined {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const chapterPath = useTapeState((s) => (s.chapter ? (s.chapters?.find((c) => c.id === s.chapter)?.path ?? '') : ''));
  return (to) => (chapterPath ? (to === chapterPath ? 'page' : undefined) : isCurrent(pathname, to));
}
