import type { ReactNode } from 'react';
import { ShellLayoutContext } from '@/components/feed/shell-context';
import { flyCanvas } from '@/components/flyover/canvas/ref';
import { WorldHost } from '@/components/world/WorldHost';
import { EditionsBar } from './EditionsBar';
import { EditionsPhone } from './EditionsPhone';
import { FabLane } from './FabLane';
import { GlobeNav } from './GlobeNav';
import { MarginColumn } from './MarginColumn';
import { MarginSlotProvider } from './margin-slot';
import { ShellEffects } from './ShellEffects';
import { Sidebar } from './Sidebar';
import { SkipLink } from './SkipLink';
import './site-shell.css';
import './editions.css';

interface SiteShellProps {
  children: ReactNode;
  /** Global dialogs and notices (cookie notice, first-run modals, shortcuts). */
  overlays?: ReactNode;
}

/**
 * The frame every standard route sits in (Steel section 9, L1 to L7).
 *
 * Phone: one column, the page title scrolls, the globe is the only fixed element apart from the owner's exception
 * (L1a, 2026-11-20): one floating-actions pill in the bottom-right lane. Desktop: a sidebar of the
 * sections at the window's edge, the content, and a margin, spanning the window (site-shell.css), and the globe is in the
 * sidebar's own sticky box, so it moves with the sidebar and nothing on a desktop page is fixed.
 *
 * This file is markup: it calls no hook, and which columns show is CSS (grid and media queries), so the shell is
 * complete with scripting off (B1). The pieces that need the client (the signed-in handle, the unread count, the
 * globe's open state) are children, each of which renders its complete resting state on the server.
 *
 * `children` and `overlays` are unchanged from the old shell, so `_site.tsx` and the router's pending fallback keep working.
 */
export function SiteShell({ children, overlays }: SiteShellProps) {
  return (
    <ShellLayoutContext value>
      <MarginSlotProvider>
        <div className="vibe-app site-shell">
          <SkipLink />
          <EditionsBar />
          {/* The graph behind every page, flown through as it scrolls, and the index's leader lines (editions.css). */}
          <canvas className="ed-sky" data-fly-canvas="sky" ref={flyCanvas} aria-hidden="true" />
          <div className="site-shell__frame">
            <Sidebar />
            <main id="main-content" tabIndex={-1} className="site-main page-root">
              {children}
            </main>
            <MarginColumn />
            {/* A handset in the gap beside the feed from 1760px, above the globe (editions.css). */}
            <EditionsPhone />
            {/* Inside the frame: on desktop the globe's box is a grid item laid over the sidebar's cell (globe-nav.css). */}
            <GlobeNav />
          </div>
          <ShellEffects />
          <FabLane />
          {/* The page in 3D, on ~, ?world or Explore (components/world/, docs/world.md). Nothing until asked. */}
          <WorldHost />
          {overlays}
        </div>
      </MarginSlotProvider>
    </ShellLayoutContext>
  );
}
