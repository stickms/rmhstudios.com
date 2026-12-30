import { useEffect, useId, useMemo, useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';
import { SIDEBAR_NAV, SIDEBAR_PINNABLE, isNavGroup, isNavLeafActive, type NavLeaf } from '@/lib/sidebar-nav';
import { GlobeBar } from './GlobeBar';
import { still } from '@/lib/planet/globe/still';
import { crown, seed, standStyle, wide } from '@/lib/planet/globe/tree';
import { SECTIONS, currentSection, viewerPathFor } from './sections';
import { usePathname } from './shell-router-state';
import { useSidebarArrangement } from './use-layout-prefs';
import { useInboxCount } from './use-inbox-count';
import { useSectionLabels } from './use-section-labels';
import './globe-nav.css';

const LEAVES: readonly NavLeaf[] = SIDEBAR_NAV.flatMap((item) => (isNavGroup(item) ? item.children : [item]));

/**
 * The small ball's still tree. The server draws it with the page; in the browser it stays as it came, so the code that
 * draws it is not sent (lib/planet draws it for a page that came without).
 */
const MOON = import.meta.env.SSR ? still('seed', seed(12), null) : '';

/**
 * The globe (docs/design/navigation.md), as plain markup: the small ball with the button on it (all a phone has at rest),
 * every place as a name at the end of its limb, and the account's bar. globe-nav.css draws it at rest and lib/planet moves it; this
 * component holds no state of it, and writes none of the attributes that file owns. Rust draws the same markup
 * (web-rs/crates/ui/src/shell/globe.rs).
 *
 * Without the script the small globe is a link to `/sections`, and the sidebar works as it is.
 */
export function GlobeNav() {
  const { t } = useTranslation('feed');
  const pathname = usePathname();
  const { data: session } = useSession();
  const inbox = useInboxCount(Boolean(session));
  const labels = useSectionLabels();
  const signedIn = Boolean(session);
  const isAdmin = Boolean((session?.user as { isAdmin?: boolean } | undefined)?.isAdmin);
  // A self-excluded member does not get the coin games (W8).
  const riskHidden = useRiskSurfacesHidden();
  const { pinned } = useSidebarArrangement();
  const places = useMemo(
    () =>
      // The Toolbox, for a viewer who pinned it, comes after Developer.
      LEAVES.flatMap((leaf) =>
        leaf.id === '/developer' ? [leaf, ...SIDEBAR_PINNABLE.filter((p) => pinned.includes(p.id))] : [leaf],
      ).filter(
        (leaf) =>
          (!leaf.requiresAuth || signedIn) &&
          (!leaf.requiresAdmin || isAdmin) &&
          !(riskHidden && isRiskSurfacePath(leaf.href)),
      ),
    [signedIn, isAdmin, riskHidden, pinned],
  );
  const section = currentSection(pathname);

  // The sections a sideways swipe on the globe steps through; "You" only for a signed-in viewer.
  const viewerPath = viewerPathFor(session?.user as { id: string; handle?: string | null } | undefined);
  const ring = SECTIONS.filter((s) => s.id !== 'you' || signedIn);
  const at = ring.findIndex((s) => s.id === section);
  const prev = at > 0 ? ring[at - 1] : undefined;
  const next = ring[at + 1];

  const wordFor = (place: NavLeaf): string =>
    place.href === '/' ? labels.front : t(place.tKey, { defaultValue: place.label });
  const current = places.findIndex((place) => isNavLeafActive(pathname, place));
  const stands = crown(
    places.map((place) => wide(wordFor(place))),
    current < 0 ? null : current,
  ).map((stand, i) => standStyle('crown', stand, i));

  const navId = useId();
  const rootRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void import('@/lib/planet/planet').then(({ mountPlanet }) => {
      if (!gone && rootRef.current) stop = mountPlanet(rootRef.current);
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, []);

  const open = t('shell-globe-open', { defaultValue: 'Open navigation' });
  const unread = t('shell-unread-count', {
    count: inbox,
    defaultValue_one: '{{count}} unread',
    defaultValue_other: '{{count}} unread',
  });

  return (
    // The floating stack (cookie notice, mini-player) lifts clear of it (comfort-suite.css).
    <div ref={rootRef} className="globe-nav" data-floating="hub">
      <div className="globe-nav__veil" aria-hidden />
      <div className="globe-nav__dock">
        <div className="globe-nav__moon" aria-hidden suppressHydrationWarning dangerouslySetInnerHTML={{ __html: MOON }} />
        <button
          type="button"
          className="globe-nav__globe"
          data-globe-button=""
          data-close={t('shell-globe-close', { defaultValue: 'Close navigation' })}
          aria-expanded={false}
          aria-controls={navId}
          aria-label={open}
        />
        {/* The sections either side, named while a swipe heads their way. */}
        <span className="globe-nav__peek" aria-hidden>
          {prev && (
            <Link to={prev.href(viewerPath)} data-side="prev" tabIndex={-1}>
              <ChevronLeft />
              {labels[prev.id]}
            </Link>
          )}
          {next && (
            <Link to={next.href(viewerPath)} data-side="next" tabIndex={-1}>
              {labels[next.id]}
              <ChevronRight />
            </Link>
          )}
        </span>
        {inbox > 0 && (
          <span className="globe-nav__dot">
            <span className="sr-only">{unread}</span>
          </span>
        )}
        <a className="globe-nav__fallback" href="/sections">
          {open}
        </a>
      </div>
      {/* All of it that moves: the light, which the script puts in, and the names. */}
      <div className="globe-nav__ball">
      <nav
        id={navId}
        className="globe-nav__pins"
        inert
        aria-label={t('shell-sections-label', { defaultValue: 'Sections' })}
      >
        {places.map((place, i) => {
          const here = isNavLeafActive(pathname, place);
          const count = place.badge === 'inbox' ? inbox : 0;
          return (
            <Link
              key={place.id}
              to={place.href}
              className="globe-nav__pin"
              data-place={place.id}
              style={stands[i]}
              draggable={false}
              aria-current={here ? 'page' : undefined}
            >
              <span className="globe-nav__pin-name">{wordFor(place)}</span>
              {count > 0 && (
                <span className="globe-nav__count">
                  <span aria-hidden>{count > 99 ? '99+' : count}</span>
                  <span className="sr-only">{unread}</span>
                </span>
              )}
            </Link>
          );
        })}
      </nav>
      </div>
      <GlobeBar />
    </div>
  );
}
