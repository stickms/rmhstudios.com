/**
 * Rebar & Rutabaga: the shell. Graphite chrome (nav, overlay, footer, the pearl wipe) around a `<main>` that each page
 * dresses itself with its own ground (`.rp-page`). `children` stands in for the page when the route's error or
 * not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, PearlWipe } from './Chrome';

export default function RebarLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <div className="rr-root">
      <a className="rr-skip" href="#main">
        {t('site.skip', { defaultValue: 'Skip to the page' })}
      </a>
      <Nav />
      <PearlWipe />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
