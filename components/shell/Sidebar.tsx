import { Suspense, lazy, useEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { MoreHorizontal } from 'lucide-react';
import { useResolvedUser, useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { SIDEBAR_SECTIONS, currentSection, isViewerPath, viewerPathFor } from './sections';
import { usePathname, useRenderedPathname } from './shell-router-state';
import { useSectionLabels } from './use-section-labels';
import { useInboxCount } from './use-inbox-count';
import { useSidebarSlotRef } from './sidebar-slot';
import { clusterPlaces, isNavGroup, isNavLeafActive, navIconFor, sidebarPlaces } from '@/lib/sidebar-nav';
import { useLayoutStore } from '@/stores/layoutStore';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { Handle } from '@/components/ui/handle';

/** The handle's menu is a lazy chunk: nothing in it is needed until it is opened. */
const AccountMenu = lazy(() =>
  import('./AccountMenu').then((m) => ({
    default: m.AccountMenu,
  })),
);

/**
 * The desktop STEM (Meniscus, 2026-12-08), top to bottom: the studio's mark and name, the four section words (Feed,
 * Inbox, Explore, Create), the places in three groups (play and read; buy and trade; what the studio builds), each
 * an icon and a word on one left edge, and at the foot the BULB where the globe sits. Between 1024 and 1279 the
 * account row sits above the bulb; from 1280 the margin carries it. The current place is a pearl droplet. It never
 * scrolls: the bulb keeps its place and the lists give way, a whole link at a time.
 *
 * THE ACCOUNT ROW IS "YOU" (owner, 2026-11-13). The avatar and handle are one link to the viewer's own profile, marked
 * current there; the three dots beside it open the account menu. Signed out, the row is "Sign in".
 *
 * It is plain markup with links, so it is complete with scripting off (B1). Below 1024px it is not displayed
 * (site-shell.css) and the phone bar and the globe navigate.
 */
export function Sidebar() {
  const { t } = useTranslation('feed');
  const pathname = usePathname();
  const { data: session, isPending: sessionUnknown } = useSession();
  // Steel M9: when the session resolves on the client, the account block replaces its empty slot.
  const accountArrival = useArrival(!sessionUnknown);
  const { resolved } = useResolvedUser();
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
  useEffect(() => {
    if (sessionUnknown) return;
    useLayoutStore.getState().hydrate({ remote: signedIn });
  }, [sessionUnknown, signedIn]);
  const more = useMemo(
    () =>
      sidebarPlaces(placesOrder, placesHidden)
        .flatMap((item) => (isNavGroup(item) ? item.children : [item]))
        .filter(
          (leaf) =>
            (!leaf.requiresAuth || signedIn) &&
            (!leaf.requiresAdmin || isAdmin) &&
            !(riskHidden && isRiskSurfacePath(leaf.href)),
        ),
    [placesOrder, placesHidden, signedIn, isAdmin, riskHidden],
  );

  // The lists show as many links as the window's height leaves room for (owner, 2026-11-12: no scrollbar in the
  // sidebar, the globe comes first). CSS does the fitting: each list is a wrapping column, so a link that does not fit
  // moves to a second column that is clipped (site-shell.css). This only takes the links that are not wholly in view
  // out of the tab order and the accessibility tree; with scripting off they are clipped all the same. Read on resize,
  // never per frame.
  const innerRef = useRef<HTMLDivElement | null>(null);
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

  const menuAnchor = useRef<HTMLButtonElement | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [menuMounted, setMenuMounted] = useState(false);
  const toggleMenu = () => {
    setMenuMounted(true);
    setMenuOpen((open) => !open);
  };

  const handle = resolved?.handle || user?.handle || null;
  const name =
    resolved?.name ||
    user?.name ||
    t('shell-you-fallback', {
      defaultValue: 'You',
    });

  return (
    <aside className="site-sidebar">
      <div ref={innerRef} className="site-sidebar__inner">
        <p className="site-sidebar__brand">
          <Link
            to="/"
            className="lq-brand"
            aria-label={t('shell-home-aria', {
              defaultValue: 'RMH Studios front page',
            })}
          >
            <img className="lq-mark" src="/favicon.svg" alt="" width={30} height={30} decoding="async" />
            {t('shell-brand', {
              defaultValue: 'RMH Studios',
            })}
          </Link>
        </p>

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
            <ul className="site-sidebar__list site-sidebar__list--more">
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

        {user ? (
          <div className={cn('site-sidebar__account', accountArrival)}>
            <Link
              to={viewerPath ?? '/login'}
              className="site-sidebar__handle"
              aria-label={t('shell-your-profile', {
                defaultValue: 'Your profile, {{name}}',
                name: handle ? `@${handle}` : name,
              })}
              aria-current={isViewerPath(pathname, viewerPath) ? 'page' : undefined}
            >
              <UserAvatar src={resolved?.image || user.image} alt="" size={28} fallbackName={name} />
              <span className="site-sidebar__handle-text">{handle ? <Handle handle={handle} /> : name}</span>
            </Link>
            <Button
              ref={menuAnchor}
              type="button"
              variant="ghost"
              size="icon-xs"
              aria-label={t('shell-account-menu', {
                defaultValue: 'More',
              })}
              title={t('shell-account-menu', {
                defaultValue: 'More',
              })}
              aria-haspopup="menu"
              aria-expanded={menuOpen}
              onClick={toggleMenu}
            >
              <MoreHorizontal className="size-4" aria-hidden />
            </Button>
            {menuMounted && (
              <Suspense fallback={null}>
                <AccountMenu
                  open={menuOpen}
                  onClose={() => setMenuOpen(false)}
                  anchorRef={menuAnchor}
                  profileHref={viewerPath ?? '/login'}
                />
              </Suspense>
            )}
          </div>
        ) : sessionUnknown ? (
          <div className="site-sidebar__account" aria-hidden />
        ) : (
          <div className={cn('site-sidebar__account', accountArrival)}>
            <Link
              to="/login"
              search={{
                callbackURL: undefined,
              }}
              className="site-sidebar__handle"
            >
              {t('shell-sign-in', {
                defaultValue: 'Sign in',
              })}
            </Link>
          </div>
        )}
        {/* The globe itself is GlobeNav's (one element for phone and desktop); this is the bulb it sits in. */}
        <div className="site-sidebar__globe-space" aria-hidden />

      </div>
    </aside>
  );
}
