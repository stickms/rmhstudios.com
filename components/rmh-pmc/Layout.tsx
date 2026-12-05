/**
 * RMH PMC layout shell — scopes the system under `.rmhp-root` (dark only) and
 * renders the nav, the route-change wipe, the page, the footer and the cursor.
 */
import { Outlet } from '@tanstack/react-router';
import '@fontsource-variable/archivo/wdth.css';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, PageWipe } from './shared';
import { Cursor } from './motion/Cursor';

export default function RmhPmcLayout() {
  const { t } = useTranslation('c-rmh-pmc');
  return (
    <div className="rmhp-root">
      <a className="skip-link" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <PageWipe />
      <main id="main">
        <Outlet />
      </main>
      <Footer />
      <Cursor />
    </div>
  );
}
