/**
 * RMH Capital's layout. Scopes the whole system under `.rmhc-root` (its own tokens, one family, one scheme; it
 * ignores the main site's Day and Night editions and uses none of its UI): the skip link first, the top bar, and
 * the page. Every page renders its own `<Tape>`, which holds the sideways scroller, the footer and the axis rail.
 * `children` stands in for the page when the route's error or not-found page renders. The router renders a
 * not-found page for an unknown child address inside this layout's own outlet, so a layout already inside one
 * renders only its page: never a second top bar.
 *
 * The journey (Journey.tsx) is rendered here, not by its routes: whenever the matched route is one of its four
 * addresses (journey/paths.ts) the layout renders `<Journey>` in the same place, and those routes render nothing.
 * Moving between the four addresses (the address following the tape, a link's travel, Back and Forward) therefore
 * never remounts it. Every other page comes through the `<Outlet>` as before.
 */
import { createContext, useContext, useEffect } from 'react';
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { TopBar } from './chrome/TopBar';
import { GlassFilters } from './glass/GlassFilters';
import { InkProvider } from './ink/InkProvider';
import Journey from './Journey';
import { focusVisibleHeading } from './tape/Chapter';
import { tapeStore } from './tape/store';
import { journeyChapterOf, journeyChapterOfRoute } from './journey/paths';

const InLayout = createContext(false);

/** The two grounds the section paints (styles/core.css: --rc-paper, --rc-deep), for the browser's own chrome. */
const GROUND_COLOR = { paper: '#eef0eb', deep: '#0a1f1a' } as const;

/**
 * The page behind the section follows the section's ground (Day and Night alike: the section keeps one scheme). The
 * ground under the middle of the screen is written on `<html>` as `data-rc-ground`, which styles/core.css reads for the
 * page's background, and as the browser's `theme-color`, so an overscroll, a safe area, an Android address bar or
 * Safari's bars carry paper over paper and deep over the deep screens and never the Night colour. The tag the site's
 * pre-paint script wrote is restored when the section unmounts.
 */
function useDocumentGround(skip: boolean) {
  useEffect(() => {
    if (skip) return;
    const html = document.documentElement;
    const found = document.head.querySelector<HTMLMetaElement>('meta[name="theme-color"][data-rmh-theme]');
    const before = found?.content;
    const meta = found ?? document.createElement('meta');
    if (!found) {
      meta.name = 'theme-color';
      meta.setAttribute('data-rmh-theme', '');
      document.head.appendChild(meta);
    }
    const apply = (ground: 'paper' | 'deep') => {
      html.setAttribute('data-rc-ground', ground);
      meta.content = GROUND_COLOR[ground];
    };
    apply(tapeStore.get().ground ?? 'paper');
    const off = tapeStore.subscribe((s) => apply(s.ground ?? 'paper'));
    return () => {
      off();
      html.removeAttribute('data-rc-ground');
      if (!found) meta.remove();
      else if (before !== undefined) meta.content = before;
    };
  }, [skip]);
}

export default function RmhCapitalLayout({ children }: { children?: ReactNode }) {
  const nested = useContext(InLayout);
  useDocumentGround(nested);
  const { t } = useTranslation('c-rmh-capital');
  // The matched leaf route decides (it changes when the new page is ready, not when the address does, so a link
  // from the journey to a deal keeps the journey on screen until the deal page can replace it).
  const chapter = useRouterState({
    select: (s) => {
      const matches = (s as { matches?: { routeId: string }[] }).matches;
      return matches?.length
        ? journeyChapterOfRoute(matches[matches.length - 1]!.routeId)
        : journeyChapterOf(s.location.pathname);
    },
  });
  // Tab out of the top bar on the journey continues from the chapter the reader is in, not from the opening
  // (whose controls would pull the tape back to the start).
  useEffect(() => {
    if (nested || !chapter) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Tab' || e.shiftKey) return;
      const id = tapeStore.get().chapter;
      const target = e.target as HTMLElement | null;
      const bar = target?.closest?.('header.rc-top');
      if (!target || !id || id === 'opening' || !bar || target.getAttribute('aria-expanded') === 'true') return;
      const tabbable = Array.from(
        bar.querySelectorAll<HTMLElement>('a[href], button:not([disabled]), [tabindex]:not([tabindex="-1"])'),
      );
      if (tabbable[tabbable.length - 1] !== target) return;
      e.preventDefault();
      focusVisibleHeading(id);
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [nested, chapter]);
  if (nested) return <>{children ?? <Outlet />}</>;
  return (
    <InLayout.Provider value>
      <div className="rmhc-root">
        <a
          className="rc-skip"
          href="#main"
          onClick={(e) => {
            // On the journey the skip goes to the heading of the chapter the reader is in, not to the top of the
            // tape (and the address keeps no #main).
            const id = tapeStore.get().chapter;
            if (!chapter || !id) return;
            e.preventDefault();
            focusVisibleHeading(id);
          }}
        >
          {t('skip-to-content', { defaultValue: 'Skip to content' })}
        </a>
        <TopBar />
        <main id="main" tabIndex={-1}>
          {children ?? (
            <>
              {chapter ? <Journey chapter={chapter} /> : null}
              <Outlet />
            </>
          )}
        </main>
        <GlassFilters />
        <InkProvider />
      </div>
    </InLayout.Provider>
  );
}
