import { useEffect, useMemo, useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Search } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { SIDEBAR_SECTIONS, currentSection, viewerPathFor } from './sections';
import { ShellAccount } from './ShellAccount';
import { usePathname, useRenderedPathname } from './shell-router-state';
import { useSectionLabels } from './use-section-labels';
import { useInboxCount } from './use-inbox-count';
import { useSidebarSlotRef } from './sidebar-slot';
import { useStemGlide } from './use-stem-glide';
import { clusterPlaces, isNavGroup, isNavLeafActive, navIconFor, sidebarPlaces } from '@/lib/sidebar-nav';
import { useLayoutStore } from '@/stores/layoutStore';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';

/**
 * The desktop STEM (Meniscus, 2026-12-08), top to bottom: the studio's mark and name, the four section words (Feed,
 * Inbox, Explore, Create), the places in three groups (play and read; buy and trade; what the studio builds), each
 * an icon and a word on one left edge, and at the foot the BULB where the globe sits. The current place is a pearl
 * droplet. It never scrolls: the bulb keeps its place and the lists give way, a whole link at a time.
 *
 * Wherever the margin is not displayed (1024 to 1279, and a page with no margin), the brand row carries what the margin
 * would: search and the account (ShellAccount: the avatar opens the menu whose first item is "You", or "Sign in").
 * The studio's name gives them its room there, and stays the link's accessible name. They cost the places no height.
 *
 * It is plain markup with links, so it is complete with scripting off (B1). Below 1024px it is not displayed
 * (site-shell.css) and the phone bar and the globe navigate.
 */
