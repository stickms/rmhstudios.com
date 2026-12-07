/**
 * Rebar & Rutabaga — the banquet site's shell. Scopes the whole system under
 * `.rr-root` (black velvet, candlelight; it ignores the main site's Day and
 * Night editions) and renders the nav, the curtain, the page and the footer.
 * `children` stands in for the page when the route's error or not-found page renders.
 */
import { useState } from 'react';
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Curtain, Footer, Nav } from './shared';
import { OrnamentDefs } from './ornament';
import { useReveals } from './motion/useReveals';

export default function RebarLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  useReveals(root);
  return (
    <div className="rr-root" ref={setRoot}>
      <OrnamentDefs />
      <a className="rr-skip" href="#main">
        {t('site.skip', { defaultValue: 'Skip to the page' })}
      </a>
      <Nav />
      <Curtain />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
