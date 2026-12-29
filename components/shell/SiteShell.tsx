import type { ReactNode } from 'react';
import { ShellLayoutContext } from '@/components/feed/shell-context';
import { AltimeterSlot } from './AltimeterSlot';
import { FabLane } from './FabLane';
import { GlobeNav } from './GlobeNav';
import { MarginColumn } from './MarginColumn';
import { MarginSlotProvider } from './margin-slot';
import { SidebarSlotProvider } from './sidebar-slot';
import { ShellBar } from './ShellBar';
import { ShellEffects } from './ShellEffects';
import { Sidebar } from './Sidebar';
import { SkipLink } from './SkipLink';
import '@/components/ui/liquid.css';
import './site-shell.css';
import './orbit-signature.css';

interface SiteShellProps {
  children: ReactNode;
  /** Global dialogs and notices (cookie notice, first-run modals, shortcuts). */
  overlays?: ReactNode;
}

/**
 * The frame every standard route sits in (Meniscus, 2026-12-08; site-shell.css says how it is laid out).
 *
 * Phone: the 56px bar at the top of the page, one column, and the globe floating bottom-centre in its dish; apart from
 * the globe, the only fixed element is the owner's exception (L1a, 2026-11-20): one floating-actions pill in the
 * bottom-right lane, and the altimeter's grip, which comes up on the edge only during a fast scroll (Altimeter.tsx). Desktop: the stem of places with the globe held in its bulb, the content, and the margin, centred
 * in the window. The globe is in the stem's own sticky box, so it moves with the stem and nothing on a desktop page is
 * fixed.
 *
 * This file is markup: it calls no hook, and which columns show is CSS (grid and media queries), so the shell is
 * complete with scripting off (B1). The pieces that need the client (the signed-in account, the unread count, the
 * globe's open state) are children, each of which renders its complete resting state on the server.
 *
 * `children` and `overlays` are unchanged from the old shell, so `_site.tsx` and the router's pending fallback keep working.
 */
export function SiteShell({ children, overlays }: SiteShellProps) {
  return (
    <ShellLayoutContext value>
      <MarginSlotProvider>
        <SidebarSlotProvider>
          <div className="vibe-app site-shell">
            <SkipLink />
            <ShellBar />
            <div className="site-shell__frame">
              <Sidebar />
              {/* Inside the frame: on desktop the globe's box is a grid item laid over the sidebar's cell (globe-nav.css).
                  Before the page, so that it is there while a page's lists are on their way (web-rs `Page::early`). */}
              <GlobeNav />
              <main id="main-content" tabIndex={-1} className="site-main page-root">
                {children}
              </main>
              {/* The page's height as an instrument: in the gutter on desktop, a fast-scroll grip on a phone. */}
              <AltimeterSlot />
              <MarginColumn />
            </div>
            <ShellEffects />
            <FabLane />
            {overlays}
          </div>
        </SidebarSlotProvider>
      </MarginSlotProvider>
    </ShellLayoutContext>
  );
}