export function Sidebar() {
  const { t } = useTranslation('feed');
  const pathname = usePathname();
  const { data: session, isPending: sessionUnknown } = useSession();
  const user = session?.user as
    | {
        id: string;
        handle?: string | null;
        name?: string | null;
        image?: string | null;
      }
    | undefined;
  const viewerPath = viewerPathFor(user);
  const current = currentSection(pathname);
  const labels = useSectionLabels();
  const inbox = useInboxCount(Boolean(session));
  // Under the word of the section on screen: that page's own index (Explore's sections), portalled in
  // (./sidebar-slot). The rendered pathname, not the URL: the page that fills the slot stays mounted until the next one
  // has loaded.
  const localSection = currentSection(useRenderedPathname());
  const setLocalSlot = useSidebarSlotRef(localSection);

  // The places the five words do not name (owner, 2026-11-12: "add more links to the left sidebar on desktop"): every
  // other destination the globe carries, as a second, quieter list of words.
  const isAdmin = Boolean(
    (
      session?.user as
        | {
            isAdmin?: boolean;
          }
        | undefined
    )?.isAdmin,
  );
  const signedIn = Boolean(session);
  // A self-excluded member does not see the coin games listed (W8).
  const riskHidden = useRiskSurfacesHidden();
  // The places, in the viewer's saved arrangement (Settings → Layout). The store reads its local mirror on mount and
  // the account row after it; the server render and the first client paint use the default order, so nothing
  // mismatches at hydration.
  const placesOrder = useLayoutStore((s) => s.sidebar.order);
  const placesHidden = useLayoutStore((s) => s.sidebar.hidden);
  // The optional places the viewer added (the Toolbox; lib/sidebar-nav.ts SIDEBAR_PINNABLE).
  const placesPinned = useLayoutStore((s) => s.sidebar.pinned);
  useEffect(() => {
    if (sessionUnknown) return;
    useLayoutStore.getState().hydrate({ remote: signedIn });
  }, [sessionUnknown, signedIn]);
  const more = useMemo(
    () =>
      sidebarPlaces(placesOrder, placesHidden, placesPinned)
        .flatMap((item) => (isNavGroup(item) ? item.children : [item]))
        .filter(
          (leaf) =>
            (!leaf.requiresAuth || signedIn) &&
            (!leaf.requiresAdmin || isAdmin) &&
            !(riskHidden && isRiskSurfacePath(leaf.href)),
        ),
    [placesOrder, placesHidden, placesPinned, signedIn, isAdmin, riskHidden],
  );

  // The lists show as many links as the window's height leaves room for (owner, 2026-11-12: no scrollbar in the
  // sidebar, the globe comes first). CSS does the fitting: each list is a wrapping column, so a link that does not fit
  // moves to a second column that is clipped (site-shell.css). This only takes the links that are not wholly in view
  // out of the tab order and the accessibility tree; with scripting off they are clipped all the same. Read on resize,
  // never per frame.
  const innerRef = useRef<HTMLDivElement | null>(null);
  useStemGlide(innerRef);
  useEffect(() => {
    const inner = innerRef.current;
    if (!inner) return;
    const fit = () => {
      for (const list of Array.from(inner.querySelectorAll<HTMLElement>('.site-sidebar__list'))) {
        const first = list.firstElementChild as HTMLElement | null;
        if (!first) continue;
        const column = first.offsetLeft;
        const floor = list.offsetTop + list.clientHeight + 1;
        for (const item of Array.from(list.children) as HTMLElement[]) {
          item.inert = Math.abs(item.offsetLeft - column) > 1 || item.offsetTop + item.offsetHeight > floor;
        }
      }
    };
    fit();
    window.addEventListener('resize', fit, {
      passive: true,
    });
    // A page's own index arriving under its section's word (./sidebar-slot) takes room from the second list.
    const sections = inner.querySelector('.site-sidebar__sections');
    const ro = typeof ResizeObserver === 'undefined' || !sections ? null : new ResizeObserver(fit);
    if (ro && sections) ro.observe(sections);
    return () => {
      window.removeEventListener('resize', fit);
      ro?.disconnect();
    };
  }, [more]);

  return (
    <aside className="site-sidebar">
      <div ref={innerRef} className="site-sidebar__inner">
        <div className="site-sidebar__brand">
          <Link
            to="/"
            className="lq-brand"
            aria-label={t('shell-home-aria', {
              defaultValue: 'RMH Studios front page',
            })}
          >
            <span className="lq-mark" aria-hidden />
            <span className="site-sidebar__brand-name">
              {t('shell-brand', {
                defaultValue: 'RMH Studios',
              })}
            </span>
          </Link>
          <div className="site-sidebar__tools">
            <Link
              to="/explore"
              search={{ q: '', tab: 'top' }}
              className="lq-act"
              aria-label={t('shell-search', { defaultValue: 'Search' })}
              title={t('shell-search', { defaultValue: 'Search' })}
            >
              <Search aria-hidden />
            </Link>
            <ShellAccount />
          </div>
        </div>

        <nav
          className="site-sidebar__sections"
          aria-label={t('shell-sections-label', {
            defaultValue: 'Sections',
          })}
        >
          <ul className="site-sidebar__list">
            {SIDEBAR_SECTIONS.map((section) => {
              const label = labels[section.id];
              const active = current === section.id;
              const count = section.id === 'inbox' ? inbox : 0;
              const Icon = navIconFor(section.href(null));
              return (
                <li key={section.id}>
                  <Link
                    to={section.href(viewerPath)}
                    className="site-sidebar__link"
                    aria-current={active ? 'page' : undefined}
                  >
                    {Icon && <Icon aria-hidden />}
                    <span className="site-sidebar__label">{label}</span>
                    {count > 0 && (
                      <span className="site-sidebar__count lq-badge">
                        <span aria-hidden>{count > 99 ? '99+' : count}</span>
                        <span className="sr-only">
                          {t('shell-unread-count', {
                            count,
                            defaultValue_one: '{{count}} unread',
                            defaultValue_other: '{{count}} unread',
                          })}
                        </span>
                      </span>
                    )}
                  </Link>
                  {section.id === localSection && <div ref={setLocalSlot} className="site-sidebar__local" />}
                </li>
              );
            })}
          </ul>
        </nav>

        {more.length > 0 && (
          <nav
            className="site-sidebar__more"
            aria-label={t('shell-sections-more', {
              defaultValue: 'More places',
            })}
          >
            <ul className="site-sidebar__list">
              {clusterPlaces(more).flatMap((group) =>
                group.map((leaf, i) => {
                  const Icon = leaf.icon;
                  const label = (
                    <>
                      <Icon aria-hidden />
                      <span className="site-sidebar__label">
                        {t(leaf.tKey, {
                          defaultValue: leaf.label,
                        })}
                      </span>
                    </>
                  );
                  return (
                    <li key={leaf.id} data-break={i === 0 ? '' : undefined}>
                      {leaf.external ? (
                        <a href={leaf.href} className="site-sidebar__link">
                          {label}
                        </a>
                      ) : (
                        <Link
                          to={leaf.href}
                          className="site-sidebar__link"
                          aria-current={isNavLeafActive(pathname, leaf) ? 'page' : undefined}
                        >
                          {label}
                        </Link>
                      )}
                    </li>
                  );
                }),
              )}
            </ul>
          </nav>
        )}

        {/* The globe itself is GlobeNav's (one element for phone and desktop); this is the bulb it sits in. */}
        <div className="site-sidebar__globe-space" aria-hidden />

      </div>
    </aside>
  );
}
