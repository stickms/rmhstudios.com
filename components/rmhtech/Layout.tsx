/**
 * Adaptive Intelligence layout. The brand thread only: the skip link, the 56px aluminium bar, the keynote band under every
 * page but the index (keynote/PageBand), the leather footer. Everything inside `<main>` is the page's own figure (each page wraps itself in `AiPage` and names its
 * ground). `children` stands in for the page when the
 * route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Bar, Footer } from './Shell';
import { PageBand } from './keynote/PageBand';

export default function AiLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <div className="tmc-root">
      <a className="ai-skip" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Bar />
      <main id="main">
        {children ?? <Outlet />}
        {children ? null : <PageBand />}
      </main>
      <Footer />
    </div>
  );
}
