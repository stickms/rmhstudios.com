/**
 * Rebar & Rutabaga: the shell. The chrome (the torn nav strip, the scrapbook menu, the stamped footer, the splash wipe)
 * around a `<main>` that each page dresses with its own palette, faces and collage. `children` stands in for the page
 * when the route's error or not-found page renders.
 *
 * `data-rr-tier` carries the motion tier (useMotionTier: `still` on the server and before scripts, then `lite` or
 * `full`), so a sheet can keep its heavier loops for the full tier and its compositor drifts for both.
 */
import { createContext, useContext, useRef } from 'react';
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, SplashWipe } from './Chrome';
import { useMotionTier } from './motion/useLiveLoop';
import { useOffscreenPause } from './motion/useOffscreenPause';
import { useRestless } from './motion/useRestless';

/** True inside the shell: a not-found or error page drawn in the layout's own outlet must not draw a second shell. */
const InShell = createContext(false);

export default function RebarLayout({ children }: { children?: ReactNode }) {
  const nested = useContext(InShell);
  if (nested) return <>{children ?? <Outlet />}</>;
  return <Shell>{children}</Shell>;
}

function Shell({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const tier = useMotionTier();
  const root = useRef<HTMLDivElement>(null);
  useOffscreenPause(root, tier);
  useRestless(root, tier);
  return (
    <InShell.Provider value={true}>
      <div className="rr-root" data-rr-tier={tier} ref={root}>
        <a className="rr-skip" href="#main">
          {t('site.skip', { defaultValue: 'Skip to the page' })}
        </a>
        <Nav />
        <SplashWipe />
        <main id="main">{children ?? <Outlet />}</main>
        <Footer />
      </div>
    </InShell.Provider>
  );
}
