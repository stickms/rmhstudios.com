/**
 * Rebar & Rutabaga: the shell. Graphite chrome (nav, overlay, footer, the pearl wipe) around a `<main>` that each page
 * dresses itself. `.rr-root` still carries the old velvet system for the pages that have not been redesigned yet; a
 * redesigned page brings its own ground (`.rr-page`) and covers it. `children` stands in for the page when the route's
 * error or not-found page renders.
 */
import { useState } from 'react';
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, PearlWipe } from './Chrome';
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
      <PearlWipe />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
