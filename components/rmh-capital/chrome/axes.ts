/**
 * What x is on each page, as the rail and the menu print it. A page passes its own entry to `<Tape axis>`, so the
 * menu row and the page's rail always agree. A business page's axis is the business's name.
 */
import { useTranslation } from 'react-i18next';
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
    // Home runs the company arc, then the firm's other pages: the label says both, so the rail tells the truth
    // when the readout prints "Deals" or "Careers" after the six stations.
    home: t('ax-chrome-axis-home-firm', { defaultValue: 'The company arc, then the firm' }),
    firm: t('ax-chrome-axis-firm', { defaultValue: 'How the firm is built' }),
    strategy: t('ax-chrome-axis-strategy', { defaultValue: 'Five theses' }),
    history: t('ax-chrome-axis-history', { defaultValue: 'Years' }),
    governance: t('ax-chrome-axis-governance', { defaultValue: 'Who decides, in order' }),
    businesses: t('ax-chrome-axis-businesses', { defaultValue: 'The company arc' }),
    deals: t('ax-chrome-axis-deals', { defaultValue: 'US dollars, log scale' }),
    insights: t('ax-chrome-axis-insights', { defaultValue: 'Published, newest first' }),
    careers: t('ax-chrome-axis-careers', { defaultValue: 'The way in, step by step' }),
    contact: t('ax-chrome-axis-contact', { defaultValue: 'Longitude, west to east' }),
    deal: t('ax-chrome-axis-deal', { defaultValue: 'The transaction' }),
    article: t('ax-chrome-axis-article', { defaultValue: 'Pages' }),
    status: t('ax-chrome-axis-status', { defaultValue: 'This site' }),
  };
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
