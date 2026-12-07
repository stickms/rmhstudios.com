/**
 * RMH Deeplink's shell: everything scoped under `.dl-root` (lapis night, gilt, vellum; it ignores the site's Day and
 * Night editions), with its own nav, menu and footer. `children` stands in for the page when the route's error or
 * not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav } from './shared';

export default function DeeplinkLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-deeplink');
  return (
    <div className="dl-root">
      <a className="dl-skip" href="#main">
        {t('skip', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
